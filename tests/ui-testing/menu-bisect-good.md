# Good

## Metadata

- **Menu:** Branch → Bisect
- **Action ID:** `menu.bisect_good`
- **Scenario file:** `menu-bisect-good.md`
- **Product status:** implemented

## When the item is enabled

A `git bisect` session is currently in progress.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Start a bisect session via **Branch → Bisect → Start…**.

## Tester actions

1. Open **Branch → Bisect → Good**.

## Expected result

- Marks the current commit as good and advances bisect to the next candidate commit (or reports the first bad commit).

## Additional / negative checks

- Disabled when no bisect session is active.
