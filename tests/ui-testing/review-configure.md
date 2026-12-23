# Configure…

## Metadata

- **Menu:** Review
- **Action ID:** `review.configure`
- **Scenario file:** `review-configure.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and no dialog/operation is active.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Review → Configure…**.
2. Inspect the detected GitHub.com URL (or unsupported-remote notice) and test **Manage Remotes…**.
3. On a GitHub.com repository, optionally enter a personal access token, click **Save Token**, reopen **Configure…**, and test **Remove Token**.

## Expected result

- Detected GitHub URL is shown; tokens save to and remove from the OS credential store without writing plaintext to disk.

## Additional / negative checks

- With an empty token input, **Save Token** stays disabled.
- Without a GitHub.com remote, the dialog explains that Review needs a GitHub.com remote and offers **Manage Remotes…**.
