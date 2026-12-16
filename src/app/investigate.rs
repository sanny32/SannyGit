use super::{conflict::WindowGeometry, tasks::TaskHandle, SannyGitApp};
use crate::git::{
    self,
    investigate::{InvestigateMode, InvestigateQuery, InvestigateResult},
};
use eframe::egui::Context;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InvestigateModeKind {
    LineRange,
    Text,
    Regex,
    Symbol,
}

pub(crate) struct InvestigateWindow {
    pub root: String,
    pub path: String,
    pub revision: Option<String>,
    pub mode_kind: InvestigateModeKind,
    pub start_line: String,
    pub end_line: String,
    pub search_text: String,
    pub ignore_whitespace: bool,
    pub max_commits: usize,
    pub result: Option<InvestigateResult>,
    pub selected_entry: Option<usize>,
    pub initial_window_geometry: Option<WindowGeometry>,
    pub focused: bool,
    pub revealed: bool,
    pub pending: bool,
    reader: Option<TaskHandle<Result<InvestigateResult, String>>>,
}

impl InvestigateWindow {
    pub(crate) fn loading(&self) -> bool {
        self.pending || self.reader.is_some()
    }

    pub(crate) fn build_query(&self) -> Result<InvestigateQuery, String> {
        let mode = match self.mode_kind {
            InvestigateModeKind::LineRange => {
                let start = self
                    .start_line
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| "Enter a valid start line number (>= 1).".to_owned())?;
                let end = self
                    .end_line
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| "Enter a valid end line number (>= start).".to_owned())?;
                if start == 0 || end < start {
                    return Err(
                        "Start line must be at least 1 and end line must be >= start line."
                            .to_owned(),
                    );
                }
                InvestigateMode::LineRange { start, end }
            }
            InvestigateModeKind::Text => {
                if self.search_text.is_empty() {
                    return Err("Enter text to search in file history.".to_owned());
                }
                InvestigateMode::Text {
                    query: self.search_text.clone(),
                }
            }
            InvestigateModeKind::Regex => {
                if self.search_text.is_empty() {
                    return Err("Enter a regular expression to search in file history.".to_owned());
                }
                InvestigateMode::Regex {
                    pattern: self.search_text.clone(),
                }
            }
            InvestigateModeKind::Symbol => {
                let name = self.search_text.trim().to_owned();
                if name.is_empty() {
                    return Err("Enter a function or symbol name to investigate.".to_owned());
                }
                InvestigateMode::Symbol { name }
            }
        };
        Ok(InvestigateQuery {
            path: self.path.clone(),
            revision: self.revision.clone(),
            mode,
            ignore_whitespace: self.ignore_whitespace,
            max_commits: self.max_commits,
        })
    }
}

impl SannyGitApp {
    pub(crate) fn can_open_investigate(&self) -> bool {
        self.query_tracked_file_target().is_some()
    }

    pub(crate) fn open_investigate(&mut self, ctx: &Context) {
        let Some((root, path)) = self.query_tracked_file_target() else {
            return;
        };
        self.open_investigate_for(ctx, root, path, None, None);
    }

    pub(crate) fn open_investigate_for(
        &mut self,
        ctx: &Context,
        root: String,
        path: String,
        revision: Option<String>,
        mode: Option<InvestigateMode>,
    ) {
        let default_query = InvestigateQuery::default_for_path(path.clone());
        let (mode_kind, start_line, end_line, search_text) = match mode {
            Some(InvestigateMode::LineRange { start, end }) => (
                InvestigateModeKind::LineRange,
                start.to_string(),
                end.to_string(),
                String::new(),
            ),
            Some(InvestigateMode::Text { query }) => (
                InvestigateModeKind::Text,
                "1".to_owned(),
                "50".to_owned(),
                query,
            ),
            Some(InvestigateMode::Regex { pattern }) => (
                InvestigateModeKind::Regex,
                "1".to_owned(),
                "50".to_owned(),
                pattern,
            ),
            Some(InvestigateMode::Symbol { name }) => (
                InvestigateModeKind::Symbol,
                "1".to_owned(),
                "50".to_owned(),
                name,
            ),
            None => (
                InvestigateModeKind::LineRange,
                "1".to_owned(),
                "50".to_owned(),
                String::new(),
            ),
        };
        self.close_investigate();
        self.dialogs.investigate = Some(InvestigateWindow {
            root,
            path,
            revision,
            mode_kind,
            start_line,
            end_line,
            search_text,
            ignore_whitespace: default_query.ignore_whitespace,
            max_commits: default_query.max_commits,
            result: None,
            selected_entry: None,
            initial_window_geometry: None,
            focused: false,
            revealed: false,
            pending: true,
            reader: None,
        });
        ctx.request_repaint();
    }

    pub(crate) fn run_investigate_query(&mut self) {
        let Some(window) = &mut self.dialogs.investigate else {
            return;
        };
        if let Err(error) = window.build_query() {
            self.report_git_read_error(false, "investigate", error);
            return;
        }
        window.reader = None;
        window.pending = true;
    }

    pub(crate) fn close_investigate(&mut self) {
        self.dialogs.investigate = None;
    }

    pub(super) fn poll_investigate(&mut self, ctx: &Context) {
        let can_read = !self.blocks_reads() && self.view_is_current();
        let Some(window) = &mut self.dialogs.investigate else {
            return;
        };
        if !can_read {
            return;
        }
        if let Some(result) = TaskHandle::poll(&mut window.reader) {
            match result.and_then(|res| res) {
                Ok(investigate) => {
                    let has_entries = !investigate.entries.is_empty();
                    window.result = Some(investigate);
                    window.selected_entry = has_entries.then_some(0);
                }
                Err(error) => self.report_git_read_error(false, "investigate", error),
            }
            return;
        }
        if !window.pending {
            return;
        }
        let query = match window.build_query() {
            Ok(q) => q,
            Err(error) => {
                window.pending = false;
                self.report_git_read_error(false, "investigate", error);
                return;
            }
        };
        let root = window.root.clone();
        let git = git::GitContext::new(self.settings.preferences.git_executable.clone());
        window.pending = false;
        match TaskHandle::spawn(
            "sannygit-investigate",
            Some(ctx.clone()),
            None,
            move |cancel| {
                git::investigate::run_investigate(
                    &git.with_cancel(cancel),
                    Path::new(&root),
                    &query,
                )
            },
        ) {
            Ok(reader) => window.reader = Some(reader),
            Err(error) => self.report_git_read_error(false, "investigate", error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
