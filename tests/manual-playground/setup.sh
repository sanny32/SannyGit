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
SUB_REMOTES="${ROOT}/submodule-remotes"
SUBTREE_DEMO="${ROOT}/subtree-demo"
SUBTREE_REMOTES="${ROOT}/subtree-remotes"
BUILD="${ROOT}/_build"

git_common() {
  git -c user.name="Playground User" \
    -c user.email="playground@example.invalid" \
    -c commit.gpgsign=false \
    -c core.hooksPath=disabled-test-hooks \
    -c init.defaultBranch=main \
    -c protocol.file.allow=always \
    "$@"
}

git_in() {
  local dir="$1"
  shift
  git -C "$dir" -c user.name="Playground User" \
    -c user.email="playground@example.invalid" \
    -c commit.gpgsign=false \
    -c core.hooksPath=disabled-test-hooks \
    -c init.defaultBranch=main \
    -c protocol.file.allow=always \
    "$@"
}

ignore_lfs_hook_dir() {
  local repo="$1"
  write_file "${repo}/.gitignore" "disabled-test-hooks/\n"
}

write_file() {
  local path="$1"
  local content="$2"
  mkdir -p "$(dirname "$path")"
  printf '%s' "$content" >"$path"
}

file_remote_url() {
  # file:///absolute/path for submodule and clone URLs
  printf 'file://%s' "$1"
}

require_git_lfs() {
  if ! command -v git-lfs >/dev/null 2>&1; then
    echo "git-lfs is required. On macOS: brew install git-lfs && git lfs install" >&2
    exit 1
  fi
  git lfs install >/dev/null 2>&1 || true
}

setup_submodule_remotes() {
  require_git_lfs
  mkdir -p "$SUB_REMOTES" "$BUILD"

  local mini_bare="${SUB_REMOTES}/mini-tool.git"
  local child_bare="${SUB_REMOTES}/child-lib.git"
  local icons_bare="${SUB_REMOTES}/icons-pack.git"
  local skin_bare="${SUB_REMOTES}/optional-skin.git"

  for bare in "$mini_bare" "$child_bare" "$icons_bare" "$skin_bare"; do
    git_common init --bare "$bare"
    git -C "$bare" lfs install --local >/dev/null 2>&1 || true
  done

  # --- mini-tool (nested inside child-lib) ---
  local mini="${BUILD}/mini-tool"
  rm -rf "$mini"
  git_common init "$mini"
  git_in "$mini" lfs install --local
  ignore_lfs_hook_dir "$mini"
  write_file "${mini}/lib.rs" "pub fn mini() -> u32 { 1 }\n"
  git_in "$mini" add -A
  git_in "$mini" commit -m "mini-tool: initial"
  write_file "${mini}/lib.rs" "pub fn mini() -> u32 { 2 }\n"
  git_in "$mini" add lib.rs
  git_in "$mini" commit -m "mini-tool: bump"
  git_in "$mini" push "$(file_remote_url "$mini_bare")" main

  # --- child-lib with nested submodule ---
  local child="${BUILD}/child-lib"
  rm -rf "$child"
  git_common init "$child"
  git_in "$child" lfs install --local
  ignore_lfs_hook_dir "$child"
  write_file "${child}/Cargo.toml" "[package]\nname = \"child-lib\"\nversion = \"0.1.0\"\n"
  write_file "${child}/src/lib.rs" "pub fn child_fn() -> &'static str { \"child\" }\n"
  git_in "$child" add -A
  git_in "$child" commit -m "child-lib: initial"
  git_in "$child" submodule add "$(file_remote_url "$mini_bare")" tools/mini-tool
  git_in "$child" submodule update --init --recursive
  git_in "$child" add .gitmodules tools/mini-tool
  git_in "$child" commit -m "child-lib: add nested mini-tool submodule"
  git_in "$child" push -u "$(file_remote_url "$child_bare")" main

  # --- icons-pack with Git LFS ---
  local icons="${BUILD}/icons-pack"
  rm -rf "$icons"
  git_common init "$icons"
  git_in "$icons" lfs install --local
  ignore_lfs_hook_dir "$icons"
  git_in "$icons" lfs track "*.bin"
  write_file "${icons}/README.md" "# Icons pack (LFS)\n"
  mkdir -p "${icons}/icons"
  # 512 KiB pseudo-binary tracked by LFS
  dd if=/dev/urandom of="${icons}/icons/sprite-sheet.bin" bs=1024 count=512 status=none
  git_in "$icons" add -A
  git_in "$icons" commit -m "icons: add LFS sprite sheet"
  git_in "$icons" push -u "$(file_remote_url "$icons_bare")" main

  # --- optional skin (parent will deinit for uninitialized state) ---
  local skin="${BUILD}/optional-skin"
  rm -rf "$skin"
  git_common init "$skin"
  ignore_lfs_hook_dir "$skin"
  write_file "${skin}/theme.css" "/* default */\n"
  git_in "$skin" add -A
  git_in "$skin" commit -m "skin: default theme"
  git_in "$skin" push -u "$(file_remote_url "$skin_bare")" main
}

