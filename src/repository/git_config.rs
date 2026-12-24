//! repository git config implementation.
use super::*;

/// How `git push` treats a submodule commit that is not on the remote.
/// `push.recurseSubmodules`: `no`, `check`, or `on-demand`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PushSubmodules {
    #[default]
    Ignore,
    Check,
    OnDemand,
}

impl PushSubmodules {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ignore => "ignore submodules",
            Self::Check => "abort if any needs to be pushed",
            Self::OnDemand => "push submodules first",
        }
    }

    fn as_config(self) -> &'static str {
        match self {
            Self::Ignore => "no",
            Self::Check => "check",
            Self::OnDemand => "on-demand",
        }
    }

    fn parse(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "check" => Self::Check,
            "on-demand" | "only" | "true" | "yes" | "on" | "1" => Self::OnDemand,
            _ => Self::Ignore,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub name: String,
    pub email: String,
    /// `pull.rebase`. `merges` and `interactive` load as rebase and stay until edited.
    pub pull_rebase: bool,
    /// `fetch.prune`. Defaults to `true` when unset.
    pub prune: bool,
    /// `fetch.pruneTags`.
    pub prune_tags: bool,
    /// `fetch.recurseSubmodules` when it is boolean true. `on-demand` loads as off.
    pub fetch_submodules: bool,
    /// `pull.recurseSubmodules` when it is boolean true.
    pub update_submodules: bool,
    /// `sannygit.initializeSubmodules`. Git has no key for initializing new submodules.
    pub initialize_submodules: bool,
    pub push_submodules: PushSubmodules,
    pub gpg_program: String,
    pub signing_key: String,
    /// `commit.gpgsign`.
    pub sign_commits: bool,
    /// `sannygit.textEncoding`. Empty is the system default. Git's `i18n.*` keys encode
    /// commit messages, not the files this dialog is choosing.
    pub encoding: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: String::new(),
            email: String::new(),
            pull_rebase: false,
            prune: true,
            prune_tags: false,
            fetch_submodules: false,
            update_submodules: false,
            initialize_submodules: false,
            push_submodules: PushSubmodules::default(),
            gpg_program: String::new(),
            signing_key: String::new(),
            sign_commits: false,
            encoding: String::new(),
        }
    }
}

pub fn settings(git: &GitContext, root: &Path) -> Result<Settings, String> {
    Ok(parse_settings(&local_config(git, root)?))
}

pub fn save_settings(git: &GitContext, root: &Path, values: &Settings) -> Result<Settings, String> {
    if [
        &values.name,
        &values.email,
        &values.gpg_program,
        &values.signing_key,
        &values.encoding,
    ]
    .iter()
    .any(|value| value.len() > 4096 || value.chars().any(char::is_control))
    {
        return Err("Settings values must be single lines up to 4 KiB.".into());
    }
    let listed = local_config(git, root)?;
    let current = parse_settings(&listed);
    // Write only values that differ from the loaded local config. A no-op OK then
    // leaves inherited and special values (`on-demand`, `merges`, `only`) in place.
    for (key, value, previous) in [
        ("user.name", &values.name, &current.name),
        ("user.email", &values.email, &current.email),
        ("gpg.program", &values.gpg_program, &current.gpg_program),
        ("user.signingkey", &values.signing_key, &current.signing_key),
        ("sannygit.textEncoding", &values.encoding, &current.encoding),
    ] {
        if value.is_empty() {
            if key_present(&listed, key) {
                unset_key(git, root, key)?;
            }
        } else if value != previous {
            replace_key(git, root, key, value)?;
        }
    }
    for (key, value, previous) in [
        ("pull.rebase", values.pull_rebase, current.pull_rebase),
        ("fetch.prune", values.prune, current.prune),
        ("fetch.pruneTags", values.prune_tags, current.prune_tags),
        (
            "fetch.recurseSubmodules",
            values.fetch_submodules,
            current.fetch_submodules,
        ),
        (
            "pull.recurseSubmodules",
            values.update_submodules,
            current.update_submodules,
        ),
        (
            "sannygit.initializeSubmodules",
            values.initialize_submodules,
            current.initialize_submodules,
        ),
        ("commit.gpgsign", values.sign_commits, current.sign_commits),
    ] {
        if value != previous {
            replace_key(git, root, key, if value { "true" } else { "false" })?;
        }
    }
    if values.push_submodules != current.push_submodules {
        replace_key(
            git,
            root,
            "push.recurseSubmodules",
            values.push_submodules.as_config(),
        )?;
    }
    settings(git, root)
}

fn local_config(git: &GitContext, root: &Path) -> Result<String, String> {
    git::text(git::run(
        git,
        root,
        &["config", "--local", "--null", "--list"],
    )?)
}

