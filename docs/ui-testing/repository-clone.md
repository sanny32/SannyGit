# Clone…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.clone`
- **Scenario file:** `repository-clone.md`
- **Default shortcut:** Ctrl+Shift+O (Cmd+Shift+O on macOS)
- **Product status:** implemented

## When the item is enabled

Enabled while the app is not running a background Git operation (no busy indicator).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Bare remote `~/SannyGit-playground/remote.git` or a network URL is available.

## Tester actions

1. Open the **Repository** menu and choose **Clone…**.
2. Set URL `file:///…/SannyGit-playground/remote.git` and destination directory.
3. Complete the wizard (branch, shallow if needed) and click **Clone**.

## Expected result

- After cloning, the repository opens in the client.
- Branches and `origin` match the remote.

## Additional / negative checks

- Canceling any step leaves no stray partial clone without explicit cleanup.
