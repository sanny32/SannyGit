# Synchronize…

## Metadata

- **Menu:** Remote → Submodule
- **Action ID:** `menu.submodule_synchronize`
- **Scenario file:** `menu-submodule-synchronize.md`
- **Product status:** implemented

## When the item is enabled

Requires an open repo with submodules; reset/deinit need a selected submodule.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Playground: init `deps/child-lib` and nested submodules.

## Tester actions

1. Open the **Remote** menu and choose **Submodule**.
2. Choose **Synchronize…**.
3. Fill the form and confirm (or cancel).

## Expected result

- Submodule Git operation completes; **Submodules** dialog status updates.

## Additional / negative checks

- Cancel does not change `.gitmodules` or the gitlink.
