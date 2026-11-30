//! Publish a complete regular file without truncating the previous contents.
use std::{
    fs,
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) fn atomic_write(target: &Path, contents: &[u8]) -> Result<(), String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let permissions = match target.symlink_metadata() {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            Some(metadata.permissions())
        }
        Ok(_) => return Err("The selected path must be a normal file.".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("Cannot inspect the selected file: {error}")),
    };
    let (temporary, mut file) = loop {
        let temporary = target.with_file_name(format!(
            ".sannygit-write-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Cannot create a temporary file: {error}")),
        }
    };
    let written = file
        .write_all(contents)
        .and_then(|()| {
            if let Some(permissions) = permissions {
                file.set_permissions(permissions)
            } else {
                Ok(())
            }
        })
        .and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temporary, target));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(|error| format!("Cannot replace the selected file: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempRepo;

    #[test]
    fn atomic_replacement_preserves_permissions_and_rejects_nonfiles() {
        let repo = TempRepo::new();
        let target = repo.0.join("file");
        fs::write(&target, b"old").unwrap();
        let permissions = target.metadata().unwrap().permissions();
        atomic_write(&target, b"complete replacement").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"complete replacement");
        assert_eq!(target.metadata().unwrap().permissions(), permissions);
        assert!(atomic_write(&repo.0, b"must not replace a directory").is_err());
        assert_eq!(fs::read(&target).unwrap(), b"complete replacement");
        assert!(!fs::read_dir(&repo.0).unwrap().any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".sannygit-write-")));
    }

    #[test]
    fn simultaneous_atomic_writes_publish_complete_files() {
        let repo = TempRepo::new();
        let target = repo.0.join("file");
        fs::write(&target, b"old").unwrap();
        let first = vec![b'a'; 16_384];
        let second = vec![b'b'; 16_384];
        std::thread::scope(|scope| {
            let a = scope.spawn(|| atomic_write(&target, &first));
            let b = scope.spawn(|| atomic_write(&target, &second));
            a.join().unwrap().unwrap();
            b.join().unwrap().unwrap();
        });
        let contents = fs::read(&target).unwrap();
        assert!(contents == first || contents == second);
    }

    #[cfg(unix)]
    #[test]
    fn atomic_replacement_rejects_symlinks_and_keeps_executable_bits() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let repo = TempRepo::new();
        let target = repo.0.join("file");
        fs::write(&target, b"original").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o751)).unwrap();
        atomic_write(&target, b"replacement").unwrap();
        assert_eq!(
            target.metadata().unwrap().permissions().mode() & 0o777,
            0o751
        );
        let link = repo.0.join("link");
        symlink(&target, &link).unwrap();
        assert!(atomic_write(&link, b"must not follow or replace").is_err());
        assert_eq!(fs::read(&target).unwrap(), b"replacement");
        assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
    }
}
