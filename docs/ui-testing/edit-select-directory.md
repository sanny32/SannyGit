# Select Directory

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.select_directory`
- **Scenario file:** `edit-select-directory.md`
- **Product status:** implemented

## When the item is enabled

The active selected file in Changes is inside a subdirectory (not at the repository root).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Select a file inside a folder such as `docs/notes.md` or `src/app.rs`.

## Tester actions

1. Select a file inside a subdirectory in Changes.
2. Open the **Edit** menu and choose **Select Directory**.

## Expected result

- All visible changed files sharing that parent directory are selected together.

## Additional / negative checks

- Selecting a file directly at the repository root disables **Select Directory**.
