pub(crate) mod images;

use self::images::ReviewImageCache;
use super::{conflict::WindowGeometry, tasks::TaskHandle, SannyGitApp};
use crate::{
    git, i18n,
    review::{MergeMethod, PrStateFilter, PullRequest, ReviewComment, Target},
};
use eframe::egui::Context;
use std::path::Path;

type ListResult = Result<(Target, Vec<PullRequest>, bool), String>;
type CommentsResult = Result<(u64, Vec<ReviewComment>), String>;

pub(crate) struct ReviewBoardWindow {
    pub root: String,
    pub target: Option<Target>,
    pub has_token: bool,
    pub filter: PrStateFilter,
    pub filter_query: String,
    pub pulls: Vec<PullRequest>,
    pub selected: Option<usize>,
    pub comments: Vec<ReviewComment>,
    pub comments_for: Option<u64>,
    pub comment_draft: String,
    pub merge_method: MergeMethod,
    pub status_message: Option<String>,
    pub initial_window_geometry: Option<WindowGeometry>,
    pub focused: bool,
    pub revealed: bool,
    pub pending_list: bool,
    pub pending_comments: Option<u64>,
    pub images: ReviewImageCache,
    list_reader: Option<TaskHandle<ListResult>>,
    comments_reader: Option<TaskHandle<CommentsResult>>,
    action_worker: Option<TaskHandle<Result<&'static str, String>>>,
}

impl ReviewBoardWindow {
    pub(crate) fn loading_list(&self) -> bool {
        self.pending_list || self.list_reader.is_some()
    }

    pub(crate) fn loading_comments(&self) -> bool {
        self.pending_comments.is_some() || self.comments_reader.is_some()
    }

    pub(crate) fn running_action(&self) -> bool {
        self.action_worker.is_some()
    }
}

impl SannyGitApp {
    pub(crate) fn open_review_board(&mut self, ctx: &Context) {
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        self.close_review_board();
        self.dialogs.review_board = Some(ReviewBoardWindow {
            root,
            target: None,
            has_token: false,
            filter: PrStateFilter::Open,
            filter_query: String::new(),
            pulls: Vec::new(),
            selected: None,
            comments: Vec::new(),
            comments_for: None,
            comment_draft: String::new(),
            merge_method: MergeMethod::Merge,
            status_message: None,
            initial_window_geometry: None,
            focused: false,
            revealed: false,
            pending_list: true,
            pending_comments: None,
            images: ReviewImageCache::new(),
            list_reader: None,
            comments_reader: None,
            action_worker: None,
        });
        ctx.request_repaint();
    }

    pub(crate) fn close_review_board(&mut self) {
        if self
            .dialogs
            .review
            .as_ref()
            .is_some_and(|form| form.host == super::review::ReviewDialogHost::ReviewBoard)
        {
            self.dialogs.review = None;
        }
        self.dialogs.review_board = None;
    }

    pub(crate) fn review_board_reload(&mut self) {
        if let Some(board) = &mut self.dialogs.review_board {
            board.list_reader = None;
            board.pending_list = true;
            board.status_message = None;
        }
    }

    pub(crate) fn review_board_select(&mut self, index: usize) {
        let Some(board) = &mut self.dialogs.review_board else {
            return;
        };
        board.selected = Some(index);
        if let Some(pr) = board.pulls.get(index) {
            if board.comments_for != Some(pr.number) {
                board.comments.clear();
                board.comments_for = None;
                board.comments_reader = None;
                board.pending_comments = Some(pr.number);
            }
        }
    }

    pub(crate) fn review_board_post_comment(&mut self, ctx: &Context) {
        let Some(board) = &mut self.dialogs.review_board else {
            return;
        };
        if board.running_action() {
            return;
        }
        let body = board.comment_draft.trim().to_owned();
        if body.is_empty() {
            return;
        }
        let Some(target) = board.target.clone() else {
            return;
        };
        let Some(number) = board
            .selected
            .and_then(|i| board.pulls.get(i))
            .map(|pr| pr.number)
        else {
            return;
        };
        board.status_message = Some(i18n::tr_key("review.posting_comment"));
        match TaskHandle::spawn(
            "sannygit-review-comment",
            Some(ctx.clone()),
            None,
            move |_| {
                target
                    .post_comment(number, &body)
                    .map(|()| "review.comment_posted")
            },
        ) {
            Ok(handle) => board.action_worker = Some(handle),
            Err(error) => self.report_git_read_error(false, "review", error.to_string()),
        }
    }

