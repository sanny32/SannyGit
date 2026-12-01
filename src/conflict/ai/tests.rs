use super::*;
use crate::conflict::{prepare, Action};
use crate::git;
use crate::test_support::{TempRepo, SYSTEM_GIT};

fn make_conflict_repo(base: &str, ours: &str, theirs: &str, diff3: bool) -> TempRepo {
    let repo = TempRepo::new();
    repo.write("file.txt", base);
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "incoming"]);
    repo.write("file.txt", theirs);
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "incoming"]);
    repo.git(&["checkout", "main"]);
    repo.write("file.txt", ours);
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "ours"]);
    let style = if diff3 { "diff3" } else { "merge" };
    assert!(git::run(
        &SYSTEM_GIT,
        &repo.0,
        &[
            "-c",
            &format!("merge.conflictStyle={style}"),
            "merge",
            "incoming"
        ],
    )
    .is_err());
    repo
}

#[test]
fn build_request_captures_inline_diff3_base_and_context() {
    let repo = make_conflict_repo(
        "line 1\nbase value\nline 3\n",
        "line 1\nours value\nline 3\n",
        "line 1\ntheirs value\nline 3\n",
        true,
    );
    let review = prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap();
    let text = review.text.as_deref().unwrap();
    let request = build_request(
        "file.txt",
        text,
        &review,
        &[],
        true,
        Some("main".into()),
        64 * 1024,
    )
    .unwrap();
    assert_eq!(request.mode_tag(), "blocks");
    assert_eq!(request.block_count(), 1);
    let AiMode::Blocks(blocks) = &request.mode else {
        panic!("expected blocks mode");
    };
    assert_eq!(blocks[0].before, "line 1\n");
    assert_eq!(blocks[0].after, "line 3\n");
    assert_eq!(blocks[0].base.as_deref(), Some("base value\n"));
    assert_eq!(blocks[0].ours, "ours value\n");
    assert_eq!(blocks[0].theirs, "theirs value\n");
    let prompt = request.prompt_text();
    assert!(prompt.contains("File: file.txt\n"));
    assert!(prompt.contains("Repository branch: main\n"));
    assert!(prompt.contains("--- BASE ---\nbase value\n"));
}

#[test]
fn build_request_aligns_stage_one_base_for_two_way_markers() {
    let repo = make_conflict_repo(
        "header\nbase middle\nfooter\n",
        "header\nours middle\nfooter\n",
        "header\ntheirs middle\nfooter\n",
        false,
    );
    let review = prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap();
    let text = review.text.as_deref().unwrap();
    assert!(!text.contains("|||||||"));
    let request = build_request("file.txt", text, &review, &[], true, None, 64 * 1024).unwrap();
    let AiMode::Blocks(blocks) = &request.mode else {
        panic!("expected blocks mode");
    };
    assert_eq!(blocks[0].base.as_deref(), Some("base middle\n"));
    assert_eq!(blocks[0].ours, "ours middle\n");
    assert_eq!(blocks[0].theirs, "theirs middle\n");
}

#[test]
fn build_request_shrinks_context_to_fit_budget_and_errors_over_limit() {
    let mut base = String::new();
    let mut ours = String::new();
    let mut theirs = String::new();
    for i in 0..30 {
        let line = format!("before-context-line-{i:02}-padding-content\n");
        base.push_str(&line);
        ours.push_str(&line);
        theirs.push_str(&line);
    }
    base.push_str("base\n");
    ours.push_str("ours\n");
    theirs.push_str("theirs\n");
    for i in 0..30 {
        let line = format!("after-context-line-{i:02}-padding-content\n");
        base.push_str(&line);
        ours.push_str(&line);
        theirs.push_str(&line);
    }
    let repo = make_conflict_repo(&base, &ours, &theirs, true);
    let review = prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap();
    let text = review.text.as_deref().unwrap();

    let full = build_request("file.txt", text, &review, &[], true, None, 64 * 1024).unwrap();
    let AiMode::Blocks(full_blocks) = &full.mode else {
        panic!("expected blocks mode");
    };
    assert_eq!(full_blocks[0].before.lines().count(), 20);
    assert_eq!(full_blocks[0].after.lines().count(), 20);

    // Budget smaller than 20-line context, larger than 3-line context.
    let tight = build_request("file.txt", text, &review, &[], true, None, 700).unwrap();
    assert!(tight.prompt_text().len() <= 700);
    let AiMode::Blocks(tight_blocks) = &tight.mode else {
        panic!("expected blocks mode");
    };
    assert!(tight_blocks[0].before.lines().count() < 20);

    // Budget too small even for 0-line context.
    let error = build_request("file.txt", text, &review, &[], true, None, 64).unwrap_err();
    assert!(error.contains("AI request limit"));
}

