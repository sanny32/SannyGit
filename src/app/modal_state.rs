use super::SannyGitApp;
use eframe::egui::ViewportId;

impl SannyGitApp {
    pub(crate) fn has_error_dialog(&self) -> bool {
        self.workspace.error.is_some() || !self.workspace.error_dialogs.pending.is_empty()
    }

    /// Returns whether the main window should present error dialogs rather than
    /// a secondary native viewport.
    pub(crate) fn main_hosts_errors(&self, embed_viewports: bool) -> bool {
        !self.settings.settings_window.open
            && (embed_viewports
                || (!self.history_window().commit_details_open
                    && !self.dialogs.about_dialog
                    && !self
                        .dialogs
                        .index_editor
                        .as_ref()
                        .is_some_and(|editor| editor.focused)
                    && !self.dialogs.blame.as_ref().is_some_and(|w| w.focused)
                    && !self.dialogs.investigate.as_ref().is_some_and(|w| w.focused)
                    && !self
                        .dialogs
                        .review_board
                        .as_ref()
                        .is_some_and(|w| w.focused)
                    && !self
                        .dialogs
                        .standard_window
                        .as_ref()
                        .is_some_and(|w| w.focused)
                    && !self.conflict_solver_open()))
    }

    /// Returns whether a viewport-scoped commit/rebase modal is open on `viewport`.
    pub(crate) fn has_viewport_modal(&self, viewport: ViewportId) -> bool {
        self.dialogs
            .edit_message
            .as_ref()
            .is_some_and(|dialog| dialog.visible && dialog.viewport == viewport)
            || self
                .dialogs
                .edit_author
                .as_ref()
                .is_some_and(|dialog| dialog.visible && dialog.viewport == viewport)
            || self
                .dialogs
                .git_note
                .as_ref()
                .is_some_and(|dialog| dialog.visible && dialog.viewport == viewport)
            || self
                .dialogs
                .interactive_rebase
                .as_ref()
                .is_some_and(|dialog| dialog.viewport == viewport)
            || self
                .dialogs
                .squash
                .as_ref()
                .is_some_and(|dialog| dialog.viewport == viewport)
            || self
                .dialogs
                .modify_split
                .as_ref()
                .is_some_and(|dialog| dialog.viewport == viewport)
    }

    /// Returns whether the History / Commit Details secondary window should be
    /// dimmed for a modal dialog hosted over it.
    pub(crate) fn history_window_modal_open(&self, viewport: ViewportId) -> bool {
        self.has_error_dialog() || self.has_viewport_modal(viewport)
    }

    /// A modal dialog owns interaction with the main window. Secondary windows
    /// like commit details, Conflict Solver, and Pull Requests remain independent
    /// and dim themselves when hosting their own modals or error dialogs.
    pub fn modal_dialog_open(&self) -> bool {
        self.main_modal_dialog_open(false)
    }

    pub(crate) fn main_modal_dialog_open(&self, embed_viewports: bool) -> bool {
        self.workspace
            .submodule_action
            .as_ref()
            .is_some_and(|session| session.has_ui())
            || self.settings.settings_window.open
            || self.dialogs.welcome_open
            || self.review_dialog_blocks_main()
            || self.dialogs.about_dialog
            || self.dialogs.update_dialog.is_some()
            || self.dialogs.tool_output.is_some()
            || self.trust_cert.is_some()
            || (!self.workspace.background_progress_only
                && self.operation_dialog_open_on_main(embed_viewports))
            || (self.has_error_dialog() && self.main_hosts_errors(embed_viewports))
    }

    fn operation_dialog_open_on_main(&self, embed_viewports: bool) -> bool {
        let viewport_dialog_on_main = if embed_viewports {
            self.edit_message_dialog_open()
                || self.edit_author_dialog_open()
                || self.dialogs.git_note.is_some()
                || self.dialogs.interactive_rebase.is_some()
                || self.dialogs.squash.is_some()
                || self.dialogs.modify_split.is_some()
        } else {
            self.has_viewport_modal(ViewportId::ROOT)
        };
        self.repository_list.open_dialog
            || self.manager.dialog.is_some()
            || self.dialogs.has_operation_dialog(
                self.dialogs.network_dialog.is_some() && !self.remote_confirmation_hidden(),
                self.dialogs
                    .conflict_dialog
                    .as_ref()
                    .is_some_and(|dialog| dialog.action != crate::conflict::Action::Edit),
                viewport_dialog_on_main,
            )
            || self.branches.has_open_dialog()
    }

    pub(super) fn tracking_blocked_by_dialog(&self) -> bool {
        let any_viewport_dialog = self.edit_message_dialog_open()
            || self.edit_author_dialog_open()
            || self.dialogs.git_note.is_some()
            || self.dialogs.interactive_rebase.is_some()
            || self.dialogs.squash.is_some()
            || self.dialogs.modify_split.is_some();
        self.repository_list.open_dialog
            || self.dialogs.welcome_open
            || self.trust_cert.is_some()
            || self.review_dialog_blocks_main()
            || self.manager.dialog.is_some()
            || self.dialogs.has_operation_dialog(
                self.dialogs.network_dialog.is_some(),
                self.dialogs.conflict_dialog.is_some(),
                any_viewport_dialog,
            )
            || self.branches.has_open_dialog()
    }
}
