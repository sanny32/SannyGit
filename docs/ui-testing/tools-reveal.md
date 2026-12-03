# Reveal in Explorer / Finder / File Manager

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.reveal_windows / tools.reveal_macos / tools.reveal_linux`
- **Scenario file:** `tools-reveal.md`
- **Product status:** implemented

## When the item is enabled

A file is selected in Changes for an open repository and refresh is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select `docs/notes.md` in Changes.
2. Open **Tools → Reveal in Explorer** (Windows), **Reveal in Finder** (macOS), or **Reveal in File Manager** (Linux).

## Expected result

- The system file manager opens with `docs/notes.md` highlighted/selected.

## Additional / negative checks

- With no file selected in Changes, **Reveal** is disabled.
