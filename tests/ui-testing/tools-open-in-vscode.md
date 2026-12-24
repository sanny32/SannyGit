# Open in VS Code

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.open_in_vscode`
- **Scenario file:** `tools-open-in-vscode.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Visual Studio Code (`code`) is installed on `PATH` (or configured in Preferences → External Tools).

## Tester actions

1. Open the **Tools** menu and choose **Open in VS Code**.

## Expected result

- Launches VS Code opened at the current repository root (or shows an error if `code` is not available).
