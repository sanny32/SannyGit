# Preferences…

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.preferences`
- **Scenario file:** `edit-preferences.md`
- **Default shortcut:** Ctrl+, (Cmd+, on macOS)
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Edit → Preferences…** (or press **Ctrl+,** / **Cmd+,**).
2. Inspect navigation sections: **User Interface** (Appearance, Date & Time, Logging), **Keyboard Shortcuts**, **Git** (Remote, External Tools), and **AI** (Context, Commit messages, Token usage).
3. Change a setting (such as theme, interface style, language EN/RU, or a shortcut override) and click **OK**.

## Expected result

- Preferences apply immediately where supported (theme, language, shortcuts) and persist across restarts.

## Additional / negative checks

- Clicking **Cancel** discards unsaved draft edits.
