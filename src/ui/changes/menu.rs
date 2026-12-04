use crate::{
    app::{RepositoryJob, SannyGitApp},
    git::index_files::IndexFlag,
    models::ChangeKind,
    ui::controls::popup_menu,
};
use eframe::egui::Ui;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(super) enum FileAction {
    Open(PathBuf),
    Reveal(PathBuf),
    ExternalDiff,
    ExternalMerge(String),
    Ignore,
    LfsInstall,
    LfsTrack,
    LfsLock,
    LfsUnlock,
    LfsPrune,
    SelectDirectory,
    SelectRepository,
    Copy(String),
    ShowChanges,
    LogFile(String),
    Commit,
    Stage,
    Unstage,
    Discard,
    Remove,
    StashSelection,
    Rename,
    FixLineEndings,
    FixCaseChange,
    IndexEditor,
    IndexFlag(IndexFlag, bool),
    Conflict(crate::conflict::Action),
}

pub(super) fn index_flag_menu(app: &SannyGitApp, flag: IndexFlag) -> popup_menu::Entry<FileAction> {
    let (title, set, clear) = match flag {
        IndexFlag::AssumeUnchanged => (
            "local.assume_unchanged",
            "local.set_assume_unchanged",
            "local.clear_assume_unchanged",
        ),
        IndexFlag::SkipWorktree => (
            "local.skip_worktree",
            "local.set_skip_worktree",
            "local.clear_skip_worktree",
        ),
    };
    let enabled = app.can_set_selected_index_flag();
    popup_menu::Entry::submenu(
        crate::i18n::tr_key(title),
        vec![
            popup_menu::Entry::item(
                crate::i18n::tr_key(set),
                enabled,
                FileAction::IndexFlag(flag, true),
            ),
            popup_menu::Entry::item(
                crate::i18n::tr_key(clear),
                enabled,
                FileAction::IndexFlag(flag, false),
            ),
        ],
    )
}

