# Search for Repositories…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.search`
- **Scenario file:** `repository-search.md`
- **Product status:** implemented

## When the item is enabled

Enabled while the app is not running a background Git operation (no busy indicator).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Several bookmarked or recent repositories exist in the list.

## Tester actions

1. Open the **Repository** menu and choose **Search for Repositories…**.
2. Type part of a path or name.
3. Select a row and open it.

## Expected result

- The filtered list matches the query; the chosen repository becomes active.
