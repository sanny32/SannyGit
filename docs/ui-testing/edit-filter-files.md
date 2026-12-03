# Filter Files

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.filter_files`
- **Scenario file:** `edit-filter-files.md`
- **Default shortcut:** Ctrl+F (Cmd+F on macOS)
- **Product status:** implemented

## When the item is enabled

An open repository is selected or the Changes list has entries.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Edit** menu and choose **Filter Files** (or press **Ctrl+F** / **Cmd+F**).
2. Type `notes` into the file filter field.
3. Press **Esc** or click the clear button to clear and close the filter.

## Expected result

- The Changes filter bar opens and receives keyboard focus (selecting existing text if non-empty).
- Only matching paths (such as `docs/notes.md`) remain visible until cleared.
