# Recreate Conflict

## Metadata

- **Menu:** Local → Resolve
- **Action ID:** `menu.resolve_recreate`
- **Scenario file:** `menu-resolve-recreate.md`
- **Product status:** implemented

## When the item is enabled

A conflicted file is selected in Changes whose conflict markers can be recreated from Git stages.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Have a conflicted file in `src/shared.rs` whose working-tree markers were edited.

## Tester actions

1. Select conflicted `src/shared.rs` in Changes.
2. Open **Local → Resolve → Recreate Conflict** and confirm.

## Expected result

- Git checkout recreates fresh conflict markers in the working copy.
