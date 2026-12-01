# Manual test playground for SannyGit

Isolated Git repositories for hands-on testing of the client. Nothing here is part of
the SannyGit product repo; the script writes trees under `~/SannyGit-playground/`.

## Create or reset the playground

```sh
./tests/manual-playground/setup.sh
```

Use `--force` to delete an existing playground and recreate it from scratch:

```sh
./tests/manual-playground/setup.sh --force
```

## What you get

| Path | Purpose |
| --- | --- |
| `~/SannyGit-playground/working` | Main working copy — open this in SannyGit |
| `~/SannyGit-playground/remote.git` | Bare `origin` for fetch / push / pull |
| `~/SannyGit-playground/feature-worktree` | Linked worktree on branch `feature/widget` |

### Working tree state (on `main`)

- **Staged:** `src/app.rs` (modified)
- **Unstaged:** `docs/notes.md` (modified)
- **Untracked:** `scratch/local.txt`
- **Ignored:** `tmp/cache.bin` (listed in `.gitignore`, file exists on disk)
- **Stash:** one entry (`wip: experimental logging`)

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

Identity for all playground commits: `Playground User <playground@example.invalid>` (signing off, hooks disabled).