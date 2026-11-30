use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

#[test]
fn parses_track_output_and_ignores_excluded_section() {
    let output = "\
Listing tracked patterns
    *.psd [lockable] (.gitattributes)
    assets/video/*.mp4 (assets/.gitattributes)
    assets/models/*.fbx [lockable] (assets/.gitattributes)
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
                lockable: true,
            },
            LfsTrackRule {
                pattern: "assets/video/*.mp4".into(),
                source: "assets/.gitattributes".into(),
                lockable: false,
            },
            LfsTrackRule {
                pattern: "assets/models/*.fbx".into(),
                source: "assets/.gitattributes".into(),
                lockable: true,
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
fn parses_track_json_and_ignores_excluded_entries() {
    let json = r#"{
            "patterns": [
                {"pattern": "*.psd", "source": ".gitattributes", "lockable": true, "tracked": true},
                {"pattern": "assets/video/*.mp4", "source": "assets/.gitattributes", "lockable": false, "tracked": true},
                {"pattern": "assets/small.psd", "source": ".gitattributes", "lockable": false, "tracked": false}
            ]
        }"#;
    assert_eq!(
        parse_track_json(json),
        Some(vec![
            LfsTrackRule {
                pattern: "*.psd".into(),
                source: ".gitattributes".into(),
                lockable: true,
            },
            LfsTrackRule {
                pattern: "assets/video/*.mp4".into(),
                source: "assets/.gitattributes".into(),
                lockable: false,
            },
        ])
    );
    assert_eq!(parse_track_json(r#"{"patterns":[]}"#), Some(Vec::new()));
    assert_eq!(parse_track_json(""), None);
    assert_eq!(parse_track_json("not json"), None);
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
    assert_eq!(
        shared_extension_pattern(&["a/one.psd".into(), "b/two.psd".into()]),
        Some("*.psd".into())
    );
    assert_eq!(
        shared_extension_pattern(&["a/one.psd".into(), "b/two.png".into()]),
        None
    );
    assert_eq!(shared_extension_pattern(&[]), None);
}

#[test]
fn parses_local_locks_json() {
    let json = r#"[
            {"id":"101","path":"assets\\hero.psd","owner":{"name":"Alice"},"locked_at":"2026-11-29T10:00:00Z"},
            {"id":"102","path":"docs/manual.pdf"}
        ]"#;
    assert_eq!(
        parse_locks_json(json),
        vec![
            LfsLockEntry {
                id: "101".into(),
                path: "assets/hero.psd".into(),
                owner: "Alice".into(),
                locked_at: "2026-11-29T10:00:00Z".into(),
            },
            LfsLockEntry {
                id: "102".into(),
                path: "docs/manual.pdf".into(),
                owner: String::new(),
                locked_at: String::new(),
            },
        ]
    );
    assert!(parse_locks_json("[]").is_empty());
    assert!(parse_locks_json("null").is_empty());
    assert!(parse_locks_json("not json").is_empty());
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
    assert!(overview.repo_configured);
    assert!(overview
        .tracked_patterns
        .iter()
        .any(|rule| rule.pattern == "*.psd" && rule.lockable));
}

#[cfg(unix)]
#[test]
fn end_to_end_smartgit_lfs_operations_with_git_wrapper() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let repo = TempRepo::new();
    repo.write("README.md", "hello\n");
    std::fs::create_dir_all(repo.0.join("assets")).unwrap();
    repo.write("assets/hero.psd", "binary\n");
    repo.git(&["add", "README.md", "assets/hero.psd"]);
    repo.git(&["commit", "-m", "initial"]);

    let real_git = crate::git::find_executable().expect("git in PATH");
    let wrapper_repo = TempRepo::new();
    let wrapper = wrapper_repo.0.join("git-wrapper");
    let log_file = wrapper_repo.0.join("lfs-calls.log");
    let locks_file = wrapper_repo.0.join("locks.txt");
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
    printf '%s %s\n' "$sub" "$*" >> "{log}"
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
            if [ "$#" -eq 1 ] && [ "$1" = "--json" ]; then
                printf '{{"patterns":['
                if [ -f .gitattributes ]; then
                    first=1
                    while IFS= read -r line; do
                        case "$line" in
                            *"filter=lfs"*)
                                pat=$(printf '%s\n' "$line" | awk '{{print $1}}')
                                lockable=false
                                case "$line" in
                                    *" lockable"*) lockable=true ;;
                                esac
                                if [ "$first" -eq 0 ]; then printf ','; fi
                                first=0
                                printf '{{"pattern":"%s","source":".gitattributes","lockable":%s,"tracked":true}}' "$pat" "$lockable"
                                ;;
                        esac
                    done < .gitattributes
                fi
                printf ']}}\n'
                exit 0
            fi
            if [ "$#" -eq 0 ]; then
                echo "Listing tracked patterns"
                if [ -f .gitattributes ]; then
                    while IFS= read -r line; do
                        case "$line" in
                            *"filter=lfs"*)
                                pat=$(printf '%s\n' "$line" | awk '{{print $1}}')
                                case "$line" in
                                    *" lockable"*)
                                        echo "    $pat [lockable] (.gitattributes)"
                                        ;;
                                    *)
                                        echo "    $pat (.gitattributes)"
                                        ;;
                                esac
                                ;;
                        esac
                    done < .gitattributes
                fi
                echo "Listing excluded patterns"
                exit 0
            fi
            extra=""
            while [ "$#" -gt 0 ]; do
                case "$1" in
                    --lockable)
                        extra=" lockable"
                        shift
                        ;;
                    --)
                        shift
                        break
                        ;;
                    *)
                        break
                        ;;
                esac
            done
            for pat in "$@"; do
                printf '%s filter=lfs diff=lfs merge=lfs -text%s\n' "$pat" "$extra" >> .gitattributes
            done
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
        lock)
            if [ "$1" = "--" ]; then shift; fi
            printf '%s\n' "$1" >> "{locks}"
            echo "Locked $1"
            exit 0
            ;;
        unlock)
            if [ "$1" = "--force" ]; then shift; fi
            if [ "$1" = "--" ]; then shift; fi
            if [ -f "{locks}" ]; then
                grep -v -F -x "$1" "{locks}" > "{locks}.tmp" || true
                mv "{locks}.tmp" "{locks}"
            fi
            echo "Unlocked $1"
            exit 0
            ;;
        locks)
            if [ -f "{locks}" ] && [ -s "{locks}" ]; then
                printf '['
                first=1
                while IFS= read -r path; do
                    if [ "$first" -eq 0 ]; then printf ','; fi
                    first=0
                    printf '{{"id":"1","path":"%s","owner":{{"name":"Alice"}},"locked_at":"2026-11-29T10:00:00Z"}}' "$path"
                done < "{locks}"
                printf ']\n'
            else
                echo '[]'
            fi
            exit 0
            ;;
        prune)
            case " $* " in
                *" --dry-run "*)
                    echo "4 local objects, 2 retained, done."
                    echo "2 files would be pruned (12.5 MB)"
                    ;;
                *)
                    echo "4 local objects, 2 retained, done."
                    echo "Deleting objects: 100% (2/2), done."
                    ;;
            esac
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
        git = real_git.display(),
        log = log_file.display(),
        locks = locks_file.display(),
    );
    fs::write(&wrapper, script).unwrap();
    let mut perms = fs::metadata(&wrapper).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&wrapper, perms).unwrap();

    let fake_git = GitContext::new(wrapper.to_string_lossy().into_owned());
    let cancel = AtomicBool::new(false);

    let before_avail = availability(&fake_git, &repo.0).unwrap();
    assert!(before_avail.cli_installed);
    assert!(!before_avail.repo_configured);
    assert!(before_avail.locked_paths.is_empty());

    let before = inspect(&fake_git, &repo.0).unwrap();
    assert!(before.installed);
    assert_eq!(before.version.as_deref(), Some("git-lfs/3.5.1 (test)"));
    assert!(!before.filter_configured);
    assert!(!before.repo_configured);
    assert!(before.tracked_patterns.is_empty());
    assert_eq!(before.status_entries.len(), 1);
    assert_eq!(before.status_entries[0].path, "assets/hero.psd");
    assert_eq!(before.tracked_files.len(), 1);
    assert_eq!(before.tracked_files[0].state, LfsObjectState::Present);
    assert_eq!(before.tracked_files[0].size.as_deref(), Some("4.2 MB"));

    install_local_with_options(
        &fake_git,
        &repo.0,
        InstallOptions {
            force: true,
            skip_smudge: true,
        },
    )
    .unwrap();
    let after_install = availability(&fake_git, &repo.0).unwrap();
    assert!(after_install.repo_configured);

    track_patterns(
        &fake_git,
        &repo.0,
        &["*.psd".into()],
        TrackOptions { lockable: true },
    )
    .unwrap();
    let after_track = inspect(&fake_git, &repo.0).unwrap();
    assert!(after_track.filter_configured);
    assert!(after_track.repo_configured);
    assert_eq!(after_track.tracked_patterns.len(), 1);
    assert_eq!(after_track.tracked_patterns[0].pattern, "*.psd");
    assert!(after_track.tracked_patterns[0].lockable);

    assert_eq!(
        lock_files(&fake_git, &repo.0, &["assets/hero.psd".into()], &cancel).unwrap(),
        1
    );
    let after_lock = availability(&fake_git, &repo.0).unwrap();
    assert!(after_lock.locked_paths.contains("assets/hero.psd"));

    assert_eq!(
        unlock_files(
            &fake_git,
            &repo.0,
            &["assets/hero.psd".into()],
            false,
            &cancel
        )
        .unwrap(),
        1
    );
    let after_unlock = availability(&fake_git, &repo.0).unwrap();
    assert!(!after_unlock.locked_paths.contains("assets/hero.psd"));

    let dry_run = preview_prune(&fake_git, &repo.0, true, &cancel).unwrap();
    assert!(dry_run.contains("2 files would be pruned (12.5 MB)"));

    let pruned = prune(
        &fake_git,
        &repo.0,
        PruneOptions {
            recent: true,
            verify_remote: true,
        },
        &cancel,
    )
    .unwrap();
    assert!(pruned.contains("Deleting objects"));

    untrack(&fake_git, &repo.0, "*.psd").unwrap();
    let after_untrack = inspect(&fake_git, &repo.0).unwrap();
    assert!(after_untrack.tracked_patterns.is_empty());

    let log = fs::read_to_string(&log_file).unwrap();
    assert!(log.contains("install --local --force --skip-smudge"));
    assert!(log.contains("track --lockable -- *.psd"));
    assert!(log.contains("lock -- assets/hero.psd"));
    assert!(log.contains("unlock -- assets/hero.psd"));
    assert!(log.contains("prune --dry-run --recent"));
    assert!(log.contains("prune --recent --verify-remote"));
}

#[cfg(unix)]
#[test]
fn inspect_falls_back_to_plain_text_track_with_lockable_marker() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let repo = TempRepo::new();
    repo.write(
        ".gitattributes",
        "*.psd filter=lfs diff=lfs merge=lfs -text lockable\n",
    );
    repo.git(&["add", ".gitattributes"]);
    repo.git(&["commit", "-m", "add gitattributes"]);

    let real_git = crate::git::find_executable().expect("git in PATH");
    let wrapper_repo = TempRepo::new();
    let wrapper = wrapper_repo.0.join("git-wrapper-legacy-lfs");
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
            echo "git-lfs/3.0.2 (legacy-test)"
            exit 0
            ;;
        track)
            if [ "$#" -gt 0 ]; then
                echo "Error: unknown flag: $1" >&2
                exit 1
            fi
            echo "Listing tracked patterns"
            echo "    *.psd [lockable] (.gitattributes)"
            echo "    assets/*.bin [lockable] (assets/.gitattributes)"
            echo "Listing excluded patterns"
            exit 0
            ;;
        status|ls-files)
            exit 0
            ;;
        locks)
            echo '[]'
            exit 0
            ;;
    esac
fi
exec "{git}" "$@"
"#,
        git = real_git.display(),
    );
    fs::write(&wrapper, script).unwrap();
    let mut perms = fs::metadata(&wrapper).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&wrapper, perms).unwrap();

    let legacy_git = GitContext::new(wrapper.to_string_lossy().into_owned());
    let overview = inspect(&legacy_git, &repo.0).unwrap();
    assert!(overview.installed);
    assert!(overview.repo_configured);
    assert_eq!(
        overview.tracked_patterns,
        vec![
            LfsTrackRule {
                pattern: "*.psd".into(),
                source: ".gitattributes".into(),
                lockable: true,
            },
            LfsTrackRule {
                pattern: "assets/*.bin".into(),
                source: "assets/.gitattributes".into(),
                lockable: true,
            },
        ]
    );
}
