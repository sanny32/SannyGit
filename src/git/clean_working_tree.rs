use std::path::Path;

use super::{run, GitContext};

#[derive(Clone, Copy)]
pub(crate) struct Options {
    pub(crate) only_ignored: bool,
    pub(crate) directories: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            only_ignored: true,
            directories: true,
        }
    }
}

impl Options {
    fn args(self, mode: &'static str) -> Vec<&'static str> {
        let scope = if self.only_ignored { "-X" } else { "-x" };
        let mut args = vec!["-c", "core.quotePath=false", "clean", mode, scope];
        if self.directories {
            args.push("-d");
        }
        args
    }
}

#[derive(Clone)]
pub(crate) struct Entry {
    pub(crate) path: String,
    pub(crate) directory: bool,
}

#[derive(Clone)]
pub(crate) struct Preview {
    output: Vec<u8>,
    pub(crate) entries: Vec<Entry>,
}

pub(crate) fn preview(git: &GitContext, root: &Path, options: Options) -> Result<Preview, String> {
    let output = run(git, root, &options.args("--dry-run"))?;
    // Git clean has no machine-readable output. The runner fixes its locale.
    let mut entries = Vec::new();
    for line in String::from_utf8_lossy(&output).lines() {
        if line.starts_with("Would skip repository ") {
            continue;
        }
        let Some(path) = line.strip_prefix("Would remove ") else {
            return Err("Git returned an unrecognized cleanup preview.".into());
        };
        let path = path
            .strip_prefix('"')
            .and_then(|path| path.strip_suffix('"'))
            .unwrap_or(path);
        entries.push(Entry {
            path: path.to_owned(),
            directory: path.ends_with('/'),
        });
    }
    Ok(Preview { output, entries })
}

pub(crate) fn clean(
    git: &GitContext,
    root: &Path,
    options: Options,
    reviewed: &Preview,
) -> Result<(), String> {
    if reviewed.entries.is_empty() || run(git, root, &options.args("--dry-run"))? != reviewed.output
    {
        return Err("The cleanup list changed. Review it again before deleting files.".into());
    }
    run(git, root, &options.args("--force")).map(|_| ())
}

#[cfg(test)]
mod tests;
