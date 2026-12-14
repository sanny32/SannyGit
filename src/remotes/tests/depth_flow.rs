use super::*;

fn shallow_fixture(commits: usize) -> (TempRepo, PathBuf, PathBuf) {
    let temp = TempRepo::new();
    let remote = temp.0.join("remote.git");
    let source = temp.0.join("source");
    let shallow = temp.0.join("shallow");
    command(
        &temp.0,
        &[
            "init",
            "--bare",
            "--initial-branch=main",
            remote.to_str().unwrap(),
        ],
    );
    command(
        &temp.0,
        &[
            "clone",
            "--",
            remote.to_str().unwrap(),
            source.to_str().unwrap(),
        ],
    );
    identity(&source);
    for i in 1..=commits {
        commit(&source, &format!("commit-{i}\n"));
    }
    command(&source, &["push", "-u", "origin", "main"]);
    command(
        &temp.0,
        &[
            "clone",
            "--no-local",
            "--depth=1",
            "--",
            remote.to_str().unwrap(),
            shallow.to_str().unwrap(),
        ],
    );
    identity(&shallow);
    (temp, source, shallow)
}

#[test]
fn parse_depth_validates_positive_bounded_integers() {
    assert_eq!(parse_depth("1"), Ok(1));
    assert_eq!(parse_depth(" 42 "), Ok(42));
    assert_eq!(parse_depth("1000000"), Ok(1_000_000));
    assert!(parse_depth("").is_err());
    assert!(parse_depth("0").is_err());
    assert!(parse_depth("-5").is_err());
    assert!(parse_depth("abc").is_err());
    assert!(parse_depth("1000001").is_err());
}

#[test]
fn fetch_more_deepens_and_unshallows_and_set_depth_shortens_shallow_boundary() {
    let (_temp, _source, shallow) = shallow_fixture(5);
    let cancel = AtomicBool::new(false);

    let state = load(&SYSTEM_GIT, &shallow).unwrap();
    assert!(state.is_shallow);
    assert_eq!(state.head_commit_count, Some(1));

    // Fetch More: deepen by 2 -> 3 commits reachable from HEAD.
    fetch_depth(
        &SYSTEM_GIT,
        &shallow,
        "origin",
        DepthRequest::Deepen(2),
        &cancel,
    )
    .unwrap();
    let state = load(&SYSTEM_GIT, &shallow).unwrap();
    assert!(state.is_shallow);
    assert_eq!(state.head_commit_count, Some(3));

    // Set Depth: shorten back to 2 commits.
    fetch_depth(
        &SYSTEM_GIT,
        &shallow,
        "origin",
        DepthRequest::Depth(2),
        &cancel,
    )
    .unwrap();
    let state = load(&SYSTEM_GIT, &shallow).unwrap();
    assert!(state.is_shallow);
    assert_eq!(state.head_commit_count, Some(2));

    // Fetch More / Set Depth: unshallow restores full history (5 commits).
    fetch_depth(
        &SYSTEM_GIT,
        &shallow,
        "origin",
        DepthRequest::Unshallow,
        &cancel,
    )
    .unwrap();
    let state = load(&SYSTEM_GIT, &shallow).unwrap();
    assert!(!state.is_shallow);
    assert_eq!(state.head_commit_count, None);
    let count = git::text(command(&shallow, &["rev-list", "--count", "HEAD"])).unwrap();
    assert_eq!(count.trim(), "5");

    // Deepen and Unshallow are rejected on a full repository.
    assert!(fetch_depth(
        &SYSTEM_GIT,
        &shallow,
        "origin",
        DepthRequest::Deepen(2),
        &cancel
    )
    .unwrap_err()
    .contains("full history"));
    assert!(fetch_depth(
        &SYSTEM_GIT,
        &shallow,
        "origin",
        DepthRequest::Unshallow,
        &cancel
    )
    .unwrap_err()
    .contains("full history"));

    // Set Depth on a full repository converts it to a shallow repository.
    fetch_depth(
        &SYSTEM_GIT,
        &shallow,
        "origin",
        DepthRequest::Depth(2),
        &cancel,
    )
    .unwrap();
    let state = load(&SYSTEM_GIT, &shallow).unwrap();
    assert!(state.is_shallow);
    assert_eq!(state.head_commit_count, Some(2));
}
