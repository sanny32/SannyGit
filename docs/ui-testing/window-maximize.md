# Maximize

## Metadata

- **Menu:** Window
- **Action ID:** `window.maximize`
- **Scenario file:** `window-maximize.md`
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Window** menu and choose **Maximize**.

## Expected result

- Window maximizes (not the same as full screen).
