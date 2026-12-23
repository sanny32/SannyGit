# Add or Create…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.add_or_create`
- **Scenario file:** `repository-add-or-create.md`
- **Default shortcut:** Ctrl+O (Cmd+O on macOS)
- **Product status:** implemented

## When the item is enabled

Always enabled (except UI read-only after a fatal error).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- The repository may be closed or already open.

## Tester actions

1. Open the **Repository** menu and choose **Add or Create…**.
2. In the dialog, pick `~/SannyGit-playground/working` or create a new empty folder.
3. Confirm **Open** / **Create**.

## Expected result

- The repository appears in the list and becomes active.
- Branches, index, and history load after refresh.

## Additional / negative checks

- Canceling the dialog does not add a repository.
