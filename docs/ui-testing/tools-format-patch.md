# Format Patch

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.format_patch`
- **Scenario file:** `tools-format-patch.md`
- **Product status:** implemented

## When the item is enabled

Refresh is allowed and either a commit is selected in Journal/History or a tag is selected in Branches.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a commit in Journal (or tag `v1.0.0` in Branches).
2. Open **Tools → Format Patch** and pick an output `.patch` file path in the save dialog.

## Expected result

- A valid patch file is written to the selected path and status confirms export.

## Additional / negative checks

- With neither a commit nor a tag selected, **Format Patch** is disabled.
