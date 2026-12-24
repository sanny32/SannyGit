# Creates $HOME\SannyGit-playground with a rich Git fixture for manual SannyGit testing.
param(
    [switch]$Force,
    [switch]$Help
)

$ErrorActionPreference = "Stop"

$Root = Join-Path $env:USERPROFILE "SannyGit-playground"

if ($Help) {
    @"
Usage: .\tests\manual-playground\setup.ps1 [-Force]

  Creates $Root (working copy, bare remote, worktree).

  -Force   Remove an existing playground and recreate it.
"@
    exit 0
}

if (Test-Path -LiteralPath $Root) {
    if (-not $Force) {
        Write-Error @"
Playground already exists at $Root.
Run with -Force to remove and recreate.
"@
        exit 1
    }
    Remove-Item -LiteralPath $Root -Recurse -Force
}

New-Item -ItemType Directory -Path $Root -Force | Out-Null
$Work = Join-Path $Root "working"
$Remote = Join-Path $Root "remote.git"
$Worktree = Join-Path $Root "feature-worktree"
$SubRemotes = Join-Path $Root "submodule-remotes"
$SubtreeDemo = Join-Path $Root "subtree-demo"
$SubtreeRemotes = Join-Path $Root "subtree-remotes"
$Build = Join-Path $Root "_build"

$GitConfig = @(
    "-c", "user.name=Playground User",
    "-c", "user.email=playground@example.invalid",
    "-c", "commit.gpgsign=false",
    "-c", "core.hooksPath=disabled-test-hooks",
    "-c", "init.defaultBranch=main",
    "-c", "protocol.file.allow=always",
    "-c", "core.autocrlf=false",
    "-c", "core.eol=lf"
)

function Invoke-GitCommon {
    param([Parameter(ValueFromRemainingArguments = $true)][string[]]$GitCommand)
    & git @GitConfig @GitCommand
    if ($LASTEXITCODE -ne 0) { throw "git $($GitCommand -join ' ') failed (exit $LASTEXITCODE)" }
}

