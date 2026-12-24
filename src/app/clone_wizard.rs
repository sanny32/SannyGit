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
        self.manager.clone_group = None;
        self.manager.clone_retry_error = None;
        self.manager.clone_ssl_prompt = None;
        self.manager.clone_options.disable_ssl_verify = false;
        self.manager.clone_options.trusted_ssl_ca = None;
        self.prefill_clone_parent();
        self.manager.dialog = Some(super::RepositoryDialog::Clone);
        self.manager.clone_clipboard_checked = false;
        ctx.request_repaint();
    }

    pub(crate) fn confirm_clone_ssl_disable(&mut self) {
        let Some(prompt) = self.manager.clone_ssl_prompt.take() else {
            return;
        };
        self.manager.clone_options.disable_ssl_verify = true;
        self.manager.clone_options.trusted_ssl_ca = None;
        self.manager.clone_retry_error = None;
        let job = if prompt.step == 0 {
            RepositoryJob::InspectClone {
                source: prompt.source,
                disable_ssl_verify: true,
                trusted_ssl_ca: None,
            }
        } else {
            let parent = self.manager.clone_parent.trim().to_owned();
            RepositoryJob::Clone {
                source: self.manager.clone_source.clone(),
                destination: crate::repository::expand_path(&parent)
                    .join(&self.manager.clone_name)
                    .display()
                    .to_string(),
                parent,
                group: self.manager.clone_group.clone(),
                options: self.manager.clone_options.clone(),
            }
        };
        self.run_repository_job(job);
    }

    pub(crate) fn dismiss_clone_ssl_prompt(&mut self) {
        self.manager.clone_ssl_prompt = None;
    }

    pub(crate) fn clone_retry_waiting_for_error(&self) -> bool {
        self.manager
            .clone_retry_error
            .as_ref()
            .is_some_and(|error| {
                self.workspace.error.as_ref() == Some(error)
                    || self.workspace.error_dialogs.pending.contains(error)
            })
    }

    pub(crate) fn prefill_clone_parent(&mut self) {
        let saved = self.settings.preferences.clone_parent_directory.trim();
        if !saved.is_empty() && crate::repository::expand_path(saved).is_dir() {
            self.manager.clone_parent = saved.to_owned();
        } else {
            self.manager.clone_parent = "~".into();
        }
    }

    pub(crate) fn remember_clone_parent(&mut self, parent: &str) -> bool {
        let trimmed = parent.trim();
        if trimmed.is_empty() || !crate::repository::expand_path(trimmed).is_dir() {
            return false;
        }
        self.settings.preferences.clone_parent_directory = trimmed.to_owned();
        self.settings
            .settings_window
            .preferences
            .clone_parent_directory = trimmed.to_owned();
        true
    }

    pub(crate) fn status_bar_message(&self) -> String {
        if self.tag_patch_pending() {
            return crate::i18n::tr_msg("Exporting patch…");
        }
        let cancelling = self
            .manager
            .cancel
            .as_ref()
            .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire));
        if !cancelling {
            if let Some(slot) = &self.manager.clone_progress {
                let guard = slot
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                return guard
                    .as_ref()
                    .map(crate::repository::CloneProgress::status_text)
                    .unwrap_or_else(|| crate::i18n::tr_msg("Receiving objects…"));
            }
        }
        crate::i18n::tr_msg(&self.workspace.status)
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
                    && !self.manager.clone_parent.trim().is_empty()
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
                    self.manager.clone_ssl_prompt = None;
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
                            RepositoryJob::InspectClone {
                                source,
                                disable_ssl_verify: self.manager.clone_options.disable_ssl_verify,
                                trusted_ssl_ca: self.manager.clone_options.trusted_ssl_ca.clone(),
                            }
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
                    _ => {
                        let parent = self.manager.clone_parent.trim().to_owned();
                        RepositoryJob::Clone {
                            source: self.manager.clone_source.clone(),
                            destination: crate::repository::expand_path(&parent)
                                .join(&self.manager.clone_name)
                                .display()
                                .to_string(),
                            parent,
                            group: self.manager.clone_group.clone(),
                            options: self.manager.clone_options.clone(),
                        }
                    }
                };
                self.run_repository_job(job);
            }
            CloneWizardAction::Back | CloneWizardAction::Continue => {}
        }
    }
}

