use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};

use super::{Job, ResultMessage};
use crate::{
    external_tools,
    git::{self, GitContext},
    gitflow::{self, FinishOutcome},
    lfs, repository, submodules,
};

pub(super) struct JobContext {
    pub(super) root: Option<PathBuf>,
    pub(super) repository_path: String,
    pub(super) diff_tool: crate::preferences::ExternalTool,
    pub(super) merge_tool: crate::preferences::ExternalTool,
    pub(super) repaint: Option<eframe::egui::Context>,
    pub(super) cancel: Arc<AtomicBool>,
}

pub(super) fn execute_job(git: &GitContext, job: Job, ctx: JobContext) -> ResultMessage {
    let JobContext {
        root,
        repository_path,
        diff_tool,
        merge_tool,
        repaint,
        cancel,
    } = ctx;
    match job {
        Job::NewWindow => ResultMessage::Window(repository::new_window()),
        Job::NewRepositoryWindow(path) => {
            ResultMessage::Window(repository::new_repository_window(&PathBuf::from(path)))
        }
        Job::Reveal(path) => ResultMessage::Editor(repository::reveal(&PathBuf::from(path))),
        Job::OpenInTerminal(path) => {
            ResultMessage::Editor(repository::open_in_terminal(&PathBuf::from(path)))
        }
        Job::OpenFile(path) => ResultMessage::Editor(repository::open_file(&path)),
        Job::RevealFile(path) => ResultMessage::Editor(repository::reveal_file(&path)),
        Job::AddOrCreate(path) => ResultMessage::Open(repository::add_or_create(git, &path)),
        Job::InspectClone(source) => {
            let result = repository::clone_branches(git, &source, &cancel);
            ResultMessage::CloneBranches { source, result }
        }
        Job::Clone {
            source,
            destination,
            options,
        } => ResultMessage::Open(repository::clone_with_options(
            git,
            &source,
            &PathBuf::from(destination),
            &options,
            &cancel,
        )),
        Job::Search { root, depth } => ResultMessage::Search(repository::search(
            git,
            &PathBuf::from(root),
            depth,
            &cancel,
        )),
        other => {
            let root = root.unwrap_or_default();
            match other {
                Job::ExternalDiff(target) => ResultMessage::Editor(external_tools::launch_diff(
                    git, &root, &target, &diff_tool,
                )),
                Job::ExternalMerge(path) => {
                    let on_exit = repaint.map(|ctx| {
                        Box::new(move || ctx.request_repaint()) as Box<dyn FnOnce() + Send>
                    });
                    ResultMessage::ExternalMerge {
                        repository: repository_path,
                        result: external_tools::launch_merge(
                            git,
                            &root,
                            &path,
                            &merge_tool,
                            on_exit,
                        ),
                    }
                }
                Job::PrepareAddWorktree => ResultMessage::WorktreeBranches(
                    repository::available_worktree_branches(git, &root),
                ),
                Job::ListWorktrees => ResultMessage::Worktrees {
                    result: repository::worktrees(git, &root),
                    snapshot: None,
                },
                Job::AddWorktree {
                    destination,
                    branch,
                    new_branch,
                } => {
                    let result = repository::add_worktree(
                        git,
                        &root,
                        &PathBuf::from(destination),
                        &branch,
                        new_branch,
                        &cancel,
                    );
                    ResultMessage::Worktrees {
                        result,
                        snapshot: Some(git::load(git, &root)),
                    }
                }
                Job::RemoveWorktree(path) => {
                    let result = repository::remove_worktree(git, &root, &PathBuf::from(path));
                    ResultMessage::Worktrees {
                        result,
                        snapshot: Some(git::load(git, &root)),
                    }
                }
                Job::PreviewPrune => ResultMessage::Prune(repository::prune_preview(git, &root)),
                Job::Prune => ResultMessage::Worktrees {
                    result: repository::prune(git, &root),
                    snapshot: Some(git::load(git, &root)),
                },
                Job::ListSubmodules => ResultMessage::Submodules {
                    result: submodules::list(git, &root),
                    snapshot: None,
                    status: None,
                    clear_form: false,
                },
                Job::AddSubmodule { url, path, branch } => {
                    let result =
                        submodules::add(git, &root, &url, &path, branch.as_deref(), &cancel)
                            .and_then(|()| submodules::list(git, &root));
                    ResultMessage::Submodules {
                        result,
                        snapshot: Some(git::load(git, &root)),
                        status: Some("Submodule added"),
                        clear_form: true,
                    }
                }
                Job::InitSubmodule(path) => {
                    let result = submodules::init(git, &root, path.as_deref())
                        .and_then(|()| submodules::list(git, &root));
                    ResultMessage::Submodules {
                        result,
                        snapshot: Some(git::load(git, &root)),
                        status: Some("Submodule initialized"),
                        clear_form: false,
                    }
                }
                Job::UpdateSubmodule {
                    path,
                    init,
                    recursive,
                } => {
                    let result =
                        submodules::update(git, &root, path.as_deref(), init, recursive, &cancel)
                            .and_then(|()| submodules::list(git, &root));
                    ResultMessage::Submodules {
                        result,
                        snapshot: Some(git::load(git, &root)),
                        status: Some("Submodules updated"),
                        clear_form: false,
                    }
                }
                Job::ResetSubmoduleGitlink(path) => {
                    let result = submodules::reset_gitlink(git, &root, &path)
                        .and_then(|()| submodules::list(git, &root));
                    ResultMessage::Submodules {
                        result,
                        snapshot: Some(git::load(git, &root)),
                        status: Some("Submodule gitlink reset"),
                        clear_form: false,
                    }
                }
                Job::InspectLfs => ResultMessage::Lfs {
                    result: lfs::inspect(git, &root),
                    snapshot: None,
                    status: None,
                    clear_input: false,
                },
                Job::InstallLfs(options) => {
                    let result = lfs::install_local_with_options(git, &root, options)
                        .and_then(|()| lfs::inspect(git, &root));
                    ResultMessage::Lfs {
                        result,
                        snapshot: Some(git::load(git, &root)),
                        status: Some("Git LFS installed in repository"),
                        clear_input: false,
                    }
                }
                Job::TrackLfs { patterns, options } => {
                    let result = lfs::track_patterns(git, &root, &patterns, options)
                        .and_then(|()| lfs::inspect(git, &root));
                    ResultMessage::Lfs {
                        result,
                        snapshot: Some(git::load(git, &root)),
                        status: Some("Git LFS pattern tracked"),
                        clear_input: true,
                    }
                }
                Job::UntrackLfsPattern(pattern) => {
                    let result =
                        lfs::untrack(git, &root, &pattern).and_then(|()| lfs::inspect(git, &root));
                    ResultMessage::Lfs {
                        result,
                        snapshot: Some(git::load(git, &root)),
                        status: Some("Git LFS pattern untracked"),
                        clear_input: false,
                    }
                }
                Job::LockLfs(paths) => {
                    let result = lfs::lock_files(git, &root, &paths, &cancel);
                    let availability = lfs::availability(git, &root).ok();
                    ResultMessage::LfsLock {
                        result,
                        locked: true,
                        availability,
                        snapshot: Some(git::load(git, &root)),
                    }
                }
                Job::UnlockLfs { paths, force } => {
                    let result = lfs::unlock_files(git, &root, &paths, force, &cancel);
                    let availability = lfs::availability(git, &root).ok();
                    ResultMessage::LfsLock {
                        result,
                        locked: false,
                        availability,
                        snapshot: Some(git::load(git, &root)),
                    }
                }
                Job::PreviewLfsPrune { recent } => {
                    ResultMessage::LfsPrunePreview(lfs::preview_prune(git, &root, recent, &cancel))
                }
                Job::PruneLfs(options) => {
                    ResultMessage::LfsPruned(lfs::prune(git, &root, options, &cancel))
                }
                Job::InspectGitFlow => ResultMessage::GitFlow {
                    result: gitflow::inspect(git, &root).map(Box::new),
                    snapshot: None,
                    status: None,
                    clear_inputs: false,
                },
                Job::ConfigureGitFlow(config) => ResultMessage::GitFlow {
                    result: gitflow::configure(git, &root, &config).map(Box::new),
                    snapshot: Some(git::load(git, &root)),
                    status: Some("Git-Flow configured".into()),
                    clear_inputs: false,
                },
                Job::StartGitFlow { kind, name } => ResultMessage::GitFlow {
                    result: gitflow::start(git, &root, kind, &name).map(Box::new),
                    snapshot: Some(git::load(git, &root)),
                    status: Some("Git-Flow branch started".into()),
                    clear_inputs: true,
                },
                Job::StartGitFlowSupport { name, base_ref } => ResultMessage::GitFlow {
                    result: gitflow::start_support(
                        git,
                        &root,
                        &name,
                        (!base_ref.trim().is_empty()).then_some(base_ref.as_str()),
                    )
                    .map(Box::new),
                    snapshot: Some(git::load(git, &root)),
                    status: Some("Support branch started".into()),
                    clear_inputs: true,
                },
                Job::IntegrateGitFlowDevelop => match gitflow::integrate_develop(git, &root) {
                    Ok(FinishOutcome::Completed { state, message }) => ResultMessage::GitFlow {
                        result: Ok(Box::new(state)),
                        snapshot: Some(git::load(git, &root)),
                        status: Some(message),
                        clear_inputs: false,
                    },
                    Ok(FinishOutcome::Conflicts {
                        state,
                        target_branch: _,
                        message,
                    }) => ResultMessage::GitFlow {
                        result: Ok(Box::new(state)),
                        snapshot: Some(git::load(git, &root)),
                        status: Some(message),
                        clear_inputs: false,
                    },
                    Err(error) => ResultMessage::GitFlow {
                        result: Err(error),
                        snapshot: Some(git::load(git, &root)),
                        status: None,
                        clear_inputs: false,
                    },
                },
                Job::FinishGitFlow {
                    kind,
                    branch,
                    options,
                } => match gitflow::finish(git, &root, kind, &branch, &options) {
                    Ok(FinishOutcome::Completed { state, message }) => ResultMessage::GitFlow {
                        result: Ok(Box::new(state)),
                        snapshot: Some(git::load(git, &root)),
                        status: Some(message),
                        clear_inputs: true,
                    },
                    Ok(FinishOutcome::Conflicts {
                        state,
                        target_branch: _,
                        message,
                    }) => ResultMessage::GitFlow {
                        result: Ok(Box::new(state)),
                        snapshot: Some(git::load(git, &root)),
                        status: Some(message),
                        clear_inputs: false,
                    },
                    Err(error) => ResultMessage::GitFlow {
                        result: Err(error),
                        snapshot: Some(git::load(git, &root)),
                        status: None,
                        clear_inputs: false,
                    },
                },
                Job::LoadSettings => ResultMessage::Settings {
                    result: repository::settings(git, &root),
                    saved: false,
                },
                Job::SaveSettings(settings) => ResultMessage::Settings {
                    result: repository::save_settings(git, &root, &settings),
                    saved: true,
                },
                Job::EditConfig { global } => ResultMessage::Editor(
                    (if global {
                        repository::user_config_path()
                    } else {
                        repository::config_path(git, &root)
                    })
                    .and_then(|path| repository::edit_config(&path)),
                ),
                _ => ResultMessage::Editor(Err("This repository action is not available.".into())),
            }
        }
    }
}
