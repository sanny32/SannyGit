# Reset Advanced…

## Metadata

- **Menu:** Local
- **Action ID:** `local.reset_advanced`
- **Scenario file:** `local-reset-advanced.md`
- **Default shortcut:** Ctrl+Shift+R (Cmd+Shift+R on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with current refs and a valid reset target (selected commit, selected ref, or HEAD).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a target commit or ref.
2. Open **Local → Reset Advanced…** (or press **Ctrl+Shift+R** / **Cmd+Shift+R**).
3. Inspect advanced reset options (such as keep/merge/hard/soft) and confirm or cancel.

## Expected result

- Reset dialog opens in advanced mode and applies the chosen reset mode when confirmed.
