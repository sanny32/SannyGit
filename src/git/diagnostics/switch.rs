//! Match known messages from git switch, which runs with LC_ALL=C.

pub(super) fn reason(diagnostic: &str) -> Option<&'static str> {
    diagnostic.lines().find_map(|line| {
        // Match only the message template. Never return paths or any other stderr text.
        if line == "error: Your local changes to the following files would be overwritten by checkout:" {
            Some("Switching branches would overwrite local changes. Commit or stash them, then try again.")
        } else if line == "error: The following untracked working tree files would be overwritten by checkout:" {
            Some("Switching branches would overwrite untracked files. Move them out of the way, then try again.")
        } else if line.starts_with("fatal: '")
            && (line.contains("' is already used by worktree at '")
                || line.contains("' is already checked out at '"))
        {
            Some("This branch is checked out in another worktree. Open that worktree to use it.")
        } else if line.starts_with("fatal: cannot switch branch while ")
            || line.starts_with("fatal: cannot switch branch during ")
        {
            Some("A Git operation is in progress. Finish or abort it before switching branches.")
        } else if line == "error: you need to resolve your current index first" {
            Some("Resolve the remaining conflicts before switching branches.")
        } else if line.starts_with("fatal: invalid reference: ") {
            Some("The selected reference no longer resolves. Refresh and select a branch or commit.")
        } else if let Some((_, cause)) = line
            .strip_prefix("fatal: Unable to create '")
            .and_then(|lock| lock.rsplit_once("/index.lock': "))
        {
            match cause.trim_end_matches('.') {
                "File exists" => Some("The Git index is locked. Wait for the other Git operation to finish, then try again."),
                "Permission denied" => Some("Git cannot write to the index. Check permissions for the repository’s Git directory."),
                "No space left on device" => Some("Git cannot update the index because the drive is full. Free some space, then try again."),
                _ => None,
            }
        } else {
            None
        }
    })
}
