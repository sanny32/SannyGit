# Pull Requests…

## Metadata

- **Menu:** Review
- **Action ID:** `review.pull_requests`
- **Scenario file:** `review-pull-requests.md`
- **Product status:** implemented

## When the item is enabled

The active repository has a GitHub.com remote and no review blocker is active.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- For positive testing, open a repository with a `github.com` remote and configured GitHub token/sign-in in **Review → Configure…**.

## Tester actions

1. On a non-GitHub remote (`working`), open **Review** and inspect **Pull Requests…**.
2. On a GitHub.com remote, choose **Review → Pull Requests…**.

## Expected result

- Disabled with an explanatory tooltip on non-GitHub remotes.
- On a configured GitHub.com repository, opens the Pull Requests board listing open/closed PRs.
