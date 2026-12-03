# SannyGit manual UI test plan

Coverage: **every menu catalog entry** from [`src/menu/items.rs`](../../src/menu/items.rs) (synced 2026-12-03: **164 menu entries** across 11 menus — **128 implemented**, **36 disabled SmartGit-parity stubs**). File names follow stable localization keys.

## Environment setup

1. Install or build the target SannyGit build.
2. Create the playground: [`tests/manual-playground/setup.sh`](../../tests/manual-playground/setup.sh) (macOS/Linux) or [`tests/manual-playground/setup.ps1`](../../tests/manual-playground/setup.ps1) (Windows) → open `~/SannyGit-playground/working`.
3. Record OS, app version, UI language (English/Russian), theme (Light/Dark, Classic/Modern), and window size (minimum 1100×700).
4. **macOS:** menus in the system menu bar; **Windows/Linux:** in-window menu bar.

## How to log results

Each file lists preconditions, steps, and expected results. In your report, cite the scenario file and outcome (PASS / FAIL + screenshot).

## Scope limits

- Automated keyboard checks cover toolbar buttons, the commit panel, the Changes
  list, the Settings Git page, Clone, repository-row activation, shared modal
  focus, and editable dropdowns. These tests feed key events directly into egui.
  The release checklist still requires a manual pass through the complete
  toolbar/sidebar sequence and individual repository dialogs under the native
  window backend.
- Panel context menus (changes, branches & stashes, journal/history), toolbar, and branch shortcut actions are covered at a high level in [`docs/RELEASE_CHECKLIST.md`](../RELEASE_CHECKLIST.md); extend this folder using the same template when adding cases.
- **Review** commands are implemented for GitHub.com remotes; non-GitHub remotes disable **Create Pull Request…** and **Sync** with an explanatory tooltip.
- The 36 entries marked *(stub)* are intentionally disabled SmartGit-parity placeholders showing “Not implemented yet”.

## Scenario index

### Repository

- [New Window](repository-new-window.md) — `repository.new_window`
- [Add or Create…](repository-add-or-create.md) — `repository.add_or_create`
- [Add Group…](repository-add-group.md) — `repository.add_group`
- [Clone…](repository-clone.md) — `repository.clone`
- [Search for Repositories…](repository-search.md) — `repository.search`
- [Close Repository](repository-close-repository.md) — `repository.close_repository`
- [Add Worktree…](repository-add-worktree.md) — `repository.add_worktree`
- [Remove Worktree…](repository-remove-worktree.md) — `repository.remove_worktree`
- [Prune Obsolete Worktrees…](repository-prune-worktrees.md) — `repository.prune_worktrees`
- [Settings…](repository-settings.md) — `repository.settings`
- [Edit Git Config → Repository…](menu-repository-config.md) — `menu.repository_config`
- [Edit Git Config → User…](menu-user-config.md) — `menu.user_config`
- [Close](repository-close.md) — `repository.close`
- [Exit](repository-exit.md) — `repository.exit`

### Edit

- [Filter Files](edit-filter-files.md) — `edit.filter_files`
- [Select Committable Files](edit-select-committable-files.md) — `edit.select_committable_files`
- [Select Directory](edit-select-directory.md) — `edit.select_directory`
- [Select Repository Root](edit-select-repository-root.md) — `edit.select_repository_root`
- [Copy Name](edit-copy-name.md) — `edit.copy_name`
- [Copy Path](edit-copy-path.md) — `edit.copy_path`
- [Copy Relative Path](edit-copy-relative-path.md) — `edit.copy_relative_path`
- [Copy Message](edit-copy-message.md) — `edit.copy_message`
- [Copy ID](edit-copy-id.md) — `edit.copy_id`
- [Clear Output](edit-clear-output.md) *(stub)* — `edit.clear_output`
- [Configure Toolbar…](edit-configure-toolbar.md) *(stub)* — `edit.configure_toolbar`
- [Preferences…](edit-preferences.md) — `edit.preferences`

### View

