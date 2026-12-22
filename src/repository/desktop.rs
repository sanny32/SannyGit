//! repository desktop implementation.
use super::*;

pub fn ensure_config_file(path: &Path) -> Result<PathBuf, String> {
    let absolute;
    let path = if path.is_absolute() {
        path
    } else {
        absolute = std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path);
        &absolute
    };
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
    }
    path.canonicalize().map_err(|e| e.to_string())
}

pub fn edit_config(path: &Path) -> Result<(), String> {
    let path = ensure_config_file(path)?;
    run_desktop_command(
        text_editor_command(),
        &path,
        "open the config file in a text editor",
    )
}

fn text_editor_command() -> Command {
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        cmd.arg("-t");
        cmd
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("notepad.exe")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Command::new("xdg-open")
    }
}

pub fn edit_file(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot edit file: {error}"))?;
    if !path.is_file() {
        return Err("The working-tree path is not a file".into());
    }
    run_desktop_command(
        text_editor_command(),
        &path,
        "open the file in a text editor",
    )
}

pub fn open_file(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open file: {error}"))?;
    if !path.is_file() {
        return Err("The working-tree path is not a file".into());
    }
    #[cfg(target_os = "macos")]
    let command = Command::new("open");
    #[cfg(target_os = "windows")]
    let command = Command::new("explorer.exe");
    #[cfg(target_os = "linux")]
    let command = Command::new("xdg-open");
    run_desktop_command(command, &path, "open the file")
}

pub fn reveal_file(path: &Path) -> Result<(), String> {
    let folder = path.parent().ok_or("The file has no containing folder")?;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if path.symlink_metadata().is_ok() {
        // Keep the final path component so that revealing a symlink selects the link.
        let folder = folder
            .canonicalize()
            .map_err(|error| format!("Cannot open containing folder: {error}"))?;
        let name = path.file_name().ok_or("The file has no name")?;
        let path = folder.join(name);
        #[cfg(target_os = "macos")]
        let mut command = Command::new("open");
        #[cfg(target_os = "macos")]
        command.arg("-R");
        #[cfg(target_os = "windows")]
        let mut command = Command::new("explorer.exe");
        #[cfg(target_os = "windows")]
        command.arg("/select,");
        return run_desktop_command(command, &path, "reveal the file");
    }
    reveal(folder)
}

pub fn reveal(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open repository folder: {error}"))?;
    if !path.is_dir() {
        return Err("Repository folder does not exist".into());
    }
    #[cfg(target_os = "macos")]
    let command = Command::new("open");
    #[cfg(target_os = "windows")]
    let command = Command::new("explorer.exe");
    #[cfg(target_os = "linux")]
    let command = Command::new("xdg-open");
    run_desktop_command(command, &path, "open the repository folder")
}

impl TerminalCommand {
    pub(super) fn new(program: impl Into<std::ffi::OsString>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            current_dir: None,
            new_console: false,
        }
    }

    pub(super) fn arg(mut self, value: impl Into<std::ffi::OsString>) -> Self {
        self.args.push(value.into());
        self
    }

    #[cfg(any(not(target_os = "macos"), test))]
    pub(super) fn current_dir(mut self, dir: &Path) -> Self {
        self.current_dir = Some(dir.to_path_buf());
        self
    }

    #[cfg(any(target_os = "windows", test))]
    pub(super) fn new_console(mut self) -> Self {
        self.new_console = true;
        self
    }
}

pub fn open_in_terminal(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open terminal: {error}"))?;
    if !path.is_dir() {
        return Err("Repository folder does not exist".into());
    }
    let candidates = terminal_commands(&path);
    try_spawn_terminal_candidates(&candidates, spawn_terminal_command)
}

