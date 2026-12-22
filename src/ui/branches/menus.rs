use super::{BranchRequest, BranchRequests};
use crate::{
    models::{BranchRef, RefKind},
    ui::controls::popup_menu,
};
pub(super) fn branch_menu(
    branch: &BranchRef,
    requested: &BranchRequests,
    shortcuts: &crate::shortcuts::ShortcutBindings,
) -> Vec<popup_menu::Entry<BranchRequest>> {
    use crate::shortcuts::BranchShortcut;
    use popup_menu::Entry as E;

    let target = || branch.full_name.clone();
    let bind = |kind: BranchShortcut| shortcuts.branch(kind);
    let refresh = "Refresh the repository and wait for the current operation";
    let needs_head = "An existing HEAD and fresh repository data are required";
    let local = branch.kind == RefKind::Local;
    let other_branch = !branch.current;
    let in_other_worktree = local && branch.worktree_path.is_some();
    let mut entries = vec![
        E::item(
            if in_other_worktree {
                "Open Worktree…"
            } else {
                "Check Out…"
            },
            requested.rename_allowed && other_branch,
            BranchRequest::Switch(target()),
        )
        .help(if in_other_worktree {
            refresh
        } else {
            "Select a branch that is not checked out and refresh the repository"
        })
        .maybe_shortcut(bind(BranchShortcut::CheckOut)),
        E::Separator,
        E::item(
            "Merge…",
            requested.tag_merge_allowed && other_branch,
            BranchRequest::MergeBranch(target()),
        )
        .help(needs_head)
        .maybe_shortcut(bind(BranchShortcut::Merge)),
        E::item(
            "Rebase…",
            requested.tag_merge_allowed && other_branch,
            BranchRequest::RebaseBranch(target()),
        )
        .help(needs_head)
        .maybe_shortcut(bind(BranchShortcut::RebaseHeadTo)),
    ];
    if local {
        entries.push(
            E::item(
                "Fast-Forward Merge",
                requested.tag_merge_allowed && other_branch,
                BranchRequest::FastForward(target()),
            )
            .help("Select another branch while a current HEAD is available")
            .maybe_shortcut(bind(BranchShortcut::FastForward)),
        );
    }
    entries.push(E::Separator);
    entries.extend([
        E::item(
            "Push",
            local && requested.rename_allowed,
            if local {
                BranchRequest::PushLocal(target(), false)
            } else {
                BranchRequest::Unavailable
            },
        )
        .help(if local {
            refresh
        } else {
            "Direct push is available for local branches"
        })
        .maybe_shortcut(bind(BranchShortcut::Push)),
        E::item(
            "Push To…",
            requested.rename_allowed,
            if local {
                BranchRequest::PushLocal(target(), true)
            } else {
                BranchRequest::PushRemoteBranch(target())
            },
        )
        .help(refresh)
        .maybe_shortcut(bind(BranchShortcut::PushTo)),
    ]);
    if local {
        let pull = branch.current && requested.current_remote_ready;
        entries.push(
            E::item("Pull…", pull, BranchRequest::PullCurrent).help(if branch.current {
                refresh
            } else {
                "Check out this branch to pull"
            }),
        );
    }
    entries.extend([
        E::Separator,
        E::item(
            "Log",
            requested.tag_log_allowed,
            BranchRequest::LogRef(target()),
        )
        .help("Wait for the current operation to finish")
        .maybe_shortcut(bind(BranchShortcut::Log)),
        E::Separator,
        E::item(
            "Reset…",
            requested.ref_reset_allowed,
            BranchRequest::ResetRef(target()),
        )
        .help(needs_head)
        .maybe_shortcut(bind(BranchShortcut::Reset)),
        E::item(
            "Reset Advanced…",
            requested.ref_reset_allowed,
            BranchRequest::ResetRefAdvanced(target()),
        )
        .help(needs_head)
        .maybe_shortcut(bind(BranchShortcut::ResetAdvanced)),
    ]);
    entries.push(E::Separator);
    if local {
        entries.push(
            E::item(
                "Rename…",
                requested.rename_allowed,
                BranchRequest::Rename(target()),
            )
            .help(refresh)
            .maybe_shortcut(bind(BranchShortcut::Rename)),
        );
    }
    entries.push(
        E::item(
            "Delete…",
            requested.rename_allowed && other_branch && !in_other_worktree,
            if local {
                BranchRequest::Delete(target())
            } else {
                BranchRequest::DeleteRemoteBranch(target())
            },
        )
        .help(if in_other_worktree {
            "This branch is checked out in another worktree and cannot be deleted."
        } else {
            "Select a branch that is not checked out and refresh the repository"
        }),
    );
    if local {
        entries.extend([
            E::Separator,
            E::item(
                "Set Tracked Branch…",
                requested.rename_allowed && requested.has_remote_refs,
                BranchRequest::SetTracking(target()),
            )
            .help("Fetch remote branches and refresh the repository")
            .maybe_shortcut(bind(BranchShortcut::SetTracking)),
            E::item(
                "Stop Tracking…",
                requested.rename_allowed && branch.upstream.is_some(),
                BranchRequest::StopTracking(target()),
            )
            .help("The selected branch must have a tracked branch")
            .maybe_shortcut(bind(BranchShortcut::StopTracking)),
        ]);
    }
    let comparing = requested.journal_comparison.as_deref() == Some(branch.full_name.as_str());
    let filtering = requested
        .journal_selected_refs
        .iter()
        .any(|r| r == &branch.full_name);
    entries.extend([
        E::Separator,
        E::item(
            if comparing {
                "Stop Comparing in Journal"
            } else {
                "Compare in Journal"
            },
            requested.tag_log_allowed && other_branch,
            BranchRequest::CompareInJournal((!comparing).then(target)),
        )
        .checked(comparing),
        E::item(
            "Filter Journal by Ref",
            requested.tag_log_allowed,
            BranchRequest::ToggleJournalFilter(target()),
        )
        .checked(filtering),
        E::item(
            "Reveal in Journal",
            requested.tag_log_allowed && crate::branches::is_commit_id(&branch.hash),
            BranchRequest::RevealInJournal(branch.hash.clone()),
        ),
        E::Separator,
        E::item(
            "Copy",
            true,
            BranchRequest::CopyRefName(branch.name.clone()),
        )
        .maybe_shortcut(bind(BranchShortcut::Copy)),
    ]);
    if local {
        let id_ready = crate::branches::is_commit_id(&branch.hash);
        entries.extend([
            E::item(
                "Copy Message",
                id_ready,
                BranchRequest::CopyCommitMessage(branch.hash.clone()),
            )
            .help("Refresh branches to load the full commit id")
            .maybe_shortcut(bind(BranchShortcut::CopyMessage)),
            E::item(
                "Copy ID",
                id_ready,
                BranchRequest::CopyCommitId(branch.hash.clone()),
            )
            .help("Refresh branches to load the full commit id")
            .maybe_shortcut(bind(BranchShortcut::CopyId)),
        ]);
    }
    entries
}

