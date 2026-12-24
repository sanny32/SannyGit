//! Structured, correlation-aware application logging with bounded rotation.
mod format;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    fmt,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    thread::{self, JoinHandle},
};

const MAX_FILE_SIZE: u64 = 5 * 1024 * 1024;
static LOGGER: Mutex<Option<Logger>> = Mutex::new(None);
static NEXT_OPERATION_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static CURRENT_OPERATION: RefCell<Option<OperationContext>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub enum Level {
    Off,
    Error,
    Warn,
    #[default]
    Info,
    Debug,
}

impl Level {
    pub const ALL: [Self; 5] = [Self::Off, Self::Error, Self::Warn, Self::Info, Self::Debug];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Error => "Errors",
            Self::Warn => "Warnings and errors",
            Self::Info => "Information",
            Self::Debug => "Debug",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
        }
    }

    fn records(self, event: Self) -> bool {
        event != Self::Off && event <= self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    App,
    Ui,
    Job,
    Git,
    Persistence,
    Llm,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Ui => "ui",
            Self::Job => "job",
            Self::Git => "git",
            Self::Persistence => "persistence",
            Self::Llm => "llm",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Err,
    Cancelled,
    TimedOut,
    StartFailed,
    OutputLimit,
    IoError,
    WorkerError,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Err => "err",
            Self::Cancelled => "cancelled",
            Self::TimedOut => "timed_out",
            Self::StartFailed => "start_failed",
            Self::OutputLimit => "output_limit",
            Self::IoError => "io_error",
            Self::WorkerError => "worker_error",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OperationId(u64);

impl OperationId {
    pub fn next() -> Self {
        Self(NEXT_OPERATION_ID.fetch_add(1, Ordering::Relaxed))
    }
}

impl fmt::Display for OperationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "op-{}", self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationContext {
    pub id: OperationId,
    pub repo: Option<String>,
    pub branch: Option<String>,
}

impl OperationContext {
    pub fn new(repo: Option<String>, branch: Option<String>) -> Self {
        Self {
            id: OperationId::next(),
            repo,
            branch,
        }
    }
}

pub struct OperationScope {
    previous: Option<OperationContext>,
}

impl Drop for OperationScope {
    fn drop(&mut self) {
        let previous = self.previous.take();
        CURRENT_OPERATION.with(|slot| {
            *slot.borrow_mut() = previous;
        });
    }
}

pub fn enter_operation(context: OperationContext) -> OperationScope {
    let previous = CURRENT_OPERATION.with(|slot| slot.borrow_mut().replace(context));
    OperationScope { previous }
}

pub fn current_operation() -> Option<OperationContext> {
    CURRENT_OPERATION.with(|slot| slot.borrow().clone())
}

pub struct Event<'a> {
    pub(crate) level: Level,
    pub(crate) category: Category,
    pub(crate) name: &'static str,
    pub(crate) operation: Option<OperationId>,
    pub(crate) repo: Option<&'a str>,
    pub(crate) branch: Option<&'a str>,
    pub(crate) duration_ms: Option<u128>,
    pub(crate) outcome: Option<Outcome>,
    pub(crate) fields: Vec<(&'static str, String)>,
}

impl<'a> Event<'a> {
    pub fn new(level: Level, category: Category, name: &'static str) -> Self {
        Self {
            level,
            category,
            name,
            operation: None,
            repo: None,
            branch: None,
            duration_ms: None,
            outcome: None,
            fields: Vec::new(),
        }
    }

    pub fn context(mut self, ctx: &'a OperationContext) -> Self {
        self.operation = Some(ctx.id);
        if self.repo.is_none() {
            self.repo = ctx.repo.as_deref();
        }
        if self.branch.is_none() {
            self.branch = ctx.branch.as_deref();
        }
        self
    }

    pub fn repo(mut self, path: &'a str) -> Self {
        if !path.trim().is_empty() {
            self.repo = Some(path);
        }
        self
    }

    pub fn repo_opt(mut self, path: Option<&'a str>) -> Self {
        if let Some(path) = path.filter(|value| !value.trim().is_empty()) {
            self.repo = Some(path);
        }
        self
    }

    pub fn branch_opt(mut self, name: Option<&'a str>) -> Self {
        if let Some(name) = name.filter(|value| !value.trim().is_empty()) {
            self.branch = Some(name);
        }
        self
    }

    pub fn duration_ms(mut self, ms: u128) -> Self {
        self.duration_ms = Some(ms);
        self
    }

    pub fn outcome(mut self, outcome: Outcome) -> Self {
        self.outcome = Some(outcome);
        self
    }

    pub fn field(mut self, key: &'static str, value: impl fmt::Display) -> Self {
        self.fields.push((key, value.to_string()));
        self
    }

    pub fn detail(self, text: impl AsRef<str>) -> Self {
        self.field("detail", text.as_ref())
    }
}

struct Logger {
    level: Level,
    sender: mpsc::SyncSender<String>,
    worker: JoinHandle<()>,
    error: Arc<Mutex<Option<String>>>,
}

pub fn path() -> Option<PathBuf> {
    crate::persistence::data_dir().map(|dir| dir.join("sannygit.log"))
}

pub fn configure(level: Level) -> Result<(), String> {
    let mut logger = LOGGER.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(logger) = logger.as_mut() {
        logger.level = level;
    } else if level != Level::Off {
        let path = path().ok_or("Cannot determine the application log location.")?;
        *logger = Some(
            Logger::start(path, level)
                .map_err(|error| format!("Cannot start the application log writer: {error}"))?,
        );
    }
    Ok(())
}

pub fn emit(event: Event<'_>) {
    let ambient = current_operation();
    let logger = LOGGER.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(logger) = logger.as_ref() {
        logger.emit(&event, ambient.as_ref());
    }
}

pub fn take_error() -> Option<String> {
    let logger = LOGGER.lock().unwrap_or_else(|error| error.into_inner());
    let logger = logger.as_ref()?;
    let mut error = logger
        .error
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    error.take()
}

pub fn shutdown() {
    let logger = LOGGER
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .take();
    if let Some(logger) = logger {
        logger.finish();
    }
}

impl Logger {
    fn start(path: PathBuf, level: Level) -> io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel::<String>(1024);
        let error = Arc::new(Mutex::new(None));
        let worker_error = Arc::clone(&error);
        let worker = thread::Builder::new()
            .name("application-log".into())
            .spawn(move || {
                let mut failed = false;
                for line in receiver {
                    match append(&path, &line, MAX_FILE_SIZE) {
                        Ok(()) => failed = false,
                        Err(error) if !failed => {
                            let mut pending = worker_error
                                .lock()
                                .unwrap_or_else(|error| error.into_inner());
                            *pending = Some(format!("Cannot write the application log: {error}"));
                            failed = true;
                        }
                        Err(_) => {}
                    }
                }
            })?;
        Ok(Self {
            level,
            sender,
            worker,
            error,
        })
    }

    fn emit(&self, event: &Event<'_>, ambient: Option<&OperationContext>) {
        if !self.level.records(event.level) {
            return;
        }
        let line = format::format_event(Utc::now(), event, ambient);
        // Logging must not block Git workers or the UI when the disk is busy.
        let _ = self.sender.try_send(line);
    }

    fn finish(self) {
        drop(self.sender);
        let _ = self.worker.join();
    }
}

fn open_private(path: &Path, append: bool) -> io::Result<fs::File> {
    let mut opts = OpenOptions::new();
    opts.create(true);
    if append {
        opts.append(true);
    } else {
        opts.truncate(false).read(true).write(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}

fn append(path: &Path, line: &str, max_size: u64) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(directory, fs::Permissions::from_mode(0o700));
        }
    }
    // Separate windows can run in separate processes using the same log.
    let lock = open_private(&path.with_extension("log.lock"), false)?;
    lock.lock()?;
    let mut file = open_private(path, true)?;
    let size = file.metadata()?.len();
    if size > 0 && size.saturating_add(line.len() as u64) > max_size {
        drop(file);
        fs::rename(path, path.with_extension("log.1"))?;
        file = open_private(path, true)?;
    }
    file.write_all(line.as_bytes())
}

#[cfg(test)]
mod tests;
