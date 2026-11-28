//! Helpers shared by the probes (included with `#[path]`; not an example itself).
#![allow(dead_code)]

#[cfg(windows)]
use std::time::{Duration, Instant};

/// Dispatch this thread's Win32 messages for `duration`, like the app's message loop would.
#[cfg(windows)]
pub fn pump_for(duration: Duration) {
    pump_until(duration, || false);
}

/// Dispatch messages until `done()` returns true or `timeout` passes; returns whether `done`.
#[cfg(windows)]
pub fn pump_until(timeout: Duration, mut done: impl FnMut() -> bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage};
    let deadline = Instant::now() + timeout;
    loop {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if done() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Where probes write files: the first CLI argument, else the temp directory.
pub fn out_dir() -> std::path::PathBuf {
    std::env::args().nth(1).map(Into::into).unwrap_or_else(std::env::temp_dir)
}

pub fn verdict(name: &str, ok: bool, detail: &str) {
    println!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        std::process::exit(1);
    }
}
