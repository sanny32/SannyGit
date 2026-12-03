# Settings…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.settings`
- **Scenario file:** `repository-settings.md`
- **Default shortcut:** Alt+Enter (Option+Return on macOS)
- **Product status:** implemented

## When the item is enabled

An open repository is selected and no background Git operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Repository** menu and choose **Settings…**.
2. Review Git repository settings (such as identity or automatic fetch) and repository-scoped AI overrides (**AI**, **Context**, **Commit messages**, **Token usage**).
3. Change a setting and save (**OK**).

## Expected result

- Values persist in repository settings across restarts; Reset discards repository AI overrides back to application defaults.
