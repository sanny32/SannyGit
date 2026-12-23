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
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Bare remote `~/SannyGit-playground/remote.git` or a network URL is available.

## Tester actions

1. Optionally copy a clone URL or local repo path to the clipboard.
2. Open the **Repository** menu and choose **Clone…**.
3. Verify clipboard prefill (if copied) and persisted parent directory; set URL `file:///…/SannyGit-playground/remote.git` and destination directory.
4. Complete the wizard (branch, shallow/recursive options if needed) and click **Clone**.

## Expected result

- Streaming clone progress appears while cloning.
- After cloning, the repository opens in the client and the parent directory is remembered for future clones.
- Branches and `origin` match the remote.

## Additional / negative checks

- Canceling any step or an in-progress clone leaves no stray partial clone without explicit cleanup.
