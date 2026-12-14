//! Shallow repository history depth operations (`Fetch More` and `Set Depth`).
use super::*;

pub const MAX_DEPTH: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepthRequest {
    Deepen(usize),
    Depth(usize),
    Unshallow,
}

pub fn parse_depth(input: &str) -> Result<usize, &'static str> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter a positive number of commits.");
    }
    let value = trimmed
        .parse::<usize>()
        .map_err(|_| "Enter a positive number of commits.")?;
    if value == 0 || value > MAX_DEPTH {
        return Err("Enter a number of commits between 1 and 1000000.");
    }
    Ok(value)
}

pub fn fetch_depth(
    git: &GitContext,
    root: &Path,
    remote: &str,
    request: DepthRequest,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let state = load(git, root)?;
    if !state.remotes.iter().any(|name| name == remote) {
        return Err("Choose a configured remote, then refresh before retrying.".into());
    }
    let timeout = Duration::from_secs(600);
    match request {
        DepthRequest::Deepen(count) => {
            if count == 0 || count > MAX_DEPTH {
                return Err("Enter a number of commits between 1 and 1000000.".into());
            }
            if !state.is_shallow {
                return Err("This repository already has full history.".into());
            }
            let flag = format!("--deepen={count}");
            git::run_controlled(
                git,
                root,
                &["fetch", "--no-recurse-submodules", &flag, "--", remote],
                timeout,
                Some(cancel),
            )?;
        }
        DepthRequest::Depth(depth) => {
            if depth == 0 || depth > MAX_DEPTH {
                return Err("Enter a number of commits between 1 and 1000000.".into());
            }
            let flag = format!("--depth={depth}");
            git::run_controlled(
                git,
                root,
                &["fetch", "--no-recurse-submodules", &flag, "--", remote],
                timeout,
                Some(cancel),
            )?;
        }
        DepthRequest::Unshallow => {
            if !state.is_shallow {
                return Err("This repository already has full history.".into());
            }
            git::run_controlled(
                git,
                root,
                &[
                    "fetch",
                    "--no-recurse-submodules",
                    "--unshallow",
                    "--",
                    remote,
                ],
                timeout,
                Some(cancel),
            )?;
        }
    }
    Ok(())
}
