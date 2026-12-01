# Edit Repository Config…

## Metadata

- **Menu:** Repository → Edit Git Config
- **Action ID:** `menu.repository_config`
- **Scenario file:** `menu-repository-config.md`
- **Product status:** implemented

## When the item is enabled

Open repository.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Repository → **Edit Git Config** → **Repository…**.
2. Wait for `.git/config` to open in the external editor or viewer.

## Expected result

- Local repo config opens without changing global config.
