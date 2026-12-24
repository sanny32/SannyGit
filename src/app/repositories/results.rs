use std::time::Instant;

use super::{Dialog, GitFlowDialogKind, ResultMessage};
use crate::app::SannyGitApp;
use crate::{git, lfs::LfsAvailability};

impl SannyGitApp {
    pub(in crate::app) fn apply_repository_result(&mut self, message: ResultMessage) {
        let keep_generation_status = self.workspace.commit.generating_message;
        self.manager.cancel = None;
        self.manager.clone_progress = None;
        self.workspace.status = "Ready".into();
        let outcome = match message {
            ResultMessage::WorktreeBranches(result) => result.map(|branches| {
                self.manager.worktree_branch = branches.first().cloned().unwrap_or_default();
                self.manager.destination = self
                    .repository_list
                    .repositories
                    .get(self.repository_list.selected_repository)
                    .map(|repository| {
                        format!(
                            "{}-{}",
                            repository.path,
                            self.manager.worktree_branch.replace('/', "-")
                        )
                    })
                    .unwrap_or_default();
                self.manager.worktree_branches = branches;
                self.manager.dialog = Some(Dialog::AddWorktree);
            }),
            ResultMessage::CloneBranches { source, result } => match result {
                Ok(branches) => {
                    if self.manager.dialog == Some(Dialog::Clone)
                        && self.manager.clone_source == source
                    {
                        self.manager.clone_options.branch =
                            branches.first().cloned().unwrap_or_default();
                        self.manager.clone_branches = branches;
                        self.manager.clone_name = source
                            .trim_end_matches('/')
                            .rsplit(['/', ':'])
                            .next()
                            .unwrap_or("repository")
                            .trim_end_matches(".git")
                            .into();
                        self.manager.clone_step = 1;
                    }
                    Ok(())
                }
                Err(error)
                    if self.manager.dialog == Some(Dialog::Clone)
                        && self.manager.clone_source == source
                        && !self.manager.clone_options.disable_ssl_verify
                        && self.manager.clone_options.trusted_ssl_ca.is_none()
                        && crate::app::clone_wizard::is_ssl_certificate_error(&error) =>
                {
                    self.manager.clone_ssl_prompt = Some(super::CloneSslPrompt {
                        step: 0,
                        source,
                        error,
                    });
                    Ok(())
                }
                Err(error) => Err(error),
            },
            ResultMessage::Window(result) | ResultMessage::Editor(result) => result,
            ResultMessage::ToolOutput {
                title_key,
                description_key,
                empty_message,
                cancelled,
                result,
            } => {
                if cancelled {
                    self.dialogs.tool_output = None;
                    Ok(())
                } else {
                    match result {
                        Ok(output) => {
                            let output = if output.trim().is_empty() {
                                empty_message.map(crate::i18n::tr_key).unwrap_or_default()
                            } else {
                                output
                            };
                            self.dialogs.tool_output =
                                Some(crate::app::tools::ToolOutputDialog::finished(
                                    title_key,
                                    description_key,
                                    output,
                                ));
                            Ok(())
                        }
                        Err(error) => {
                            self.dialogs.tool_output = None;
                            Err(error)
                        }
                    }
                }
            }
            ResultMessage::ToolMutation {
                status,
                result,
                snapshot,
            } => {
                self.apply_repository_snapshot(snapshot, false);
                result.map(|()| {
                    self.workspace.status = crate::i18n::tr_key(status);
                })
            }
            ResultMessage::ExternalMerge { repository, result } => result.map(|watch| {
                self.tasks.external_merge_watchers.push((
                    repository,
                    crate::app::tasks::TaskHandle::from_join(watch.receiver, watch.worker),
                ));
            }),
            ResultMessage::Open { group, result } => result.map(|snapshot| {
                self.finish_open_snapshot(snapshot, group);
            }),
            ResultMessage::Cloned {
                parent,
                group,
                result,
            } => match result {
                Ok(snapshot) => {
                    self.manager.clone_retry_error = None;
                    if self.remember_clone_parent(&parent) {
                        self.manager.clone_parent = parent;
                    }
                    self.finish_open_snapshot(snapshot, group);
                    self.finish_pending_clone(true);
                    Ok(())
                }
                Err(error)
                    if self.manager.dialog == Some(Dialog::Clone)
                        && !self.manager.clone_options.disable_ssl_verify
                        && self.manager.clone_options.trusted_ssl_ca.is_none()
                        && crate::app::clone_wizard::is_ssl_certificate_error(&error) =>
                {
                    self.manager.clone_retry_error = None;
                    self.manager.clone_ssl_prompt = Some(super::CloneSslPrompt {
                        step: 2,
                        source: self.manager.clone_source.clone(),
                        error,
                    });
                    self.finish_pending_clone(false);
                    Ok(())
                }
                Err(error) => {
                    if self.manager.dialog == Some(Dialog::Clone) {
                        self.manager.clone_retry_error = Some(error.clone());
                    }
                    self.finish_pending_clone(false);
                    Err(error)
                }
            },
            ResultMessage::Search(result) => result.map(|result| {
                self.manager.search_summary = format!(
                    "{} found; {} skipped{}",
                    result.repositories.len(),
                    result.skipped,
                    if result.limited {
                        "; search limit reached"
                    } else {
                        ""
                    }
                );
                self.manager.found = result
                    .repositories
                    .into_iter()
                    .map(|r| (r.name, r.path, true))
                    .collect();
            }),
            ResultMessage::Worktrees { result, snapshot } => {
                let changed = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.manager.worktree_availability = None;
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                result.map(|trees| {
                    self.manager.worktrees = trees;
                    self.manager.confirm_remove = false;
                    self.manager.prune_preview = None;
                    if changed {
                        self.manager.dialog = None;
                        self.workspace.status = "Worktrees updated".into();
                    }
                })
            }
            ResultMessage::Prune(result) => {
                result.map(|preview| self.manager.prune_preview = Some(preview))
            }
            ResultMessage::Submodules {
                result,
                snapshot,
                status,
                clear_form,
            } => {
                let changed = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                result.map(|entries| {
                    self.manager.submodules_loaded = true;
                    let keep_selection = self
                        .manager
                        .selected_submodule
                        .as_deref()
                        .is_some_and(|selected| entries.iter().any(|entry| entry.path == selected));
                    if !keep_selection {
                        self.manager.selected_submodule =
                            entries.first().map(|entry| entry.path.clone());
                    }
                    self.manager.submodules = entries;
                    self.manager.confirm_reset_submodule = false;
                    if clear_form {
                        self.manager.submodule_url.clear();
                        self.manager.submodule_path.clear();
                        self.manager.submodule_branch.clear();
                    }
                    if changed {
                        self.manager.dialog = None;
                        if let Some(message) = status {
                            self.workspace.status = message.into();
                        }
                    }
                })
            }
            ResultMessage::Subtrees(result) => {
                self.manager.subtree_loaded = true;
                result.map(|context| {
                    if let Some(repository) = self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                    {
                        self.manager.subtree_availability =
                            Some((repository.path.clone(), !context.subtrees.is_empty()));
                        self.manager.subtree_availability_checked = Some(Instant::now());
                    }
                    if self.manager.subtree_form.prefix.is_empty()
                        && self.manager.subtree_form.kind != super::SubtreeDialogKind::Add
                    {
                        if let Some(first) = context.subtrees.first() {
                            self.manager.subtree_form.prefix = first.prefix.clone();
                        }
                    }
                    if self.manager.subtree_form.repository.is_empty()
                        && self.manager.subtree_form.kind == super::SubtreeDialogKind::Push
                    {
                        if let Some(first_remote) = context.remotes.first() {
                            self.manager.subtree_form.repository = first_remote.clone();
                        }
                    }
                    self.manager.subtree_context = context;
                })
            }
            ResultMessage::SubtreeCompleted { result, snapshot } => {
                self.invalidate_subtree_availability();
                self.apply_repository_snapshot(snapshot, result.is_ok());
                result.map(|message| {
                    self.manager.dialog = None;
                    self.workspace.status = message;
                })
            }
            ResultMessage::Lfs {
                result,
                snapshot,
                status,
                clear_input,
            } => {
                let changed = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                self.manager.lfs_loaded = true;
                result.map(|overview| {
                    if let Some(repository) = self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                    {
                        self.manager.lfs_availability = Some((
                            repository.path.clone(),
                            LfsAvailability {
                                cli_installed: overview.installed,
                                repo_configured: overview.repo_configured,
                                locked_paths: overview
                                    .locks
                                    .iter()
                                    .map(|lock| lock.path.clone())
                                    .collect(),
                                tracked_patterns: overview
                                    .tracked_patterns
                                    .iter()
                                    .map(|rule| rule.pattern.clone())
                                    .collect(),
                            },
                        ));
                        self.manager.lfs_availability_checked = Some(Instant::now());
                    }
                    let keep_selection =
                        self.manager
                            .selected_lfs_pattern
                            .as_deref()
                            .is_some_and(|selected| {
                                overview
                                    .tracked_patterns
                                    .iter()
                                    .any(|rule| rule.pattern == selected)
                            });
                    if !keep_selection {
                        self.manager.selected_lfs_pattern = overview
                            .tracked_patterns
                            .first()
                            .map(|rule| rule.pattern.clone());
                    }
                    self.manager.lfs_overview = Some(overview);
                    if clear_input {
                        self.manager.lfs_pattern_input.clear();
                    }
                    if changed {
                        self.manager.dialog = None;
                        if let Some(message) = status {
                            self.workspace.status = message.into();
                        }
                    }
                })
            }
            ResultMessage::LfsLock {
                result,
                locked,
                availability,
                snapshot,
            } => {
                if let Some(snapshot) = snapshot {
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                if let (Some(repository), Some(availability)) = (
                    self.repository_list
                        .repositories
                        .get(self.repository_list.selected_repository),
                    availability,
                ) {
                    self.manager.lfs_availability = Some((repository.path.clone(), availability));
                    self.manager.lfs_availability_checked = Some(Instant::now());
                }
                result.map(|count| {
                    self.workspace.status = match (locked, count) {
                        (true, 1) => crate::i18n::tr_msg("Git LFS file locked"),
                        (true, count) => crate::i18n::tr_args(
                            "Locked %{count} files in Git LFS",
                            &[("count", &count.to_string())],
                        ),
                        (false, 1) => crate::i18n::tr_msg("Git LFS file unlocked"),
                        (false, count) => crate::i18n::tr_args(
                            "Unlocked %{count} files in Git LFS",
                            &[("count", &count.to_string())],
                        ),
                    };
                })
            }
            ResultMessage::LfsPrunePreview(result) => {
                self.manager.lfs_prune_loaded = true;
                result.map(|preview| {
                    self.manager.lfs_prune_preview = Some(preview);
                })
            }
            ResultMessage::LfsPruned(result) => result.map(|output| {
                self.manager.dialog = None;
                self.manager.lfs_prune_preview = Some(output);
                self.workspace.status = "Git LFS objects pruned".into();
            }),
            ResultMessage::GitFlow {
                result,
                snapshot,
                status,
                clear_inputs,
            } => {
                let changed = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                result.map(|state| {
                    let state = *state;
                    if let Some(repository) = self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                    {
                        self.manager.gitflow_availability =
                            Some((repository.path.clone(), state.clone()));
                        self.manager.gitflow_availability_checked = Some(Instant::now());
                    }
                    self.manager.gitflow_loaded = true;
                    self.manager.gitflow_config_draft = state.config.clone();
                    if self.manager.gitflow_support_base.trim().is_empty() {
                        self.manager.gitflow_support_base = state.config.master.clone();
                    }
                    let filter_kind = match self.manager.dialog {
                        Some(Dialog::GitFlow(GitFlowDialogKind::Finish(kind))) => Some(kind),
                        _ => None,
                    };
                    let keep_selection = self
                        .manager
                        .gitflow_selected_branch
                        .as_deref()
                        .is_some_and(|selected| {
                            state.active_branches.iter().any(|branch| {
                                branch.full_branch == selected
                                    && filter_kind.is_none_or(|kind| branch.kind == kind)
                            })
                        });
                    if !keep_selection {
                        self.manager.gitflow_selected_branch = state
                            .active_branches
                            .iter()
                            .filter(|branch| filter_kind.is_none_or(|kind| branch.kind == kind))
                            .find(|branch| branch.current)
                            .or_else(|| {
                                state.active_branches.iter().find(|branch| {
                                    filter_kind.is_none_or(|kind| branch.kind == kind)
                                })
                            })
                            .map(|branch| branch.full_branch.clone());
                    }
                    if self.manager.dialog == Some(Dialog::GitFlow(GitFlowDialogKind::Overview))
                        && !state.initialized
                    {
                        self.manager.dialog = Some(Dialog::GitFlow(GitFlowDialogKind::Configure));
                    }
                    self.manager.gitflow_state = Some(state);
                    if clear_inputs {
                        self.manager.gitflow_start_name.clear();
                        self.manager.gitflow_finish_tag_name.clear();
                    }
                    if changed {
                        self.manager.dialog = None;
                        if let Some(message) = status {
                            self.workspace.status = message;
                        }
                    }
                })
            }
            ResultMessage::Settings { result, saved } => result.map(|settings| {
                self.manager.settings = Some(settings);
                if saved {
                    self.workspace.history.reveal_head();
                    self.manager.dialog = None;
                    self.workspace.status = "Repository settings saved".into();
                }
            }),
        };
        if let Err(error) = outcome {
            self.workspace.error = Some(error);
            self.workspace.status =
                "Operation failed; inspect the current state before retrying".into();
        }
        if keep_generation_status && self.workspace.commit.generating_message {
            self.workspace.status = "Generating commit message…".into();
        }
    }

    fn apply_repository_snapshot(
        &mut self,
        snapshot: Result<git::Snapshot, String>,
        reveal_head: bool,
    ) {
        match snapshot {
            Ok(snapshot) => {
                self.apply_snapshot(snapshot);
                if reveal_head {
                    self.workspace.history.reveal_head_on_reload();
                }
            }
            Err(error) => {
                self.set_view_current(false);
                self.workspace.error = Some(format!("Refresh required: {error}"));
            }
        }
    }

    fn finish_open_snapshot(&mut self, snapshot: git::Snapshot, group: Option<String>) {
        crate::logging::emit(
            crate::logging::Event::new(
                crate::logging::Level::Info,
                crate::logging::Category::Job,
                "repo.opened",
            )
            .repo(&snapshot.repository.path)
            .branch_opt((!snapshot.branch.is_empty()).then_some(snapshot.branch.as_str()))
            .outcome(crate::logging::Outcome::Ok),
        );
        self.apply_snapshot_in_group(snapshot, group);
        self.workspace.history.reveal_head_on_reload();
        self.manager.dialog = None;
        self.workspace.status = "Repository opened".into();
    }
}