fn parse_settings(listed: &str) -> Settings {
    let mut settings = Settings::default();
    for item in listed.split('\0') {
        let Some((key, value)) = item.split_once('\n') else {
            continue;
        };
        match key.to_ascii_lowercase().as_str() {
            "user.name" => settings.name = value.into(),
            "user.email" => settings.email = value.into(),
            "pull.rebase" => settings.pull_rebase = rebase_enabled(value),
            "fetch.prune" => settings.prune = config_bool(value),
            "fetch.prunetags" => settings.prune_tags = config_bool(value),
            "fetch.recursesubmodules" => settings.fetch_submodules = config_bool(value),
            "pull.recursesubmodules" => settings.update_submodules = config_bool(value),
            "sannygit.initializesubmodules" => settings.initialize_submodules = config_bool(value),
            "push.recursesubmodules" => settings.push_submodules = PushSubmodules::parse(value),
            "gpg.program" => settings.gpg_program = value.into(),
            "user.signingkey" => settings.signing_key = value.into(),
            "commit.gpgsign" => settings.sign_commits = config_bool(value),
            "sannygit.textencoding" => settings.encoding = value.into(),
            _ => {}
        }
    }
    settings
}

fn rebase_enabled(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "true" | "yes" | "on" | "1" | "merges" | "interactive"
    )
}

fn config_bool(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "true" | "yes" | "on" | "1"
    )
}

fn key_present(listed: &str, key: &str) -> bool {
    listed.split('\0').any(|item| {
        item.split_once('\n')
            .is_some_and(|(name, _)| name.eq_ignore_ascii_case(key))
    })
}

fn replace_key(git: &GitContext, root: &Path, key: &str, value: &str) -> Result<(), String> {
    git::run(
        git,
        root,
        &["config", "--local", "--replace-all", "--", key, value],
    )?;
    Ok(())
}

fn unset_key(git: &GitContext, root: &Path, key: &str) -> Result<(), String> {
    git::run(git, root, &["config", "--local", "--unset-all", "--", key])?;
    Ok(())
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

pub fn trust_ssl_certificate(
    git: &GitContext,
    root: &Path,
    origin: &str,
    cert_path: &Path,
) -> Result<(), String> {
    let ca_key = format!("http.{origin}.sslCAInfo");
    let ca_value = crate::ssl_cert::git_config_path(cert_path);
    git::run(git, root, &["config", "--local", &ca_key, &ca_value])?;
    let verify_key = format!("http.{origin}.sslVerify");
    let _ = git::run_checked(
        git,
        root,
        &["config", "--local", "--unset-all", &verify_key],
        None,
        Duration::from_secs(15),
        None,
    );
    #[cfg(target_os = "windows")]
    if uses_schannel_backend(git, root) {
        let backend_key = format!("http.{origin}.sslBackend");
        git::run(git, root, &["config", "--local", &backend_key, "openssl"])?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub(super) fn uses_schannel_backend(git: &GitContext, cwd: &Path) -> bool {
    git::run_checked(
        git,
        cwd,
        &["config", "--get", "http.sslBackend"],
        None,
        Duration::from_secs(5),
        None,
    )
    .ok()
    .is_some_and(|stdout| {
        String::from_utf8_lossy(&stdout)
            .trim()
            .eq_ignore_ascii_case("schannel")
    })
}

#[cfg(target_os = "windows")]
fn clone_needs_openssl_backend(git: &GitContext, cwd: &Path) -> bool {
    uses_schannel_backend(git, cwd)
}

#[cfg(not(target_os = "windows"))]
fn clone_needs_openssl_backend(_git: &GitContext, _cwd: &Path) -> bool {
    false
}

pub(super) fn clone_ssl_config_entries(
    git: &GitContext,
    cwd: &Path,
    source: &str,
    disable_ssl_verify: bool,
    trusted_ssl_ca: Option<&(String, String)>,
) -> Vec<String> {
    if let Some((origin, ca_path)) = trusted_ssl_ca {
        let mut entries = vec![format!("http.{origin}.sslCAInfo={ca_path}")];
        if clone_needs_openssl_backend(git, cwd) {
            entries.push(format!("http.{origin}.sslBackend=openssl"));
        }
        entries
    } else if disable_ssl_verify {
        let key = crate::ssl_cert::HttpsOrigin::parse(source)
            .map(|o| format!("http.{}.sslVerify=false", o.git_origin))
            .unwrap_or_else(|| "http.sslVerify=false".to_owned());
        vec![key]
    } else {
        Vec::new()
    }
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

pub fn system_encoding_name() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetACP() -> u32;
        }
        // SAFETY: GetACP takes no arguments and returns the process ANSI code page.
        let acp = unsafe { GetACP() };
        match acp {
            65001 => "UTF-8".to_owned(),
            932 => "MS932".to_owned(),
            936 => "GBK".to_owned(),
            949 => "MS949".to_owned(),
            950 => "Big5".to_owned(),
            20866 => "KOI8-R".to_owned(),
            _ => format!("Cp{acp}"),
        }
    }
    #[cfg(not(windows))]
    {
        "UTF-8".to_owned()
    }
}
