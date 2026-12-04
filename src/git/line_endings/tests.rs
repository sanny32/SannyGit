use super::*;
use crate::test_support::TempRepo;

#[test]
fn converts_multiple_files_and_keeps_staged_bytes_and_missing_final_newline() {
    let repo = TempRepo::new();
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "mixed\r\nnext\nlast");
    repo.write("other file", "one\ntwo\n");
    let paths = ["file".into(), "other file".into()];
    convert(&repo.0, &paths, LineEnding::CrLf).unwrap();
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"mixed\r\nnext\r\nlast"
    );
    assert_eq!(
        std::fs::read(repo.0.join("other file")).unwrap(),
        b"one\r\ntwo\r\n"
    );
    let staged = crate::git::run(
        &crate::test_support::SYSTEM_GIT,
        &repo.0,
        &["show", ":file"],
    )
    .unwrap();
    assert_eq!(staged, b"staged\n");
    convert(&repo.0, &paths, LineEnding::Lf).unwrap();
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"mixed\nnext\nlast"
    );
    assert_eq!(
        std::fs::read(repo.0.join("other file")).unwrap(),
        b"one\ntwo\n"
    );
    assert_eq!(
        converted(b"keep\rthis\r\n", LineEnding::Lf).unwrap(),
        b"keep\rthis\n"
    );
}

#[test]
fn invalid_batch_leaves_other_files_untouched() {
    let repo = TempRepo::new();
    repo.write("text", "one\n");
    std::fs::write(repo.0.join("binary"), b"one\0\n").unwrap();
    for path in ["binary", "missing", "../outside"] {
        assert!(convert(&repo.0, &["text".into(), path.into()], LineEnding::CrLf).is_err());
        assert_eq!(std::fs::read(repo.0.join("text")).unwrap(), b"one\n");
    }
}
