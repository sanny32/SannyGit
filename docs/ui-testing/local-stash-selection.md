# Stash Selection…

## Metadata

- **Menu:** Local
- **Action ID:** `local.stash_selection`
- **Scenario file:** `local-stash-selection.md`
- **Product status:** implemented

## When the item is enabled

One or more stashable files are selected in Changes and stash mutations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Select only `docs/notes.md` in Changes (leaving `src/app.rs` unselected).

## Tester actions

1. Select one or more changed files in Changes.
2. Open **Local → Stash Selection…**.
3. Enter a message and save the partial stash.

## Expected result

- Only the selected file(s) are stashed; unselected changes remain in the working tree.

## Additional / negative checks

- With no eligible files selected, **Stash Selection…** is disabled.
