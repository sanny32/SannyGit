# Manual test playground for SannyGit

Isolated Git repositories for hands-on testing of the client. Nothing here is part of
the SannyGit product repo; the script writes trees under `~/SannyGit-playground/`.

## Create or reset the playground

**macOS / Linux:**

```sh
./tests/manual-playground/setup.sh
```

**Windows (PowerShell):**

```powershell
.\tests\manual-playground\setup.ps1
```

Use `--force` / `-Force` to delete an existing playground and recreate it from scratch:

```sh
./tests/manual-playground/setup.sh --force
```

```powershell
.\tests\manual-playground\setup.ps1 -Force
```

## What you get

| Path | Purpose |
| --- | --- |
| `~/SannyGit-playground/working` | Main working copy — open this in SannyGit |
| `~/SannyGit-playground/remote.git` | Bare `origin` for fetch / push / pull |
| `~/SannyGit-playground/feature-worktree` | Linked worktree on branch `feature/widget` |
| `~/SannyGit-playground/submodule-remotes/` | Bare `file://` URLs for submodule tests |
| `~/SannyGit-playground/subtree-demo` | Clean repository with `libs/shared` subtree for testing `Remote → Subtree` |
| `~/SannyGit-playground/subtree-remotes/` | Bare remotes (`shared-lib.git`, `extra-lib.git`, `push-target.git`) for Subtree tests |

Requires **git-lfs** on `PATH` (`brew install git-lfs && git lfs install` on macOS; `winget install GitHub.GitLFS` on Windows). The script exits with a hint if LFS is missing.

On all platforms the playground lives under your home directory: `~/SannyGit-playground` (Unix) or `%USERPROFILE%\SannyGit-playground` (Windows).

### Working tree state (on `main`)

- **Staged:** `src/app.rs` (modified)
- **Unstaged:** `docs/notes.md` (modified)
- **Untracked:** `scratch/local.txt`
- **Ignored:** `tmp/cache.bin` (listed in `.gitignore`, file exists on disk)
- **Stash:** one entry (`wip: experimental logging`)
- **Git LFS:** `assets/lfs/demo-model.bin` committed via LFS; working copy has a newer unstaged blob (256 KiB → 260 KiB)

### Submodules

| Path | Role |
| --- | --- |
| `deps/child-lib` | Library repo; **+** new commit inside not recorded in parent |
| `deps/child-lib/tools/mini-tool` | **Nested** submodule |
| `vendor/icons-pack` | Submodule with **LFS** (`icons/sprite-sheet.bin`); dirty `README.md` |
| `skins/optional` | Registered in `.gitmodules` but **deinitialized** (`-` in `git submodule status`) |

After clone or reset, run `git submodule update --init --recursive` (except `skins/optional`, intentionally deinit).

### Subtree demo (`~/SannyGit-playground/subtree-demo`)

A clean working copy with `libs/shared` already added from remote `shared-lib` (`v1.0.0`) plus a local commit inside `libs/shared/local_note.txt`:

- **Add…**: Directory `libs/extra`, Repository `extra-lib`, Commit / Ref `main`
- **Merge…**: Directory `libs/shared`, Repository `shared-lib`, Commit / Ref `main` (pulls upstream `v2.0.0`)
- **Split…**: Directory `libs/shared`, Branch `shared-split`
- **Reset…**: Directory `libs/shared`, Repository `shared-lib`, Commit / Ref `shared-v1`
- **Push…**: Directory `libs/shared`, Repository `push-target`, Target Branch `exported`

### Branches

- `main` — checked out; `develop` is merged; `release/1.0` is behind `main`
- `develop` — extra commits merged into `main`
- `feature/widget` — 2 commits ahead of merge-base; also checked out in the worktree
- `hotfix/security` — 1 commit, fast-forward merge into `main` possible
- `experiment/diverged` — diverged from `main` (rebase / merge practice)
- `old/merged-sidebar` — already merged; safe to delete after refresh
- `conflict/demo` — merge into `main` produces conflict markers in `src/shared.rs`

### Tags

- `v0.9.0`, `v1.0.0`

### Try in SannyGit

1. **Repository → Open** → `~/SannyGit-playground/working`
2. Review staged / unstaged / untracked in the changes list
3. **Branches:** switch, create, delete `old/merged-sidebar`
4. **History:** paging search across 30+ commits
5. **Stash** list / apply / drop
6. **Remotes:** `origin` → `../remote.git`; push `main` or `feature/widget`
7. Check out `conflict/demo`, merge `main`, open conflict resolver
8. **Worktrees:** `feature-worktree` shares the same repo
9. **Submodules** dialog: init/update, nested `mini-tool`, deinit `skins/optional`
10. **Git LFS:** track files, push to `origin`, LFS inside `vendor/icons-pack`

Identity for all playground commits: `Playground User <playground@example.invalid>` (signing off, hooks disabled).