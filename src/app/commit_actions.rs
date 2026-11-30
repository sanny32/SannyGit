//! Dispatch explicit commit actions outside the journal renderer.
use super::SannyGitApp;
use eframe::egui;

#[derive(Clone)]
pub(crate) enum CommitAction {
    Log(String),
    Merge(String),
    Rebase(String),
    CherryPick(String),
    Revert(String),
    Checkout(String),
    NewBranch(String),
    CompareWithHead,
    SetComparison(String),
    CompareWithComparison,
    ClearComparison,
    Reset(String),
    ResetAdvanced(String),
    Push(String),
    CopyMessage(String),
    CopyId(String),
}

impl SannyGitApp {
    pub(crate) fn apply_commit_action(
        &mut self,
        ctx: &egui::Context,
        action: CommitAction,
        history_window: bool,
    ) -> Option<String> {
        match action {
            CommitAction::Log(hash) if !history_window => {
                if self.open_commit_history(&hash) {
                    return Some(hash);
                }
            }
            CommitAction::Log(hash) => {
                if self
                    .workspace
                    .history
                    .commits
                    .iter()
                    .any(|commit| commit.hash == hash)
                {
                    self.select_commit(hash.clone());
                    self.workspace.history.commit_details_open = true;
                    self.workspace.history.reveal_commit = Some(hash);
                }
            }
            CommitAction::Merge(hash) => self.open_merge_commit(hash),
            CommitAction::Rebase(hash) => self.open_rebase_commit(hash),
            CommitAction::CherryPick(hash) => self.cherry_pick_commit(hash),
            CommitAction::Revert(hash) => self.revert_commit(hash),
            CommitAction::Checkout(hash) => self.checkout_commit(hash),
            CommitAction::NewBranch(hash) => self.open_branch_at_commit(hash),
            CommitAction::CompareWithHead => self.compare_selected_with_head(),
            CommitAction::SetComparison(hash) => self.set_comparison_commit(hash),
            CommitAction::CompareWithComparison => self.compare_selected_with_marker(),
            CommitAction::ClearComparison => self.clear_commit_comparison(),
            CommitAction::Reset(hash) => self.open_commit_reset(hash),
            CommitAction::ResetAdvanced(hash) => self.open_advanced_commit_reset(hash),
            CommitAction::Push(hash) => self.open_push_up_to(hash),
            CommitAction::CopyMessage(message) => crate::app::copy_to_clipboard(ctx, message),
            CommitAction::CopyId(hash) => ctx.copy_text(hash),
        }
        None
    }
}
