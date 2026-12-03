# Create Pull Request…

## Metadata

- **Menu:** Review
- **Action ID:** `review.create`
- **Scenario file:** `review-create.md`
- **Default shortcut:** None on Windows/Linux (Ctrl+Option+U on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository has a GitHub.com remote, a branch with commits is checked out (not detached HEAD), and no dialog/operation is active.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Open a test repository with a GitHub.com remote (or temporarily add a GitHub.com remote URL in the playground).

## Tester actions

1. Check out a local branch with commits.
2. Open **Review → Create Pull Request…**.

## Expected result

- The default browser opens to GitHub's branch comparison / pull-request creation URL for the current branch.

## Additional / negative checks

- On a repository without a GitHub.com remote (such as the default playground `file://` remote), the item is disabled with tooltip “Review needs a GitHub.com remote.”.
