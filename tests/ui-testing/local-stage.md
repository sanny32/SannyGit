# Stage

## Metadata

- **Menu:** Local
- **Action ID:** `local.stage`
- **Scenario file:** `local-stage.md`
- **Default shortcut:** Ctrl+T (Cmd+T on macOS)
- **Product status:** implemented

## When the item is enabled

One or more stageable unstaged or untracked files are selected in Changes.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has unstaged `docs/notes.md` and untracked `scratch/local.txt`.

## Tester actions

1. Select an unstaged file in the Changes list.
2. Open the **Local** menu and choose **Stage** (or press **Ctrl+T** / **Cmd+T**).

## Expected result

- The selected file becomes staged and the staged indicator/count updates.

## Additional / negative checks

- With no selection or only already-staged files selected, **Stage** is disabled.
