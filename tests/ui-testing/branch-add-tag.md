# Add Tag…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.add_tag`
- **Scenario file:** `branch-add-tag.md`
- **Default shortcut:** Shift+F7
- **Product status:** implemented

## When the item is enabled

Open repository with current refs loaded and an existing HEAD commit.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Branch → Add Tag…** (or press **Shift+F7**).
2. Enter a tag name (leave message empty for a lightweight tag, or enter a message for an annotated tag) and click **Add Tag** (or **Add Tag & Push**).

## Expected result

- The new tag appears under Tags in the Branches panel and matches `git tag -l`.

## Additional / negative checks

- Duplicate or invalid tag names are rejected before running Git.
