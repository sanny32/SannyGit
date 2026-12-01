//! Clone wizard transitions and job construction, separate from rendering.
use super::{RepositoryJob, SannyGitApp};

pub(crate) enum CloneWizardAction {
    Continue,
    Back,
    Cancel,
}

impl SannyGitApp {
    pub(crate) fn open_clone_wizard(&mut self, ctx: &eframe::egui::Context) {
        self.manager.clone_step = 0;
        self.manager.dialog = Some(super::RepositoryDialog::Clone);
        self.manager.clone_clipboard_checked = false;
        ctx.request_repaint();
    }

    pub(crate) fn prepare_clone_wizard(&mut self, ctx: &eframe::egui::Context) {
        if self.manager.clone_step > 2 {
            self.manager.clone_step = 0;
        }
        if !self.manager.clone_clipboard_checked {
            self.manager.clone_clipboard_checked = true;
            if self.manager.clone_step == 0 && self.manager.clone_form.active_input_empty() {
                self.manager.clone_clipboard_read.request(ctx);
            }
        }
        if let Some(text) = self.manager.clone_clipboard_read.poll(ctx) {
            if self.manager.clone_step == 0 && self.manager.clone_form.prefill_from_clipboard(&text)
            {
                self.workspace.error = None;
            }
        }
    }

    pub(crate) fn reset_clone_clipboard_prefill(&mut self, ctx: &eframe::egui::Context) {
        self.manager.clone_clipboard_checked = false;
        self.manager.clone_clipboard_read.discard(ctx);
    }

    pub(crate) fn clone_wizard_can_continue(&self) -> bool {
        if self.busy() {
            return false;
        }
        match self.manager.clone_step {
            0 => self.manager.clone_form.resolve().is_ok(),
            1 => true,
            2 => {
                let name = &self.manager.clone_name;
                !name.is_empty()
                    && std::path::Path::new(name).components().count() == 1
                    && !matches!(name.as_str(), "." | "..")
                    && !name.contains(['/', '\\'])
                    && !self.manager.clone_parent.is_empty()
            }
            _ => false,
        }
    }

    pub(crate) fn apply_clone_wizard_action(&mut self, action: CloneWizardAction) {
        match action {
            CloneWizardAction::Cancel => {
                if self.busy() {
                    self.cancel_repository_job();
                } else {
                    self.manager.dialog = None;
                    self.manager.clone_clipboard_checked = false;
                }
            }
            CloneWizardAction::Back if !self.busy() => {
                self.manager.clone_step = self.manager.clone_step.saturating_sub(1);
            }
            CloneWizardAction::Continue if self.clone_wizard_can_continue() => {
                let job = match self.manager.clone_step {
                    0 => match self.manager.clone_form.resolve() {
                        Ok(source) => {
                            self.manager.clone_source = source.clone();
                            RepositoryJob::InspectClone(source)
                        }
                        Err(error) => {
                            self.workspace.error = Some(error);
                            return;
                        }
                    },
                    1 => {
                        self.manager.clone_step = 2;
                        return;
                    }
                    _ => RepositoryJob::Clone {
                        source: self.manager.clone_source.clone(),
                        destination: crate::repository::expand_path(&self.manager.clone_parent)
                            .join(&self.manager.clone_name)
                            .display()
                            .to_string(),
                        options: self.manager.clone_options.clone(),
                    },
                };
                self.run_repository_job(job);
            }
            CloneWizardAction::Back | CloneWizardAction::Continue => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wizard_rejects_invalid_destination_and_bounds_back_navigation() {
        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.manager.clone_step = 2;
        app.manager.clone_parent = "unused-test-directory".into();
        for name in ["", ".", "..", "nested/name", "nested\\name"] {
            app.manager.clone_name = name.into();
            assert!(!app.clone_wizard_can_continue());
            app.apply_clone_wizard_action(CloneWizardAction::Continue);
            assert!(!app.busy());
        }
        app.apply_clone_wizard_action(CloneWizardAction::Back);
        assert_eq!(app.manager.clone_step, 1);
        app.apply_clone_wizard_action(CloneWizardAction::Continue);
        assert_eq!(app.manager.clone_step, 2);
        app.manager.clone_step = 0;
        app.apply_clone_wizard_action(CloneWizardAction::Back);
        assert_eq!(app.manager.clone_step, 0);
    }
}
