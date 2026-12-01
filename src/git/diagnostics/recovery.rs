use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Recovery {
    IndexLocked,
    IndexPermissionDenied,
    IndexDiskFull,
    TrustRepository(String),
}

pub(crate) fn for_error(error: &str) -> Option<Recovery> {
    let (summary, diagnostic) = error.split_once("\n\nGit diagnostic:\n")?;
    if summary.starts_with("Git add failed.") {
        // Clean filters can write arbitrary stderr during add. Offer only advice.
        return diagnostic.lines().find_map(|line| {
            let lock = line.strip_prefix("fatal: Unable to create '")?;
            let (_, reason) = lock.rsplit_once("/index.lock': ")?;
            match reason.strip_suffix('.').unwrap_or(reason) {
                "File exists" => Some(Recovery::IndexLocked),
                "Permission denied" => Some(Recovery::IndexPermissionDenied),
                "No space left on device" => Some(Recovery::IndexDiskFull),
                _ => None,
            }
        });
    }
    let directory = super::dubious_ownership_directory(error)?;
    // The global exception must name a single absolute directory.
    (Path::new(&directory).is_absolute() && !directory.contains('*'))
        .then_some(Recovery::TrustRepository(directory))
}