    pub(crate) fn review_board_merge(&mut self, ctx: &Context) {
        let Some(board) = &mut self.dialogs.review_board else {
            return;
        };
        if board.running_action() {
            return;
        }
        let Some(target) = board.target.clone() else {
            return;
        };
        let Some(number) = board
            .selected
            .and_then(|i| board.pulls.get(i))
            .map(|pr| pr.number)
        else {
            return;
        };
        let method = board.merge_method;
        board.status_message = Some(i18n::tr_key("review.merging_pr"));
        match TaskHandle::spawn(
            "sannygit-review-merge",
            Some(ctx.clone()),
            None,
            move |_| {
                target
                    .merge_pull_request(number, method)
                    .map(|()| "review.pr_merged")
            },
        ) {
            Ok(handle) => board.action_worker = Some(handle),
            Err(error) => self.report_git_read_error(false, "review", error.to_string()),
        }
    }

    pub(super) fn poll_review_board(&mut self, ctx: &Context) {
        let Some(board) = &mut self.dialogs.review_board else {
            return;
        };
        board.images.poll(ctx);
        if let Some(res) = TaskHandle::poll(&mut board.action_worker) {
            match res.and_then(|r| r) {
                Ok(key) => {
                    board.status_message = Some(i18n::tr_key(key));
                    if key == "review.comment_posted" {
                        board.comment_draft.clear();
                        if let Some(pr) = board.selected.and_then(|i| board.pulls.get(i)) {
                            board.pending_comments = Some(pr.number);
                        }
                    } else if key == "review.pr_merged" {
                        board.pending_list = true;
                    }
                }
                Err(error) => {
                    board.status_message = None;
                    let msg = if error.starts_with("review.") {
                        i18n::tr_key(&error)
                    } else {
                        error
                    };
                    self.report_git_read_error(false, "review", msg);
                }
            }
            return;
        }
        if let Some(res) = TaskHandle::poll(&mut board.list_reader) {
            match res.and_then(|r| r) {
                Ok((target, pulls, has_token)) => {
                    board.target = Some(target);
                    board.has_token = has_token;
                    let first_num = pulls.first().map(|pr| pr.number);
                    board.pulls = pulls;
                    board.selected = first_num.map(|_| 0);
                    board.comments.clear();
                    board.comments_for = None;
                    board.pending_comments = first_num;
                }
                Err(error) => {
                    let msg = if error.starts_with("review.") {
                        i18n::tr_key(&error)
                    } else {
                        error
                    };
                    self.report_git_read_error(false, "review", msg);
                }
            }
            return;
        }
        if let Some(res) = TaskHandle::poll(&mut board.comments_reader) {
            match res.and_then(|r| r) {
                Ok((num, comments)) => {
                    board.comments_for = Some(num);
                    board.comments = comments;
                }
                Err(error) => {
                    let msg = if error.starts_with("review.") {
                        i18n::tr_key(&error)
                    } else {
                        error
                    };
                    self.report_git_read_error(false, "review", msg);
                }
            }
            return;
        }
        if board.pending_list {
            board.pending_list = false;
            let root = board.root.clone();
            let filter = board.filter;
            let git = git::GitContext::new(self.settings.preferences.git_executable.clone());
            let servers = self.settings.preferences.hosting_servers.clone();
            match TaskHandle::spawn(
                "sannygit-review-list",
                Some(ctx.clone()),
                None,
                move |cancel| {
                    let target = Target::discover_with_servers(
                        &git.with_cancel(cancel),
                        Path::new(&root),
                        &servers,
                    )?;
                    if !target.supports_integrated_api() {
                        return Ok((target, Vec::new(), false));
                    }
                    let (pulls, has_token) = target.list_pull_requests(filter)?;
                    Ok((target, pulls, has_token))
                },
            ) {
                Ok(handle) => board.list_reader = Some(handle),
                Err(error) => self.report_git_read_error(false, "review", error.to_string()),
            }
            return;
        }
        if let Some(number) = board.pending_comments.take() {
            if let Some(target) = board.target.clone() {
                if target.supports_integrated_api() {
                    match TaskHandle::spawn(
                        "sannygit-review-comments",
                        Some(ctx.clone()),
                        None,
                        move |_| target.fetch_comments(number).map(|c| (number, c)),
                    ) {
                        Ok(handle) => board.comments_reader = Some(handle),
                        Err(error) => {
                            self.report_git_read_error(false, "review", error.to_string())
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
