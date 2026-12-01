# Undo

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.undo`
- **Scenario file:** `edit-undo.md`
- **Default shortcut:** Ctrl+Z / Cmd+Z
- **Product status:** implemented

## When the item is enabled

Enabled when a text field has focus; **Cut**/**Copy** require a non-empty selection.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- A dialog with a text field is open (commit message, search, clone).

## Tester actions

1. Focus the text field and select text (for Cut/Copy).
2. Open the **Edit** menu and choose **Undo**.

## Expected result

- Standard **Undo** runs in the field without losing focus.

## Additional / negative checks

- Without focus, items are disabled or have no effect.

## Notes

- On macOS, the same items live in the system **Edit** menu.
