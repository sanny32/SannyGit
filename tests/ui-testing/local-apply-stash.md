# Apply Stash…

## Metadata

- **Menu:** Local
- **Action ID:** `local.apply_stash`
- **Scenario file:** `local-apply-stash.md`
- **Default shortcut:** Ctrl+Shift+S (Cmd+Shift+S on macOS)
- **Product status:** implemented

## When the item is enabled

Stash operations are allowed and at least one stash exists (or stashes are not yet loaded).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground starts with one stash (`wip: experimental logging`).

## Tester actions

1. Optionally select a stash under **Stashes** in the Branches panel.
2. Open **Local → Apply Stash…** (or press **Ctrl+Shift+S** / **Cmd+Shift+S**).
3. Preview the stash diff and choose **Apply** (keeps stash) or **Pop** (applies and removes).

## Expected result

- Stashed changes are applied to the working tree; stash list updates if popped.

## Additional / negative checks

- When the repository has no stashes, **Apply Stash…** is disabled.
