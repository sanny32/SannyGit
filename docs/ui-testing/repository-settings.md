# Settings…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.settings`
- **Scenario file:** `repository-settings.md`
- **Default shortcut:** Alt+Enter
- **Product status:** implemented

## When the item is enabled

Open repository; not busy.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Repository** menu and choose **Settings…**.
2. Change a setting (e.g. automatic fetch) and **Apply**.

## Expected result

- Values persist in repository settings across restarts.