pub(super) fn tag_menu(
    tag: &BranchRef,
    requested: &BranchRequests,
) -> Vec<popup_menu::Entry<BranchRequest>> {
    use popup_menu::Entry as E;

    let comparing = requested.journal_comparison.as_deref() == Some(tag.full_name.as_str());
    let filtering = requested
        .journal_selected_refs
        .iter()
        .any(|r| r == &tag.full_name);
    vec![
        E::item(
            "Check Out…",
            requested.tag_actions_allowed,
            BranchRequest::Switch(tag.full_name.clone()),
        )
        .help("Refresh the repository and tags before continuing"),
        E::Separator,
        E::item(
            "Merge…",
            requested.tag_merge_allowed,
            BranchRequest::MergeTag(tag.full_name.clone()),
        )
        .help(
            "Merge requires an existing HEAD, fresh repository data and no operation in progress",
        ),
        E::Separator,
        E::item(
            if comparing {
                "Stop Comparing in Journal"
            } else {
                "Compare in Journal"
            },
            requested.tag_log_allowed,
            BranchRequest::CompareInJournal((!comparing).then(|| tag.full_name.clone())),
        )
        .checked(comparing),
        E::item(
            "Filter Journal by Ref",
            requested.tag_log_allowed,
            BranchRequest::ToggleJournalFilter(tag.full_name.clone()),
        )
        .checked(filtering),
        E::item(
            "Reveal in Journal",
            requested.tag_log_allowed && crate::branches::is_commit_id(&tag.hash),
            BranchRequest::RevealInJournal(tag.hash.clone()),
        ),
        E::Separator,
        E::item(
            "Push",
            requested.tag_actions_allowed,
            BranchRequest::PushTag(tag.full_name.clone()),
        )
        .help("Refresh the repository and wait for the current operation"),
        E::item(
            "Push To…",
            requested.tag_actions_allowed,
            BranchRequest::PushTagTo(tag.full_name.clone()),
        )
        .help("Refresh the repository and wait for the current operation"),
        E::Separator,
        E::item(
            "Log",
            requested.tag_log_allowed,
            BranchRequest::LogRef(tag.full_name.clone()),
        )
        .help("Wait for the current operation to finish"),
        E::Separator,
        E::item(
            "Reset…",
            requested.ref_reset_allowed,
            BranchRequest::ResetRef(tag.full_name.clone()),
        )
        .help(
            "Reset requires an existing HEAD, fresh repository data and no operation in progress",
        ),
        E::item(
            "Reset Advanced…",
            requested.ref_reset_allowed,
            BranchRequest::ResetRefAdvanced(tag.full_name.clone()),
        )
        .help(
            "Reset requires an existing HEAD, fresh repository data and no operation in progress",
        ),
        E::item(
            "Delete…",
            requested.tag_actions_allowed,
            BranchRequest::DeleteTag(tag.full_name.clone()),
        )
        .help("Refresh the repository and wait for the current operation"),
        E::Separator,
        E::item("Copy", true, BranchRequest::CopyRefName(tag.name.clone())),
        if tag.tag_subject.is_some() {
            E::item(
                "Copy Message",
                true,
                BranchRequest::CopyTagMessage(tag.hash.clone()),
            )
        } else {
            E::item("Copy Message", false, BranchRequest::Unavailable)
                .help("This tag has no message")
        },
        E::Separator,
        E::item(
            "Format Patch",
            requested.tag_patch_allowed,
            BranchRequest::FormatTagPatch(tag.hash.clone()),
        )
        .help("Refresh the repository and wait for the current operation"),
        E::item(
            "Fast-Forward Merge",
            requested.tag_merge_allowed,
            BranchRequest::FastForward(tag.full_name.clone()),
        )
        .help("Move HEAD to the tagged commit when it is a descendant of HEAD"),
    ]
}

