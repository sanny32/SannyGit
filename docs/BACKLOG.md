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

## UI — Journal (history)

### Commit context menu matches SmartGit

**Problem:** The journal paints commits via `src/ui/journal.rs` and opens a
right-click menu through `commit_menu` (`src/ui/journal/menu.rs`), but its structure
and coverage differ from SmartGit’s history context menu (screenshot from
2026-12-03). SmartGit groups **Log** (**⌘L**), **Merge…** / **Cherry-Pick…** /
**Revert…** / **Rebase…** (**⌘D**), history rewrite (**Modify…**, **Split…**,
**Squash…** (**⌘J**), **Edit Message…** (**F2**), **Edit Author…**,
**Rebase Interactive From…**), **Add Branch…** (**F7**) / **Add Tag…** (**⇧F7**),
**Reset…** (**⌘R**) / **Reset Advanced…** (**⇧⌘R**), **Push Up To…**,
**Use Message for Commit** (**⇧⌘K**), **Copy Message**, **Copy ID**, with
shortcuts shown in the menu and items disabled when they do not apply.

SannyGit’s menu mixes comparison helpers (**Compare with HEAD**, **Set as
Comparison Commit**, …), **Check Out**, **New Branch…**, and **Push** (tracked
branch only) instead of **Push Up To…**; it omits tag/rewrite/amend commands and
does not display shortcut text like native menus. Several SmartGit actions are not
implemented at all (`docs/ROADMAP.md` — interactive rebase, squash/split/modify
commits, amend message/author).

**Goal:** Align the journal commit context menu with SmartGit’s ordering,
separators, labels (ellipses on dialogs), enablement rules, and shortcut column
(`popup_menu` + `shortcuts/catalog.rs` where commands exist). Map **Add Branch…**
/**Add Tag…** to existing branch/tag flows; **Push Up To…** to `push_up_to`.
Implement or stub missing rewrite actions consistently with the **Branch** menu
backlog. Keep comparison actions only if they stay in SmartGit’s equivalent
(reconcile with parity review). Wire **Use Message for Commit** into the commit
panel. Cover HEAD vs non-HEAD, merge commits, busy/blocked reads, and abbreviated
hashes — extend `src/ui/journal/tests/journal_menu.rs`.

**Likely touch points:** `src/ui/journal/menu.rs`, `src/ui/journal.rs` (context
handler), `src/app/commit_actions.rs`, `src/shortcuts/catalog.rs`,
`src/ui/controls/popup_menu.rs`, `src/app/menu_actions.rs` (global **Log** **⌘L**),
`src/ui/push_up_to.rs`, `docs/ROADMAP.md`.

**Status:** Not started
