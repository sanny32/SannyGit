# Integrate Develop…

## Metadata

- **Menu:** Branch → Git-Flow
- **Action ID:** `branch.git_flow_integrate_develop`
- **Scenario file:** `branch-git-flow-integrate_develop.md`
- **Product status:** implemented

## When the item is enabled

Git-Flow branching rules apply (init, active feature/hotfix/release).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Run **Configure…** for the repo if Git-Flow is not initialized.

## Tester actions

1. Branch → Git-Flow → **Integrate Develop…**.
2. Fill parameters and confirm.

## Expected result

- Branch is created/finished per Git-Flow; branch UI updates.
