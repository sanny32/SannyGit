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

## Bugs

### File log from Changes window fails (`git rev-list` exit 129)

**Problem:** Opening **Log** for a file from the Working Tree changes list
(`FileAction::LogFile` in `src/ui/changes/menu.rs` → `open_file_log` in
`src/app/compare.rs`) opens the history window (`Log: {path}`) but loading fails
with **The operation could not be completed.** / **Git rev-list failed** and exit
code **129**; the graph stays empty and the toolbar shows **History unavailable**
(screenshot 2026-12-04, e.g. `src/ui/index_editor.rs` in the SannyGit repo).

**Cause:** File-scoped history uses `Scope::File` in `src/history/query.rs`, which
runs:

```text
git rev-list --topo-order --follow --max-count=… HEAD -- <path>
```

`--follow` is valid for `git log` but **not** for `git rev-list` on current Git
releases (reproduces locally with exit 129 and usage text).

**Goal:**

- Load file history with a supported invocation (e.g. `git log --follow`
  `--format=%H` with the same limits, or `rev-list` without `--follow` if rename
  following is handled another way).
- Treat “no commits touch this path yet” as an empty graph, not a fatal error.
- Add a regression test in `src/history/tests.rs` (dedicated test repo, not this
  checkout).
- Keep **Query → Log** and branch/tag log behavior unchanged.

**Likely touch points:** `src/history/query.rs` (`Scope::File` branch),
`src/app/compare.rs`, `src/app/history.rs` (`file:` tag), `src/ui/changes/menu.rs`,
`src/ui/journal.rs` (reload / unavailable state), `src/git/process.rs` /
`src/git/diagnostics.rs`; `docs/ROADMAP.md` file log row if behavior description
changes.

**Status:** Not started
