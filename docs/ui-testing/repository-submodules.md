# Submodules…

## Metadata

- **Menu:** Remote → Submodule
- **Action ID:** `repository.submodules`
- **Scenario file:** `repository-submodules.md`
- **Product status:** implemented

## When the item is enabled

Open repository with `.gitmodules`.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Remote → Submodule → **Submodules…**.
2. Review status; run init/update for `skins/optional` or nested paths.

## Expected result

- The submodule table matches `git submodule status`.
