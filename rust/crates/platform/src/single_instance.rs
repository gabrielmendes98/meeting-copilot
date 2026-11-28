//! One running copy per user session: the replacement for `app.requestSingleInstanceLock()` and
//! the `second-instance` event (`src/main.ts:1011-1017`), where a second launch quit and the
//! first instance opened its workspace.
//!
//! Windows uses a named mutex `Local\{name}` as the lock and a named auto-reset event
//! `Local\{name}.signal` for "open your workspace". Signals coalesce: several launches between two
//! polls count once.

use std::fmt;
use std::time::Duration;

/// The lock held by the first instance. Dropping it releases the lock.
pub struct Instance {
    #[cfg(windows)]
    handles: Option<imp::Handles>,
    error: Option<String>,
}

/// Returned to a second instance; [`AlreadyRunning::signal`] asks the first one to show itself.
pub struct AlreadyRunning {
    name: String,
    #[cfg(windows)]
    event: imp::Handle,
}

/// Take the single-instance lock `name` (use [`crate::APP_NAME`]).
///
/// If the OS lock cannot be created at all (or on targets other than Windows), this returns an
/// `Instance` that does not enforce anything; [`Instance::error`] says why.
pub fn acquire(name: &str) -> Result<Instance, AlreadyRunning> {
    imp::acquire(name)
}

/// The kernel object name for `name` with a suffix: `Local\` (per session) and no backslashes.
pub fn object_name(name: &str, suffix: &str) -> String {
    format!("Local\\{}{suffix}", name.replace('\\', "_"))
}

impl Instance {
    /// Whether another launch asked us to open the workspace since the last call (`second-instance`).
    pub fn poll_signals(&self) -> bool {
        self.wait_signal(Duration::ZERO)
    }

    /// Wait up to `timeout` for a signal (for a background thread that forwards signals to the UI).
    pub fn wait_signal(&self, _timeout: Duration) -> bool {
        #[cfg(windows)]
        if let Some(handles) = &self.handles {
            return imp::wait(&handles.event, _timeout);
        }
        false
    }

    /// Why the lock is not enforced, if it is not.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

impl AlreadyRunning {
    /// Ask the first instance to open its workspace.
    pub fn signal(&self) -> Result<(), String> {
        #[cfg(windows)]
        {
            imp::set(&self.event)
        }
        #[cfg(not(windows))]
        {
            Err(crate::not_supported("Single-instance signalling"))
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Debug for AlreadyRunning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AlreadyRunning").field("name", &self.name).finish()
    }
}

impl fmt::Display for AlreadyRunning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is already running.", self.name)
    }
}

impl std::error::Error for AlreadyRunning {}

impl fmt::Debug for Instance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Instance").field("error", &self.error).finish()
    }
}

#[cfg(windows)]
mod imp {
    use super::{AlreadyRunning, Instance, object_name};
    use crate::win::{last_error, pcwstr, wide};
    use std::time::Duration;
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject};

    pub struct Handle(HANDLE);
    // Kernel object handles may be used from any thread.
    unsafe impl Send for Handle {}
    unsafe impl Sync for Handle {}
    impl Drop for Handle {
        fn drop(&mut self) {
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    pub struct Handles {
        _mutex: Handle,
        pub event: Handle,
    }

    pub fn acquire(name: &str) -> Result<Instance, AlreadyRunning> {
        let unenforced = |error: String| Instance { handles: None, error: Some(error) };
        let event_name = wide(&object_name(name, ".signal"));
        // Auto-reset, initially unsignalled; opened if the first instance already created it.
        let event = match unsafe { CreateEventW(None, false, false, pcwstr(&event_name)) } {
            Ok(handle) => Handle(handle),
            Err(e) => return Ok(unenforced(format!("Could not create the single-instance signal: {}", e.message()))),
        };
        let mutex_name = wide(&object_name(name, ""));
        let mutex = unsafe { CreateMutexW(None, false, pcwstr(&mutex_name)) };
        let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let mutex = match mutex {
            Ok(handle) => Handle(handle),
            Err(_) => return Ok(unenforced(last_error("CreateMutexW"))),
        };
        if already {
            drop(mutex);
            return Err(AlreadyRunning { name: name.to_string(), event });
        }
        Ok(Instance { handles: Some(Handles { _mutex: mutex, event }), error: None })
    }

    pub fn wait(event: &Handle, timeout: Duration) -> bool {
        let millis = timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        (unsafe { WaitForSingleObject(event.0, millis) }) == WAIT_OBJECT_0
    }

    pub fn set(event: &Handle) -> Result<(), String> {
        unsafe { SetEvent(event.0) }.map_err(|e| format!("Could not reach the running instance: {}", e.message()))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{AlreadyRunning, Instance};

    pub fn acquire(_name: &str) -> Result<Instance, AlreadyRunning> {
        Ok(Instance { error: Some(crate::not_supported("The single-instance lock")) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_names_are_session_local() {
        assert_eq!(object_name("Meeting Copilot", ""), "Local\\Meeting Copilot");
        assert_eq!(object_name("a\\b", ".signal"), "Local\\a_b.signal");
    }

    #[cfg(windows)]
    #[test]
    fn second_acquire_signals_the_first() {
        let name = format!("copilot-platform-test-{}", std::process::id());
        let first = acquire(&name).expect("first acquire");
        assert!(first.error().is_none());
        assert!(!first.poll_signals());
        let second = acquire(&name).expect_err("second acquire must fail");
        assert_eq!(second.to_string(), format!("{name} is already running."));
        second.signal().unwrap();
        second.signal().unwrap();
        assert!(first.poll_signals());
        assert!(!first.poll_signals(), "signals coalesce");
        drop(second);
        drop(first);
        let again = acquire(&name).expect("lock is released on drop");
        drop(again);
    }
}
