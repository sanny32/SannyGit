# Commit…

## Metadata

- **Menu:** Local
- **Action ID:** `local.commit`
- **Scenario file:** `local-commit.md`
- **Default shortcut:** Ctrl+K (Cmd+K on macOS)
- **Product status:** implemented

## When the item is enabled

There are committable changes, a non-empty commit message, and no active commit blocker (such as unresolved conflicts).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has staged `src/app.rs` and unstaged `docs/notes.md`.

## Tester actions

1. Enter a commit message in the Commit panel (optionally toggle **Staged only** or **Amend**).
2. Open the **Local** menu and choose **Commit…** (or press **Ctrl+K** / **Cmd+K**).

## Expected result

- A new commit appears at HEAD in Journal/History.
- Default Commit includes all changes; **Staged only** preserves unstaged changes.
- The **N staged** count follows the index after an external `git add` or `git restore --staged`, including when the window regains focus, without pressing Refresh. The staged paths stay in the Changes list.

## Additional / negative checks

- With an empty message or unresolved conflicts, **Commit…** is disabled.
- Push HEAD to a test remote. With **Preferences → Remote → Allow modifying pushed commits** off, turning on **Amend** shows a warning. If HEAD is pushed after Amend is enabled, submitting it shows the same warning and preserves the draft and index.
- Enable **Allow modifying pushed commits** and repeat. Amend can now update the local commit.
