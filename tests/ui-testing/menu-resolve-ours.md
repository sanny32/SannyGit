# Take Ours

## Metadata

- **Menu:** Local → Resolve
- **Action ID:** `menu.resolve_ours`
- **Scenario file:** `menu-resolve-ours.md`
- **Product status:** implemented

## When the item is enabled

A conflicted file is selected in Changes during an active conflict sequence.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Produce a conflict in `src/shared.rs` by merging `conflict/demo` into `main`.

## Tester actions

1. Select conflicted `src/shared.rs` in Changes.
2. Open **Local → Resolve → Take Ours** and confirm.

## Expected result

- The current branch's (`ours`) version is kept and staged; conflict status clears.