- [Previous Change](view-previous-change.md) — `view.previous_change`
- [Next Change](view-next-change.md) — `view.next_change`
- [Refresh](view-refresh.md) — `view.refresh`
- [Show Toolbar](view-show-toolbar.md) — `view.show_toolbar`
- [Separate Working Tree and Index](view-separate-wt-index.md) *(stub)* — `view.separate_wt_index`
- [Files from Subdirectories](view-files-from-subdirectories.md) — `view.files_from_subdirectories`
- [Show Unchanged Files](view-show-unchanged.md) *(stub)* — `view.show_unchanged`
- [Show Unversioned Files](view-show-unversioned.md) — `view.show_unversioned`
- [Show Ignored Files](view-show-ignored.md) — `view.show_ignored`
- [Show 'Assume Unchanged' Files](view-show-assume-unchanged.md) *(stub)* — `view.show_assume_unchanged`
- [Show 'Skip Worktree' Files](view-show-skip-worktree.md) *(stub)* — `view.show_skip_worktree`
- [Show Only Staged Files](view-show-only-staged.md) — `view.show_only_staged`
- [Show Rename Source](view-show-rename-source.md) — `view.show_rename_source`
- [Show Files From Submodules](view-show-submodule-files.md) *(stub)* — `view.show_submodule_files`
- [Enter Full Screen](window-full-screen.md) — `view.enter_full_screen`

### Remote

- [Pull…](remote-pull.md) — `remote.pull`
- [Fetch](remote-fetch.md) — `remote.fetch`
- [Fetch All](remote-fetch-all.md) — `remote.fetch_all`
- [Fetch More…](remote-fetch-more.md) *(stub)* — `remote.fetch_more`
- [Synchronize…](remote-synchronize.md) — `remote.synchronize`
- [Push](remote-push.md) — `remote.push`
- [Push To…](remote-push-to.md) — `remote.push_to`
- [Push Up To…](remote-push-up-to.md) — `remote.push_up_to`
- [Add…](remote-add.md) — `remote.add`
- [Rename…](remote-rename.md) *(stub)* — `remote.rename`
- [Delete…](remote-delete.md) — `remote.delete`
- [Submodule → Initialize…](menu-submodule-initialize.md) — `menu.submodule_initialize`
- [Submodule → Synchronize…](menu-submodule-synchronize.md) — `menu.submodule_synchronize`
- [Submodule → Reset…](menu-submodule-reset.md) — `menu.submodule_reset`
- [Submodule → Add…](menu-submodule-add.md) — `menu.submodule_add`
- [Submodule → Deactivate…](menu-submodule-deactivate.md) — `menu.submodule_deactivate`
- [Submodule → Deinit…](menu-submodule-deinit.md) — `menu.submodule_deinit`
- [Submodule → Unregister…](menu-submodule-unregister.md) — `menu.submodule_unregister`
- [Submodule → Submodules…](repository-submodules.md) — `repository.submodules`
- [Subtree → Add…](menu-subtree-add.md) *(stub)* — `menu.subtree_add`
- [Subtree → Merge…](menu-subtree-merge.md) *(stub)* — `menu.subtree_merge`
- [Subtree → Push…](menu-subtree-push.md) *(stub)* — `menu.subtree_push`
- [Subtree → Reset…](menu-subtree-reset.md) *(stub)* — `menu.subtree_reset`
- [Subtree → Split…](menu-subtree-split.md) *(stub)* — `menu.subtree_split`
- [Set Depth…](remote-set-depth.md) *(stub)* — `remote.set_depth`
- [Properties…](remote-properties.md) — `remote.properties`

### Local

