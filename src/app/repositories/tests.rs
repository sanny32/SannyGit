use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::theme::ThemeChoice;
#[cfg(test)]
use std::sync::mpsc;
use std::{collections::HashMap, path::Path};

mod bookmark_persistence;
mod clone_state;
mod list_refresh;
mod repository_removal;
mod results_and_dialogs;

#[derive(Default)]
struct Storage(HashMap<String, String>);
impl eframe::Storage for Storage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

fn finish_restore(app: &mut SannyGitApp) {
    // Parallel integration tests can delay Git process startup on Windows CI.
    // Return as soon as the worker finishes, but allow for a loaded runner.
    let deadline = Instant::now() + Duration::from_secs(30);
    while app.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        app.poll_worker();
    }
    assert!(!app.busy(), "Repository restore did not finish");
}
