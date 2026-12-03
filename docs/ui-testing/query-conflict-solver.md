# Conflict Solver

## Metadata

- **Menu:** Query
- **Action ID:** `query.conflict_solver`
- **Scenario file:** `query-conflict-solver.md`
- **Product status:** implemented

## When the item is enabled

A conflicted file is selected in Changes.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Merge `conflict/demo` into `main` so `src/shared.rs` is conflicted.

## Tester actions

1. Select conflicted `src/shared.rs` in Changes.
2. Open **Query → Conflict Solver**.

## Expected result

- Conflict Solver opens for `src/shared.rs` with 3-way panes, layouts, and resolution controls.

## Additional / negative checks

- With no conflicted file selected, **Conflict Solver** is disabled.
