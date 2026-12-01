# Preferences…

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.preferences`
- **Scenario file:** `tools-preferences.md`
- **Default shortcut:** Ctrl+,
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Tools** menu and choose **Preferences…**.
2. Change theme, language, or shortcuts; apply.

## Expected result

- Settings persist and apply without restart where supported.
