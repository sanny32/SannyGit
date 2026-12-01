# About SannyGit

## Metadata

- **Menu:** Help
- **Action ID:** `help.about`
- **Scenario file:** `help-about.md`
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Help** menu and choose **About SannyGit**.

## Expected result

- Version and description show; dialog closes with **OK**.
