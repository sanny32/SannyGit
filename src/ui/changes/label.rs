/// Name painted on a Changes row.
///
/// With directory grouping, the folder header already shows the directory, so the
/// row shows only the remaining segment. Tooltips and path actions keep the full path.
pub(super) fn grouped_file_label(
    path: &str,
    source: Option<&str>,
    show_source: bool,
    grouped: bool,
) -> String {
    let Some(source) = source.filter(|_| show_source) else {
        return visible_segment(path, grouped);
    };
    if !grouped {
        return format!("{source} → {path}");
    }
    let directory = match path.rfind('/') {
        Some(index) => &path[..index],
        None => "",
    };
    format!(
        "{} → {}",
        path_under(source, directory),
        path_under(path, directory)
    )
}

fn visible_segment(path: &str, grouped: bool) -> String {
    if grouped {
        path.rsplit_once('/')
            .map_or(path, |(_, name)| name)
            .to_owned()
    } else {
        path.to_owned()
    }
}

/// Path relative to a directory group. The repository root keeps the full path.
fn path_under(path: &str, directory: &str) -> String {
    if let Some(rest) = child_of(path, directory) {
        return rest.to_owned();
    }
    let mut ups = 0;
    let mut parent = directory;
    while let Some(index) = parent.rfind('/') {
        ups += 1;
        parent = &parent[..index];
        if let Some(rest) = child_of(path, parent) {
            return format!("{}{rest}", "../".repeat(ups));
        }
    }
    format!("{}{path}", "../".repeat(ups + 1))
}

fn child_of<'a>(path: &'a str, directory: &str) -> Option<&'a str> {
    if directory.is_empty() {
        return Some(path);
    }
    path.strip_prefix(directory)?.strip_prefix('/')
}
