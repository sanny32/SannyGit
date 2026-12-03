use super::*;
use crate::diff::parse_unified_diff;

fn lines(patch: &str) -> Vec<DiffLine> {
    parse_unified_diff(patch)
}

fn indexes(lines: &[DiffLine], text: &str) -> BTreeSet<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.text == text)
        .map(|(index, _)| index)
        .collect()
}

const REPLACEMENT: &str = "\
Working tree changes (index → working tree)
diff --git a/file b/file
index 1111111..2222222 100644
--- a/file
+++ b/file
@@ -1,3 +1,3 @@ context
 one
-two
+TWO
 three
";

#[test]
fn line_range_filters_context_and_stops_at_section_boundaries() {
    let preview = lines(&format!(
        "{REPLACEMENT}Staged changes\n{}",
        REPLACEMENT.lines().skip(1).collect::<Vec<_>>().join("\n")
    ));
    let removed = indexes(&preview, "two");
    let added = indexes(&preview, "TWO");
    let first = *removed.first().unwrap();
    let last = *added.first().unwrap();
    assert_eq!(
        line_range(&preview, last + 1, first - 1),
        Some(BTreeSet::from([first, last]))
    );
    assert_eq!(line_range(&preview, first, *added.last().unwrap()), None);
}

#[test]
fn content_markers_do_not_split_hunks_or_change_areas() {
    for text in [
        "diff --git a/other b/other",
        "Staged changes",
        "Working tree changes",
        "Conflict:",
        "Untracked file",
    ] {
        let input = format!("Working tree changes\ndiff --git a/file b/file\n--- a/file\n+++ b/file\n@@ -1 +1 @@\n-{text}\n+replacement\n");
        let lines = lines(&input);
        let selected = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.kind == DiffLineKind::Removed)
            .map(|(index, _)| index)
            .collect();
        assert_eq!(hunk_changes(&lines, 4).len(), 2);
        let PatchPlan::Apply(patch) = partial_patch(&lines, &selected, DiffEdit::Stage).unwrap()
        else {
            panic!("expected a patch");
        };
        assert!(patch.contains(&format!("-{text}\n")), "{patch}");
    }
}

#[test]
fn untracked_content_markers_remain_file_contents() {
    let input = "Untracked file\n+++ file\n+Staged changes\n+Conflict:\n+diff --git a/file b/file\n+Untracked file\n";
    let lines = lines(input);
    assert_eq!(untracked_added(&lines).len(), 4);
    let PatchPlan::Apply(patch) =
        partial_patch(&lines, &indexes(&lines, "Conflict:"), DiffEdit::Stage).unwrap()
    else {
        panic!("expected a patch");
    };
    assert!(patch.ends_with("+Conflict:\n"));
}

#[test]
fn partial_edits_preserve_function_context_in_hunk_headers() {
    for suffix in [" fn f() -> i32", " +99 -88", " @@ -77 +66 @@"] {
        for edit in [DiffEdit::Stage, DiffEdit::Unstage, DiffEdit::Discard] {
            let banner = if edit == DiffEdit::Unstage {
                "Staged changes"
            } else {
                "Working tree changes"
            };
            let input = format!("{banner}\ndiff --git a/file b/file\n--- a/file\n+++ b/file\n@@ -1 +1 @@{suffix}\n-old\n+new\n");
            let lines = lines(&input);
            let selected = indexes(&lines, "old")
                .union(&indexes(&lines, "new"))
                .copied()
                .collect();
            let PatchPlan::Apply(patch) = partial_patch(&lines, &selected, edit).unwrap() else {
                panic!("expected a patch");
            };
            assert!(
                patch.contains(&format!("@@ -1,1 +1,1 @@{suffix}\n")),
                "{patch}"
            );
            assert!(patch.contains("-old\n+new\n"), "{patch}");
        }
    }
}

#[test]
fn staging_one_side_of_a_replacement_keeps_the_other_line() {
    let lines = lines(REPLACEMENT);
    let addition = indexes(&lines, "TWO");
    let plan = partial_patch(&lines, &addition, DiffEdit::Stage).unwrap();
    let PatchPlan::Apply(patch) = plan else {
        panic!("expected a patch");
    };
    assert!(patch.contains("@@ -1,3 +1,4 @@ context\n"));
    assert!(patch.contains(" one\n two\n+TWO\n three\n"), "{patch}");
    assert!(!patch.contains("-two"));

    let removal = indexes(&lines, "two");
    let PatchPlan::Apply(patch) = partial_patch(&lines, &removal, DiffEdit::Stage).unwrap() else {
        panic!("expected a patch");
    };
    assert!(patch.contains("@@ -1,3 +1,2 @@ context\n"));
    assert!(patch.contains(" one\n-two\n three\n"), "{patch}");
    assert!(!patch.contains("+TWO"));
}

#[test]
fn discarding_an_addition_omits_the_unstaged_deletion() {
    let lines = lines(REPLACEMENT);
    let PatchPlan::Apply(patch) =
        partial_patch(&lines, &indexes(&lines, "TWO"), DiffEdit::Discard).unwrap()
    else {
        panic!("expected a patch");
    };
    assert!(patch.contains("+TWO\n"), "{patch}");
    assert!(!patch.contains("-two\n"), "{patch}");
    assert!(patch.contains(" three\n"), "{patch}");
}

#[test]
fn a_second_hunk_can_be_staged_without_the_first() {
    let lines = lines(
        "\
Working tree changes (index → working tree)
diff --git a/file b/file
--- a/file
+++ b/file
@@ -1,3 +1,3 @@
 one
-two
+TWO
 three
@@ -10,3 +10,3 @@
 ten
-eleven
+ELEVEN
 twelve
",
    );
    let mut selected = indexes(&lines, "eleven");
    selected.extend(indexes(&lines, "ELEVEN"));
    let PatchPlan::Apply(patch) = partial_patch(&lines, &selected, DiffEdit::Stage).unwrap() else {
        panic!("expected a patch");
    };
    assert!(!patch.contains("TWO"), "{patch}");
    assert!(patch.contains("-eleven\n+ELEVEN\n"), "{patch}");
    assert!(patch.contains("@@ -10,3 +10,3 @@\n"), "{patch}");
}

#[test]
fn untracked_stage_keeps_only_the_selected_lines() {
    let lines = lines(
        "\
Untracked file
--- /dev/null
+++ notes/new file.txt
@@ -0,0 +1,3 @@
+one
+two
+three
",
    );
    let PatchPlan::Apply(patch) =
        partial_patch(&lines, &indexes(&lines, "two"), DiffEdit::Stage).unwrap()
    else {
        panic!("expected a patch");
    };
    assert!(patch.contains("diff --git \"a/notes/new file.txt\" \"b/notes/new file.txt\"\n"));
    assert!(patch.contains("@@ -0,0 +1,1 @@\n+two\n"), "{patch}");
    let PatchPlan::RewriteUntracked { path, kept_lines } =
        partial_patch(&lines, &indexes(&lines, "two"), DiffEdit::Discard).unwrap()
    else {
        panic!("expected a rewrite");
    };
    assert_eq!(path, "notes/new file.txt");
    assert_eq!(kept_lines, vec!["one".to_owned(), "three".to_owned()]);
}