pub(super) fn add_branch_menu(allowed: bool) -> Vec<popup_menu::Entry<BranchRequest>> {
    use popup_menu::Entry as E;
    vec![E::item("Add Branch…", allowed, BranchRequest::AddBranch)
        .help("Wait for the current operation to finish")]
}

/// One remote shows its actions directly. Several remotes each get a submenu,
/// so the branch list stays a flat `origin/main` row.
pub(super) fn remote_header_menu(
    remotes: &[(&str, Option<&str>)],
    requested: &BranchRequests,
) -> Vec<popup_menu::Entry<BranchRequest>> {
    use popup_menu::Entry as E;
    match remotes {
        [] => Vec::new(),
        [(name, url)] => remote_menu(name, *url, requested),
        many => many
            .iter()
            .map(|(name, url)| E::submenu((*name).to_owned(), remote_menu(name, *url, requested)))
            .collect(),
    }
}

/// Context menu for one remote, such as `origin`.
pub(super) fn remote_menu(
    remote: &str,
    url: Option<&str>,
    requested: &BranchRequests,
) -> Vec<popup_menu::Entry<BranchRequest>> {
    use popup_menu::Entry as E;

    let name = || remote.to_owned();
    let ready = requested.remote_actions_allowed;
    let refresh = "Refresh the repository and wait for the current operation";
    let current = requested.current_remote_ready;
    vec![
        E::item("Fetch", ready, BranchRequest::RemoteFetch(name())).help(refresh),
        E::item("Fetch More…", ready, BranchRequest::RemoteFetchMore(name())).help(refresh),
        E::Separator,
        E::item("Pull…", current, BranchRequest::RemotePull(name()))
            .help("Check out a local branch to pull"),
        E::item("Push To…", current, BranchRequest::RemotePushTo(name()))
            .help("Check out a local branch to push to this remote"),
        E::Separator,
        E::item("Rename…", ready, BranchRequest::RemoteRename(name())).help(refresh),
        E::item("Delete…", ready, BranchRequest::RemoteDelete(name())).help(refresh),
        E::Separator,
        E::item(
            "Copy URL",
            url.is_some(),
            BranchRequest::RemoteCopyUrl(name()),
        )
        .help("This remote has no fetch URL"),
        E::Separator,
        E::item("Set Depth…", ready, BranchRequest::RemoteSetDepth(name())).help(refresh),
        E::item(
            "Properties…",
            ready,
            BranchRequest::RemoteProperties(name()),
        )
        .help(refresh),
    ]
}
