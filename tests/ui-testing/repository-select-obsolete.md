# Select Obsolete Repositories…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.select_obsolete`
- **Scenario file:** `repository-select-obsolete.md`
- **Product status:** implemented

## When the item is enabled

No blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Optionally add a temporary repository to the Repositories sidebar and then delete or move its directory on disk.

## Tester actions

1. Open the **Repository** menu and choose **Select Obsolete Repositories…**.
2. Review the list of missing/invalid repository entries and confirm or cancel removal.

## Expected result

- Repositories whose paths no longer exist on disk are detected and listed for cleanup.
- Valid repositories remain untouched.
