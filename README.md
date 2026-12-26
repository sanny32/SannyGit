# SannyGit

A desktop Git client for Windows, Linux and macOS, built with Rust and egui and inspired by SmartGit.

![SannyGit main window](.github/assets/main-window.png)

Requires Rust 1.95+ and Git 2.36+ on `PATH`.

Supports:

- Repository creation, cloning, groups, and worktrees
- Status, diff, staging, and the index editor
- Discard and clean
- Stash save, apply, pop, drop, and rename
- Commit, amend, and undo
- AI commit messages, explanations, conflict solving, and tag suggestions (OpenAI-compatible providers, ChatGPT, or GitHub Copilot)
- History, blame, and investigate
- Branches, tags, merge, rebase, cherry-pick, revert, and bisect
- History rewrite: edit the message and author, modify, split, squash, and interactive rebase
- Git Flow
- Fetch, pull, push, and synchronize
- Submodules, subtrees, and Git LFS
- Pull requests on GitHub, GitLab, Bitbucket Cloud, Codeberg, and Gitea/Forgejo
- English and Russian

History loads in pages of 500 commits, up to 10,000. The journal filter covers loaded commits. Search Git looks through the full history and returns up to 500 commits. Azure DevOps and Bitbucket Server pull requests open in the browser.

## Build

The build scripts install missing dependencies and build in Release mode:

```sh
./build.sh                       # Linux / macOS
./build.sh --tests               # Include tests
./build.sh --install             # Build and install
./build.sh --install=/path       # Use a custom install prefix
```

On Windows:

```powershell
.\build.ps1
.\build.ps1 -Tests -Install
.\build.ps1 -InstallPrefix "C:\Apps\SannyGit"
```

On macOS, sign each build with the same Keychain certificate so access survives updates. The certificate must already be installed:

```sh
./build.sh --sign="Certificate name or SHA-1 identity" --install
```

Touch ID also needs `--keychain-profile=/path/SannyGit.provisionprofile`: a provisioning profile for `io.github.sanny32.SannyGit` that allows Keychain access.

## MIT License

Copyright 2026 Alexandr Ananev [mail@ananev.org]

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
