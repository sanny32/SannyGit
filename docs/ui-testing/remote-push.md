# Push…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.push`
- **Scenario file:** `remote-push.md`
- **Default shortcut:** Ctrl+PageUp
- **Product status:** implemented

## When the item is enabled

Commits to push exist; upstream is configured.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Remote** menu and choose **Push…**.
2. Confirm push (branch and remote).

## Expected result

- Commits appear on `origin`; ahead/behind status updates.
