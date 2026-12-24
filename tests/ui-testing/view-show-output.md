# Show Output Panel

## Metadata

- **Menu:** View
- **Action ID:** `view.show_output`
- **Scenario file:** `view-show-output.md`
- **Product status:** implemented

## When the item is enabled

Always enabled.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **View** menu and toggle **Show Output Panel**.
2. Run a Git command (e.g. **View → Refresh** or **Remote → Fetch**) and observe the Output panel.
3. Toggle **Show Output Panel** off again.

## Expected result

- The Output panel appears at the bottom of the workspace and displays Git command logs.
- Toggling it off hides the Output panel without clearing the log.
