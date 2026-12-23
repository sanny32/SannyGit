# Open in Explorer / Finder / File Manager

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.open_in_windows / tools.open_in_macos / tools.open_in_linux`
- **Scenario file:** `tools-open-in-file-manager.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and refresh is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a file inside a subfolder (e.g. `docs/notes.md`) or leave no file selected.
2. Open **Tools → Open in Explorer** (Windows), **Open in Finder** (macOS), or **Open in File Manager** (Linux).

## Expected result

- The system file manager opens at the selected file's parent folder, or at the repository root if no file folder applies.
