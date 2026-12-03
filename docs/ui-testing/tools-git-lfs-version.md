# Git-LFS Version

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.git_lfs_version`
- **Scenario file:** `tools-git-lfs-version.md`
- **Product status:** implemented

## When the item is enabled

Always enabled while reads are not blocked.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Tools → Git-LFS Version**.
2. Test **Copy** and close the dialog.

## Expected result

- Output dialog shows the installed `git-lfs` version (or a clear error if Git LFS is not installed).
