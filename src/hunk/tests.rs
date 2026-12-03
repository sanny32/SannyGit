use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};
use std::collections::BTreeSet;

fn commit_base(repo: &TempRepo, body: &str) {
    repo.write("file", body);
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
}

fn change_lines(patch: &str, text: &str) -> Vec<usize> {
    crate::diff::parse_unified_diff(patch)
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            line.text == text
                && matches!(
                    line.kind,
                    crate::models::DiffLineKind::Added | crate::models::DiffLineKind::Removed
                )
        })
        .map(|(index, _)| index)
        .collect()
}

fn apply_fragment(repo: &TempRepo, row: &str, chars: std::ops::Range<usize>, edit: DiffEdit) {
    let patch = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "file",
        ChangeKind::Modified,
        None,
        false,
    )
    .unwrap();
    let line = change_lines(&patch, row)[0];
    let request = prepare_fragment(
        "file",
        ChangeKind::Modified,
        &patch,
        &diff_edit::Fragment { line, chars },
        edit,
    )
    .unwrap();
    apply(&SYSTEM_GIT, &repo.0, &request).unwrap();
}

#[test]
fn fragment_operations_preserve_other_changes_and_missing_final_newline() {
    let repo = TempRepo::new();
    commit_base(&repo, "before\nname=кот; flag=off");
    repo.write("file", "before\nname=пёс; flag=yes");

    apply_fragment(&repo, "name=пёс; flag=yes", 5..8, DiffEdit::Stage);
    assert_eq!(repo.git(&["show", ":file"]), "before\nname=пёс; flag=off");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "before\nname=пёс; flag=yes"
    );

    apply_fragment(&repo, "name=пёс; flag=off", 5..6, DiffEdit::Unstage);
    assert_eq!(repo.git(&["show", ":file"]), "before\nname=кёс; flag=off");

    apply_fragment(&repo, "name=пёс; flag=yes", 15..18, DiffEdit::Discard);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "before\nname=пёс; flag=off"
    );
    assert_eq!(repo.git(&["show", ":file"]), "before\nname=кёс; flag=off");
}

#[test]
fn untracked_fragment_stage_and_discard_preserve_line_endings() {
    let repo = TempRepo::new();
    repo.write("file", "before\r\nselect me");
    let prepare = |edit| {
        let diff = crate::git::file_diff(
            &SYSTEM_GIT,
            &repo.0,
            "file",
            ChangeKind::Untracked,
            None,
            false,
        )
        .unwrap();
        let line = change_lines(&diff, "select me")[0];
        prepare_fragment(
            "file",
            ChangeKind::Untracked,
            &diff,
            &diff_edit::Fragment { line, chars: 0..6 },
            edit,
        )
        .unwrap()
    };
    apply(&SYSTEM_GIT, &repo.0, &prepare(DiffEdit::Discard)).unwrap();
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"before\r\n me"
    );
    repo.write("file", "before\r\nselect me");
    apply(&SYSTEM_GIT, &repo.0, &prepare(DiffEdit::Stage)).unwrap();
    assert_eq!(repo.git(&["show", ":file"]), "select");
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"before\r\nselect me"
    );
}

#[test]
fn inserting_a_fragment_after_an_unterminated_line_keeps_rows_separate() {
    let repo = TempRepo::new();
    commit_base(&repo, "before");
    repo.write("file", "before\nnew text");

    apply_fragment(&repo, "new text", 0..3, DiffEdit::Stage);

    assert_eq!(repo.git(&["show", ":file"]), "before\nnew");
}