- [Fix Line-Endings…](local-fix-line-endings.md) *(stub)* — `local.fix_line_endings`
- [Stage](local-stage.md) — `local.stage`
- [Unstage](local-unstage.md) — `local.unstage`
- [Index Editor](local-index-editor.md) *(stub)* — `local.index_editor`
- [Ignore…](local-ignore.md) — `local.ignore`
- [Edit Ignore File…](local-edit-ignore-file.md) — `local.edit_ignore_file`
- [Move or Rename…](local-move-or-rename.md) — `local.move_or_rename`
- [Resolve → Conflict Solver…](menu-resolve-conflict.md) — `menu.resolve_conflict`
- [Resolve → Take Ours](menu-resolve-ours.md) — `menu.resolve_ours`
- [Resolve → Take Theirs](menu-resolve-theirs.md) — `menu.resolve_theirs`
- [Resolve → Recreate Conflict](menu-resolve-recreate.md) — `menu.resolve_recreate`
- [Toggle ‘Assume Unchanged’](local-toggle-assume-unchanged.md) *(stub)* — `local.toggle_assume_unchanged`
- [Toggle ‘Skip Worktree’](local-toggle-skip-worktree.md) *(stub)* — `local.toggle_skip_worktree`
- [Fix Case-Change…](local-fix-case-change.md) *(stub)* — `local.fix_case_change`
- [Commit…](local-commit.md) — `local.commit`
- [Reset…](local-reset.md) — `local.reset`
- [Reset Advanced…](local-reset-advanced.md) — `local.reset_advanced`
- [Undo Last Commit…](local-undo-last-commit.md) *(stub)* — `local.undo_last_commit`
- [LFS → Install…](menu-lfs-install.md) — `menu.lfs_install`
- [LFS → Track…](menu-lfs-track.md) — `menu.lfs_track`
- [LFS → Lock](menu-lfs-lock.md) — `menu.lfs_lock`
- [LFS → Unlock](menu-lfs-unlock.md) — `menu.lfs_unlock`
- [LFS → Prune…](menu-lfs-prune.md) — `menu.lfs_prune`
- [Discard…](local-discard.md) — `local.discard`
- [Remove…](local-remove.md) — `local.remove`
- [Delete…](local-delete.md) — `local.delete`
- [Clean Working Tree…](local-clean-working-tree.md) *(stub)* — `local.clean_working_tree`
- [Stash All…](local-stash-all.md) — `local.stash_all`
- [Stash Selection…](local-stash-selection.md) — `local.stash_selection`
- [Apply Stash…](local-apply-stash.md) — `local.apply_stash`
- [Rename Stash…](local-rename-stash.md) — `local.rename_stash`
- [Drop Stash…](local-drop-stash.md) — `local.drop_stash`
- [Run Garbage Collector…](local-run-gc.md) *(stub)* — `local.run_gc`

### Branch

