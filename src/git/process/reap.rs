//! Reap a Git child without signaling a PID that may already have been reused.
//!
//! `wait` releases the pid. After that, the same number can name another
//! process, so a late `kill` is not safe. The waiter is the only thread that
//! signals, and it does so only before it reaps.

use std::{
    io,
    process::{Child, ExitStatus},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

pub(super) fn wait_child(child: &mut Child, pid: u32, stop: &AtomicBool) -> io::Result<ExitStatus> {
    let Some(pid) = i32::try_from(pid).ok().filter(|pid| *pid > 0) else {
        return child.wait();
    };
    #[cfg(target_os = "linux")]
    if let Some(status) = wait_pidfd(child, pid, stop) {
        return status;
    }
    wait_polling(child, pid, stop)
}

fn signal_group(pid: i32) {
    // SAFETY: `pid` is this Git child, started in its own process group, and
    // this thread has not reaped it. The pid and the group id still name that
    // child or its zombie, not a recycled id.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
        libc::kill(pid, libc::SIGKILL);
    }
}

fn wait_polling(child: &mut Child, pid: i32, stop: &AtomicBool) -> io::Result<ExitStatus> {
    let mut delay = Duration::from_millis(2);
    loop {
        if stop.load(Ordering::Acquire) {
            signal_group(pid);
            return child.wait();
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(50));
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(target_os = "linux")]
fn wait_pidfd(child: &mut Child, pid: i32, stop: &AtomicBool) -> Option<io::Result<ExitStatus>> {
    // SAFETY: `pid` is our unreaped child. Both arguments are widened so the
    // variadic syscall does not pass a truncated register. A negative return
    // means this kernel cannot open a pidfd.
    let pidfd = unsafe {
        libc::syscall(
            libc::SYS_pidfd_open,
            libc::c_long::from(pid),
            libc::c_long::from(0i32),
        )
    };
    if pidfd < 0 {
        return None;
    }
    let Ok(pidfd) = i32::try_from(pidfd) else {
        return None;
    };
    // SAFETY: `pidfd` is the descriptor just opened. CLOEXEC keeps Git
    // descendants from inheriting it.
    unsafe {
        libc::fcntl(pidfd, libc::F_SETFD, libc::FD_CLOEXEC);
    }
    let status = loop {
        if stop.load(Ordering::Acquire) {
            signal_group(pid);
            break child.wait();
        }
        let mut pollfd = libc::pollfd {
            fd: pidfd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: `pollfd` refers to the open pidfd. The timeout is 10 ms so a
        // stop request is noticed while the process is still alive.
        let rc = unsafe { libc::poll(&mut pollfd, 1 as libc::nfds_t, 10) };
        if rc < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            break child.wait();
        }
        if (pollfd.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR)) != 0 {
            // The child is a zombie until `wait` below, so the group id is
            // still ours if a stop arrived in the same wake-up.
            if stop.load(Ordering::Acquire) {
                signal_group(pid);
            }
            break child.wait();
        }
    };
    // SAFETY: `pidfd` is still open and is not used again.
    unsafe { libc::close(pidfd) };
    Some(status)
}