#[test]
fn stage_unstage_and_discard_hunks_and_lines() {
    let repo = TempRepo::new();
    let mut base = String::new();
    for line in 1..=20 {
        base.push_str(&format!("line {line}\n"));
    }
    commit_base(&repo, &base);
    let mut edited = base.clone();
    edited = edited.replacen("line 2\n", "LINE 2\n", 1);
    edited = edited.replacen("line 18\n", "LINE 18\n", 1);
    repo.write("file", &edited);

    let patch = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "file",
        ChangeKind::Modified,
        None,
        false,
    )
    .unwrap();
    let second = change_lines(&patch, "line 18");
    let second_new = change_lines(&patch, "LINE 18");
    let mut hunk = second.clone();
    hunk.extend(second_new.iter().copied());
    let request = prepare(
        "file",
        ChangeKind::Modified,
        None,
        &patch,
        &hunk,
        DiffEdit::Stage,
    )
    .unwrap();
    apply(&SYSTEM_GIT, &repo.0, &request).unwrap();
    let staged = repo.git(&["diff", "--cached", "--", "file"]);
    assert!(staged.contains("+LINE 18"), "{staged}");
    assert!(!staged.contains("LINE 2"), "{staged}");
    let unstaged = repo.git(&["diff", "--", "file"]);
    assert!(unstaged.contains("+LINE 2"), "{unstaged}");
    assert!(!unstaged.contains("LINE 18"), "{unstaged}");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        edited
    );

    let staged_patch = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "file",
        ChangeKind::Modified,
        None,
        false,
    )
    .unwrap();
    let mut removal = change_lines(&staged_patch, "line 18");
    removal.extend(change_lines(&staged_patch, "LINE 18"));
    assert!(!removal.is_empty(), "{staged_patch}");
    let request = prepare(
        "file",
        ChangeKind::Modified,
        None,
        &staged_patch,
        &removal,
        DiffEdit::Unstage,
    )
    .unwrap();
    apply(&SYSTEM_GIT, &repo.0, &request).unwrap();
    assert!(
        repo.git(&["diff", "--cached"]).is_empty(),
        "index should be clean"
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        edited
    );

    let work = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "file",
        ChangeKind::Modified,
        None,
        false,
    )
    .unwrap();
    let mut discard_lines = change_lines(&work, "LINE 18");
    discard_lines.extend(change_lines(&work, "line 18"));
    let request = prepare(
        "file",
        ChangeKind::Modified,
        None,
        &work,
        &discard_lines,
        DiffEdit::Discard,
    )
    .unwrap();
    apply(&SYSTEM_GIT, &repo.0, &request).unwrap();
    let restored = std::fs::read_to_string(repo.0.join("file")).unwrap();
    assert!(restored.contains("line 18\n"), "{restored}");
    assert!(restored.contains("LINE 2\n"), "{restored}");
    assert!(repo.git(&["diff", "--cached"]).is_empty());
}

#[test]
fn staging_only_the_added_side_keeps_the_old_line_indexed() {
    let repo = TempRepo::new();
    commit_base(&repo, "one\ntwo\nthree\n");
    repo.write("file", "one\nTWO\nthree\n");
    let patch = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "file",
        ChangeKind::Modified,
        None,
        false,
    )
    .unwrap();
    let added = change_lines(&patch, "TWO");
    let request = prepare(
        "file",
        ChangeKind::Modified,
        None,
        &patch,
        &added,
        DiffEdit::Stage,
    )
    .unwrap();
    apply(&SYSTEM_GIT, &repo.0, &request).unwrap();
    assert_eq!(repo.git(&["show", ":file"]), "one\ntwo\nTWO\nthree\n");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "one\nTWO\nthree\n"
    );
}

#[test]
fn untracked_lines_can_be_staged_or_discarded() {
    let repo = TempRepo::new();
    commit_base(&repo, "tracked\n");
    repo.write("new", "one\ntwo\nthree\n");
    let patch = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "new",
        ChangeKind::Untracked,
        None,
        false,
    )
    .unwrap();
    let two = change_lines(&patch, "two");
    let request = prepare(
        "new",
        ChangeKind::Untracked,
        None,
        &patch,
        &two,
        DiffEdit::Stage,
    )
    .unwrap();
    apply(&SYSTEM_GIT, &repo.0, &request).unwrap();
    assert_eq!(repo.git(&["show", ":new"]), "two\n");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("new")).unwrap(),
        "one\ntwo\nthree\n"
    );

    let patch = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "new",
        ChangeKind::Untracked,
        None,
        false,
    )
    .unwrap();
    // The worktree file is still the full untracked file. Its preview is the
    // remaining unstaged lines plus the staged line as a separate section.
    let discard = change_lines(&patch, "three");
    assert!(!discard.is_empty(), "{patch}");
    let request = prepare(
        "new",
        ChangeKind::Untracked,
        None,
        &patch,
        &discard,
        DiffEdit::Discard,
    )
    .unwrap();
    apply(&SYSTEM_GIT, &repo.0, &request).unwrap();
    assert_eq!(
        std::fs::read_to_string(repo.0.join("new")).unwrap(),
        "one\ntwo\n"
    );
    assert_eq!(repo.git(&["show", ":new"]), "two\n");
}

#[test]
fn a_stale_diff_is_rejected_without_writes() {
    let repo = TempRepo::new();
    commit_base(&repo, "one\ntwo\n");
    repo.write("file", "one\nTWO\n");
    let patch = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "file",
        ChangeKind::Modified,
        None,
        false,
    )
    .unwrap();
    let added = change_lines(&patch, "TWO");
    let mut prepared = prepare(
        "file",
        ChangeKind::Modified,
        None,
        &patch,
        &added,
        DiffEdit::Stage,
    )
    .unwrap();
    repo.write("file", "one\nchanged again\n");
    let error = apply(&SYSTEM_GIT, &repo.0, &prepared).unwrap_err();
    assert!(error.contains("diff changed"), "{error}");
    assert!(repo.git(&["diff", "--cached"]).is_empty());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "one\nchanged again\n"
    );
    prepared.expected_diff.clear();
    let _ = BTreeSet::<usize>::new();
}
