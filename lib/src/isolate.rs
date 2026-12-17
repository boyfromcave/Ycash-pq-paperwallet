// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! Cutting the process off from the network, by the operating system, before any key exists.
//!
//! The generator contains no network code (its dependency graph is checked for that), so this
//! is a second, independent barrier: even a compromised dependency cannot send a key anywhere.
//!
//! - **Linux**: the process moves into a new, empty network namespace (`unshare(CLONE_NEWNET)`,
//!   through a new user namespace when it is not root). It has no interface but a loopback
//!   that is down. Some systems forbid unprivileged user namespaces; then this reports that it
//!   could not isolate, and `unshare -n` or an air gap does the job.
//! - **macOS**: the process enters a sandbox profile that denies every network operation
//!   (`sandbox_init`, Seatbelt).
//! - **Elsewhere**: not isolated; the caller says so.
//!
//! Call [`enter`] first thing, on the main thread, before any other thread starts.

/// The outcome of [`enter`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Isolation {
    /// The OS now refuses this process any network access; how.
    Isolated(&'static str),
    /// The process is not isolated by the OS; why.
    NotIsolated(String),
}

impl Isolation {
    /// Whether the OS barrier is in place.
    pub fn is_isolated(&self) -> bool {
        matches!(self, Isolation::Isolated(_))
    }
}

#[cfg(target_os = "linux")]
fn errno() -> String {
    std::io::Error::last_os_error().to_string()
}

/// Cut this process off from the network. Irreversible for the life of the process.
#[cfg(target_os = "linux")]
pub fn enter() -> Isolation {
    const HOW: &str = "an empty network namespace";
    // SAFETY: getuid, getgid and unshare take no pointers; unshare changes only this process.
    let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
    if unsafe { libc::unshare(libc::CLONE_NEWNET) } == 0 {
        return Isolation::Isolated(HOW);
    }
    if unsafe { libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNET) } != 0 {
        return Isolation::NotIsolated(format!(
            "this system does not let an unprivileged process leave the network ({})",
            errno()
        ));
    }
    // Keep the user's own identity inside the new user namespace, so that the output file is
    // created as the user. Best effort: the network is already gone whatever happens here.
    let _ = std::fs::write("/proc/self/setgroups", "deny");
    let _ = std::fs::write("/proc/self/uid_map", format!("{uid} {uid} 1"));
    let _ = std::fs::write("/proc/self/gid_map", format!("{gid} {gid} 1"));
    Isolation::Isolated(HOW)
}

/// Cut this process off from the network. Irreversible for the life of the process.
#[cfg(target_os = "macos")]
pub fn enter() -> Isolation {
    use std::ffi::{c_char, c_int, CStr};
    extern "C" {
        fn sandbox_init(profile: *const c_char, flags: u64, errorbuf: *mut *mut c_char) -> c_int;
        fn sandbox_free_error(errorbuf: *mut c_char);
    }
    let profile = c"(version 1)(allow default)(deny network*)";
    let mut err: *mut c_char = std::ptr::null_mut();
    // SAFETY: `profile` is a NUL-terminated string that outlives the call; `err` is either left
    // null or set to a string the system allocated, which is read once and freed with the
    // system's own function.
    let rc = unsafe { sandbox_init(profile.as_ptr(), 0, &mut err) };
    if rc == 0 {
        return Isolation::Isolated("a sandbox that denies all network access");
    }
    let why = if err.is_null() {
        "sandbox_init failed".to_string()
    } else {
        let s = unsafe { CStr::from_ptr(err) }
            .to_string_lossy()
            .into_owned();
        unsafe { sandbox_free_error(err) };
        s
    };
    Isolation::NotIsolated(why)
}

/// Not available on this platform.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn enter() -> Isolation {
    Isolation::NotIsolated("this platform has no network isolation this program can ask for".into())
}
