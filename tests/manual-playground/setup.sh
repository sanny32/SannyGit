#!/usr/bin/env bash
# Creates ~/SannyGit-playground with a rich Git fixture for manual SannyGit testing.
set -euo pipefail

ROOT="${HOME}/SannyGit-playground"
FORCE=0
for arg in "$@"; do
  case "$arg" in
    --force) FORCE=1 ;;
    -h | --help)
      echo "Usage: $0 [--force]"
      echo "  Creates ${ROOT} (working copy, bare remote, worktree)."
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

if [[ -d "$ROOT" ]]; then
  if [[ "$FORCE" -ne 1 ]]; then
    echo "Playground already exists at ${ROOT}." >&2
    echo "Run with --force to remove and recreate." >&2
    exit 1
  fi
  rm -rf "$ROOT"
fi

mkdir -p "$ROOT"
WORK="${ROOT}/working"
REMOTE="${ROOT}/remote.git"
WORKTREE="${ROOT}/feature-worktree"

git_common() {
  git -c user.name="Playground User" \
    -c user.email="playground@example.invalid" \
    -c commit.gpgsign=false \
    -c core.hooksPath=disabled-test-hooks \
    -c init.defaultBranch=main \
    "$@"
}

write_file() {
  local path="$1"
  local content="$2"
  mkdir -p "$(dirname "$path")"
  printf '%s' "$content" >"$path"
}

# --- Bare remote ---
git_common init --bare "$REMOTE"

# --- Working copy ---
git_common init "$WORK"
cd "$WORK"
git_common remote add origin "$REMOTE"

write_file "${WORK}/.gitignore" $'tmp/\n*.log\n'
write_file "${WORK}/README.md" "# Playground\n\nOpen this folder in SannyGit.\n"
write_file "${WORK}/src/app.rs" $'fn main() {\n    println!("hello v1");\n}\n'
write_file "${WORK}/src/shared.rs" $'pub fn shared() -> &\'static str {\n    "base"\n}\n'
write_file "${WORK}/docs/notes.md" $'# Notes\n\nInitial.\n'

git_common add -A
git_common commit -m "Initial import"

for i in $(seq 2 12); do
  write_file "${WORK}/docs/notes.md" "# Notes\n\nHistory chunk ${i}.\n"
  git_common add docs/notes.md
  git_common commit -m "docs: history entry ${i}"
done

git_common branch develop
git_common checkout develop
write_file "${WORK}/src/app.rs" $'fn main() {\n    println!("develop build");\n}\n'
git_common add src/app.rs
git_common commit -m "develop: alternate entrypoint"
write_file "${WORK}/docs/notes.md" "# Notes\n\ndevelop-only line\n"
git_common add docs/notes.md
git_common commit -m "develop: notes"

git_common checkout main
git_common merge --no-edit develop
git_common tag -a v0.9.0 -m "v0.9.0"

git_common branch feature/widget
git_common checkout feature/widget
write_file "${WORK}/src/widget.rs" "pub struct Widget;\n"
git_common add src/widget.rs
git_common commit -m "feature: add Widget"
write_file "${WORK}/src/widget.rs" "pub struct Widget { id: u32 }\n"
git_common add src/widget.rs
git_common commit -m "feature: Widget id field"

git_common checkout main
write_file "${WORK}/src/shared.rs" $'pub fn shared() -> &\'static str {\n    "main-line"\n}\n'
git_common add src/shared.rs
git_common commit -m "main: evolve shared()"
git_common tag -a v1.0.0 -m "v1.0.0"

git_common branch release/1.0
git_common checkout release/1.0
# release/1.0 stays one commit behind main

git_common checkout main
git_common branch hotfix/security
git_common checkout hotfix/security
write_file "${WORK}/src/app.rs" $'fn main() {\n    println!("hello v1 patched");\n}\n'
git_common add src/app.rs
git_common commit -m "hotfix: security wording"

git_common checkout main
git_common branch experiment/diverged
git_common checkout experiment/diverged
write_file "${WORK}/src/app.rs" $'fn main() {\n    println!("experiment");\n}\n'
git_common add src/app.rs
git_common commit -m "experiment: diverged main"
git_common checkout main
write_file "${WORK}/docs/notes.md" "# Notes\n\nmain moved forward\n"
git_common add docs/notes.md
git_common commit -m "main: forward on notes"

git_common branch old/merged-sidebar
git_common checkout old/merged-sidebar
write_file "${WORK}/src/sidebar.rs" "pub fn sidebar() {}\n"
git_common add src/sidebar.rs
git_common commit -m "sidebar: placeholder"
git_common checkout main
git_common merge --no-edit old/merged-sidebar

git_common branch conflict/demo
git_common checkout conflict/demo
write_file "${WORK}/src/shared.rs" $'pub fn shared() -> &\'static str {\n    "conflict-branch"\n}\n'
git_common add src/shared.rs
git_common commit -m "conflict: rewrite shared on branch"

git_common checkout main

# Working tree dirt for UI testing
write_file "${WORK}/src/app.rs" $'fn main() {\n    println!("hello v1 — staged");\n}\n'
git_common add src/app.rs
write_file "${WORK}/docs/notes.md" "# Notes\n\nUnstaged edit on main.\n"
mkdir -p "${WORK}/scratch"
write_file "${WORK}/scratch/local.txt" "untracked\n"
mkdir -p "${WORK}/tmp"
write_file "${WORK}/tmp/cache.bin" "ignored blob\n"

write_file "${WORK}/src/logging.rs" "// experimental tracing\n"
git_common add src/logging.rs
git_common stash push -m "wip: experimental logging" -- src/logging.rs

git_common worktree add "$WORKTREE" feature/widget

git_common push -u origin main
git_common push origin develop feature/widget hotfix/security experiment/diverged \
  release/1.0 conflict/demo old/merged-sidebar
git_common push origin v0.9.0 v1.0.0

cat <<EOF

Playground ready.

  Open in SannyGit:  ${WORK}
  Bare remote:       ${REMOTE}
  Extra worktree:    ${WORKTREE}  (branch feature/widget)

Branches include merged deletes, diverged history, tags, stash, and conflict/demo.
See tests/manual-playground/README.md in the SannyGit repo.

EOF