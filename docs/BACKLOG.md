# Backlog

Ideas and polish items that are not yet ordered in `ROADMAP.md`. Each entry
should be small enough to pick up without re-scoping the roadmap.

## Dependencies

### Drop the egui and winit git patches

**Problem:** `Cargo.toml` replaces crates.io builds with two unmerged upstream
fixes. Neither is in a release `eframe` 0.37 can use.

- `eframe` and `egui_extras` come from `quazardous/egui` at `5a5cc7f`
  ([emilk/egui#8890](https://github.com/emilk/egui/pull/8890)). Child viewports
  need `eframe::viewport_winit_window`, which that PR adds, to parent native
  dialogs and to resolve an `HWND` / Wayland toplevel by `ViewportId` from
  `Context` alone. Official crates through **eframe 0.38.1** still have no
  `viewport_winit_window` on docs.rs; [#8889](https://github.com/emilk/egui/issues/8889)
  and [#8890](https://github.com/emilk/egui/pull/8890) remain **open** (not
  merged). **eframe 0.38.1** only rephrases `Frame::winit_window` as the window
  of the active viewport's `Frame`; that does not replace lookup of another
  viewport by id.
- `winit` comes from `rust-windowing/winit` at `39c4009`
  ([rust-windowing/winit#4694](https://github.com/rust-windowing/winit/pull/4694)),
  a 0.30 backport of the Windows mixed-DPI drag fix. Crates.io **winit 0.30.13**
  (latest on the 0.30 line; no 0.30.14) still uses the pre-fix `WM_DPICHANGED`
  path while dragging. [#4694](https://github.com/rust-windowing/winit/pull/4694)
  is still **open** (not merged). The same class of fix **is** on **master**
  ([#4341](https://github.com/rust-windowing/winit/pull/4341), merged) and in
  **0.31.0-beta.5**; **eframe 0.37** / **0.38** still depend on **winit 0.30.13**.

**Last checked (2026-12-18):** `[patch.crates-io]` remains in `Cargo.toml`.
`Cargo.lock` still pulls `eframe` / `egui_extras` from `quazardous/egui@5a5cc7f`
and `winit@39c4009`. Six call sites use `eframe::viewport_winit_window`
(native window helpers, branches dialog, tool output, settings tabs). **Patches
cannot be removed yet** (upstream has not shipped either fix on the release lines
this app can use).

**Goal:** When each fix ships in an official release that this app can depend
on, delete that `[patch.crates-io]` entry and use the crates.io crate. Drop the
egui fork only once `viewport_winit_window` (or an equivalent child-viewport
handle) is in the `eframe` version we take. Drop the winit pin only once the
mixed-DPI drag fix is in the `winit` 0.30 line `eframe` requires, or once
`eframe` itself moves to a `winit` that already has it. The two can land
separately.

**Likely touch points:** `Cargo.toml` `[patch.crates-io]`, `Cargo.lock`,
call sites of `eframe::viewport_winit_window` (`src/native_window_linux.rs`,
`src/native_window.rs`, `src/ui/branches.rs`, `src/ui/tool_output.rs`,
`src/ui/repository_dialogs/settings_tabs.rs`).

**Status:** Not started (blocked on upstream releases / merges)

## UI

### Honor WindowButtons in Wayland window decorations

**Problem:** About requests that Minimize and Maximize be disabled, but winit
ignores `WindowButtons` on Wayland. The Adwaita frame still shows both buttons
on Ubuntu GNOME Wayland.

**Goal:** About shows only Close in its title bar. The main window keeps its
usual controls. Verify both windows on Ubuntu GNOME Wayland.

**Options:** Patch the pinned winit to honor `WindowButtons` in its client-side
frame, or wait for upstream support in a version compatible with eframe.

**Status:** Not started