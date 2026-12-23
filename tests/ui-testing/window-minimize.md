# Minimize

## Metadata

- **Menu:** Window
- **Action ID:** `window.minimize`
- **Scenario file:** `window-minimize.md`
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Window** menu and choose **Minimize**.

## Expected result

- Window minimizes to dock/task bar.
