# Push

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.push`
- **Scenario file:** `remote-push.md`
- **Default shortcut:** Alt+PageUp (Cmd+PageUp on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with remote operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- At least one local commit exists ahead of the tracked remote branch.

## Tester actions

1. Open the **Remote** menu and choose **Push**.
2. Review branch and remote details (and explicit `--force-with-lease` option only if non-fast-forward) and confirm push.

## Expected result

- Commits appear on `origin` using `--no-force` by default; ahead/behind tracking counts update.
