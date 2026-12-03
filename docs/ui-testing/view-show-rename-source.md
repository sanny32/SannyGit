# Show Rename Source

## Metadata

- **Menu:** View
- **Action ID:** `view.show_rename_source`
- **Scenario file:** `view-show-rename-source.md`
- **Default shortcut:** Ctrl+7 (Cmd+7 on macOS)
- **Product status:** implemented

## When the item is enabled

Not busy and either a repository is selected or Changes is non-empty (checkable toggle).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Stage a file rename (e.g. via **Local → Move or Rename…**).

## Tester actions

1. Toggle **View → Show Rename Source** off and on while a renamed file is in Changes.

## Expected result

- The renamed row displays or hides its original source path according to the toggle state.
