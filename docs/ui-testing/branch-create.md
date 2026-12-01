# Create…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.create`
- **Scenario file:** `branch-create.md`
- **Default shortcut:** F7
- **Product status:** implemented

## When the item is enabled

HEAD exists; ref creation is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Branch** menu and choose **Create…**.
2. Name the branch `test/ui-manual` from current HEAD.

## Expected result

- Branch appears in the tree; optional checkout.