pub(super) fn file_context_menu(
    app: &SannyGitApp,
    index: usize,
) -> Vec<popup_menu::Entry<FileAction>> {
    use popup_menu::Entry as E;
    let Some(change) = app.workspace.changes.get(index) else {
        return Vec::new();
    };
    let repository = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository);
    let mut entries = Vec::new();
    if let Some(repository) = repository {
        let path = Path::new(&repository.path).join(&change.path);
        let reveal = if cfg!(target_os = "macos") {
            "Reveal in Finder"
        } else if cfg!(target_os = "windows") {
            "Show in Explorer"
        } else {
            "Open Containing Folder"
        };
        entries.push(E::submenu(
            "Open",
            vec![
                E::item(
                    "Open File",
                    !app.blocks_reads() && change.kind != ChangeKind::Deleted,
                    FileAction::Open(path.clone()),
                )
                .help("The file must exist in the working tree and no file-changing operation can be running"),
                E::item(reveal, !app.blocks_reads(), FileAction::Reveal(path))
                    .help("Show this file in its folder"),
            ],
        ));
    }
    let diff_configured = app.settings.preferences.external_diff_tool.is_configured();
    entries.extend([
        E::item("Show Changes", true, FileAction::ShowChanges),
        E::item(crate::i18n::tr_key("local.index_editor"), app.can_open_index_editor(), FileAction::IndexEditor),
        E::item(
            "Open in External Diff Tool",
            repository.is_some() && !app.blocks_reads() && diff_configured,
            FileAction::ExternalDiff,
        )
        .help(if diff_configured {
            "Compare this file using the configured external diff tool"
        } else {
            "Configure an external diff tool in Preferences"
        }),
        E::item(
            "Log",
            !app.blocks_reads() && repository.is_some(),
            FileAction::LogFile(change.path.clone()),
        )
        .help("Open the history of this file"),
        E::Separator,
        E::item(
            "Commit…",
            !app.busy() && repository.is_some() && app.selected_change_indices().len() <= 1,
            FileAction::Commit,
        )
        .help("To commit selected files, Stage them and use Staged only in the commit panel"),
        E::Separator,
        E::item(
            "Stage",
            app.selected_staging_allowed(true),
            FileAction::Stage,
        )
        .help(
            "Stage selected changes. For a merge conflict, stage after editing the file to resolve it.",
        ),
        E::item(
            "Unstage",
            app.selected_staging_allowed(false),
            FileAction::Unstage,
        )
        .help(
            "Select a staged file after refreshing",
        ),
        E::item(
            "Ignore…",
            app.can_ignore_selected_changes(),
            FileAction::Ignore,
        )
        .help("Select untracked files with supported names, then refresh if needed"),
        E::Separator,
        E::submenu(
            "LFS",
            vec![
                E::item(
                    "Install…",
                    app.lfs_install_blocker().is_none(),
                    FileAction::LfsInstall,
                )
                .help(app.lfs_install_blocker().unwrap_or(
                    "Configure Git LFS filters and hooks locally for this repository",
                )),
                E::item(
                    "Track…",
                    app.lfs_track_blocker().is_none(),
                    FileAction::LfsTrack,
                )
                .help(app.lfs_track_blocker().unwrap_or(
                    "Track selected files or pattern with Git LFS",
                )),
                E::Separator,
                E::item(
                    "Lock",
                    app.lfs_lock_blocker().is_none(),
                    FileAction::LfsLock,
                )
                .help(app.lfs_lock_blocker().unwrap_or(
                    "Lock selected files on the Git LFS server",
                )),
                E::item(
                    "Unlock",
                    app.lfs_unlock_blocker().is_none(),
                    FileAction::LfsUnlock,
                )
                .help(app.lfs_unlock_blocker().unwrap_or(
                    "Unlock selected files on the Git LFS server",
                )),
                E::Separator,
                E::item(
                    "Prune…",
                    app.lfs_prune_blocker().is_none(),
                    FileAction::LfsPrune,
                )
                .help(app.lfs_prune_blocker().unwrap_or(
                    "Delete old and unreferenced Git LFS objects from local storage",
                )),
            ],
        ),
        E::Separator,
    ]);
    use crate::conflict::Action;
    if change.kind == ChangeKind::Conflicted {
        let merge_configured = app.settings.preferences.external_merge_tool.is_configured();
        entries.push(E::item(
            Action::Edit.label(),
            app.can_open_conflict(index, Action::Edit),
            FileAction::Conflict(Action::Edit),
        ));
        entries.push(
            E::item(
                "Open in External Merge Tool",
                repository.is_some() && !app.busy() && merge_configured,
                FileAction::ExternalMerge(change.path.clone()),
            )
            .help(if merge_configured {
                "Resolve this conflict using the configured external merge tool"
            } else {
                "Configure an external merge tool in Preferences"
            }),
        );
    }
    if change.kind == ChangeKind::Conflicted || change.staged {
        let actions = if change.kind == ChangeKind::Conflicted {
            &[Action::Ours, Action::Theirs, Action::Recreate][..]
        } else {
            &[Action::Recreate][..]
        };
        entries.push(E::submenu(
            "Resolve",
            actions
                .iter()
                .map(|&action| {
                    E::item(
                        action.label(),
                        app.can_open_conflict(index, action),
                        FileAction::Conflict(action),
                    )
                    .help(action.description())
                })
                .collect(),
        ));
        entries.push(E::Separator);
    }
    entries.extend([
        E::item(
            "Discard…",
            app.discard_blocker().is_none(),
            FileAction::Discard,
        )
        .help(app.discard_blocker().unwrap_or("")),
        E::item(
            "Remove…",
            app.remove_blocker().is_none(),
            FileAction::Remove,
        )
        .help(
            app.remove_blocker()
                .unwrap_or("Delete the selected tracked files and stage their removal"),
        ),
        E::item(
            "Stash Selection…",
            app.stash_selection_allowed(),
            FileAction::StashSelection,
        )
        .help("Select files that are not conflicted, then wait until the working tree is current"),
        E::item(crate::i18n::tr_key("local.fix_line_endings"), app.can_fix_line_endings(), FileAction::FixLineEndings),
        E::item(crate::i18n::tr_key("local.fix_case_change"), app.can_fix_case_change(), FileAction::FixCaseChange),
        index_flag_menu(app, IndexFlag::AssumeUnchanged),
        index_flag_menu(app, IndexFlag::SkipWorktree),
        E::item("Rename…", app.rename_path_allowed(), FileAction::Rename).help(
            "Select one file that is not deleted or conflicted, and wait until the working tree is current",
        ),
        E::Separator,
    ]);
    for (label, text) in [
        ("Copy Name", app.selected_change_names_text()),
        ("Copy Path", app.selected_change_paths_text()),
        (
            "Copy Relative Path",
            app.selected_change_relative_paths_text(),
        ),
    ] {
        entries.push(E::item(
            label,
            text.is_some(),
            FileAction::Copy(text.unwrap_or_default()),
        ));
    }
    entries.extend([
        E::Separator,
        E::item(
            "Select Directory",
            Path::new(&change.path)
                .parent()
                .is_some_and(|folder| !folder.as_os_str().is_empty()),
            FileAction::SelectDirectory,
        )
        .help("Select visible changes in this folder and its subfolders"),
        E::item("Select Repository Root", true, FileAction::SelectRepository)
            .help("Select all visible changes in this repository"),
    ]);
    entries
}

