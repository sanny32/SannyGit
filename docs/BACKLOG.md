# Backlog

Ideas and polish items that are not yet ordered in `ROADMAP.md`. Each entry
should be small enough to pick up without re-scoping the roadmap.

## Dependencies

### Drop the egui and winit git patches

**Problem:** `Cargo.toml` replaces crates.io builds with two unmerged upstream
fixes. Neither is in a release `eframe` 0.37 can use.

- `eframe` and `egui_extras` come from `quazardous/egui` at `5a5cc7f`
  ([emilk/egui#8890](https://github.com/emilk/egui/pull/8890)). Official
  `eframe` only exposes the root window (`Frame::winit_window`, since 0.34.3).
  Child viewports need `eframe::viewport_winit_window`, which that PR adds.
  Latest release is 0.37.0 (2026-10-15); the PR is still open.
- `winit` comes from `rust-windowing/winit` at `39c4009`
  ([rust-windowing/winit#4694](https://github.com/rust-windowing/winit/pull/4694)),
  a 0.30 backport of the Windows mixed-DPI drag fix. Stable 0.30.13 does not
  include it. The same class of fix is on master
  ([#4341](https://github.com/rust-windowing/winit/pull/4341)) and in
  `0.31.0-beta`, which `eframe` 0.37 does not support.

**Goal:** When each fix ships in an official release that this app can depend
on, delete that `[patch.crates-io]` entry and use the crates.io crate. Drop the
egui fork only once `viewport_winit_window` (or an equivalent child-viewport
handle) is in the `eframe` version we take. Drop the winit pin only once the
mixed-DPI drag fix is in the `winit` 0.30 line `eframe` requires, or once
`eframe` itself moves to a `winit` that already has it. The two can land
separately.

**Likely touch points:** `Cargo.toml` `[patch.crates-io]`, `Cargo.lock`,
call sites of `eframe::viewport_winit_window` (`src/native_window_linux.rs`,
`src/ui/branches.rs`).

**Status:** Not started

## UI — Menu bar

**Shortcut reference (SmartGit 21.2):** Parity targets default menu accelerators on
**Windows** (verified on this machine; `accelerators.yml` has no overrides) and
**macOS** (SmartGit docs / KeyCombiner defaults). In this section, write bindings
as **Windows / macOS** when the primary modifier differs (**Ctrl** ↔ **⌘**,
**Alt** ↔ **⌥** where SmartGit uses it); use a single key when both match
(**F5**, **F6**, **F7**, **Del**, …). Implement in `src/shortcuts/catalog.rs` via
`PRIMARY_MODIFIERS`, `REMOTE_MODIFIERS`, and per-platform catalog rows.

| Role | Windows (examples) | macOS (examples) |
| --- | --- | --- |
| Primary modifier | **Ctrl+K** | **⌘K** |
| Remote pull/push | **Alt+Page Down/Up** | **⌘Page Down/Up** |
| Copy path (Edit) | **Alt+Ins** | **⌃⌘C** |
| Copy relative path | **Alt+Shift+Ins** | **⇧⌘C** |
| Select committable | **Ctrl+Shift+A** | **⌥⌘A** |
| Clear output | **Ctrl+Backspace** | **⌘⌫** |
| Blame / Investigate | **Ctrl+Shift+L** / **Ctrl+Shift+Alt+L** | **⌥⌘L** / **⌥⇧⌘L** |
| Create pull request | _(no default)_ | **⌃⌥U** |

## Accessibility — keyboard navigation

### Tab order between controls (Shift+Tab reverse)

**Problem:** Desktop users expect **Tab** / **Shift+Tab** to move focus through
interactive controls (toolbar, file list, commit message, dialogs, settings forms).
SannyGit relies on egui defaults and ad-hoc focus (`request_focus`, list
`focus_id` in `src/ui/changes.rs` clears on Tab). Many panels use custom-painted
rows and non-focusable buttons; modal dialogs do not document a consistent tab ring.
`shortcut_from_input` intentionally ignores bare **Tab** (not a menu shortcut).
Release checklist still lists keyboard-only operation as unverified.

**Goal:** Define and implement a predictable tab order for the Working Tree and
shared dialogs:

- All primary inputs, buttons, checkboxes, and list regions participate in egui’s
  focus chain (or explicit `tab_index` / `push_id` ordering where needed).
- **Tab** forward and **Shift+Tab** backward; focus visible (theme focus stroke).
- Skip disabled controls; trap focus inside modal layers until dismissed.
- Do not steal **Tab** from multiline fields except when adding optional
  “focus next field” behavior where SmartGit does the same.
- Add focused UI tests or kittest coverage for at least Settings, Clone wizard,
  and commit panel; note gaps in `docs/ui-testing/`.

**Likely touch points:** `src/ui/mod.rs`, panel modules (`toolbar`, `changes`,
`commit_panel`, `settings.rs`), `src/ui/controls/dialog_style.rs` (modal focus),
`eframe`/`egui` `Style` focus visuals, `src/shortcuts.rs` (no conflict with Tab),
`.agents/docs/ui.md`, `docs/RELEASE_CHECKLIST.md` keyboard section.

**Status:** In progress — working tree list region and filter ids use explicit tab
stops; shared focus helper in `src/ui/controls/focus.rs` with tests for Settings
(Git page), Clone wizard, commit panel, and Changes list. Gaps: full toolbar/sidebar
rings, every repository dialog, and kittest coverage (`docs/ui-testing/`).
