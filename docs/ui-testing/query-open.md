# Open

## Metadata

- **Menu:** Query
- **Action ID:** `query.open`
- **Scenario file:** `query-open.md`
- **Product status:** implemented

## When the item is enabled

A non-deleted file is selected in Changes for an open repository.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has `docs/notes.md` in Changes.

## Tester actions

1. Select `docs/notes.md` in Changes.
2. Open **Query → Open**.

## Expected result

- The selected file opens in the operating system's default application.

## Additional / negative checks

- Selecting a deleted file or clearing selection disables **Open**.
