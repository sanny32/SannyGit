# Close Repository

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.close_repository`
- **Scenario file:** `repository-close-repository.md`
- **Default shortcut:** Ctrl+W (Cmd+W on macOS)
- **Product status:** implemented

## When the item is enabled

Enabled with an open selected repository and no global busy state.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Optional: open a repo with a commit message draft.

## Tester actions

1. Open the **Repository** menu and choose **Close Repository**.
2. If prompted, confirm or cancel discarding the draft.

## Expected result

- The repository leaves the working area but stays in bookmarks.
- The commit draft is cleared only after confirmation.

## Additional / negative checks

- With no selected repository, the item is disabled.