fn terminal_commands(path: &Path) -> Vec<TerminalCommand> {
    #[cfg(target_os = "macos")]
    {
        macos_terminal_commands(path)
    }
    #[cfg(target_os = "windows")]
    {
        windows_terminal_commands(path)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let env_terminal = std::env::var_os("TERMINAL");
        linux_terminal_commands(path, env_terminal.as_deref())
    }
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn macos_terminal_commands(path: &Path) -> Vec<TerminalCommand> {
    vec![TerminalCommand::new("open")
        .arg("-a")
        .arg("Terminal")
        .arg(path.as_os_str())]
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn strip_windows_verbatim(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(stripped) = text.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn windows_terminal_commands(path: &Path) -> Vec<TerminalCommand> {
    let dir = strip_windows_verbatim(path);
    vec![
        TerminalCommand::new("wt.exe")
            .arg("-d")
            .arg(dir.as_os_str())
            .current_dir(&dir),
        TerminalCommand::new("pwsh.exe")
            .current_dir(&dir)
            .new_console(),
        TerminalCommand::new("powershell.exe")
            .current_dir(&dir)
            .new_console(),
        TerminalCommand::new("cmd.exe")
            .current_dir(&dir)
            .new_console(),
    ]
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
pub(super) fn flag_with_path(prefix: &str, path: &Path) -> std::ffi::OsString {
    let mut value = std::ffi::OsString::from(prefix);
    value.push(path.as_os_str());
    value
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
pub(super) fn linux_terminal_commands(
    path: &Path,
    env_terminal: Option<&std::ffi::OsStr>,
) -> Vec<TerminalCommand> {
    let mut commands = Vec::new();
    if let Some(program) = env_terminal.filter(|value| {
        !value.is_empty() && value.to_str().is_none_or(|text| !text.trim().is_empty())
    }) {
        commands.push(TerminalCommand::new(program).current_dir(path));
    }
    commands.extend([
        TerminalCommand::new("xdg-terminal-exec").current_dir(path),
        TerminalCommand::new("x-terminal-emulator").current_dir(path),
        TerminalCommand::new("gnome-terminal")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("konsole")
            .arg("--workdir")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("xfce4-terminal")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("alacritty")
            .arg("--working-directory")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("kitty")
            .arg("--directory")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("wezterm")
            .arg("start")
            .arg("--cwd")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("ghostty")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("tilix")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("mate-terminal")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("foot")
            .arg("--working-directory")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("xterm").current_dir(path),
    ]);
    commands
}

pub(super) fn spawn_terminal_command(candidate: &TerminalCommand) -> std::io::Result<()> {
    let mut command = Command::new(&candidate.program);
    command.args(&candidate.args);
    if let Some(dir) = &candidate.current_dir {
        command.current_dir(dir);
    }
    #[cfg(target_os = "windows")]
    if candidate.new_console {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x00000010); // CREATE_NEW_CONSOLE
    } else {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    #[cfg(not(target_os = "windows"))]
    {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    let mut child = command.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub(super) fn try_spawn_terminal_candidates(
    candidates: &[TerminalCommand],
    mut spawn: impl FnMut(&TerminalCommand) -> std::io::Result<()>,
) -> Result<(), String> {
    for candidate in candidates {
        match spawn(candidate) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("Cannot open terminal: {error}")),
        }
    }
    Err("Cannot open terminal: no supported terminal emulator was found".into())
}

fn run_desktop_command(mut command: Command, path: &Path, action: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let path = strip_windows_verbatim(path);
    #[cfg(target_os = "windows")]
    let path = path.as_path();
    let mut child = command
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Cannot {action}: {error}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn new_repository_window(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open repository: {error}"))?;
    if !path.is_dir() {
        return Err("Repository folder does not exist".into());
    }
    spawn_window(Some(&path))
}

pub fn new_window() -> Result<(), String> {
    spawn_window(None)
}

fn spawn_window(path: Option<&Path>) -> Result<(), String> {
    let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    command.env_remove("SANNYGIT_OPEN_REPOSITORY");
    if let Some(path) = path {
        command.env("SANNYGIT_OPEN_REPOSITORY", path);
    }
    let mut child = command
        .env("SANNYGIT_SECONDARY_WINDOW", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Cannot open new window: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn is_obsolete(path: &Path) -> bool {
    !path.is_dir() || !path.join(".git").exists()
}

pub fn open_in_vscode(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open repository in VS Code: {error}"))?;
    if !path.is_dir() {
        return Err("Repository folder does not exist".into());
    }
    #[cfg(target_os = "windows")]
    let target = strip_windows_verbatim(&path);
    #[cfg(not(target_os = "windows"))]
    let target = path;
    let candidates = vscode_candidates(&target);
    let mut last_error = None;
    for (program, args) in candidates {
        let mut command = Command::new(&program);
        command
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        match command.spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
            Err(error) => last_error = Some(error.to_string()),
        }
    }
    Err(format!(
        "Cannot open Visual Studio Code. Make sure 'code' is installed and available in PATH.{}",
        last_error.map(|e| format!(" ({e})")).unwrap_or_default()
    ))
}

fn vscode_candidates(target: &Path) -> Vec<(std::ffi::OsString, Vec<std::ffi::OsString>)> {
    let arg = target.as_os_str().to_os_string();
    #[cfg(target_os = "windows")]
    {
        let mut list = vec![
            ("code.cmd".into(), vec![arg.clone()]),
            ("code".into(), vec![arg.clone()]),
        ];
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let bin = PathBuf::from(local).join(r"Programs\Microsoft VS Code\bin\code.cmd");
            if bin.is_file() {
                list.push((bin.into_os_string(), vec![arg.clone()]));
            }
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            let bin = PathBuf::from(pf).join(r"Microsoft VS Code\bin\code.cmd");
            if bin.is_file() {
                list.push((bin.into_os_string(), vec![arg]));
            }
        }
        list
    }
    #[cfg(target_os = "macos")]
    {
        vec![
            ("code".into(), vec![arg.clone()]),
            (
                "open".into(),
                vec!["-a".into(), "Visual Studio Code".into(), arg],
            ),
        ]
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        vec![("code".into(), vec![arg])]
    }
}