pub(crate) fn is_ssl_certificate_error(error: &str) -> bool {
    crate::git::diagnostics::recovery::is_ssl_certificate_error(error)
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

    #[test]
    fn failed_clone_returns_to_the_directory_step_after_acknowledgement() {
        use eframe::egui::{self, pos2, vec2, RawInput, Rect};

        let ctx = egui::Context::default();
        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.open_clone_wizard(&ctx);
        app.manager.clone_step = 2;
        app.manager.clone_name = "retry destination".into();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let render = |app: &mut SannyGitApp| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                    ..Default::default()
                },
                |ui| crate::ui::show(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let paints = |output: &egui::FullOutput, label| {
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == label)
            })
        };
        render(&mut app);
        assert!(paints(&render(&mut app), "Finish"));
        app.workspace.background_progress_only = true;
        assert!(!paints(&render(&mut app), "Finish"));

        app.workspace.background_progress_only = false;
        let error = "The destination folder is not empty. Choose an empty folder.";
        app.apply_repository_result(crate::app::repositories::ResultMessage::Cloned {
            parent: app.manager.clone_parent.clone(),
            group: None,
            result: Err(error.into()),
        });
        assert!(!paints(&render(&mut app), "Finish"));
        let failed = render(&mut app);
        assert!(paints(&failed, "Attention required"));
        assert!(paints(&failed, error));
        assert!(!paints(&failed, "Finish"));

        app.dismiss_error();
        assert!(paints(&render(&mut app), "Finish"));
        assert_eq!(app.manager.clone_step, 2);
        assert_eq!(app.manager.clone_name, "retry destination");
    }

    #[test]
    fn clone_parent_directory_persists_prefills_and_preserves_go_back() {
        let root = std::env::temp_dir().join(format!(
            "sannygit-clone-parent-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir_a = root.join("workspace-a");
        let dir_b = root.join("workspace-b");
        std::fs::create_dir_all(&dir_a).unwrap();
        std::fs::create_dir_all(&dir_b).unwrap();
        let path_a = dir_a.to_string_lossy().into_owned();
        let path_b = dir_b.to_string_lossy().into_owned();
        let missing = root.join("does-not-exist").to_string_lossy().into_owned();

        let ctx = eframe::egui::Context::default();
        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);

        // Invalid or empty paths are ignored.
        assert!(!app.remember_clone_parent(""));
        assert!(!app.remember_clone_parent("   "));
        assert!(!app.remember_clone_parent(&missing));
        assert!(app.settings.preferences.clone_parent_directory.is_empty());

        // Remembering a valid folder prefills the next wizard open.
        assert!(app.remember_clone_parent(&format!("  {path_a}  ")));
        assert_eq!(app.settings.preferences.clone_parent_directory, path_a);
        app.open_clone_wizard(&ctx);
        assert_eq!(app.manager.clone_parent, path_a);

        // Editing parent on step 2 and pressing Go Back keeps the edited parent in-session.
        app.manager.clone_options.disable_ssl_verify = true;
        app.manager.clone_step = 2;
        app.manager.clone_parent = path_b.clone();
        app.apply_clone_wizard_action(CloneWizardAction::Back);
        assert_eq!(app.manager.clone_step, 1);
        assert_eq!(app.manager.clone_parent, path_b);
        assert!(app.manager.clone_options.disable_ssl_verify);
        app.apply_clone_wizard_action(CloneWizardAction::Continue);
        assert_eq!(app.manager.clone_step, 2);
        assert_eq!(app.manager.clone_parent, path_b);

        // Failed clone must not overwrite the remembered parent directory.
        app.apply_repository_result(crate::app::repositories::ResultMessage::Cloned {
            parent: path_b.clone(),
            group: None,
            result: Err("Clone failed".into()),
        });
        assert_eq!(app.settings.preferences.clone_parent_directory, path_a);

        // Closing and reopening restores the last persisted valid parent and resets SSL verify.
        app.open_clone_wizard(&ctx);
        assert_eq!(app.manager.clone_parent, path_a);
        assert!(!app.manager.clone_options.disable_ssl_verify);

        // Applying Settings preserves the remembered clone parent directory.
        app.open_settings();
        app.settings
            .settings_window
            .preferences
            .clone_parent_directory
            .clear();
        app.apply_settings().unwrap();
        assert_eq!(app.settings.preferences.clone_parent_directory, path_a);

        // Preferences JSON round-trip preserves clone_parent_directory and defaults when absent.
        let json = serde_json::to_string(&app.settings.preferences).unwrap();
        let loaded: crate::preferences::Preferences = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.clone_parent_directory, path_a);
        let legacy: crate::preferences::Preferences = serde_json::from_str("{}").unwrap();
        assert!(legacy.clone_parent_directory.is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn status_bar_message_shows_live_clone_progress_until_cancelled() {
        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.workspace.status = "Cloning repository…".into();
        let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        app.manager.clone_progress = Some(std::sync::Arc::clone(&slot));
        app.manager.cancel = Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
            false,
        )));

        assert_eq!(app.status_bar_message(), "Receiving objects…");

        *slot.lock().unwrap() = Some(crate::repository::CloneProgress::ReceivingObjects {
            percent: 42,
            done: 52,
            total: 123,
            transfer: Some("1.20 MiB | 2.40 MiB/s".into()),
        });
        assert_eq!(
            app.status_bar_message(),
            "Receiving objects: 42% (52/123), 1.20 MiB | 2.40 MiB/s"
        );

        app.cancel_repository_job();
        assert!(app.manager.clone_progress.is_none());
        assert_eq!(app.status_bar_message(), "Cancelling operation…");
    }

    #[test]
    fn ssl_certificate_error_detection_and_prompt_flow() {
        assert!(is_ssl_certificate_error(
            "fatal: unable to access 'https://git.corp/a/b.git/': SSL certificate problem: self-signed certificate"
        ));
        assert!(is_ssl_certificate_error(
            "fatal: unable to access 'https://git.corp/a/b.git/': schannel: SEC_E_UNTRUSTED_ROOT (0x80090325)"
        ));
        assert!(is_ssl_certificate_error(
            "server certificate verification failed. CAfile: none"
        ));
        assert!(!is_ssl_certificate_error(
            "fatal: Authentication failed for 'https://git.corp/a/b.git/'"
        ));
        assert!(!is_ssl_certificate_error(
            "The destination folder is not empty. Choose an empty folder."
        ));

        let ctx = eframe::egui::Context::default();
        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.open_clone_wizard(&ctx);
        app.manager.clone_source = "https://git.corp/team/repo.git".into();

        // SSL failure on InspectClone opens the prompt instead of the generic error dialog.
        let ssl_error = "Git ls-remote failed.\n\nGit diagnostic:\nfatal: unable to access 'https://git.corp/team/repo.git/': SSL certificate problem: unable to get local issuer certificate";
        app.apply_repository_result(crate::app::repositories::ResultMessage::CloneBranches {
            source: app.manager.clone_source.clone(),
            result: Err(ssl_error.into()),
        });
        assert!(app.workspace.error.is_none());
        assert_eq!(
            app.manager.clone_ssl_prompt.as_ref().map(|p| p.step),
            Some(0)
        );

        // Dismissing keeps SSL verification enabled.
        app.dismiss_clone_ssl_prompt();
        assert!(app.manager.clone_ssl_prompt.is_none());
        assert!(!app.manager.clone_options.disable_ssl_verify);

        // SSL failure on Clone step also opens the prompt (step 2).
        app.manager.clone_step = 2;
        app.apply_repository_result(crate::app::repositories::ResultMessage::Cloned {
            parent: app.manager.clone_parent.clone(),
            group: None,
            result: Err(ssl_error.into()),
        });
        assert!(app.workspace.error.is_none());
        assert_eq!(
            app.manager.clone_ssl_prompt.as_ref().map(|p| p.step),
            Some(2)
        );

        // If disable_ssl_verify is already true, an error falls through to the normal error dialog.
        app.manager.clone_ssl_prompt = None;
        app.manager.clone_options.disable_ssl_verify = true;
        app.apply_repository_result(crate::app::repositories::ResultMessage::CloneBranches {
            source: app.manager.clone_source.clone(),
            result: Err(ssl_error.into()),
        });
        assert!(app.manager.clone_ssl_prompt.is_none());
        assert_eq!(app.workspace.error.as_deref(), Some(ssl_error));
    }
}
