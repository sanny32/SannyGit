# Submodules…

## Metadata

- **Menu:** Remote → Submodule
- **Action ID:** `repository.submodules`
- **Scenario file:** `repository-submodules.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and no background Git operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Remote → Submodule → Submodules…**.
2. Inspect the table columns (path, status, branch/state, commit, URL) and select a row such as `skins/optional` or `deps/child-lib`.
3. Test single-row actions (**Open**, **Add…**, **Initialize…**, **Synchronize…**) and the **More** menu (**Reset…**, **Deactivate…**, **Deinit…**, **Unregister…**).

## Expected result

- The table matches `git submodule status`.
- Single-row actions operate on the selected submodule and refresh the table.

## Additional / negative checks

- With no row selected, row-specific actions such as **Open** remain disabled with explanatory tooltips.