- [Git-Flow → Git-Flow…](branch-git-flow.md) — `branch.git_flow`
- [Git-Flow → Start Feature…](branch-git-flow-start_feature.md) — `branch.git_flow_start_feature`
- [Git-Flow → Integrate Develop…](branch-git-flow-integrate_develop.md) — `branch.git_flow_integrate_develop`
- [Git-Flow → Finish Feature…](branch-git-flow-finish_feature.md) — `branch.git_flow_finish_feature`
- [Git-Flow → Start Hotfix…](branch-git-flow-start_hotfix.md) — `branch.git_flow_start_hotfix`
- [Git-Flow → Finish Hotfix…](branch-git-flow-finish_hotfix.md) — `branch.git_flow_finish_hotfix`
- [Git-Flow → Start Release…](branch-git-flow-start_release.md) — `branch.git_flow_start_release`
- [Git-Flow → Finish Release…](branch-git-flow-finish_release.md) — `branch.git_flow_finish_release`
- [Git-Flow → Start Support Branch…](branch-git-flow-start_support.md) — `branch.git_flow_start_support`
- [Git-Flow → Configure…](branch-git-flow-configure.md) — `branch.git_flow_configure`
- [Check Out…](branch-check-out.md) — `branch.check_out`
- [Merge…](branch-merge.md) — `branch.merge`
- [Cherry-Pick…](branch-cherry-pick.md) — `branch.cherry_pick`
- [Revert…](branch-revert.md) — `branch.revert`
- [Rebase → Rebase HEAD To…](branch-rebase-head-to.md) — `branch.rebase_head_to`
- [Rebase → Rebase To HEAD…](menu-rebase-to-head.md) *(stub)* — `menu.rebase_to_head`
- [Bisect → Start…](menu-bisect-start.md) *(stub)* — `menu.bisect_start`
- [Bisect → Good](menu-bisect-good.md) *(stub)* — `menu.bisect_good`
- [Bisect → Bad](menu-bisect-bad.md) *(stub)* — `menu.bisect_bad`
- [Bisect → Reset](menu-bisect-reset.md) *(stub)* — `menu.bisect_reset`
- [Fast-Forward Merge](branch-fast-forward.md) — `branch.fast_forward`
- [Continue](branch-continue-sequence.md) — `branch.continue_sequence`
- [Abort](branch-abort-sequence.md) — `branch.abort_sequence`
- [Add Branch…](branch-create.md) — `branch.create`
- [Add Tag…](branch-add-tag.md) — `branch.add_tag`
- [Rename…](branch-rename.md) — `branch.rename`
- [Delete…](branch-delete.md) — `branch.delete`
- [Modify…](branch-modify-commit.md) *(stub)* — `branch.modify_commit`
- [Split…](branch-split-commit.md) *(stub)* — `branch.split_commit`
- [Squash…](branch-squash-commits.md) *(stub)* — `branch.squash_commits`
- [Edit Message…](branch-edit-commit-message.md) *(stub)* — `branch.edit_commit_message`
- [Edit Author…](branch-edit-commit-author.md) *(stub)* — `branch.edit_commit_author`
- [Rebase Interactive From…](branch-rebase-interactive-from.md) *(stub)* — `branch.rebase_interactive_from`
- [Set Tracked Branch…](branch-set-tracking.md) — `branch.set_tracking`
- [Stop Tracking…](branch-stop-tracking.md) — `branch.stop_tracking`

### Query

- [Open](query-open.md) — `query.open`
- [Show Changes](query-show-changes.md) — `query.show_changes`
- [Conflict Solver](query-conflict-solver.md) — `query.conflict_solver`
- [Log](query-log.md) — `query.log`
- [Blame](query-blame.md) *(stub)* — `query.blame`
- [Investigate](query-investigate.md) *(stub)* — `query.investigate`

### Tools

- [Open File](tools-open-file.md) — `tools.open_file`
- [Open in Explorer / Finder / File Manager](tools-open-in-file-manager.md) — `tools.open_in_file_manager`
- [Open in Terminal](tools-open-in-terminal.md) — `tools.open_in_terminal`
- [Reveal in Explorer / Finder / File Manager](tools-reveal.md) — `tools.reveal`
- [Edit](tools-edit.md) — `tools.edit`
- [Open in Git-Shell](tools-open-in-git-shell.md) — `tools.open_in_git_shell`
- [Set Executable Flag](tools-set-executable-flag.md) — `tools.set_executable_flag`
- [Unset Executable Flag](tools-unset-executable-flag.md) — `tools.unset_executable_flag`
- [Format Patch](tools-format-patch.md) — `tools.format_patch`
- [Apply Patch](tools-apply-patch.md) — `tools.apply_patch`
- [Verify Database](tools-verify-database.md) — `tools.verify_database`
- [Fast-Forward Merge](branch-fast-forward.md) — `tools.fast_forward_merge`
- [Git Version](tools-git-version.md) — `tools.git_version`
- [Git-LFS Version](tools-git-lfs-version.md) — `tools.git_lfs_version`
- [Git Config](tools-git-config.md) — `tools.git_config`

### Review

- [Create Pull Request…](review-create.md) — `review.create`
- [Sync](review-sync.md) — `review.sync`
- [Configure…](review-configure.md) — `review.configure`

### Window

- [New Window](repository-new-window.md) — `repository.new_window`
- [Maximize](window-maximize.md) — `window.maximize`
- [Minimize](window-minimize.md) — `window.minimize`
- [Full Screen](window-full-screen.md) — `window.full_screen`

### Help

- [About SannyGit](help-about.md) — `help.about`