pub(super) fn apply_file_action(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    index: usize,
    action: FileAction,
    visible: &[usize],
) {
    app.workspace.selection.active = index;
    match action {
        FileAction::ShowChanges => app.select_change(index, false, false, visible),
        FileAction::LogFile(path) => {
            app.open_file_log(path);
            crate::ui::journal::focus_history(ui.ctx());
        }
        FileAction::Commit => ui.ctx().memory_mut(|memory| {
            memory.request_focus(eframe::egui::Id::unique("commit.message"));
        }),
        FileAction::Open(path) => app.run_repository_job(RepositoryJob::OpenFile(path)),
        FileAction::Reveal(path) => app.run_repository_job(RepositoryJob::RevealFile(path)),
        FileAction::ExternalDiff => app.open_external_diff(index),
        FileAction::ExternalMerge(path) => app.open_external_merge(path),
        FileAction::Ignore => app.open_ignore_dialog(),
        FileAction::LfsInstall => app.open_lfs_install_dialog(),
        FileAction::LfsTrack => app.open_lfs_track_dialog(),
        FileAction::LfsLock => app.lock_selected_lfs_files(),
        FileAction::LfsUnlock => app.unlock_selected_lfs_files(),
        FileAction::LfsPrune => app.open_lfs_prune_dialog(),
        FileAction::SelectDirectory => app.select_directory_for(index, visible),
        FileAction::SelectRepository => app.select_repository_root_in(Some(index), visible),
        FileAction::Copy(text) => ui.ctx().copy_text(text),
        FileAction::Stage => app.set_selected_staged(true),
        FileAction::Unstage => app.set_selected_staged(false),
        FileAction::Discard => app.open_discard(),
        FileAction::Remove => app.open_remove(),
        FileAction::StashSelection => app.open_stash_selection(),
        FileAction::Rename => app.open_rename_dialog(),
        FileAction::FixLineEndings => app.open_line_endings(),
        FileAction::FixCaseChange => app.open_case_change(),
        FileAction::IndexEditor => app.open_index_editor(ui.ctx()),
        FileAction::IndexFlag(flag, enabled) => app.set_selected_index_flag(flag, enabled),
        FileAction::Conflict(action) => app.open_conflict(index, action),
    }
}
