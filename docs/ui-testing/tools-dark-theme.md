# Dark Theme

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.dark_theme`
- **Scenario file:** `tools-dark-theme.md`
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Tools** menu and choose **Dark Theme**.

## Expected result

- UI switches to dark palette.
