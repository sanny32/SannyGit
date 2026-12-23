# Codebase shape and ongoing edits

SannyGit is a mid-size Git desktop client in Rust. Most production code sits in
`src/ui/` (panels and dialogs) and `src/app/` (orchestration, workers, state),
with Git execution and parsing in `src/git/` and sibling domain modules
(`branches`, `history`, `remotes`, `conflict`, and similar). Production files
are kept at or below 500 lines; preserve that discipline on every change (see
`AGENTS.md` Development Rules).

## Layer boundaries

| Layer | Location | Responsibility |
| --- | --- | --- |
| UI | `src/ui/` | Layout, egui widgets, dialogs. Call `SannyGitApp` handlers; no Git, network, or blocking I/O on paint/layout paths. See [UI rules](ui.md). |
| App | `src/app/` | State transitions, `worker` / `operation` / `runtime`, dialog flags, polling background results, readiness (`state.rs`). |
| Git and domain | `src/git/`, `src/*.rs` domain crates | Command execution, parsing, pure logic; egui only at boundaries. See [Backend rules](backend.md). |

Extend the narrowest layer first. Mirror existing module trees (`src/ui/branches/`,
`src/app/repositories/`, `src/ui/settings/`) rather than inventing new layout
patterns.

Do not mix Git logic with panel rendering. [Source map](source-map.md) lists
common paths.

## Module splits

- Keep **module roots thin** (`app.rs`, `ui/mod.rs`, `repositories.rs`,
  `settings.rs`): submodules, shared types, glue only.
- Prefer **focused sibling files** (`row.rs`, `menus.rs`, `job_runner.rs`) over
  one catch-all file.
- When a production file would exceed 500 lines, extract cohesive responsibilities
  into a subdirectory and move inline `#[cfg(test)] mod tests` to sibling
  `tests.rs`.
- After a split, run tests for the affected module.

## Tests

- `tests.rs` and `tests/` are exempt from the 500-line production limit but
  should stay maintainable and under 1,000 lines. Past that, keep shared
  helpers in `tests.rs` and move cohesive cases into sibling modules under
  `tests/`.
- Add cases to the **domain** test module (`app/repositories/tests.rs`,
  `ui/changes/tests.rs`, …) when the scenario belongs to one feature.
- Reserve `src/app/tests.rs` for truly cross-cutting application behavior.
- Reuse `crate::test_support` (`TempRepo`, `SYSTEM_GIT`). Avoid duplicate fixtures
  across UI and app tests.

Tests and agents must not mutate the SannyGit checkout; use disposable repos
(temp directories, `tests/fixtures`). See `AGENTS.md` Git Safety.

## High-churn areas

Read the linked rules before non-trivial edits:

| Area | Notes |
| --- | --- |
| `src/app/repositories/`, `RepositoryManager` | Background jobs, LFS, GitFlow, bookmarks, dialogs |
| `src/ui/branches.rs`, `changes.rs`, `journal.rs`, `repositories.rs` | Trees, DnD, menus, sync with app |
| `src/ui/conflict/`, `src/conflict/` | Comparison layout, resolution |
| `src/app/state.rs`, `worker.rs`, `operation.rs` | Readiness, concurrency, worker ordering |
| `src/shortcuts.rs`, menu catalog tests | SmartGit parity; `catalog_lists_every_menu_action_even_without_a_shortcut` |

## i18n

- User-visible strings go through i18n.
- When adding keys, update **both** `locales/en.yml` and `locales/ru.yml` in the
  same change set.

## Dependencies and logging

- `Cargo.toml` may patch `eframe` and `winit` from git. Remove a patch only
  when the task explicitly covers it and the official release includes the fix
  (https://github.com/sanny32/SannyGit/issues/2).
- Emit structured events through `logging::emit(logging::Event::new(...))` with
  stable `Category` (`app`, `ui`, `job`, `git`, `persistence`, `llm`), event
  names, and `Outcome`. Correlate multi-thread work with
  `logging::enter_operation` / `GitContext::with_operation`.
- `sannygit.log` (and rotated `sannygit.log.1`) uses single-line logfmt fields
  (`cat=`, `event=`, `op=`, `repo=`, `branch=`, `duration_ms=`, `outcome=`).
  Filter by `op=op-N` to trace a user action through worker threads and Git
  commands. Never log passwords, tokens, API keys, raw URLs, or unredacted
  stderr.

## Platform code

- Windowing and menus: `native_window*` (per OS), `native_menu` (macOS). Match
  existing `cfg(target_os = …)` gates in `src/main.rs` and neighbors.