function Invoke-GitIn {
    param(
        [string]$Dir,
        [Parameter(ValueFromRemainingArguments = $true)][string[]]$GitCommand
    )
    $all = @("-C", $Dir) + $GitConfig + $GitCommand
    & git @all
    if ($LASTEXITCODE -ne 0) { throw "git -C `"$Dir`" $($GitCommand -join ' ') failed (exit $LASTEXITCODE)" }
}

function Set-RepoFile {
    param(
        [string]$Path,
        [string]$Content
    )
    $parent = Split-Path -Parent $Path
    if ($parent) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    [System.IO.File]::WriteAllText($Path, $Content, [System.Text.UTF8Encoding]::new($false))
}

function Get-FileRemoteUrl {
    param([string]$Path)
    $resolved = (Resolve-Path -LiteralPath $Path).Path
    $slash = $resolved -replace '\\', '/'
    return "file:///$slash"
}

function Write-RandomFile {
    param(
        [string]$Path,
        [int]$SizeBytes
    )
    $parent = Split-Path -Parent $Path
    if ($parent) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    $bytes = New-Object byte[] $SizeBytes
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    try {
        $rng.GetBytes($bytes)
    }
    finally {
        $rng.Dispose()
    }
    [System.IO.File]::WriteAllBytes($Path, $bytes)
}

function Assert-GitLfs {
    $lfs = Get-Command git-lfs -ErrorAction SilentlyContinue
    if (-not $lfs) {
        Write-Error "git-lfs is required. Install via: winget install GitHub.GitLFS"
        exit 1
    }
    & git lfs install 2>$null
}

function Set-IgnoreLfsHookDir {
    param([string]$Repo)
    Set-RepoFile -Path (Join-Path $Repo ".gitignore") -Content "disabled-test-hooks/`n"
}

function Initialize-SubmoduleRemotes {
    Assert-GitLfs
    New-Item -ItemType Directory -Path $SubRemotes, $Build -Force | Out-Null

    $miniBare = Join-Path $SubRemotes "mini-tool.git"
    $childBare = Join-Path $SubRemotes "child-lib.git"
    $iconsBare = Join-Path $SubRemotes "icons-pack.git"
    $skinBare = Join-Path $SubRemotes "optional-skin.git"

    foreach ($bare in @($miniBare, $childBare, $iconsBare, $skinBare)) {
        Invoke-GitCommon init --bare $bare
        & git -C $bare lfs install --local 2>$null
    }

    $mini = Join-Path $Build "mini-tool"
    if (Test-Path -LiteralPath $mini) { Remove-Item -LiteralPath $mini -Recurse -Force }
    Invoke-GitCommon init $mini
    Invoke-GitIn $mini lfs install --local
    Set-IgnoreLfsHookDir $mini
    Set-RepoFile (Join-Path $mini "lib.rs") "pub fn mini() -> u32 { 1 }`n"
    Invoke-GitIn $mini add -A
    Invoke-GitIn $mini commit -m "mini-tool: initial"
    Set-RepoFile (Join-Path $mini "lib.rs") "pub fn mini() -> u32 { 2 }`n"
    Invoke-GitIn $mini add lib.rs
    Invoke-GitIn $mini commit -m "mini-tool: bump"
    Invoke-GitIn $mini push (Get-FileRemoteUrl $miniBare) main

    $child = Join-Path $Build "child-lib"
    if (Test-Path -LiteralPath $child) { Remove-Item -LiteralPath $child -Recurse -Force }
    Invoke-GitCommon init $child
    Invoke-GitIn $child lfs install --local
    Set-IgnoreLfsHookDir $child
    Set-RepoFile (Join-Path $child "Cargo.toml") "[package]`nname = `"child-lib`"`nversion = `"0.1.0`"`n"
    Set-RepoFile (Join-Path $child "src\lib.rs") "pub fn child_fn() -> &'static str { `"child`" }`n"
    Invoke-GitIn $child add -A
    Invoke-GitIn $child commit -m "child-lib: initial"
    Invoke-GitIn $child submodule add (Get-FileRemoteUrl $miniBare) tools/mini-tool
    Invoke-GitIn $child submodule update --init --recursive
    Invoke-GitIn $child add .gitmodules tools/mini-tool
    Invoke-GitIn $child commit -m "child-lib: add nested mini-tool submodule"
    Invoke-GitIn $child push -u (Get-FileRemoteUrl $childBare) main

    $icons = Join-Path $Build "icons-pack"
    if (Test-Path -LiteralPath $icons) { Remove-Item -LiteralPath $icons -Recurse -Force }
    Invoke-GitCommon init $icons
    Invoke-GitIn $icons lfs install --local
    Set-IgnoreLfsHookDir $icons
    Invoke-GitIn $icons lfs track "*.bin"
    Set-RepoFile (Join-Path $icons "README.md") "# Icons pack (LFS)`n"
    Write-RandomFile (Join-Path $icons "icons\sprite-sheet.bin") (512 * 1024)
    Invoke-GitIn $icons add -A
    Invoke-GitIn $icons commit -m "icons: add LFS sprite sheet"
    Invoke-GitIn $icons push -u (Get-FileRemoteUrl $iconsBare) main

    $skin = Join-Path $Build "optional-skin"
    if (Test-Path -LiteralPath $skin) { Remove-Item -LiteralPath $skin -Recurse -Force }
    Invoke-GitCommon init $skin
    Set-IgnoreLfsHookDir $skin
    Set-RepoFile (Join-Path $skin "theme.css") "/* default */`n"
    Invoke-GitIn $skin add -A
    Invoke-GitIn $skin commit -m "skin: default theme"
    Invoke-GitIn $skin push -u (Get-FileRemoteUrl $skinBare) main
}

function Add-SubmodulesAndLfsToMain {
    Assert-GitLfs
    Push-Location $Work
    try {
        Invoke-GitCommon lfs install --local
        Invoke-GitCommon lfs track "assets/lfs/*.bin"
        Write-RandomFile (Join-Path $Work "assets\lfs\demo-model.bin") (256 * 1024)
        Invoke-GitCommon add .gitattributes assets/lfs/demo-model.bin
        Invoke-GitCommon commit -m "assets: add Git LFS demo model"

        $childBare = Join-Path $SubRemotes "child-lib.git"
        $iconsBare = Join-Path $SubRemotes "icons-pack.git"
        $skinBare = Join-Path $SubRemotes "optional-skin.git"

        Invoke-GitCommon submodule add (Get-FileRemoteUrl $childBare) deps/child-lib
        Invoke-GitCommon submodule add (Get-FileRemoteUrl $iconsBare) vendor/icons-pack
        Invoke-GitCommon submodule add (Get-FileRemoteUrl $skinBare) skins/optional
        Invoke-GitCommon submodule update --init --recursive
        Invoke-GitCommon add .gitmodules deps/child-lib vendor/icons-pack skins/optional
        Invoke-GitCommon commit -m "deps: add submodules (nested + LFS pack + optional skin)"
        Invoke-GitCommon submodule deinit -f skins/optional
    }
    finally {
        Pop-Location
    }
}

Invoke-GitCommon init --bare $Remote
& git -C $Remote lfs install --local 2>$null

Initialize-SubmoduleRemotes

Invoke-GitCommon init $Work
Push-Location $Work
try {
    Invoke-GitCommon remote add origin $Remote

    Set-RepoFile (Join-Path $Work ".gitignore") "tmp/`n*.log`ndisabled-test-hooks/`n"
    Set-RepoFile (Join-Path $Work "README.md") "# Playground`n`nOpen this folder in SannyGit.`n"
    Set-RepoFile (Join-Path $Work "src\app.rs") @'
fn main() {
    println!("hello v1");
}
'@
    Set-RepoFile (Join-Path $Work "src\shared.rs") @'
pub fn shared() -> &'static str {
    "base"
}
'@
    Set-RepoFile (Join-Path $Work "docs\notes.md") "# Notes`n`nInitial.`n"

    Invoke-GitCommon add -A
    Invoke-GitCommon commit -m "Initial import"

    foreach ($i in 2..12) {
        Set-RepoFile (Join-Path $Work "docs\notes.md") "# Notes`n`nHistory chunk $i.`n"
        Invoke-GitCommon add docs/notes.md
        Invoke-GitCommon commit -m "docs: history entry $i"
    }

    Invoke-GitCommon branch develop
    Invoke-GitCommon checkout develop
    Set-RepoFile (Join-Path $Work "src\app.rs") @'
fn main() {
    println!("develop build");
}
'@
    Invoke-GitCommon add src/app.rs
    Invoke-GitCommon commit -m "develop: alternate entrypoint"
    Set-RepoFile (Join-Path $Work "docs\notes.md") "# Notes`n`ndevelop-only line`n"
    Invoke-GitCommon add docs/notes.md
    Invoke-GitCommon commit -m "develop: notes"

    Invoke-GitCommon checkout main
    Invoke-GitCommon merge --no-edit develop
    Invoke-GitCommon tag -a v0.9.0 -m "v0.9.0"

    Invoke-GitCommon branch feature/widget
    Invoke-GitCommon checkout feature/widget
    Set-RepoFile (Join-Path $Work "src\widget.rs") "pub struct Widget;`n"
    Invoke-GitCommon add src/widget.rs
    Invoke-GitCommon commit -m "feature: add Widget"
    Set-RepoFile (Join-Path $Work "src\widget.rs") "pub struct Widget { id: u32 }`n"
    Invoke-GitCommon add src/widget.rs
    Invoke-GitCommon commit -m "feature: Widget id field"

    Invoke-GitCommon checkout main
    Set-RepoFile (Join-Path $Work "src\shared.rs") @'
pub fn shared() -> &'static str {
    "main-line"
}
'@
    Invoke-GitCommon add src/shared.rs
    Invoke-GitCommon commit -m "main: evolve shared()"
    Invoke-GitCommon tag -a v1.0.0 -m "v1.0.0"

    Invoke-GitCommon branch release/1.0
    Invoke-GitCommon checkout release/1.0

    Invoke-GitCommon checkout main
    Invoke-GitCommon branch hotfix/security
    Invoke-GitCommon checkout hotfix/security
    Set-RepoFile (Join-Path $Work "src\app.rs") @'
