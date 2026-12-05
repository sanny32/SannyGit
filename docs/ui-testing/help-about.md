# About SannyGit

## Metadata

- **Menu:** Help
- **Action ID:** `help.about`
- **Scenario file:** `help-about.md`
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Help** menu and choose **About SannyGit**.

## Expected result

- The title bar and close control are visible. The dialog cannot be resized.
- Branding, version, description, links, copyright, and the entire **OK** button are visible.
- Close with **OK**, reopen, and close with the title-bar close control.

On Ubuntu 26, run this scenario in a Wayland session at 100% and fractional
display scaling. GNOME Wayland uses the winit client-side frame. To compare
with the window-manager frame, repeat via XWayland when available:

```sh
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET sannygit
```
