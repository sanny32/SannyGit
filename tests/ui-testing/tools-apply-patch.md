# Apply Patch

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.apply_patch`
- **Scenario file:** `tools-apply-patch.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and working-tree mutations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Have a `.patch` or `.diff` file ready (for example created via **Tools → Format Patch**).

## Tester actions

1. Open **Tools → Apply Patch**.
2. Choose the `.patch` / `.diff` file in the file picker.

## Expected result

- The patch applies to the working tree, Changes refreshes, and status reports “Patch applied”.

## Additional / negative checks

- Canceling the file picker makes no changes; an incompatible patch reports a clear error.
