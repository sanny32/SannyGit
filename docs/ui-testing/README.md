# SannyGit manual UI test plan

Coverage: **every menu catalog entry** from [`src/menu.rs`](../../src/menu.rs), including submenus and **Edit** actions. File names follow stable localization keys.

## Environment setup

1. Install or build the target SannyGit build.
2. Create the playground: [`tests/manual-playground/setup.sh`](../../tests/manual-playground/setup.sh) → open `~/SannyGit-playground/working`.
3. Record OS, app version, UI language, theme (Classic/Modern), and window size (minimum 1100×700).
4. **macOS:** menus in the system menu bar; **Windows/Linux:** in-window menu bar.

## How to log results

Each file lists preconditions, steps, and expected results. In your report, cite the scenario file and outcome (PASS / FAIL + screenshot).

## Scope limits

- Panel context menus (changes, branches, history), toolbar, and branch shortcut actions are covered at a high level in [`docs/RELEASE_CHECKLIST.md`](../RELEASE_CHECKLIST.md); extend this folder using the same template when adding cases.
- **Blame…** and **Review…** are marked as not implemented.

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
- [Edit Repository Config…](menu-repository-config.md) — `menu.repository_config`
- [Edit User Config…](menu-user-config.md) — `menu.user_config`
- [Close](repository-close.md) — `repository.close`
- [Exit](repository-exit.md) — `repository.exit`

### Edit

- [Undo](edit-undo.md) — `edit.undo`
- [Redo](edit-redo.md) — `edit.redo`
- [Cut](edit-cut.md) — `edit.cut`
- [Copy](edit-copy.md) — `edit.copy`
- [Paste](edit-paste.md) — `edit.paste`
- [Select All](edit-select_all.md) — `edit.select_all`

### View

- [Refresh](view-refresh.md) — `view.refresh`

### Remote

- [Fetch…](remote-fetch.md) — `remote.fetch`
- [Pull…](remote-pull.md) — `remote.pull`
- [Push…](remote-push.md) — `remote.push`
- [Push Selected Tag…](remote-push-tag.md) — `remote.push_tag`
- [Manage Remotes…](remote-manage.md) — `remote.manage`
- [Initialize…](menu-submodule-initialize.md) — `menu.submodule_initialize`
- [Synchronize…](menu-submodule-synchronize.md) — `menu.submodule_synchronize`
- [Reset…](menu-submodule-reset.md) — `menu.submodule_reset`
- [Add…](menu-submodule-add.md) — `menu.submodule_add`
- [Deactivate…](menu-submodule-deactivate.md) — `menu.submodule_deactivate`
- [Deinit…](menu-submodule-deinit.md) — `menu.submodule_deinit`
- [Unregister…](menu-submodule-unregister.md) — `menu.submodule_unregister`
- [Submodules…](repository-submodules.md) — `repository.submodules`

### Local

- [Stage](local-stage.md) — `local.stage`
- [Unstage](local-unstage.md) — `local.unstage`
- [Commit](local-commit.md) — `local.commit`
- [Install…](menu-lfs-install.md) — `menu.lfs_install`
- [Track…](menu-lfs-track.md) — `menu.lfs_track`
- [Lock](menu-lfs-lock.md) — `menu.lfs_lock`
- [Unlock](menu-lfs-unlock.md) — `menu.lfs_unlock`
- [Prune…](menu-lfs-prune.md) — `menu.lfs_prune`
- [Discard…](local-discard.md) — `local.discard`
- [Stashes…](local-stashes.md) — `local.stashes`

### Branch

- [Git-Flow…](branch-git-flow.md) — `branch.git_flow`
- [Start Feature…](branch-git-flow-start_feature.md) — `branch.git_flow_start_feature`
- [Integrate Develop…](branch-git-flow-integrate_develop.md) — `branch.git_flow_integrate_develop`
- [Finish Feature…](branch-git-flow-finish_feature.md) — `branch.git_flow_finish_feature`
- [Start Hotfix…](branch-git-flow-start_hotfix.md) — `branch.git_flow_start_hotfix`
- [Finish Hotfix…](branch-git-flow-finish_hotfix.md) — `branch.git_flow_finish_hotfix`
- [Start Release…](branch-git-flow-start_release.md) — `branch.git_flow_start_release`
- [Finish Release…](branch-git-flow-finish_release.md) — `branch.git_flow_finish_release`
- [Start Support Branch…](branch-git-flow-start_support.md) — `branch.git_flow_start_support`
- [Configure…](branch-git-flow-configure.md) — `branch.git_flow_configure`
- [Create…](branch-create.md) — `branch.create`
- [Switch](branch-switch.md) — `branch.switch`
- [Rename…](branch-rename.md) — `branch.rename`
- [Delete…](branch-delete.md) — `branch.delete`
- [Merge…](branch-merge-picker.md) — `branch.merge_picker`
- [Rebase…](branch-rebase-picker.md) — `branch.rebase_picker`

### Query

- [Reload History](query-reload-history.md) — `query.reload_history`
- [Blame… (not implemented)](menu-blame.md) *(stub)* — `menu.blame`

### Tools

- [Preferences…](tools-preferences.md) — `tools.preferences`
- [Light Theme](tools-light-theme.md) — `tools.light_theme`
- [Dark Theme](tools-dark-theme.md) — `tools.dark_theme`

### Review

- [Review… (not implemented)](menu-review.md) *(stub)* — `menu.review`

### Window

- [Maximize](window-maximize.md) — `window.maximize`
- [Minimize](window-minimize.md) — `window.minimize`
- [Full Screen](window-full-screen.md) — `window.full_screen`

### Help

- [About SannyGit](help-about.md) — `help.about`
