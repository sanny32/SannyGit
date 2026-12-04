use crate::discard::{file_state, safe_path, Contents};
use crate::i18n::{tr_args, tr_msg};
use std::path::Path;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum LineEnding {
    #[default]
    Lf,
    CrLf,
}

pub(crate) fn convert(root: &Path, paths: &[String], ending: LineEnding) -> Result<(), String> {
    let mut batch = Vec::new();
    let mut total_bytes = 0;
    for path in paths {
        let target = safe_path(root, path)?;
        let state = file_state(&target).map_err(|error| format!("{path}: {error}"))?;
        let Contents::File(bytes) = &state.contents else {
            return Err(format!("{path}: {}", tr_msg("Select a regular text file.")));
        };
        total_bytes += bytes.len();
        if total_bytes > 32 * 1024 * 1024 {
            return Err(tr_msg("The selected files exceed the 32 MiB batch limit."));
        }
        let updated =
            converted(bytes, ending).map_err(|error| format!("{path}: {}", tr_msg(error)))?;
        if updated != *bytes {
            batch.push((path, state, updated));
        }
    }
    for (completed, (path, expected, updated)) in batch.into_iter().enumerate() {
        let write = || {
            let target = safe_path(root, path)?;
            if file_state(&target)? != expected {
                return Err(tr_msg(
                    "The file changed during conversion. Refresh and retry.",
                ));
            }
            super::atomic_write(&target, &updated)
        };
        write().map_err(|error| {
            tr_args(
                "%{path}: %{error} (%{count} files converted)",
                &[
                    ("path", path),
                    ("error", &error),
                    ("count", &completed.to_string()),
                ],
            )
        })?;
    }
    Ok(())
}

fn converted(bytes: &[u8], ending: LineEnding) -> Result<Vec<u8>, &'static str> {
    if std::str::from_utf8(bytes).is_err()
        || bytes
            .iter()
            .any(|byte| matches!(byte, 0..=8 | 11..=12 | 14..=31 | 127))
    {
        return Err("Line-ending conversion requires UTF-8 text.");
    }
    let mut output = Vec::with_capacity(bytes.len());
    let mut previous_cr = false;
    for &byte in bytes {
        if byte == b'\n' {
            match (ending, previous_cr) {
                (LineEnding::Lf, true) => {
                    output.pop();
                }
                (LineEnding::CrLf, false) => output.push(b'\r'),
                _ => {}
            }
        }
        output.push(byte);
        previous_cr = byte == b'\r';
    }
    Ok(output)
}

#[cfg(test)]
mod tests;
