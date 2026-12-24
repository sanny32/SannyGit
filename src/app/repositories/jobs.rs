use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};

use super::job_runner::{execute_job, JobContext};
use super::{Job, ResultMessage};
use crate::app::{SannyGitApp, WorkerResult};
use crate::{
    external_tools::{self, DiffTarget},
    git, repository,
};

impl SannyGitApp {
    pub fn open_external_diff(&mut self, index: usize) {
        let Some(change) = self.workspace.changes.get(index) else {
            return;
        };
        let target = DiffTarget {
            path: change.path.clone(),
            original_path: change.original_path.clone(),
            kind: change.kind,
        };
        self.run_repository_job(Job::ExternalDiff(target));
    }

    pub fn open_external_merge(&mut self, path: String) {
        self.run_repository_job(Job::ExternalMerge(path));
    }

    pub fn run_repository_job(&mut self, job: Job) {
        #[cfg(windows)]
        match job {
            Job::NewWindow => {
                self.window_requests.push(None);
                return;
            }
            Job::NewRepositoryWindow(path) => {
                self.window_requests.push(Some(path));
                return;
            }
            _ => {}
        }
        if self.view_job_during_generation(&job)
            || (self.busy() && matches!(job, Job::NewRepositoryWindow(_)))
        {
            self.start_view_job(job);
            return;
        }
        if self.busy() {
            return;
        }
        let root = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| PathBuf::from(&r.path));
        let needs_root = matches!(
            job,
            Job::ExternalDiff(_)
                | Job::ExternalMerge(_)
                | Job::SetExecutableFlag { .. }
                | Job::ApplyPatch(_)
                | Job::VerifyDatabase
                | Job::ListWorktrees
                | Job::PrepareAddWorktree
                | Job::AddWorktree { .. }
                | Job::SubmoduleWorkflow(_)
                | Job::InspectSubtrees
                | Job::SubtreeWorkflow(_)
                | Job::RemoveWorktree(_)
                | Job::PreviewPrune
                | Job::Prune
                | Job::ListSubmodules
                | Job::InspectLfs
                | Job::InstallLfs(_)
                | Job::TrackLfs { .. }
                | Job::UntrackLfsPattern(_)
                | Job::LockLfs(_)
                | Job::UnlockLfs { .. }
                | Job::PreviewLfsPrune { .. }
                | Job::PruneLfs(_)
                | Job::InspectGitFlow
                | Job::ConfigureGitFlow(_)
                | Job::StartGitFlow { .. }
                | Job::StartGitFlowSupport { .. }
                | Job::IntegrateGitFlowDevelop
                | Job::FinishGitFlow { .. }
                | Job::LoadSettings
                | Job::SaveSettings(_)
                | Job::EditConfig { global: false }
                | Job::EditIgnoreFile
        );
        if needs_root && root.is_none() {
            return;
        }
        let diff_tool = self.settings.preferences.external_diff_tool.clone();
        let merge_tool = self.settings.preferences.external_merge_tool.clone();
        let edit_tool = self.settings.preferences.external_edit_tool.clone();
        let repaint = self.tasks.index_repaint.clone();
        let repository_path = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| r.path.clone())
            .unwrap_or_default();
        self.workspace.error = None;
        let status = match &job {
            Job::NewWindow | Job::NewRepositoryWindow(_) => "Opening new window…",
            Job::Reveal(_) => "Opening repository folder…",
            Job::OpenInTerminal(_) => "Opening terminal…",
            Job::OpenInVsCode(_) => "Opening VS Code…",
            Job::OpenInGitShell(_) => "Opening Git-Shell…",
            Job::OpenFile(_) => "Opening file…",
            Job::EditFile(_) => "Opening file in editor…",
            Job::RevealFile(_) => "Opening containing folder…",
            Job::SetExecutableFlag {
                executable: true, ..
            } => "Setting executable flag…",
            Job::SetExecutableFlag {
                executable: false, ..
            } => "Unsetting executable flag…",
            Job::ApplyPatch(_) => "Applying patch…",
            Job::VerifyDatabase => "Verifying Git database…",
            Job::GitVersion => "Checking Git version…",
            Job::GitLfsVersion => "Checking Git-LFS version…",
            Job::GitConfig => "Loading Git configuration…",
            Job::ExternalDiff(_) => "Opening external diff tool…",
            Job::ExternalMerge(_) => "Opening external merge tool…",
            Job::AddOrCreate { .. } => "Opening repository…",
            Job::InspectClone { .. } => "Inspecting repository…",
            Job::Clone { .. } => "Cloning repository…",
            Job::Search { .. } => "Searching repositories…",
            Job::ListWorktrees | Job::PrepareAddWorktree => "Loading worktrees…",
            Job::AddWorktree { .. } => "Adding worktree…",
            Job::RemoveWorktree(_) => "Removing worktree…",
            Job::PreviewPrune => "Inspecting obsolete worktrees…",
            Job::Prune => "Pruning obsolete worktree metadata…",
            Job::ListSubmodules => "Loading submodules…",
            Job::SubmoduleWorkflow(_) => "Updating submodules…",
            Job::InspectSubtrees => "Loading subtrees…",
            Job::SubtreeWorkflow(form) => match form.kind {
                super::SubtreeDialogKind::Add => "Adding subtree…",
                super::SubtreeDialogKind::Merge => "Merging subtree…",
                super::SubtreeDialogKind::Push => "Pushing subtree…",
                super::SubtreeDialogKind::Reset => "Resetting subtree…",
                super::SubtreeDialogKind::Split => "Splitting subtree…",
            },
            Job::InspectLfs => "Loading Git LFS status…",
            Job::InstallLfs(_) => "Installing Git LFS in repository…",
            Job::TrackLfs { .. } => "Tracking Git LFS pattern…",
            Job::UntrackLfsPattern(_) => "Untracking Git LFS pattern…",
            Job::LockLfs(_) => "Locking files in Git LFS…",
            Job::UnlockLfs { .. } => "Unlocking files in Git LFS…",
            Job::PreviewLfsPrune { .. } => "Calculating prunable Git LFS objects…",
            Job::PruneLfs(_) => "Pruning local Git LFS objects…",
            Job::InspectGitFlow => "Loading Git-Flow configuration…",
            Job::ConfigureGitFlow(_) => "Configuring Git-Flow…",
            Job::StartGitFlow { .. } | Job::StartGitFlowSupport { .. } => {
                "Starting Git-Flow branch…"
            }
            Job::IntegrateGitFlowDevelop => "Integrating develop into feature branch…",
            Job::FinishGitFlow { .. } => "Finishing Git-Flow branch…",
            Job::LoadSettings => "Loading repository settings…",
            Job::SaveSettings(_) => "Saving repository settings…",
            Job::EditConfig { .. } => "Opening Git config…",
            Job::EditIgnoreFile => "Opening .gitignore…",
        };
        if !(self.blocks_reads() && matches!(job, Job::NewRepositoryWindow(_))) {
            self.workspace.status = status.into();
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let tool_dialog = tool_output_dialog_for_job(&job, &cancel);
        let clone_progress =
            matches!(job, Job::Clone { .. }).then(|| Arc::new(std::sync::Mutex::new(None)));
        let pending_clone_path = match &job {
            Job::Clone { destination, .. } => Some(destination.clone()),
            _ => None,
        };
        self.manager.clone_progress = clone_progress.clone();
        self.manager.cancel = matches!(
            job,
            Job::InspectClone { .. }
                | Job::Clone { .. }
                | Job::Search { .. }
                | Job::VerifyDatabase
                | Job::AddWorktree { .. }
                | Job::SubmoduleWorkflow(_)
                | Job::SubtreeWorkflow(_)
                | Job::LockLfs(_)
                | Job::UnlockLfs { .. }
                | Job::PreviewLfsPrune { .. }
                | Job::PruneLfs(_)
        )
        .then(|| cancel.clone());
        let close_on_start = matches!(
            &job,
            Job::AddOrCreate { .. }
                | Job::Clone { .. }
                | Job::AddWorktree { .. }
                | Job::SubmoduleWorkflow(_)
                | Job::SubtreeWorkflow(_)
                | Job::RemoveWorktree(_)
                | Job::Prune
                | Job::InstallLfs(_)
                | Job::TrackLfs { .. }
                | Job::UntrackLfsPattern(_)
                | Job::LockLfs(_)
                | Job::UnlockLfs { .. }
                | Job::PruneLfs(_)
                | Job::ConfigureGitFlow(_)
                | Job::StartGitFlow { .. }
                | Job::StartGitFlowSupport { .. }
                | Job::IntegrateGitFlowDevelop
                | Job::FinishGitFlow { .. }
                | Job::SaveSettings(_)
        );
        let ctx = JobContext {
            root,
            repository_path,
            diff_tool,
            merge_tool,
            edit_tool,
            repaint,
            cancel,
            clone_progress,
        };
        if !self.start_worker(move |git| {
            WorkerResult::RepositoryTask(Box::new(execute_job(git, job, ctx)))
        }) {
            self.manager.cancel = None;
            self.manager.clone_progress = None;
            self.manager.pending_clone_path = None;
            self.manager.pending_clone_previous_selection = None;
            self.manager.pending_clone_added_repository = false;
        } else {
            if let Some(path) = pending_clone_path {
                self.add_pending_clone(path);
            }
            if let Some(dialog) = tool_dialog {
                self.dialogs.tool_output = Some(dialog);
            }
            if close_on_start {
                self.workspace.background_progress_only = true;
            }
        }
    }

    pub fn cancel_repository_job(&mut self) {
        if let Some(cancel) = &self.manager.cancel {
            git::signal_cancel(cancel);
            self.manager.clone_progress = None;
            self.workspace.status = "Cancelling operation…".into();
        }
    }

    pub(super) fn view_job_during_generation(&self, job: &Job) -> bool {
        self.workspace.commit.generating_message
            && self.tasks.worker.is_none()
            && matches!(
                job,
                Job::NewWindow
                    | Job::NewRepositoryWindow(_)
                    | Job::Reveal(_)
                    | Job::OpenInTerminal(_)
                    | Job::OpenInVsCode(_)
                    | Job::OpenInGitShell(_)
                    | Job::OpenFile(_)
                    | Job::RevealFile(_)
                    | Job::VerifyDatabase
                    | Job::GitVersion
                    | Job::GitLfsVersion
                    | Job::GitConfig
                    | Job::ExternalDiff(_)
            )
    }

    fn start_view_job(&mut self, job: Job) {
        let root = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| PathBuf::from(&r.path));
        if matches!(job, Job::ExternalDiff(_) | Job::VerifyDatabase) && root.is_none() {
            return;
        }
        let diff_tool = self.settings.preferences.external_diff_tool.clone();
        self.workspace.error = None;
        self.workspace.status = match &job {
            Job::NewWindow | Job::NewRepositoryWindow(_) => "Opening new window…",
            Job::Reveal(_) => "Opening repository folder…",
            Job::OpenInTerminal(_) => "Opening terminal…",
            Job::OpenInVsCode(_) => "Opening VS Code…",
            Job::OpenInGitShell(_) => "Opening Git-Shell…",
            Job::OpenFile(_) => "Opening file…",
            Job::RevealFile(_) => "Opening containing folder…",
            Job::VerifyDatabase => "Verifying Git database…",
            Job::GitVersion => "Checking Git version…",
            Job::GitLfsVersion => "Checking Git-LFS version…",
            Job::GitConfig => "Loading Git configuration…",
            Job::ExternalDiff(_) => "Opening external diff tool…",
            _ => return,
        }
        .into();
        let cancel = Arc::new(AtomicBool::new(false));
        let tool_dialog = tool_output_dialog_for_job(&job, &cancel);
        let cancel_for_worker = cancel.clone();
        match self.spawn_reader(None, move |git| {
            let result = match job {
                Job::NewWindow => ResultMessage::Window(repository::new_window()),
                Job::NewRepositoryWindow(path) => {
                    ResultMessage::Window(repository::new_repository_window(&PathBuf::from(path)))
                }
                Job::Reveal(path) => {
                    ResultMessage::Editor(repository::reveal(&PathBuf::from(path)))
                }
                Job::OpenInTerminal(path) => {
                    ResultMessage::Editor(repository::open_in_terminal(&PathBuf::from(path)))
                }
                Job::OpenInVsCode(path) => {
                    ResultMessage::Editor(repository::open_in_vscode(&PathBuf::from(path)))
                }
                Job::OpenInGitShell(path) => {
                    ResultMessage::Editor(repository::open_in_git_shell(git, &PathBuf::from(path)))
                }
                Job::OpenFile(path) => ResultMessage::Editor(repository::open_file(&path)),
                Job::RevealFile(path) => ResultMessage::Editor(repository::reveal_file(&path)),
                Job::VerifyDatabase => {
                    let result = repository::verify_database(
                        git,
                        &root.unwrap_or_default(),
                        &cancel_for_worker,
                    );
                    ResultMessage::ToolOutput {
                        title_key: "tools.verify_database",
                        description_key: "tools.verify_database_desc",
                        empty_message: Some("tools.verify_database_clean"),
                        cancelled: cancel_for_worker.load(std::sync::atomic::Ordering::Relaxed),
                        result,
                    }
                }
                Job::GitVersion => ResultMessage::ToolOutput {
                    title_key: "tools.git_version",
                    description_key: "tools.git_version_desc",
                    empty_message: None,
                    cancelled: false,
                    result: repository::git_version(git),
                },
                Job::GitLfsVersion => ResultMessage::ToolOutput {
                    title_key: "tools.git_lfs_version",
                    description_key: "tools.git_lfs_version_desc",
                    empty_message: None,
                    cancelled: false,
                    result: repository::git_lfs_version(git),
                },
                Job::GitConfig => ResultMessage::ToolOutput {
                    title_key: "tools.git_config",
                    description_key: "tools.git_config_desc",
                    empty_message: Some("tools.git_config_empty"),
                    cancelled: false,
                    result: repository::git_config_list(git, root.as_deref()),
                },
                Job::ExternalDiff(target) => ResultMessage::Editor(external_tools::launch_diff(
                    git,
                    &root.unwrap_or_default(),
                    &target,
                    &diff_tool,
                )),
                _ => ResultMessage::Editor(Err("This action cannot run as a view job.".into())),
            };
            WorkerResult::RepositoryTask(Box::new(result))
        }) {
            Ok(receiver) => {
                if let Some(dialog) = tool_dialog {
                    self.dialogs.tool_output = Some(dialog);
                }
                self.tasks.external_reader = Some(receiver);
            }
            Err(error) => {
                self.workspace.error = Some(error);
                if self.workspace.commit.generating_message {
                    self.workspace.status = "Generating commit message…".into();
                }
            }
        }
    }
}

fn tool_output_dialog_for_job(
    job: &Job,
    cancel: &Arc<AtomicBool>,
) -> Option<crate::app::tools::ToolOutputDialog> {
    use crate::app::tools::ToolOutputDialog;
    match job {
        Job::VerifyDatabase => Some(ToolOutputDialog::loading(
            "tools.verify_database",
            "tools.verify_database_desc",
            "tools.status_verifying_database",
            Some(cancel.clone()),
        )),
        Job::GitVersion => Some(ToolOutputDialog::loading(
            "tools.git_version",
            "tools.git_version_desc",
            "tools.status_checking_git_version",
            None,
        )),
        Job::GitLfsVersion => Some(ToolOutputDialog::loading(
            "tools.git_lfs_version",
            "tools.git_lfs_version_desc",
            "tools.status_checking_git_lfs_version",
            None,
        )),
        Job::GitConfig => Some(ToolOutputDialog::loading(
            "tools.git_config",
            "tools.git_config_desc",
            "tools.status_loading_git_config",
            None,
        )),
        _ => None,
    }
}
