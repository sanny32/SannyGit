//! repository git config implementation.
use super::*;

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub name: String,
    pub email: String,
}

pub fn settings(git: &GitContext, root: &Path) -> Result<Settings, String> {
    let output = git::text(git::run(
        git,
        root,
        &["config", "--local", "--null", "--list"],
    )?)?;
    let mut settings = Settings::default();
    for item in output.split('\0') {
        if let Some((key, value)) = item.split_once('\n') {
            match key {
                "user.name" => settings.name = value.into(),
                "user.email" => settings.email = value.into(),
                _ => {}
            }
        }
    }
    Ok(settings)
}

pub fn save_settings(git: &GitContext, root: &Path, values: &Settings) -> Result<Settings, String> {
    if [&values.name, &values.email]
        .iter()
        .any(|v| v.len() > 4096 || v.chars().any(char::is_control))
    {
        return Err("Identity values must be single lines up to 4 KiB.".into());
    }
    let existing = git::text(git::run(
        git,
        root,
        &["config", "--local", "--null", "--list"],
    )?)?;
    for (key, value) in [("user.name", &values.name), ("user.email", &values.email)] {
        if value.is_empty() {
            if existing
                .split('\0')
                .any(|item| item.split_once('\n').is_some_and(|(name, _)| name == key))
            {
                git::run(git, root, &["config", "--local", "--unset-all", key])?;
            }
        } else {
            git::run(
                git,
                root,
                &["config", "--local", "--replace-all", key, value],
            )?;
        }
    }
    settings(git, root)
}

pub fn config_path(git: &GitContext, root: &Path) -> Result<PathBuf, String> {
    let common = git::text(git::run(git, root, &["rev-parse", "--git-common-dir"])?)?;
    let common = PathBuf::from(common.trim_end_matches('\n'));
    Ok(if common.is_absolute() {
        common
    } else {
        root.join(common)
    }
    .join("config"))
}

pub fn user_config_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("GIT_CONFIG_GLOBAL") {
        return Ok(path.into());
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or("Cannot find the home directory")?;
    let main = PathBuf::from(home).join(".gitconfig");
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| main.parent().unwrap_or(Path::new(".")).join(".config"))
        .join("git/config");
    Ok(if main.exists() || !xdg.exists() {
        main
    } else {
        xdg
    })
}

pub fn add_safe_directory(git: &GitContext, directory: &str) -> Result<(), String> {
    add_safe_directory_in(git, &["--global"], directory)
}

pub(super) fn add_safe_directory_in(
    git: &GitContext,
    scope: &[&str],
    directory: &str,
) -> Result<(), String> {
    if directory.is_empty()
        || directory == "*"
        || directory.len() > 4096
        || directory.chars().any(char::is_control)
    {
        return Err("Select a valid repository directory before trusting it.".into());
    }
    // Run outside the untrusted repository so Git does not inspect its local config first.
    let cwd = std::env::temp_dir();
    let mut read_args = vec!["config"];
    read_args.extend_from_slice(scope);
    read_args.extend(["--null", "--get-all", "safe.directory"]);
    let existing =
        match git::run_checked(git, &cwd, &read_args, None, Duration::from_secs(15), None) {
            Ok(bytes) => git::text(bytes)?,
            Err(error) if error.kind == git::FailureKind::Exit && error.exit_code == Some(1) => {
                String::new()
            }
            Err(error) => return Err(error.to_string()),
        };
    if existing.split('\0').any(|entry| entry == directory) {
        return Ok(());
    }
    let mut write_args = vec!["config"];
    write_args.extend_from_slice(scope);
    write_args.extend(["--add", "--", "safe.directory", directory]);
    git::run(git, &cwd, &write_args)?;
    Ok(())
}