add_submodules_and_lfs_to_main() {
  require_git_lfs
  git_common lfs install --local
  git_common lfs track "assets/lfs/*.bin"
  mkdir -p "${WORK}/assets/lfs"
  dd if=/dev/urandom of="${WORK}/assets/lfs/demo-model.bin" bs=1024 count=256 status=none
  git_common add .gitattributes assets/lfs/demo-model.bin
  git_common commit -m "assets: add Git LFS demo model"

  local child_bare="${SUB_REMOTES}/child-lib.git"
  local icons_bare="${SUB_REMOTES}/icons-pack.git"
  local skin_bare="${SUB_REMOTES}/optional-skin.git"

  git_common submodule add "$(file_remote_url "$child_bare")" deps/child-lib
  git_common submodule add "$(file_remote_url "$icons_bare")" vendor/icons-pack
  git_common submodule add "$(file_remote_url "$skin_bare")" skins/optional
  git_common submodule update --init --recursive
  git_common add .gitmodules deps/child-lib vendor/icons-pack skins/optional
  git_common commit -m "deps: add submodules (nested + LFS pack + optional skin)"

  git_common submodule deinit -f skins/optional
}

# --- Bare remote ---
git_common init --bare "$REMOTE"
git -C "$REMOTE" lfs install --local >/dev/null 2>&1 || true

setup_submodule_remotes

# --- Working copy ---
git_common init "$WORK"
cd "$WORK"
git_common remote add origin "$REMOTE"

write_file "${WORK}/.gitignore" $'tmp/\n*.log\ndisabled-test-hooks/\n'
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
write_file "${WORK}/src/shared.rs" $'pub fn shared() -> &\'static str {\n    "main-after-fork"\n}\n'
git_common add src/shared.rs
git_common commit -m "main: diverge shared() from conflict/demo"

add_submodules_and_lfs_to_main

# Submodule dirt: new commit inside child-lib (parent still records old SHA)
write_file "${WORK}/deps/child-lib/src/lib.rs" "pub fn child_fn() -> &'static str { \"child dirty\" }\n"
git_in "${WORK}/deps/child-lib" add src/lib.rs
git_in "${WORK}/deps/child-lib" commit -m "child-lib: dirty commit not recorded in parent"

# Dirty working tree inside LFS submodule
write_file "${WORK}/vendor/icons-pack/README.md" "# Icons pack (LFS)\n\nUncommitted README tweak.\n"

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

# Unstaged change to parent LFS pointer payload
dd if=/dev/urandom of="${WORK}/assets/lfs/demo-model.bin" bs=1024 count=260 status=none

git_common worktree add "$WORKTREE" feature/widget

git_common push -u origin main
git_in "$WORK" lfs push --all origin main
git_common push origin develop feature/widget hotfix/security experiment/diverged \
  release/1.0 conflict/demo old/merged-sidebar
git_common push origin v0.9.0 v1.0.0

