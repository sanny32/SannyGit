# Light Theme

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.light_theme`
- **Scenario file:** `tools-light-theme.md`
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Tools** menu and choose **Light Theme**.

## Expected result

- UI switches to light palette; system theme follow is turned off.
