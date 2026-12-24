# Reset

## Metadata

- **Menu:** Branch → Bisect
- **Action ID:** `menu.bisect_reset`
- **Scenario file:** `menu-bisect-reset.md`
- **Product status:** implemented

## When the item is enabled

A `git bisect` session is currently in progress.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Start a bisect session via **Branch → Bisect → Start…**.

## Tester actions

1. Open **Branch → Bisect → Reset**.

## Expected result

- Ends the bisect session (`git bisect reset`) and restores the original branch/HEAD.

## Additional / negative checks

- Disabled when no bisect session is active.
