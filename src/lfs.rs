//! Git LFS inspection, status, and pattern tracking backend. No UI rendering.
use std::{collections::HashSet, fs, path::Path};

use crate::git::{self, GitContext};

const GITATTRIBUTES_LIMIT: u64 = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LfsTrackRule {
    pub pattern: String,
    pub source: String,
    pub lockable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfsObjectState {
    Present,
    Pointer,
}

impl LfsObjectState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Present => "Downloaded",
            Self::Pointer => "Pointer",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LfsTrackedFile {
    pub oid: String,
    pub path: String,
    pub state: LfsObjectState,
    pub size: Option<String>,
}

impl LfsTrackedFile {
    pub fn short_oid(&self) -> &str {
        let len = self.oid.len().min(10);
        &self.oid[..len]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LfsStatusEntry {
    pub index_status: char,
    pub worktree_status: char,
    pub path: String,
}

impl LfsStatusEntry {
    pub fn code(&self) -> String {
        let mut code = String::with_capacity(2);
        code.push(self.index_status);
        code.push(self.worktree_status);
        code
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LfsOverview {
    pub installed: bool,
    pub version: Option<String>,
    pub filter_configured: bool,
    pub tracked_patterns: Vec<LfsTrackRule>,
    pub status_entries: Vec<LfsStatusEntry>,
    pub tracked_files: Vec<LfsTrackedFile>,
}

pub fn inspect(git: &GitContext, root: &Path) -> Result<LfsOverview, String> {
    let config = git::run(git, root, &["config", "--null", "--list"])?;
    let filter_configured = has_lfs_filter_config(&config);
    let root_rules = read_root_gitattributes(root);
    let version = probe_version(git, root);
    let Some(version) = version else {
        return Ok(LfsOverview {
            installed: false,
            version: None,
            filter_configured,
            tracked_patterns: root_rules,
            status_entries: Vec::new(),
            tracked_files: Vec::new(),
        });
    };

    let track_output = git::text(git::run(git, root, &["lfs", "track"])?)?;
    let mut tracked_patterns = parse_track_output(&track_output);
    let lockable_root: HashSet<&str> = root_rules
        .iter()
        .filter(|rule| rule.lockable)
        .map(|rule| rule.pattern.as_str())
        .collect();
    for rule in &mut tracked_patterns {
        if rule.source == ".gitattributes" && lockable_root.contains(rule.pattern.as_str()) {
            rule.lockable = true;
        }
    }

    let head_exists = git::run(git, root, &["rev-parse", "--verify", "HEAD^{commit}"]).is_ok();
    let status_entries = match git::run(git, root, &["lfs", "status", "--porcelain"]) {
        Ok(bytes) => parse_status_porcelain(&git::text(bytes)?),
        Err(_) if !head_exists => Vec::new(),
        Err(error) => return Err(error),
    };
    let tracked_files = if head_exists {
        let ls_output = git::text(git::run(
            git,
            root,
            &["lfs", "ls-files", "--long", "--size"],
        )?)?;
        parse_ls_files(&ls_output)
    } else {
        Vec::new()
    };

    Ok(LfsOverview {
        installed: true,
        version: Some(version),
        filter_configured,
        tracked_patterns,
        status_entries,
        tracked_files,
    })
}

pub fn install_local(git: &GitContext, root: &Path) -> Result<(), String> {
    git::run(git, root, &["lfs", "install", "--local"]).map(|_| ())
}

pub fn track(git: &GitContext, root: &Path, pattern: &str) -> Result<(), String> {
    let pattern = validate_pattern(pattern)?;
    git::run(git, root, &["lfs", "track", "--", pattern]).map(|_| ())
}

pub fn untrack(git: &GitContext, root: &Path, pattern: &str) -> Result<(), String> {
    let pattern = validate_pattern(pattern)?;
    git::run(git, root, &["lfs", "untrack", "--", pattern]).map(|_| ())
}

pub fn suggest_pattern_for_path(path: &str) -> String {
    let normalized = path.trim().replace('\\', "/");
    let file_name = Path::new(&normalized)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(normalized.as_str());
    if let Some((stem, ext)) = file_name.rsplit_once('.') {
        if !stem.is_empty() && !ext.is_empty() && !ext.chars().any(char::is_whitespace) {
            return format!("*.{ext}");
        }
    }
    normalized
}

fn probe_version(git: &GitContext, root: &Path) -> Option<String> {
    let bytes = git::run(git, root, &["lfs", "version"]).ok()?;
    let text = git::text(bytes).ok()?;
    let line = text.lines().next()?.trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_owned())
    }
}

fn validate_pattern(pattern: &str) -> Result<&str, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err("Enter a file path or pattern to track with Git LFS.".into());
    }
    if pattern.starts_with('-') || pattern.chars().any(char::is_control) {
        return Err("Invalid Git LFS tracking pattern.".into());
    }
    Ok(pattern)
}

fn has_lfs_filter_config(bytes: &[u8]) -> bool {
    let mut process = false;
    let mut clean = false;
    let mut smudge = false;
    for record in bytes.split(|&byte| byte == 0) {
        if record.is_empty() {
            continue;
        }
        let Some(split) = record.iter().position(|&byte| byte == b'\n') else {
            continue;
        };
        let Ok(key) = std::str::from_utf8(&record[..split]) else {
            continue;
        };
        let Ok(value) = std::str::from_utf8(&record[split + 1..]) else {
            continue;
        };
        let configured = !value.trim().is_empty();
        match key {
            "filter.lfs.process" => process = configured,
            "filter.lfs.clean" => clean = configured,
            "filter.lfs.smudge" => smudge = configured,
            _ => {}
        }
    }
    process || clean || smudge
}

fn read_root_gitattributes(root: &Path) -> Vec<LfsTrackRule> {
    let path = root.join(".gitattributes");
    let Ok(metadata) = fs::symlink_metadata(&path) else {
        return Vec::new();
    };
    if !metadata.is_file() || metadata.len() > GITATTRIBUTES_LIMIT {
        return Vec::new();
    }
    let Ok(content) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    parse_gitattributes(&content, ".gitattributes")
}

fn parse_gitattributes(content: &str, source: &str) -> Vec<LfsTrackRule> {
    let mut rules = Vec::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((pattern, attrs)) = split_gitattributes_line(line) else {
            continue;
        };
        let mut is_lfs = false;
        let mut lockable = false;
        for token in attrs.split_whitespace() {
            if token == "filter=lfs" {
                is_lfs = true;
            } else if token == "lockable" {
                lockable = true;
            }
        }
        if is_lfs {
            rules.push(LfsTrackRule {
                pattern: pattern.replace("[[:space:]]", " "),
                source: source.to_owned(),
                lockable,
            });
        }
    }
    rules
}

