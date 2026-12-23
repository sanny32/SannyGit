# Ignore…

## Metadata

- **Menu:** Local
- **Action ID:** `local.ignore`
- **Scenario file:** `local-ignore.md`
- **Default shortcut:** Ctrl+I (Cmd+I on macOS)
- **Product status:** implemented

## When the item is enabled

Repository view is current, not busy, and all selected files in Changes are untracked.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has untracked `scratch/local.txt`.

## Tester actions

1. Select `scratch/local.txt` in Changes.
2. Open **Local → Ignore…** (or press **Ctrl+I** / **Cmd+I**).
3. Choose target `.gitignore` (repository root or file's folder) and exact path or glob pattern, then confirm.

## Expected result

- The entry is appended to `.gitignore` and `scratch/local.txt` disappears from untracked Changes.

## Additional / negative checks

- Selecting a tracked file disables **Ignore…**.
