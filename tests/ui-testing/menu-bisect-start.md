# Start…

## Metadata

- **Menu:** Branch → Bisect
- **Action ID:** `menu.bisect_start`
- **Scenario file:** `menu-bisect-start.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected, no bisect is currently active, and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Branch → Bisect → Start…**.
2. Choose a Bad commit (e.g. `HEAD`) and a Good commit (an earlier commit in `main`), then confirm.

## Expected result

- Git enters bisect mode, checks out the midpoint commit, and enables **Good**, **Bad**, and **Reset** in **Branch → Bisect**.
