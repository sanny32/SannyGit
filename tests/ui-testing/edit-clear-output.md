# Clear Output

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.clear_output`
- **Scenario file:** `edit-clear-output.md`
- **Product status:** implemented

## When the item is enabled

The Git command output log is non-empty.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Enable **View → Show Output Panel** and run any Git action (such as **View → Refresh**) so log entries exist.

## Tester actions

1. Open the **Edit** menu and choose **Clear Output**.

## Expected result

- All entries in the Output panel are cleared.
- **Edit → Clear Output** becomes disabled until new output is recorded.
