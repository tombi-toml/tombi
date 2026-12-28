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

    while is_alive(id) {
        std::thread::sleep(POLL_INTERVAL);
    }
}

#[cfg(unix)]
fn is_alive(id: u32) -> bool {
    let Some(pid) = i32::try_from(id)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return false;
    };
    // Any other error, such as EPERM, means that the process exists.
    rustix::process::test_kill_process(pid) != Err(rustix::io::Errno::SRCH)
}

#[cfg(windows)]
fn wait_for_exit(id: u32) {
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};

    use windows_sys::Win32::{
        Foundation::{ERROR_ACCESS_DENIED, WAIT_OBJECT_0},
        System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    };

    // SAFETY: The call takes no pointers.
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, id) };
    if handle.is_null() {
        if std::io::Error::last_os_error().raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) {
            // The process exists but cannot be watched.
            park_forever();
        }
        return;
    }
    // SAFETY: `OpenProcess` returned a valid handle that nothing else owns.
    let process = unsafe { OwnedHandle::from_raw_handle(handle) };
    // SAFETY: The handle stays open during the call.
    if unsafe { WaitForSingleObject(process.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
        park_forever();
    }
}

#[cfg(windows)]
fn park_forever() -> ! {
    loop {
        std::thread::park();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::is_alive;

    #[test]
    fn reaped_process_is_not_alive() {
        let mut child = std::process::Command::new("cat")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        assert!(is_alive(child.id()));

        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!is_alive(child.id()));
    }
}