setup_subtree_demo() {
  mkdir -p "$SUBTREE_REMOTES"
  local shared_bare="${SUBTREE_REMOTES}/shared-lib.git"
  local extra_bare="${SUBTREE_REMOTES}/extra-lib.git"
  local push_bare="${SUBTREE_REMOTES}/push-target.git"
  git_common init --bare "$shared_bare"
  git_common init --bare "$extra_bare"
  git_common init --bare "$push_bare"

  local shared_build="${BUILD}/subtree-shared"
  mkdir -p "$shared_build"
  git_in "$shared_build" init
  write_file "${shared_build}/README.md" "# shared-lib\n\nReusable library imported as a Git subtree.\n"
  write_file "${shared_build}/lib.rs" "pub fn version() -> &'static str { \"1.0.0\" }\n"
  git_in "$shared_build" add .
  git_in "$shared_build" commit -m "shared-lib: initial v1.0.0"
  git_in "$shared_build" tag shared-v1
  git_in "$shared_build" remote add origin "$shared_bare"
  git_in "$shared_build" push -u origin main
  git_in "$shared_build" push origin shared-v1

  local extra_build="${BUILD}/subtree-extra"
  mkdir -p "$extra_build"
  git_in "$extra_build" init
  write_file "${extra_build}/README.md" "# extra-lib\n\nReady for Remote -> Subtree -> Add.\n"
  write_file "${extra_build}/extra.rs" "pub fn extra() -> i32 { 42 }\n"
  git_in "$extra_build" add .
  git_in "$extra_build" commit -m "extra-lib: initial commit"
  git_in "$extra_build" remote add origin "$extra_bare"
  git_in "$extra_build" push -u origin main

  mkdir -p "$SUBTREE_DEMO"
  git_in "$SUBTREE_DEMO" init
  git_in "$SUBTREE_DEMO" config user.name "Playground User"
  git_in "$SUBTREE_DEMO" config user.email "playground@example.invalid"
  mkdir -p "${SUBTREE_DEMO}/src"
  write_file "${SUBTREE_DEMO}/README.md" "# Subtree Demo\n\nClean repository for testing Remote -> Subtree (Add, Merge, Split, Reset, Push).\n"
  write_file "${SUBTREE_DEMO}/src/main.rs" "fn main() { println!(\"subtree demo\"); }\n"
  git_in "$SUBTREE_DEMO" add .
  git_in "$SUBTREE_DEMO" commit -m "initial: app scaffold"

  git_in "$SUBTREE_DEMO" remote add shared-lib "$shared_bare"
  git_in "$SUBTREE_DEMO" remote add extra-lib "$extra_bare"
  git_in "$SUBTREE_DEMO" remote add push-target "$push_bare"
  git_in "$SUBTREE_DEMO" fetch shared-lib --tags
  git_in "$SUBTREE_DEMO" fetch extra-lib

  git_in "$SUBTREE_DEMO" subtree add --prefix=libs/shared --squash shared-lib main

  write_file "${SUBTREE_DEMO}/libs/shared/local_note.txt" "Local edit inside libs/shared for Split and Push testing.\n"
  git_in "$SUBTREE_DEMO" add libs/shared/local_note.txt
  git_in "$SUBTREE_DEMO" commit -m "libs/shared: add local note"

  write_file "${shared_build}/lib.rs" "pub fn version() -> &'static str { \"2.0.0\" }\n"
  write_file "${shared_build}/CHANGELOG.md" "## 2.0.0\n- Upstream update ready for Subtree Merge.\n"
  git_in "$shared_build" add .
  git_in "$shared_build" commit -m "shared-lib: release v2.0.0"
  git_in "$shared_build" push origin main
  git_in "$SUBTREE_DEMO" fetch shared-lib

  rm -rf "$BUILD"
}

setup_subtree_demo

cat <<EOF

Playground ready.

  Open in SannyGit:  ${WORK}
  Subtree demo repo: ${SUBTREE_DEMO}
  Bare remote:       ${REMOTE}
  Extra worktree:    ${WORKTREE}  (branch feature/widget)

Includes submodules (nested, LFS pack, deinitialized skin), Git LFS assets, branches,
tags, stash, conflict/demo, and a clean Subtree demo repo (libs/shared + remotes).
Submodule remotes: ${SUB_REMOTES}
Subtree remotes:   ${SUBTREE_REMOTES}
See tests/manual-playground/README.md in the SannyGit repo.

EOF