# Merge…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.merge_picker`
- **Scenario file:** `branch-merge-picker.md`
- **Product status:** implemented

## When the item is enabled

Merge is allowed (no blocking operation).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Branch** menu and choose **Merge…**.
2. Pick commit/branch and merge strategy; run.

## Expected result

- Merge commit or fast-forward; conflicts open the resolver.
