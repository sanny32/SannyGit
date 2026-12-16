use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

#[test]
fn edits_ancestor_author_preserving_timestamp_and_descendants() {
    let repo = TempRepo::new();
    repo.write("a.txt", "a\n");
    repo.git(&["add", "a.txt"]);
    repo.git(&["commit", "-m", "first"]);
    let first = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let original_date = repo.git(&["show", "-s", "--format=%at %ad", "--date=raw", &first]);

    repo.write("b.txt", "b\n");
    repo.git(&["add", "b.txt"]);
    repo.git(&["commit", "-m", "second"]);
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

    let (orig_name, orig_email) = read_author(&SYSTEM_GIT, &repo.0, &first).unwrap();
    assert!(!orig_name.is_empty());
    assert!(!orig_email.is_empty());

    execute(
        &SYSTEM_GIT,
        &repo.0,
        "main",
        &head,
        &first,
        "Ada Lovelace",
        "ada@example.org",
        true,
    )
    .unwrap();

    let new_head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    assert_ne!(new_head, head);
    let new_first = repo.git(&["rev-parse", "HEAD~1"]).trim().to_owned();
    assert_eq!(
        read_author(&SYSTEM_GIT, &repo.0, &new_first).unwrap(),
        ("Ada Lovelace".into(), "ada@example.org".into())
    );
    let new_date = repo.git(&["show", "-s", "--format=%at %ad", "--date=raw", &new_first]);
    assert_eq!(new_date, original_date);
    assert_eq!(
        read_author(&SYSTEM_GIT, &repo.0, &new_head).unwrap(),
        (orig_name, orig_email)
    );
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "second");
}

#[test]
fn rejects_invalid_author_fields() {
    assert!(validate_author("", "a@b.c").is_err());
    assert!(validate_author("Ada", "").is_err());
    assert!(validate_author("Ada <bad>", "a@b.c").is_err());
    assert!(validate_author("Ada", "a\nb@c").is_err());
}