fn split_gitattributes_line(line: &str) -> Option<(String, &str)> {
    if let Some(rest) = line.strip_prefix('"') {
        let mut pattern = String::new();
        let mut escaped = false;
        for (idx, ch) in rest.char_indices() {
            if escaped {
                pattern.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                let attrs = rest[idx + 1..].trim();
                return (!pattern.is_empty() && !attrs.is_empty()).then_some((pattern, attrs));
            } else {
                pattern.push(ch);
            }
        }
        None
    } else {
        let split = line.find(char::is_whitespace)?;
        let pattern = &line[..split];
        let attrs = line[split..].trim();
        (!pattern.is_empty() && !attrs.is_empty()).then_some((pattern.to_owned(), attrs))
    }
}

fn parse_track_output(output: &str) -> Vec<LfsTrackRule> {
    let mut rules = Vec::new();
    let mut in_tracked_section = true;
    for raw_line in output.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("Listing tracked") {
            in_tracked_section = true;
            continue;
        }
        if trimmed.starts_with("Listing excluded") {
            in_tracked_section = false;
            continue;
        }
        if !in_tracked_section {
            continue;
        }
        if !raw_line.starts_with(' ') && !raw_line.starts_with('\t') {
            continue;
        }
        let (pattern, source) = match trimmed.rsplit_once(" (") {
            Some((pattern, rest)) if rest.ends_with(')') => {
                (pattern.trim(), rest.trim_end_matches(')').trim())
            }
            _ => (trimmed, ".gitattributes"),
        };
        if !pattern.is_empty() {
            rules.push(LfsTrackRule {
                pattern: pattern.to_owned(),
                source: source.to_owned(),
                lockable: false,
            });
        }
    }
    rules
}

