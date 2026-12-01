# Push Selected Tag…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.push_tag`
- **Scenario file:** `remote-push-tag.md`
- **Product status:** implemented

## When the item is enabled

A tag is selected; pushing the tag is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Local tag `v1.0.0` exists.

## Tester actions

1. Select a tag in branches/history UI.
2. Open the **Remote** menu and choose **Push Selected Tag…**.

## Expected result

- The tag is pushed to the remote.

## Additional / negative checks

- Without a selected tag, the item is disabled.