fn main() {
    println!("hello v1 patched");
}
'@
    Invoke-GitCommon add src/app.rs
    Invoke-GitCommon commit -m "hotfix: security wording"

    Invoke-GitCommon checkout main
    Invoke-GitCommon branch experiment/diverged
    Invoke-GitCommon checkout experiment/diverged
    Set-RepoFile (Join-Path $Work "src\app.rs") @'
fn main() {
    println!("experiment");
}
'@
    Invoke-GitCommon add src/app.rs
    Invoke-GitCommon commit -m "experiment: diverged main"
    Invoke-GitCommon checkout main
    Set-RepoFile (Join-Path $Work "docs\notes.md") "# Notes`n`nmain moved forward`n"
    Invoke-GitCommon add docs/notes.md
    Invoke-GitCommon commit -m "main: forward on notes"

    Invoke-GitCommon branch old/merged-sidebar
    Invoke-GitCommon checkout old/merged-sidebar
    Set-RepoFile (Join-Path $Work "src\sidebar.rs") "pub fn sidebar() {}`n"
    Invoke-GitCommon add src/sidebar.rs
    Invoke-GitCommon commit -m "sidebar: placeholder"
    Invoke-GitCommon checkout main
    Invoke-GitCommon merge --no-edit old/merged-sidebar

    Invoke-GitCommon branch conflict/demo
    Invoke-GitCommon checkout conflict/demo
    Set-RepoFile (Join-Path $Work "src\shared.rs") @'