fn parse_status_porcelain(output: &str) -> Vec<LfsStatusEntry> {
    let mut entries = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim_end_matches('\r');
        let mut chars = line.chars();
        let Some(index_status) = chars.next() else {
            continue;
        };
        let Some(worktree_status) = chars.next() else {
            continue;
        };
        if chars.next() != Some(' ') {
            continue;
        }
        let path = chars.as_str().trim();
        if path.is_empty() {
            continue;
        }
        entries.push(LfsStatusEntry {
            index_status,
            worktree_status,
            path: path.to_owned(),
        });
    }
    entries
}

fn parse_ls_files(output: &str) -> Vec<LfsTrackedFile> {
    let mut files = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim_end_matches('\r');
        let Some((oid, rest)) = line.split_once(' ') else {
            continue;
        };
        if oid.len() < 7 || !oid.chars().all(|ch| ch.is_ascii_hexdigit()) {
            continue;
        }
        let Some((marker, rest)) = rest.split_once(' ') else {
            continue;
        };
        let state = match marker {
            "*" => LfsObjectState::Present,
            "-" => LfsObjectState::Pointer,
            _ => continue,
        };
        let rest = rest.trim();
        if rest.is_empty() {
            continue;
        }
        let (path, size) = split_trailing_size(rest);
        if path.is_empty() {
            continue;
        }
        files.push(LfsTrackedFile {
            oid: oid.to_owned(),
            path: path.to_owned(),
            state,
            size: size.map(str::to_owned),
        });
    }
    files
}

fn split_trailing_size(value: &str) -> (&str, Option<&str>) {
    let Some((prefix, suffix)) = value.rsplit_once(" (") else {
        return (value, None);
    };
    let Some(inner) = suffix.strip_suffix(')') else {
        return (value, None);
    };
    if is_lfs_human_size(inner) && !prefix.is_empty() {
        (prefix, Some(inner))
    } else {
        (value, None)
    }
}

