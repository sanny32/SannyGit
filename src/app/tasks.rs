//! Shared ownership of background channels, cancellation and worker lifetimes.
use eframe::egui::Context;
use std::{
    cell::Cell,
    sync::{atomic::AtomicBool, mpsc, Arc},
    thread::JoinHandle,
    time::Duration,
};

pub(super) struct TaskHandle<T> {
    receiver: mpsc::Receiver<T>,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    completed: Cell<bool>,
    streaming: bool,
}

impl<T> TaskHandle<T> {
    pub(super) fn cancel(&self) {
        crate::git::signal_cancel(&self.cancel);
    }

    pub(super) fn cancellation(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub(super) fn try_recv(&self) -> Result<T, mpsc::TryRecvError> {
        let result = self.receiver.try_recv();
        if matches!(result, Err(mpsc::TryRecvError::Disconnected))
            || (!self.streaming && result.is_ok())
        {
            self.completed.set(true);
        }
        result
    }

    pub(super) fn poll_next(&self) -> Option<Result<T, ()>> {
        match self.try_recv() {
            Ok(value) => Some(Ok(value)),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(())),
        }
    }

    /// Only used by shutdown and tests; frame polling remains nonblocking.
    pub(super) fn recv_timeout(&self, timeout: Duration) -> Result<T, mpsc::RecvTimeoutError> {
        let result = self.receiver.recv_timeout(timeout);
        if matches!(result, Err(mpsc::RecvTimeoutError::Disconnected))
            || (!self.streaming && result.is_ok())
        {
            self.completed.set(true);
        }
        result
    }

    #[cfg(test)]
    pub(super) fn recv(&self) -> Result<T, mpsc::RecvError> {
        let result = self.receiver.recv();
        if !self.streaming || result.is_err() {
            self.completed.set(true);
        }
        result
    }

    pub(super) fn poll(slot: &mut Option<Self>) -> Option<Result<T, String>> {
        let result = match slot.as_ref()?.poll_next()? {
            Ok(value) => Ok(value),
            Err(()) => Err("Background reader stopped unexpectedly".into()),
        };
        *slot = None;
        Some(result)
    }
}

impl<T: Send + 'static> TaskHandle<T> {
    pub(super) fn spawn(
        name: &str,
        repaint: Option<Context>,
        cancel: Option<Arc<AtomicBool>>,
        job: impl FnOnce(Arc<AtomicBool>) -> T + Send + 'static,
    ) -> std::io::Result<Self> {
        Self::spawn_channel(name, repaint, cancel, false, move |sender, cancel| {
            let _ = sender.send(job(cancel));
        })
    }

    pub(super) fn spawn_channel(
        name: &str,
        repaint: Option<Context>,
        cancel: Option<Arc<AtomicBool>>,
        streaming: bool,
        job: impl FnOnce(mpsc::Sender<T>, Arc<AtomicBool>) + Send + 'static,
    ) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let cancel = cancel.unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
        let flag = cancel.clone();
        let worker = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                // Drop also wakes the frame if the worker unwinds before publishing.
                struct WakeOnDrop(Option<Context>);
                impl Drop for WakeOnDrop {
                    fn drop(&mut self) {
                        if let Some(context) = &self.0 {
                            context.request_repaint();
                        }
                    }
                }
                let _wake = WakeOnDrop(repaint);
                job(sender, flag);
            })?;
        Ok(Self {
            receiver,
            cancel,
            worker: Some(worker),
            completed: Cell::new(false),
            streaming,
        })
    }
}

impl<T> TaskHandle<T> {
    /// Keeps a thread that was started outside `spawn`, such as an external tool.
    pub(super) fn from_join(receiver: mpsc::Receiver<T>, worker: JoinHandle<()>) -> Self {
        Self {
            receiver,
            cancel: Arc::new(AtomicBool::new(false)),
            worker: Some(worker),
            completed: Cell::new(false),
            streaming: true,
        }
    }
}

impl<T> From<mpsc::Receiver<T>> for TaskHandle<T> {
    fn from(receiver: mpsc::Receiver<T>) -> Self {
        Self {
            receiver,
            cancel: Arc::new(AtomicBool::new(false)),
            worker: None,
            completed: Cell::new(false),
            streaming: true,
        }
    }
}

impl<T> Drop for TaskHandle<T> {
    fn drop(&mut self) {
        if !self.completed.get() && !self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            self.cancel();
        }
        // Dropping a JoinHandle detaches; never join a background job on the UI thread.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn dropping_a_live_task_signals_cancel_without_joining() {
        let (release, wait) = mpsc::channel();
        let task = TaskHandle::spawn("task-drop-test", None, None, move |_| wait.recv()).unwrap();
        let cancel = task.cancellation();
        drop(task);
        assert!(cancel.load(Ordering::Acquire));
        release.send(()).unwrap();
    }

    #[test]
    fn completed_tasks_do_not_mark_successful_operations_cancelled() {
        let task = TaskHandle::spawn("task-result-test", None, None, |_| 42).unwrap();
        let cancel = task.cancellation();
        assert_eq!(task.recv_timeout(Duration::from_secs(5)).unwrap(), 42);
        drop(task);
        assert!(!cancel.load(Ordering::Acquire));
    }

    #[test]
    fn streams_keep_all_messages_and_disconnection_is_reported() {
        let task = TaskHandle::spawn_channel("task-stream-test", None, None, true, |sender, _| {
            sender.send(1).unwrap();
            sender.send(2).unwrap();
        })
        .unwrap();
        assert_eq!(task.recv_timeout(Duration::from_secs(5)).unwrap(), 1);
        assert_eq!(task.recv_timeout(Duration::from_secs(5)).unwrap(), 2);
        let mut slot = Some(task);
        let started = std::time::Instant::now();
        let disconnected = loop {
            match TaskHandle::poll(&mut slot) {
                Some(result) => break result.is_err(),
                None if started.elapsed() < Duration::from_secs(5) => std::thread::yield_now(),
                None => break false,
            }
        };
        assert!(disconnected);
        assert!(slot.is_none());
    }
}
