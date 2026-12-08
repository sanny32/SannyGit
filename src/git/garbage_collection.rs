use std::{path::Path, time::Duration};

use super::{run as git_run, run_controlled, GitContext};

#[derive(Clone, Copy, Default)]
pub(crate) struct Options {
    pub(crate) prune_recent: bool,
    pub(crate) aggressive: bool,
    pub(crate) expire_reflogs: bool,
}

pub(crate) fn run(git: &GitContext, root: &Path, options: Options) -> Result<(), String> {
    if options.expire_reflogs {
        git_run(git, root, &["stash", "clear"])?;
        git_run(
            git,
            root,
            &[
                "reflog",
                "expire",
                "--all",
                "--expire=now",
                "--expire-unreachable=now",
            ],
        )?;
    }

    let mut args = vec!["gc"];
    if options.prune_recent {
        args.push("--prune=now");
    }
    if options.aggressive {
        args.push("--aggressive");
    }
    run_controlled(git, root, &args, Duration::from_secs(60 * 60), None).map(|_| ())
}

#[cfg(test)]
mod tests;
