//! Shared menu order and actions for native macOS and in-window desktop menus.
mod items;

pub use self::items::{MENUS, OPEN_IN_FILE_MANAGER_LABEL_KEY, REVEAL_LABEL_KEY};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    NewWindow,
    StandardWindow,
    MaximizeWindow,
    MinimizeWindow,
    FullScreen,
    AddGroup,
    Clone,
    SearchRepositories,
    SelectObsoleteRepositories,
    CloseRepository,
    AddWorktree,
    RemoveWorktree,
    PruneWorktrees,
    Submodules,
    SubmoduleInitialize,
    SubmoduleSynchronize,
    SubmoduleReset,
    SubmoduleAdd,
    SubmoduleDeactivate,
    SubmoduleDeinit,
    SubmoduleUnregister,
    SubtreeAdd,
    SubtreeMerge,
    SubtreePush,
    SubtreeReset,
    SubtreeSplit,
    RepositorySettings,
    EditRepositoryConfig,
    EditUserConfig,
    Open,
    FilterFiles,
    SelectCommittableFiles,
    SelectDirectory,
    SelectRepositoryRoot,
    CopyName,
    CopyPath,
    CopyRelativePath,
    CopyMessage,
    CopyId,
    ClearOutput,
    PreviousChange,
    NextChange,
    Refresh,
    ReviewPullRequests,
    ReviewCreatePullRequest,
    ReviewSync,
    ReviewConfigure,
    ShowToolbar,
    ShowOutputPanel,
    ShowSubdirectoryFiles,
    ShowSubmoduleFiles,
    ShowUnversionedFiles,
    ShowIgnoredFiles,
    ShowUnchangedFiles,
    ShowAssumeUnchangedFiles,
    ShowSkipWorktreeFiles,
    ShowOnlyStagedFiles,
    ShowRenameSource,
    SeparateWorkingTreeAndIndex,
    Fetch,
    FetchAll,
    FetchMore,
    Pull,
    Synchronize,
    Push,
    PushTo,
    PushUpTo,
    AddRemote,
    RenameRemote,
    DeleteRemote,
    SetDepth,
    Stage,
    Unstage,
    Ignore,
    EditIgnoreFile,
    MoveOrRename,
    FixLineEndings,
    FixCaseChange,
    IndexEditor,
    SetAssumeUnchanged,
    ClearAssumeUnchanged,
    SetSkipWorktree,
    ClearSkipWorktree,
    ResolveConflict,
    ResolveOurs,
    ResolveTheirs,
    ResolveRecreate,
    Commit,
    Reset,
    ResetAdvanced,
    UndoLastCommit,
    LfsInstall,
    LfsTrack,
    LfsLock,
    LfsUnlock,
    LfsPrune,
    Discard,
    RunGarbageCollector,
    CleanWorkingTree,
    Remove,
    DeleteFile,
    StashAll,
    StashSelection,
    ApplyStash,
    RenameStash,
    DropStash,
    Merge,
    CherryPick,
    Revert,
    Rebase,
    RebaseToHead,
    BisectStart,
    BisectGood,
    BisectBad,
    BisectReset,
    ModifyCommit,
    SplitCommit,
    SquashCommits,
    EditCommitMessage,
    EditCommitAuthor,
    RebaseInteractiveFrom,
    FastForwardMerge,
    ContinueSequence,
    AbortSequence,
    GitFlow,
    GitFlowStartFeature,
    GitFlowIntegrateDevelop,
    GitFlowFinishFeature,
    GitFlowStartHotfix,
    GitFlowFinishHotfix,
    GitFlowStartRelease,
    GitFlowFinishRelease,
    GitFlowStartSupport,
    GitFlowConfigure,
    DeleteBranch,
    ManageRemotes,
    CreateBranch,
    AddTag,
    SwitchBranch,
    RenameBranch,
    SetTrackedBranch,
    StopTracking,
    QueryOpen,
    ShowChanges,
    QueryConflictSolver,
    ReloadHistory,
    Blame,
    Investigate,
    ToolsOpenFile,
    OpenInFileManager,
    OpenInTerminal,
    OpenInVsCode,
    RevealInFileManager,
    ToolsEdit,
    OpenInGitShell,
    SetExecutableFlag,
    UnsetExecutableFlag,
    FormatPatch,
    ApplyPatch,
    VerifyDatabase,
    GitVersion,
    GitLfsVersion,
    GitConfig,
    Preferences,
    Close,
    Exit,
    CheckForUpdates,
    About,
}

impl MenuAction {
    /// Stable dotted action identifier from the menu catalog, for structured logs.
    pub fn id(self) -> &'static str {
        fn find(items: &[MenuItem], target: MenuAction) -> Option<&'static str> {
            for item in items {
                if item.action == Some(target) {
                    return Some(item.label_key);
                }
                if let Some(found) = find(item.children, target) {
                    return Some(found);
                }
            }
            None
        }
        for menu in MENUS {
            if let Some(id) = find(menu.items, self) {
                return id;
            }
        }
        "unknown"
    }
}

#[cfg(not(target_os = "macos"))]
impl MenuAction {
    pub fn shortcut(
        self,
        bindings: &crate::shortcuts::ShortcutBindings,
    ) -> Option<eframe::egui::KeyboardShortcut> {
        crate::shortcuts::menu_action_shortcut(bindings, self)
    }
}

pub struct MenuItem {
    pub label_key: &'static str,
    pub action: Option<MenuAction>,
    pub children: &'static [MenuItem],
    pub separator: bool,
    /// Opens a page outside the app. The row draws the external-link mark after the label.
    pub external: bool,
}

#[cfg(not(target_os = "macos"))]
impl MenuItem {
    pub fn label(&self) -> String {
        crate::i18n::tr_key(self.label_key)
    }
}

pub struct Menu {
    pub title_key: &'static str,
    pub items: &'static [MenuItem],
}

#[cfg(not(target_os = "macos"))]
impl Menu {
    pub fn title(&self) -> String {
        crate::i18n::tr_key(self.title_key)
    }
}

#[cfg(target_os = "macos")]
pub fn actions() -> Vec<MenuAction> {
    fn collect(items: &[MenuItem], actions: &mut Vec<MenuAction>) {
        for item in items {
            if let Some(action) = item.action {
                actions.push(action);
            }
            collect(item.children, actions);
        }
    }
    let mut result = Vec::new();
    for menu in MENUS {
        collect(menu.items, &mut result);
    }
    result
}
