# Settings…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.settings`
- **Scenario file:** `repository-settings.md`
- **Default shortcut:** Alt+Enter (Option+Return on macOS)
- **Product status:** implemented

## When the item is enabled

An open repository is selected and no background Git operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Repository** menu and choose **Settings…**.
2. Review each tab:
   - **User & Encoding:** name, email, and text file encoding (including system default). An empty name or email inherits the Git setting.
   - **Pull:** prune obsolete remote-tracked branches, always fetch submodule commits, update registered submodules, and initialize new submodules.
   - **Push:** submodule handling (ignore, abort, or push first).
   - **Signing:** GPG program, signing key, and sign all commits.
3. Change a setting and save (**OK**). Choose **Cancel** on a second edit and reopen the dialog.

## Expected result

- **OK** writes the edited values to the repository's local Git config and closes the dialog. Reopening shows the saved values. **Cancel** leaves the config unchanged.
- Empty name, email, GPG program, and signing key remove that local key. System default removes the text-encoding override.
- A save that does not change a value leaves special Git values such as `pull.rebase=merges` and `fetch.recurseSubmodules=on-demand` as they were.
