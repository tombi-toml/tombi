//! Ends the server with the editor, even if the editor dies without closing the
//! channel (another process may still hold its end open).

/// Watches on a thread of its own, so that a blocked runtime cannot delay the exit.
pub fn watch(id: u32) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("client-process-watch".to_string())
        .spawn(move || {
            wait_for_exit(id);
            // Do not log here: nobody reads the stderr of a dead client, and a
            // write to a full pipe would block the exit.
            // 1 is the exit code of a server that ends without a `shutdown` request.
            std::process::exit(1);
        })?;
    Ok(())
}

#[cfg(unix)]
fn wait_for_exit(id: u32) {
    const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(3);

    let Some(pid) = i32::try_from(id)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return;
    };
    // Polling is the fallback: it does not see that a process has exited until
    // its parent reaps it.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if wait_for_exit_event(pid).is_ok() {
        return;
    }
    while is_alive(pid) {
        std::thread::sleep(POLL_INTERVAL);
    }
}

#[cfg(target_os = "linux")]
fn wait_for_exit_event(pid: rustix::process::Pid) -> rustix::io::Result<()> {
    use rustix::{
        event::{PollFd, PollFlags, poll},
        io::{Errno, retry_on_intr},
        process::{PidfdFlags, pidfd_open},
    };

    let process = match pidfd_open(pid, PidfdFlags::empty()) {
        Err(Errno::SRCH) => return Ok(()),
        result => result?,
    };
    retry_on_intr(|| poll(&mut [PollFd::new(&process, PollFlags::IN)], None))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn wait_for_exit_event(pid: rustix::process::Pid) -> rustix::io::Result<()> {
    use rustix::{
        buffer::spare_capacity,
        event::kqueue::{Event, EventFilter, EventFlags, ProcessEvents, kevent, kqueue},
        io::{Errno, retry_on_intr},
    };

    let queue = kqueue()?;
    let changes = [Event::new(
        EventFilter::Proc {
            pid,
            flags: ProcessEvents::EXIT,
        },
        EventFlags::ADD,
        std::ptr::null_mut(),
    )];
    let mut events = Vec::with_capacity(1);
    // SAFETY: The change registers a process, not a file descriptor.
    retry_on_intr(|| unsafe { kevent(&queue, &changes, spare_capacity(&mut events), None) })?;
    match events.first() {
        Some(event) if event.flags().contains(EventFlags::ERROR) => {
            let error = Errno::from_raw_os_error(event.data() as i32);
            // The process is already gone.
            if error == Errno::SRCH {
                Ok(())
            } else {
                Err(error)
            }
        }
        _ => Ok(()),
    }
}

#[cfg(unix)]
fn is_alive(pid: rustix::process::Pid) -> bool {
    // Any other error, such as EPERM, means that the process exists.
    rustix::process::test_kill_process(pid) != Err(rustix::io::Errno::SRCH)
}

#[cfg(windows)]
fn wait_for_exit(id: u32) {
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};

    use windows_sys::Win32::{
        Foundation::{ERROR_INVALID_PARAMETER, WAIT_OBJECT_0},
        System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    };

    // SAFETY: The call takes no pointers.
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, id) };
    if handle.is_null() {
        let error = std::io::Error::last_os_error();
        // There is no process with this ID.
        if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            return;
        }
        never_exit(id, &error);
    }
    // SAFETY: `OpenProcess` returned a valid handle that nothing else owns.
    let process = unsafe { OwnedHandle::from_raw_handle(handle) };
    // SAFETY: The handle stays open during the call.
    if unsafe { WaitForSingleObject(process.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
        never_exit(id, &std::io::Error::last_os_error());
    }
}

/// Keeps the server usable when the process exists but cannot be watched.
#[cfg(windows)]
fn never_exit(id: u32, error: &std::io::Error) -> ! {
    log::warn!(
        "cannot watch the client process {id}, so the server will not exit with it: {error}"
    );
    loop {
        std::thread::park();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn reaped_process_is_not_alive() {
        let mut child = std::process::Command::new("cat")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let pid = rustix::process::Pid::from_child(&child);
        assert!(is_alive(pid));

        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!is_alive(pid));
        // Returns at once for a process that is already gone.
        wait_for_exit(child.id());
    }
}
