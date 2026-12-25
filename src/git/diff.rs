//! git diff implementation.
use super::*;

pub(super) fn path_excluded(path: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        let pattern = pattern.trim();
        if pattern.is_empty() {
            return false;
        }
        if let Some(suffix) = pattern.strip_prefix('*') {
            path.ends_with(suffix)
        } else {
            path == pattern || path.ends_with(&format!("/{pattern}"))
        }
    })
}

pub(super) fn omit_untracked_patch_content(
    root: &Path,
    path: &str,
    max_content_bytes: usize,
) -> bool {
    if max_content_bytes == 0 || untracked_binary_path(path) {
        return true;
    }
    let file = root.join(path);
    let metadata = match std::fs::symlink_metadata(&file) {
        Ok(metadata) => metadata,
        Err(_) => return true,
    };
    if !metadata.is_file() {
        return true;
    }
    metadata.len() > max_content_bytes as u64
}

fn untracked_binary_path(path: &str) -> bool {
    let Some(ext) = Path::new(path).extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    [
        "otf", "ttf", "woff", "woff2", "eot", "png", "jpg", "jpeg", "gif", "webp", "ico", "icns",
        "pdf", "zip", "gz", "exe", "dll", "dylib", "so", "wasm",
    ]
    .iter()
    .any(|kind| ext.eq_ignore_ascii_case(kind))
}

pub fn diff(
    git: &GitContext,
    root: &Path,
    path: &str,
    kind: ChangeKind,
    original_path: Option<&str>,
) -> Result<String, String> {
    file_diff(git, root, path, kind, original_path, false)
}

pub fn file_diff(
    git: &GitContext,
    root: &Path,
    path: &str,
    kind: ChangeKind,
    original_path: Option<&str>,
    ignore_whitespace: bool,
) -> Result<String, String> {
    read_file_diff(git, root, path, kind, original_path, ignore_whitespace).map_err(|error| {
        match error {
            FileDiffError::Limit(message) | FileDiffError::Read(message) => message,
        }
    })
}

pub(crate) fn file_diff_preview(
    git: &GitContext,
    root: &Path,
    path: &str,
    kind: ChangeKind,
    original_path: Option<&str>,
    ignore_whitespace: bool,
) -> Result<String, String> {
    match read_file_diff(git, root, path, kind, original_path, ignore_whitespace) {
        Ok(patch) => Ok(patch),
        Err(FileDiffError::Limit(_)) => Ok(crate::i18n::tr_msg(
            "Preview unavailable. The diff exceeds 2 MiB, 10,000 lines, or 16 KiB per line.",
        )),
        Err(FileDiffError::Read(error)) => Err(error),
    }
}

enum FileDiffError {
    Limit(String),
    Read(String),
}

impl From<String> for FileDiffError {
    fn from(error: String) -> Self {
        Self::Read(error)
    }
}

fn read_patch(git: &GitContext, root: &Path, args: &[&str]) -> Result<String, FileDiffError> {
    let output = run_checked(git, root, args, None, git.timeout(), None).map_err(|error| {
        if error.kind == FailureKind::OutputLimit {
            FileDiffError::Limit(error.to_string())
        } else {
            FileDiffError::Read(error.to_string())
        }
    })?;
    Ok(text(output)?)
}

fn read_file_diff(
    git: &GitContext,
    root: &Path,
    path: &str,
    kind: ChangeKind,
    original_path: Option<&str>,
    ignore_whitespace: bool,
) -> Result<String, FileDiffError> {
    if kind == ChangeKind::Untracked || kind == ChangeKind::Ignored {
        let file = root.join(path);
        let metadata = std::fs::symlink_metadata(&file).map_err(|e| e.to_string())?;
        if !metadata.is_file() {
            return Ok("Preview is unavailable for directories and symbolic links".into());
        }
        if metadata.len() > OUTPUT_LIMIT as u64 {
            return Ok("File exceeds the 2 MiB preview limit — preview unavailable".into());
        }
        if untracked_binary_path(path) {
            return Ok("Binary file — text preview unavailable".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(file)
            .map_err(|e| e.to_string())?
            .take((OUTPUT_LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > OUTPUT_LIMIT {
            return Ok("File exceeds the 2 MiB preview limit — preview unavailable".into());
        }
        if bytes.contains(&0) {
            return Ok("Binary file — text preview unavailable".into());
        }
        let content = text(bytes)?;
        let mut patch = format!(
            "Untracked file\n--- /dev/null\n+++ {path}\n@@ -0,0 +1,{} @@\n",
            content.lines().count()
        );
        for line in content.split_terminator('\n') {
            writeln!(patch, "+{line}").map_err(|e| e.to_string())?;
        }
        if !content.is_empty() && !content.ends_with('\n') {
            patch.push_str("\\ No newline at end of file\n");
        }
        return limit_diff(patch).map_err(FileDiffError::Limit);
    }
    // Keep index and working-tree patches separate, including files changed in both.
    let mut index_args = diff_args();
    index_args.extend_from_slice(&["--cached", "--", path]);
    if ignore_whitespace {
        index_args.insert(1, "--ignore-space-change");
    }
    if let Some(source) = original_path {
        index_args.push(source);
    }
    let index = read_patch(git, root, &index_args)?;
    let mut worktree_args = diff_args();
    if kind == ChangeKind::Conflicted {
        worktree_args.push("--ours");
    }
    worktree_args.extend_from_slice(&["--", path]);
    if ignore_whitespace {
        worktree_args.insert(1, "--ignore-space-change");
    }
    if let Some(source) = original_path {
        worktree_args.push(source);
    }
    let worktree = read_patch(git, root, &worktree_args)?;
    let mut result = String::new();
    if !index.is_empty() {
        result.push_str("Staged changes (HEAD → index)\n");
        result.push_str(&index);
    }
    if !worktree.is_empty() {
        result.push_str(if kind == ChangeKind::Conflicted {
            "Conflict: working tree compared with ours\n"
        } else {
            "Working tree changes (index → working tree)\n"
        });
        result.push_str(&worktree);
    }
    if result.is_empty() {
        result
            .push_str("No text diff available. The file may have changed; refresh the repository.");
    }
    limit_diff(result).map_err(FileDiffError::Limit)
}

pub(crate) fn limit_diff(patch: String) -> Result<String, String> {
    if patch.len() > OUTPUT_LIMIT
        || patch.lines().count() > 10_000
        || patch.lines().any(|line| line.len() > 16_384)
    {
        Err("Diff exceeds the display limit (2 MiB, 10,000 lines or 16 KiB per line)".into())
    } else {
        Ok(patch)
    }
}
