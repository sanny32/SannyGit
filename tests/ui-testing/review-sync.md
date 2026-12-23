# Sync

## Metadata

- **Menu:** Review
- **Action ID:** `review.sync`
- **Scenario file:** `review-sync.md`
- **Default shortcut:** Shift+F5
- **Product status:** implemented

## When the item is enabled

Open repository has a GitHub.com remote, a branch with commits is checked out, and no dialog/operation is active.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Open a test repository with a GitHub.com remote (configure a token in **Review → Configure…** for private repos).

## Tester actions

1. Open **Review → Sync** (or press **Shift+F5**).

## Expected result

- SannyGit queries GitHub read-only and displays open PR presence and latest GitHub Actions run status in the status bar.

## Additional / negative checks

- Without a GitHub.com remote or on detached HEAD, the item is disabled with an explanatory tooltip.
- Invalid tokens report an auth error pointing to **Review → Configure…**.
