# Add Group…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.add_group`
- **Scenario file:** `repository-add-group.md`
- **Product status:** implemented

## When the item is enabled

Enabled while the app is not running a background Git operation (no busy indicator).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Repository** menu and choose **Add Group…**.
2. Enter a group name and confirm.
3. Optionally drag a repository into the new group.

## Expected result

- A collapsible group with that name appears in the repository list.
