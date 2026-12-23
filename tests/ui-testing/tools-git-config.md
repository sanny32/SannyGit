# Git Config

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.git_config`
- **Scenario file:** `tools-git-config.md`
- **Product status:** implemented

## When the item is enabled

Always enabled while reads are not blocked.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Tools → Git Config**.
2. Scroll through the effective configuration entries. Long lines stay on one line and scroll horizontally. Resize the dialog from the corner, test **Copy**, and close.
3. Reopen **Tools → Git Config** and verify the scroll position starts back at the top.

## Expected result

- Output dialog lists effective Git configuration entries from system, global, and repository files.
- The dialog can be resized. Configuration lines do not wrap.
