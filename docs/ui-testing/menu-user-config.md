# Edit User Config…

## Metadata

- **Menu:** Repository → Edit Git Config
- **Action ID:** `menu.user_config`
- **Scenario file:** `menu-user-config.md`
- **Product status:** implemented

## When the item is enabled

Always (unless repository list background jobs block UI).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Repository → **Edit Git Config** → **User…**.

## Expected result

- Global `~/.gitconfig` (or platform equivalent) opens.