fn is_lfs_human_size(text: &str) -> bool {
    let Some((number, unit)) = text.split_once(' ') else {
        return false;
    };
    let valid_number = !number.is_empty()
        && number.chars().filter(|&ch| ch == '.').count() <= 1
        && number.chars().all(|ch| ch.is_ascii_digit() || ch == '.');
    let valid_unit = matches!(
        unit,
        "B" | "KB" | "MB" | "GB" | "TB" | "PB" | "KiB" | "MiB" | "GiB" | "TiB" | "PiB"
    );
    valid_number && valid_unit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempRepo, SYSTEM_GIT};

    #[test]
    fn parses_track_output_and_ignores_excluded_section() {
        let output = "\
Listing tracked patterns
    *.psd (.gitattributes)
    assets/video/*.mp4 (assets/.gitattributes)
    spaced file.bin (.gitattributes)
Listing excluded patterns
    assets/small.psd (.gitattributes)
";
        let rules = parse_track_output(output);
        assert_eq!(
            rules,
            vec![
                LfsTrackRule {
                    pattern: "*.psd".into(),
                    source: ".gitattributes".into(),
                    lockable: false,
                },
                LfsTrackRule {
                    pattern: "assets/video/*.mp4".into(),
                    source: "assets/.gitattributes".into(),
                    lockable: false,
                },
                LfsTrackRule {
                    pattern: "spaced file.bin".into(),
                    source: ".gitattributes".into(),
                    lockable: false,
                },
            ]
        );
    }

    #[test]
    fn parses_gitattributes_with_lockable_and_spaces() {
        let attrs = "\
# comment
*.txt text
*.psd filter=lfs diff=lfs merge=lfs -text lockable
my[[:space:]]file.bin filter=lfs diff=lfs merge=lfs -text
\"quoted path.dat\" filter=lfs diff=lfs merge=lfs -text
";
        let rules = parse_gitattributes(attrs, ".gitattributes");
        assert_eq!(
            rules,
            vec![
                LfsTrackRule {
                    pattern: "*.psd".into(),
                    source: ".gitattributes".into(),
                    lockable: true,
                },
                LfsTrackRule {
                    pattern: "my file.bin".into(),
                    source: ".gitattributes".into(),
                    lockable: false,
                },
                LfsTrackRule {
                    pattern: "quoted path.dat".into(),
                    source: ".gitattributes".into(),
                    lockable: false,
                },
            ]
        );
    }

    #[test]
    fn parses_status_porcelain_and_ls_files_with_sizes_and_parentheses() {
        let status = "M  assets/hero.psd\n A docs/guide.pdf\nR  old.bin -> new.bin\n?? raw.dat\n";
        assert_eq!(
            parse_status_porcelain(status),
            vec![
                LfsStatusEntry {
                    index_status: 'M',
                    worktree_status: ' ',
                    path: "assets/hero.psd".into(),
                },
                LfsStatusEntry {
                    index_status: ' ',
                    worktree_status: 'A',
                    path: "docs/guide.pdf".into(),
                },
                LfsStatusEntry {
                    index_status: 'R',
                    worktree_status: ' ',
                    path: "old.bin -> new.bin".into(),
                },
                LfsStatusEntry {
                    index_status: '?',
                    worktree_status: '?',
                    path: "raw.dat".into(),
                },
            ]
        );

        let ls = "\
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef * assets/hero (final).psd (12.5 MB)
fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210 - videos/demo (draft).mp4
";
        assert_eq!(
            parse_ls_files(ls),
            vec![
                LfsTrackedFile {
                    oid: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
                    path: "assets/hero (final).psd".into(),
                    state: LfsObjectState::Present,
                    size: Some("12.5 MB".into()),
                },
                LfsTrackedFile {
                    oid: "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210".into(),
                    path: "videos/demo (draft).mp4".into(),
                    state: LfsObjectState::Pointer,
                    size: None,
                },
            ]
        );
    }

    #[test]
    fn validates_patterns_and_suggests_extension_glob() {
        assert_eq!(validate_pattern(" *.psd ").unwrap(), "*.psd");
        assert!(validate_pattern("").is_err());
        assert!(validate_pattern("   ").is_err());
        assert!(validate_pattern("--lockable").is_err());
        assert!(validate_pattern("foo\nbar").is_err());

        assert_eq!(suggest_pattern_for_path("assets/models/hero.fbx"), "*.fbx");
        assert_eq!(suggest_pattern_for_path("archive.tar.gz"), "*.gz");
        assert_eq!(suggest_pattern_for_path("Makefile"), "Makefile");
        assert_eq!(suggest_pattern_for_path(".env"), ".env");
    }

    #[test]
    fn detects_filter_config_in_null_delimited_output() {
        let configured = b"user.name\nAlice\0filter.lfs.process\ngit-lfs filter-process\0";
        assert!(has_lfs_filter_config(configured));
        let empty = b"user.name\nAlice\0filter.lfs.clean\n\0";
        assert!(!has_lfs_filter_config(empty));
    }

    #[test]
    fn inspect_reads_gitattributes_gracefully_even_without_git_lfs() {
        let repo = TempRepo::new();
        repo.write(
            ".gitattributes",
            "*.psd filter=lfs diff=lfs merge=lfs -text lockable\n",
        );
        repo.git(&["add", ".gitattributes"]);
        repo.git(&["commit", "-m", "add gitattributes"]);

        let overview = inspect(&SYSTEM_GIT, &repo.0).unwrap();
        assert!(overview
            .tracked_patterns
            .iter()
            .any(|rule| rule.pattern == "*.psd" && rule.lockable));
    }

    #[cfg(unix)]
    #[test]
    fn end_to_end_inspect_install_track_and_untrack_with_git_wrapper() {
        use std::os::unix::fs::PermissionsExt;

        let repo = TempRepo::new();
        repo.write("README.md", "hello\n");
        repo.git(&["add", "README.md"]);
        repo.git(&["commit", "-m", "initial"]);

        let real_git = crate::git::find_executable().expect("git in PATH");
        let wrapper_repo = TempRepo::new();
        let wrapper = wrapper_repo.0.join("git-wrapper");
        let script = format!(
            r#"#!/bin/sh
export GIT_CONFIG_GLOBAL=/dev/null
export GIT_CONFIG_SYSTEM=/dev/null
found_lfs=0
while [ "$#" -gt 0 ]; do
    case "$1" in
        --no-pager|--no-optional-locks)
            shift
            ;;
        -c)
            shift 2
            ;;
        lfs)
            found_lfs=1
            shift
            break
            ;;
        *)
            break
            ;;
    esac
done
if [ "$found_lfs" -eq 1 ]; then
    sub="$1"
    shift
    case "$sub" in
        version)
            echo "git-lfs/3.5.1 (test)"
            exit 0
            ;;
        install)
            "{git}" config --local filter.lfs.process "git-lfs filter-process"
            exit 0
            ;;
        track)
            if [ "$#" -eq 0 ]; then
                echo "Listing tracked patterns"
                if [ -f .gitattributes ]; then
                    while IFS= read -r line; do
                        case "$line" in
                            *"filter=lfs"*)
                                pat=$(printf '%s\n' "$line" | awk '{{print $1}}')
                                echo "    $pat (.gitattributes)"
                                ;;
                        esac
                    done < .gitattributes
                fi
                echo "Listing excluded patterns"
                exit 0
            fi
            if [ "$1" = "--" ]; then shift; fi
            printf '%s filter=lfs diff=lfs merge=lfs -text\n' "$1" >> .gitattributes
            exit 0
            ;;
        untrack)
            if [ "$1" = "--" ]; then shift; fi
            if [ -f .gitattributes ]; then
                grep -v -F "$1 filter=lfs" .gitattributes > .gitattributes.tmp || true
                mv .gitattributes.tmp .gitattributes
            fi
            exit 0
            ;;
        status)
            echo "M  assets/hero.psd"
            exit 0
            ;;
        ls-files)
            echo "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef * assets/hero.psd (4.2 MB)"
            exit 0
            ;;
    esac
fi
exec "{git}" "$@"
"#,
            git = real_git.display()
        );
        fs::write(&wrapper, script).unwrap();
        let mut perms = fs::metadata(&wrapper).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&wrapper, perms).unwrap();

        let fake_git = GitContext::new(wrapper.to_string_lossy().into_owned());

        let before = inspect(&fake_git, &repo.0).unwrap();
        assert!(before.installed);
        assert_eq!(before.version.as_deref(), Some("git-lfs/3.5.1 (test)"));
        assert!(!before.filter_configured);
        assert!(before.tracked_patterns.is_empty());
        assert_eq!(before.status_entries.len(), 1);
        assert_eq!(before.status_entries[0].path, "assets/hero.psd");
        assert_eq!(before.tracked_files.len(), 1);
        assert_eq!(before.tracked_files[0].state, LfsObjectState::Present);
        assert_eq!(before.tracked_files[0].size.as_deref(), Some("4.2 MB"));

        install_local(&fake_git, &repo.0).unwrap();
        track(&fake_git, &repo.0, "*.psd").unwrap();
        let after_track = inspect(&fake_git, &repo.0).unwrap();
        assert!(after_track.filter_configured);
        assert_eq!(after_track.tracked_patterns.len(), 1);
        assert_eq!(after_track.tracked_patterns[0].pattern, "*.psd");

        untrack(&fake_git, &repo.0, "*.psd").unwrap();
        let after_untrack = inspect(&fake_git, &repo.0).unwrap();
        assert!(after_untrack.tracked_patterns.is_empty());
    }
}
