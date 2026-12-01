# Switch

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.switch`
- **Scenario file:** `branch-switch.md`
- **Product status:** implemented

## When the item is enabled

No checkout blocker (clean tree or allowed switch).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Branch** menu and choose **Switch**.
2. Pick `develop` and confirm.

## Expected result

- Current branch changes; changes list refreshes.
