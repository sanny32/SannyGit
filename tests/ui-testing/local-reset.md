# Reset…

## Metadata

- **Menu:** Local
- **Action ID:** `local.reset`
- **Scenario file:** `local-reset.md`
- **Default shortcut:** Ctrl+R (Cmd+R on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with current refs and a valid reset target (selected commit in Journal/History, selected branch/tag, or HEAD).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Optionally select a commit in Journal or a ref in Branches.
2. Open **Local → Reset…** (or press **Ctrl+R** / **Cmd+R**).
3. Choose reset mode (Soft / Mixed / Hard) and confirm (or Cancel to keep state).

## Expected result

- HEAD/index/working tree update according to the chosen reset mode.

## Additional / negative checks

- Cancel leaves HEAD and working tree untouched.
