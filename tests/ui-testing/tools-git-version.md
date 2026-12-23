# Git Version

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.git_version`
- **Scenario file:** `tools-git-version.md`
- **Product status:** implemented

## When the item is enabled

Always enabled while reads are not blocked (works even without an open repository).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Tools → Git Version**.
2. Test **Copy** and dismiss with **OK** or **Esc**.

## Expected result

- Output dialog shows the installed Git version reported by the configured Git executable.