#[test]
fn apply_resolutions_splices_multiple_blocks_and_preserves_crlf_and_deletions() {
    let base = "top\r\nfirst base\r\nmid\r\nsecond base\r\nbottom\r\n";
    let ours = "top\r\nfirst ours\r\nmid\r\nsecond ours\r\nbottom\r\n";
    let theirs = "top\r\nfirst theirs\r\nmid\r\nsecond theirs\r\nbottom\r\n";
    let repo = make_conflict_repo(base, ours, theirs, true);
    let review = prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap();
    let text = review.text.as_deref().unwrap();
    let request = build_request("file.txt", text, &review, &[], true, None, 64 * 1024).unwrap();
    assert_eq!(request.block_count(), 2);

    // Resolve block 0 with combined text and block 1 with empty deletion.
    let resolved = apply_resolutions(
        text,
        &request,
        AiResolution::Blocks(vec![
            (0, "first ours\nfirst theirs".into()),
            (1, String::new()),
        ]),
        &review,
    )
    .unwrap();
    assert_eq!(
        resolved,
        "top\r\nfirst ours\r\nfirst theirs\r\nmid\r\nbottom\r\n"
    );
}

#[test]
fn apply_resolutions_rejects_invalid_ids_nul_and_remaining_markers() {
    let repo = make_conflict_repo("a\nbase\nz\n", "a\nours\nz\n", "a\ntheirs\nz\n", true);
    let review = prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap();
    let text = review.text.as_deref().unwrap();
    let request = build_request("file.txt", text, &review, &[], true, None, 64 * 1024).unwrap();

    assert!(apply_resolutions(text, &request, AiResolution::Blocks(vec![]), &review).is_err());
    assert!(apply_resolutions(
        text,
        &request,
        AiResolution::Blocks(vec![(9, "ok".into())]),
        &review,
    )
    .is_err());
    assert!(apply_resolutions(
        text,
        &request,
        AiResolution::Blocks(vec![(0, "bad\0byte".into())]),
        &review,
    )
    .is_err());
    let marker_error = apply_resolutions(
        text,
        &request,
        AiResolution::Blocks(vec![(
            0,
            "<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> incoming\n".into(),
        )]),
        &review,
    )
    .unwrap_err();
    assert!(marker_error.contains("conflict markers"));
}

#[test]
fn build_request_handles_recovered_and_markerless_full_file_modes() {
    let repo = make_conflict_repo("a\nbase\nz\n", "a\nours\nz\n", "a\ntheirs\nz\n", true);
    repo.write("file.txt", "a\nmanual edit\nz\n");
    let review = prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap();
    assert!(review.has_recovered_conflicts());
    let text = review.text.clone().unwrap();
    let request = build_request("file.txt", &text, &review, &[], true, None, 64 * 1024).unwrap();
    assert_eq!(request.mode_tag(), "blocks");
    assert_eq!(request.block_count(), 1);

    // When markers were never written and no recovered conflicts exist, fallback to FullFile
    // only when allow_full_file is true.
    let mut markerless = review;
    markerless.merge_snapshot = None;
    markerless.recovered_conflicts.clear();
    let full = build_request("file.txt", &text, &markerless, &[], true, None, 64 * 1024).unwrap();
    assert_eq!(full.mode_tag(), "full_file");
    let applied = apply_resolutions(
        &text,
        &full,
        AiResolution::FullFile("a\nmerged\nz\n".into()),
        &markerless,
    )
    .unwrap();
    assert_eq!(applied, "a\nmerged\nz\n");

    let refused = build_request("file.txt", &text, &markerless, &[], false, None, 64 * 1024);
    assert!(refused.is_err());
}
