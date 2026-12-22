//! Filesystem path safety and streaming SHA-256 snapshotting for reviewed discards.
use std::{
    io::Read,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

const INLINE_LIMIT: u64 = 2 * 1024 * 1024;
const HASH_BUFFER_SIZE: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Contents {
    Missing,
    File(Vec<u8>),
    LargeFile { len: u64, sha256: [u8; 32] },
    Link(PathBuf),
    Directory { entries: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileState {
    pub(crate) contents: Contents,
    modified: Option<SystemTime>,
    readonly: bool,
    #[cfg(unix)]
    identity: (u64, u64, u32),
}

pub(super) fn normal_directory(metadata: &std::fs::Metadata) -> bool {
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Also reject directory junctions and other reparse points, which are
        // not necessarily classified as symbolic links by FileType.
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return false;
        }
    }
    true
}

fn inspect_untracked_directory(dir: &Path) -> Result<usize, String> {
    let mut stack = vec![dir.to_path_buf()];
    let mut count = 0usize;
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current)
            .map_err(|error| format!("Cannot inspect selected directory: {error}"))?
        {
            let entry =
                entry.map_err(|error| format!("Cannot inspect directory entry: {error}"))?;
            if entry.file_name() == ".git" {
                return Err(
                    "Nested Git repositories and submodules cannot be discarded here. Use Remote → Submodule → Reset… for submodules."
                        .into(),
                );
            }
            count += 1;
            let meta = entry
                .path()
                .symlink_metadata()
                .map_err(|error| format!("Cannot inspect directory entry: {error}"))?;
            if normal_directory(&meta) {
                stack.push(entry.path());
            }
        }
    }
    Ok(count)
}

pub(crate) fn safe_path(root: &Path, name: &str) -> Result<PathBuf, String> {
    if name.is_empty()
        || name.contains('\0')
        || Path::new(name)
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("Select one repository-relative file path.".into());
    }
    let path = root.join(name);
    let mut parent = root.to_path_buf();
    let components: Vec<_> = Path::new(name).components().collect();
    for component in components.iter().take(components.len().saturating_sub(1)) {
        parent.push(component);
        match parent.symlink_metadata() {
            Ok(metadata) if normal_directory(&metadata) => {}
            Ok(_) => {
                return Err(
                    "A parent path is not a normal directory. Resolve it outside SannyGit.".into(),
                )
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "Cannot inspect the file's parent directory: {error}"
                ))
            }
        }
    }
    Ok(path)
}

pub(crate) fn file_state(path: &Path) -> Result<FileState, String> {
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(FileState {
                contents: Contents::Missing,
                modified: None,
                readonly: false,
                #[cfg(unix)]
                identity: (0, 0, 0),
            })
        }
        Err(error) => return Err(format!("Cannot inspect selected file: {error}")),
    };
    let contents = if metadata.file_type().is_symlink() {
        Contents::Link(
            std::fs::read_link(path)
                .map_err(|error| format!("Cannot read symbolic link: {error}"))?,
        )
    } else if metadata.is_file() {
        let mut file = std::fs::File::open(path)
            .map_err(|error| format!("Cannot open selected file: {error}"))?;
        if metadata.len() <= INLINE_LIMIT {
            let mut bytes = Vec::new();
            file.by_ref()
                .take(INLINE_LIMIT + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| format!("Cannot read selected file: {error}"))?;
            if bytes.len() as u64 <= INLINE_LIMIT {
                Contents::File(bytes)
            } else {
                let mut hasher = ring::digest::Context::new(&ring::digest::SHA256);
                hasher.update(&bytes);
                let mut len = bytes.len() as u64;
                let mut buffer = [0u8; HASH_BUFFER_SIZE];
                loop {
                    let read = file
                        .read(&mut buffer)
                        .map_err(|error| format!("Cannot read selected file: {error}"))?;
                    if read == 0 {
                        break;
                    }
                    len += read as u64;
                    hasher.update(&buffer[..read]);
                }
                let mut sha256 = [0u8; 32];
                sha256.copy_from_slice(hasher.finish().as_ref());
                Contents::LargeFile { len, sha256 }
            }
        } else {
            let mut hasher = ring::digest::Context::new(&ring::digest::SHA256);
            let mut buffer = [0u8; HASH_BUFFER_SIZE];
            let mut len = 0u64;
            loop {
                let read = file
                    .read(&mut buffer)
                    .map_err(|error| format!("Cannot read selected file: {error}"))?;
                if read == 0 {
                    break;
                }
                len += read as u64;
                hasher.update(&buffer[..read]);
            }
            let mut sha256 = [0u8; 32];
            sha256.copy_from_slice(hasher.finish().as_ref());
            Contents::LargeFile { len, sha256 }
        }
    } else if normal_directory(&metadata) {
        Contents::Directory {
            entries: inspect_untracked_directory(path)?,
        }
    } else {
        return Err(
            "Discard supports files, symbolic links, and regular untracked directories, not junctions or special entries."
                .into(),
        );
    };
    Ok(FileState {
        contents,
        modified: metadata.modified().ok(),
        readonly: metadata.permissions().readonly(),
        #[cfg(unix)]
        identity: {
            use std::os::unix::fs::MetadataExt;
            (metadata.dev(), metadata.ino(), metadata.mode())
        },
    })
}
