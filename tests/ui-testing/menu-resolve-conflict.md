# Conflict Solver…

## Metadata

- **Menu:** Local → Resolve
- **Action ID:** `menu.resolve_conflict`
- **Scenario file:** `menu-resolve-conflict.md`
- **Default shortcut:** Ctrl+Shift+V (Cmd+Shift+V on macOS)
- **Product status:** implemented

## When the item is enabled

A conflicted file is selected in Changes during a merge, cherry-pick, revert, or rebase.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Merge `conflict/demo` into `main` in the playground so `src/shared.rs` is conflicted.

## Tester actions

1. Select conflicted `src/shared.rs` in Changes.
2. Open **Local → Resolve → Conflict Solver…** (or press **Ctrl+Shift+V** / **Cmd+Shift+V**).
3. Test layout switches (**Left + Merge**, **All**, **Merge + Right**, **Merge Below**), **Base Changes**, Take Left/Right/Both, optional **AI Solver** (if AI is configured), and click **Save**.

## Expected result

- Conflict markers are resolved, the file is saved and staged, and `src/shared.rs` clears its conflicted status.

## Additional / negative checks

- With no conflicted file selected, the item is disabled.
