use super::{run_checked, run_controlled, FailureKind, GitContext};
use std::path::Path;

pub(crate) fn read_note(
    git: &GitContext,
    root: &Path,
    commit: &str,
) -> Result<Option<String>, String> {
    if !super::is_object_id(commit) {
        return Err("Invalid commit object ID.".to_owned());
    }
    match run_checked(
        git,
        root,
        &["notes", "show", commit],
        None,
        git.timeout(),
        None,
    ) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes)
                .trim_end_matches(['\r', '\n'])
                .to_owned();
            Ok(Some(text))
        }
        Err(error) if error.kind == FailureKind::Exit && error.exit_code == Some(1) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn save_note(
    git: &GitContext,
    root: &Path,
    commit: &str,
    message: &str,
) -> Result<(), String> {
    if !super::is_object_id(commit) {
        return Err("Invalid commit object ID.".to_owned());
    }
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err("Enter a note message or use Remove Note.".to_owned());
    }
    run_controlled(
        git,
        root,
        &["notes", "add", "-f", "-m", trimmed, commit],
        git.timeout(),
        None,
    )?;
    Ok(())
}

pub(crate) fn remove_note(git: &GitContext, root: &Path, commit: &str) -> Result<(), String> {
    if !super::is_object_id(commit) {
        return Err("Invalid commit object ID.".to_owned());
    }
    run_controlled(git, root, &["notes", "remove", commit], git.timeout(), None)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempRepo, SYSTEM_GIT};

    #[test]
    fn reads_saves_updates_and_removes_git_note() {
        let repo = TempRepo::new();
        repo.write("file.txt", "hello\n");
        repo.git(&["add", "file.txt"]);
        repo.git(&["commit", "-m", "Initial commit"]);
        let head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

        assert_eq!(read_note(&SYSTEM_GIT, &repo.0, &head).unwrap(), None);

        save_note(&SYSTEM_GIT, &repo.0, &head, "First note\nLine 2").unwrap();
        assert_eq!(
            read_note(&SYSTEM_GIT, &repo.0, &head).unwrap().as_deref(),
            Some("First note\nLine 2")
        );

        save_note(&SYSTEM_GIT, &repo.0, &head, "Updated note").unwrap();
        assert_eq!(
            read_note(&SYSTEM_GIT, &repo.0, &head).unwrap().as_deref(),
            Some("Updated note")
        );

        remove_note(&SYSTEM_GIT, &repo.0, &head).unwrap();
        assert_eq!(read_note(&SYSTEM_GIT, &repo.0, &head).unwrap(), None);
    }
}
