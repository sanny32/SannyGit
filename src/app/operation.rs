//! Typed completion semantics, independent of presentation text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OperationKind {
    BranchRenamed,
    FileRenamed,
    TagCreatedAndPushed,
    TagCreated,
    RefSwitched,
    Checkout,
    BranchCreatedAndSwitched,
    BranchCreated,
    CommitAmended,
    CommitCreated,
    BranchDeleted,
    TagDeleted,
    TagPushed,
    RemoteBranchPushed,
    RemoteBranchDeleted,
    LocalBranchPushed,
    CommitsPushed,
    TrackingUpdated,
    TrackingStopped,
    Reset,
    RemoteConfigurationUpdated,
    FileRestored,
    UntrackedDeleted,
    FilesDiscarded,
    FilesRemoved,
    MergeChangesDiscarded,
    Merge,
    MergeConflicted,
    MergeReady,
    Rebase,
    SquashMerge,
    FastForwardMerge,
    FileStaged,
    IndexUpdated,
    StashSaved,
    StashApplied,
    StashPopped,
    StashDropped,
    StashRenamed,
    Push,
    Sync,
    Fetch,
    Pull,
    IgnoreUpdated,
    ConflictResolved,
    ConflictRecreated,
    CherryPickFailed,
    RevertFailed,
    CherryPickConflicted,
    CherryPick,
    RevertConflicted,
    Revert,
    CherryPickAborted,
    RevertAborted,
    RebaseAborted,
    MergeAborted,
    SequenceConflicted,
    RebaseFailed,
    Complete,
    CherryPickSkipped,
    RevertSkipped,
    RebaseSkipped,
    HunkStaged,
    LinesStaged,
    HunkUnstaged,
    LinesUnstaged,
    HunkDiscarded,
    LinesDiscarded,
}

impl OperationKind {
    pub(super) fn is_stash(self) -> bool {
        matches!(
            self,
            Self::StashSaved
                | Self::StashApplied
                | Self::StashPopped
                | Self::StashDropped
                | Self::StashRenamed
        )
    }

    pub(super) fn creates_branch(self) -> bool {
        matches!(self, Self::BranchCreated | Self::BranchCreatedAndSwitched)
    }

    pub(super) fn message(self) -> &'static str {
        match self {
            Self::BranchRenamed => "Branch renamed",
            Self::FileRenamed => "File renamed",
            Self::TagCreatedAndPushed => "Tag created and pushed",
            Self::TagCreated => "Tag created",
            Self::RefSwitched => "Branch or tag switched",
            Self::Checkout => "Checkout complete",
            Self::BranchCreatedAndSwitched => "Branch created and switched",
            Self::BranchCreated => "Branch created",
            Self::CommitAmended => "Commit amended",
            Self::CommitCreated => "Commit created",
            Self::BranchDeleted => "Branch deleted",
            Self::TagDeleted => "Tag deleted",
            Self::TagPushed => "Tag pushed",
            Self::RemoteBranchPushed => "Remote branch pushed",
            Self::RemoteBranchDeleted => "Remote branch deleted",
            Self::LocalBranchPushed => "Local branch pushed",
            Self::CommitsPushed => "Commits pushed",
            Self::TrackingUpdated => "Branch tracking updated",
            Self::TrackingStopped => "Branch tracking stopped",
            Self::Reset => "Reset complete",
            Self::RemoteConfigurationUpdated => "Remote configuration updated",
            Self::FileRestored => "File restored from index",
            Self::UntrackedDeleted => "Untracked file deleted",
            Self::FilesDiscarded => "Files discarded",
            Self::FilesRemoved => "Files removed",
            Self::MergeChangesDiscarded => "Merge changes discarded",
            Self::Merge => "Merge complete",
            Self::MergeConflicted => "Merge started. Resolve conflicts in the working tree",
            Self::MergeReady => "Merge ready to review and commit",
            Self::Rebase => "Rebase complete",
            Self::SquashMerge => "Squash merge staged. Review and commit",
            Self::FastForwardMerge => "Fast-forward merge complete",
            Self::FileStaged => "File staged",
            Self::IndexUpdated => "Index updated",
            Self::StashSaved => "Stash saved",
            Self::StashApplied => "Stash applied; entry retained",
            Self::StashPopped => "Stash applied and removed",
            Self::StashDropped => "Stash dropped",
            Self::StashRenamed => "Stash renamed",
            Self::Push => "Push complete",
            Self::Sync => "Sync complete",
            Self::Fetch => "Fetch complete",
            Self::Pull => "Pull complete",
            Self::IgnoreUpdated => ".gitignore updated",
            Self::ConflictResolved => "Conflict resolved",
            Self::ConflictRecreated => "Conflict recreated",
            Self::CherryPickFailed => "Cherry-pick failed",
            Self::RevertFailed => "Revert failed",
            Self::CherryPickConflicted => {
                "Cherry-pick started. Resolve conflicts in the working tree"
            }
            Self::CherryPick => "Cherry-pick complete",
            Self::RevertConflicted => "Revert started. Resolve conflicts in the working tree",
            Self::Revert => "Revert complete",
            Self::CherryPickAborted => "Cherry-pick aborted",
            Self::RevertAborted => "Revert aborted",
            Self::RebaseAborted => "Rebase aborted",
            Self::MergeAborted => "Merge aborted",
            Self::SequenceConflicted => "Resolve conflicts in the working tree",
            Self::RebaseFailed => "Rebase failed",
            Self::Complete => "Operation complete",
            Self::CherryPickSkipped => "Cherry-pick skipped",
            Self::RevertSkipped => "Revert skipped",
            Self::RebaseSkipped => "Rebase step skipped",
            Self::HunkStaged => "Hunk staged",
            Self::LinesStaged => "Lines staged",
            Self::HunkUnstaged => "Hunk unstaged",
            Self::LinesUnstaged => "Lines unstaged",
            Self::HunkDiscarded => "Hunk discarded",
            Self::LinesDiscarded => "Lines discarded",
        }
    }
}

impl From<crate::remotes::Operation> for OperationKind {
    fn from(operation: crate::remotes::Operation) -> Self {
        match operation {
            crate::remotes::Operation::Fetch => Self::Fetch,
            crate::remotes::Operation::Pull => Self::Pull,
            crate::remotes::Operation::Push => Self::Push,
            crate::remotes::Operation::Sync => Self::Sync,
        }
    }
}

impl std::fmt::Display for OperationKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}
