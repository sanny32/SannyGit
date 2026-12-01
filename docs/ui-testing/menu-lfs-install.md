# Install…

## Metadata

- **Menu:** Local → LFS
- **Action ID:** `menu.lfs_install`
- **Scenario file:** `menu-lfs-install.md`
- **Product status:** implemented

## When the item is enabled

Depends on `git-lfs` on PATH and repo state (see disabled tooltips).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- `git-lfs` installed; playground has `assets/lfs/demo-model.bin`.

## Tester actions

1. Open the **Local** menu and choose **LFS**.
2. Choose **Install…**.
3. Follow the dialog (track pattern, locks, prune).

## Expected result

- LFS operation completes; `.gitattributes` / locks update as expected.

## Additional / negative checks

- Without git-lfs, the item shows an unavailable hint.