pub fn shared() -> &'static str {
    "conflict-branch"
}
'@
    Invoke-GitCommon add src/shared.rs
    Invoke-GitCommon commit -m "conflict: rewrite shared on branch"

    Invoke-GitCommon checkout main
    Set-RepoFile (Join-Path $Work "src\shared.rs") @'
pub fn shared() -> &'static str {
    "main-after-fork"
}
'@
    Invoke-GitCommon add src/shared.rs
    Invoke-GitCommon commit -m "main: diverge shared() from conflict/demo"

    Add-SubmodulesAndLfsToMain

    Set-RepoFile (Join-Path $Work "deps\child-lib\src\lib.rs") @'
pub fn child_fn() -> &'static str { "child dirty" }
'@
    Invoke-GitIn (Join-Path $Work "deps\child-lib") add src/lib.rs
    Invoke-GitIn (Join-Path $Work "deps\child-lib") commit -m "child-lib: dirty commit not recorded in parent"

    Set-RepoFile (Join-Path $Work "vendor\icons-pack\README.md") "# Icons pack (LFS)`n`nUncommitted README tweak.`n"

    Set-RepoFile (Join-Path $Work "src\app.rs") @'
fn main() {
    println!("hello v1 — staged");
}
'@
    Invoke-GitCommon add src/app.rs
    Set-RepoFile (Join-Path $Work "docs\notes.md") "# Notes`n`nUnstaged edit on main.`n"
    New-Item -ItemType Directory -Path (Join-Path $Work "scratch") -Force | Out-Null
    Set-RepoFile (Join-Path $Work "scratch\local.txt") "untracked`n"
    New-Item -ItemType Directory -Path (Join-Path $Work "tmp") -Force | Out-Null
    Set-RepoFile (Join-Path $Work "tmp\cache.bin") "ignored blob`n"

    Set-RepoFile (Join-Path $Work "src\logging.rs") "// experimental tracing`n"
    Invoke-GitCommon add src/logging.rs
    Invoke-GitCommon stash push -m "wip: experimental logging" -- src/logging.rs

    Write-RandomFile (Join-Path $Work "assets\lfs\demo-model.bin") (260 * 1024)

    Invoke-GitCommon worktree add $Worktree feature/widget

    Invoke-GitCommon push -u origin main
    Invoke-GitIn $Work lfs push --all origin main
    Invoke-GitCommon push origin develop feature/widget hotfix/security experiment/diverged `
        release/1.0 conflict/demo old/merged-sidebar
    Invoke-GitCommon push origin v0.9.0 v1.0.0
}
finally {
    Pop-Location
}

function New-SubtreeDemo {
    New-Item -ItemType Directory -Path $SubtreeRemotes -Force | Out-Null
    $sharedBare = Join-Path $SubtreeRemotes "shared-lib.git"
    $extraBare = Join-Path $SubtreeRemotes "extra-lib.git"
    $pushBare = Join-Path $SubtreeRemotes "push-target.git"
    Invoke-GitCommon init --bare $sharedBare
    Invoke-GitCommon init --bare $extraBare
    Invoke-GitCommon init --bare $pushBare

    $sharedBuild = Join-Path $Build "subtree-shared"
    New-Item -ItemType Directory -Path $sharedBuild -Force | Out-Null
    Invoke-GitIn $sharedBuild init
    Set-RepoFile (Join-Path $sharedBuild "README.md") "# shared-lib`n`nReusable library imported as a Git subtree.`n"
    Set-RepoFile (Join-Path $sharedBuild "lib.rs") "pub fn version() -> &'static str { `"1.0.0`" }`n"
    Invoke-GitIn $sharedBuild add .
    Invoke-GitIn $sharedBuild commit -m "shared-lib: initial v1.0.0"
    Invoke-GitIn $sharedBuild tag shared-v1
    Invoke-GitIn $sharedBuild remote add origin $sharedBare
    Invoke-GitIn $sharedBuild push -u origin main
    Invoke-GitIn $sharedBuild push origin shared-v1

    $extraBuild = Join-Path $Build "subtree-extra"
    New-Item -ItemType Directory -Path $extraBuild -Force | Out-Null
    Invoke-GitIn $extraBuild init
    Set-RepoFile (Join-Path $extraBuild "README.md") "# extra-lib`n`nReady for Remote -> Subtree -> Add.`n"
    Set-RepoFile (Join-Path $extraBuild "extra.rs") "pub fn extra() -> i32 { 42 }`n"
    Invoke-GitIn $extraBuild add .
    Invoke-GitIn $extraBuild commit -m "extra-lib: initial commit"
    Invoke-GitIn $extraBuild remote add origin $extraBare
    Invoke-GitIn $extraBuild push -u origin main

    New-Item -ItemType Directory -Path $SubtreeDemo -Force | Out-Null
    Invoke-GitIn $SubtreeDemo init
    Invoke-GitIn $SubtreeDemo config user.name "Playground User"
    Invoke-GitIn $SubtreeDemo config user.email "playground@example.invalid"
    Set-RepoFile (Join-Path $SubtreeDemo "README.md") "# Subtree Demo`n`nClean repository for testing Remote -> Subtree (Add, Merge, Split, Reset, Push).`n"
    Set-RepoFile (Join-Path $SubtreeDemo "src\main.rs") "fn main() { println!(`"subtree demo`"); }`n"
    Invoke-GitIn $SubtreeDemo add .
    Invoke-GitIn $SubtreeDemo commit -m "initial: app scaffold"

    Invoke-GitIn $SubtreeDemo remote add shared-lib $sharedBare
    Invoke-GitIn $SubtreeDemo remote add extra-lib $extraBare
    Invoke-GitIn $SubtreeDemo remote add push-target $pushBare
    Invoke-GitIn $SubtreeDemo fetch shared-lib --tags
    Invoke-GitIn $SubtreeDemo fetch extra-lib

    Invoke-GitIn $SubtreeDemo subtree add --prefix=libs/shared --squash shared-lib main

    Set-RepoFile (Join-Path $SubtreeDemo "libs\shared\local_note.txt") "Local edit inside libs/shared for Split and Push testing.`n"
    Invoke-GitIn $SubtreeDemo add libs/shared/local_note.txt
    Invoke-GitIn $SubtreeDemo commit -m "libs/shared: add local note"

    # Advance upstream shared-lib to v2.0.0 so Merge has incoming changes
    Set-RepoFile (Join-Path $sharedBuild "lib.rs") "pub fn version() -> &'static str { `"2.0.0`" }`n"
    Set-RepoFile (Join-Path $sharedBuild "CHANGELOG.md") "## 2.0.0`n- Upstream update ready for Subtree Merge.`n"
    Invoke-GitIn $sharedBuild add .
    Invoke-GitIn $sharedBuild commit -m "shared-lib: release v2.0.0"
    Invoke-GitIn $sharedBuild push origin main
    Invoke-GitIn $SubtreeDemo fetch shared-lib

    Remove-Item -LiteralPath $Build -Recurse -Force -ErrorAction SilentlyContinue
}

New-SubtreeDemo

@"
Playground ready.

  Open in SannyGit:  $Work
  Subtree demo repo: $SubtreeDemo
  Bare remote:       $Remote
  Extra worktree:    $Worktree  (branch feature/widget)

Includes submodules (nested, LFS pack, deinitialized skin), Git LFS assets, branches,
tags, stash, conflict/demo, and a clean Subtree demo repo (libs/shared + remotes).
Submodule remotes: $SubRemotes
Subtree remotes:   $SubtreeRemotes
See tests/manual-playground/README.md in the SannyGit repo.

"@