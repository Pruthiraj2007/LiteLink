//! Single-instance guard so relaunching LiteLink while it is minimized to the
//! system tray focuses the existing window instead of spawning duplicates that
//! conflict over port 47890 and mismatch QR pairing tokens.

use std::sync::atomic::{AtomicBool, Ordering};

static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn request_show() {
    SHOW_REQUESTED.store(true, Ordering::Relaxed);
}

pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::Relaxed)
}

fn ping_existing_instance(port: u16) {
    use std::io::{Read, Write};
    use std::net::{Shutdown, SocketAddr, TcpStream};
    use std::time::Duration;

    let Ok(addr) = format!("127.0.0.1:{port}").parse::<SocketAddr>() else {
        return;
    };

    // Retry briefly in case the existing instance is still finishing HTTP bind.
    for attempt in 0..3 {
        if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(600)) {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(600)));
            let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
            let req = format!(
                "GET /api/internal/show HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
            );
            if stream.write_all(req.as_bytes()).is_ok() {
                let _ = stream.flush();
                let _ = stream.shutdown(Shutdown::Write);
                let mut buf = [0u8; 256];
                let _ = stream.read(&mut buf);
                return;
            }
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(120));
        }
    }
}

#[cfg(target_os = "windows")]
mod win_single {
    use std::ffi::c_void;

    const ERROR_ALREADY_EXISTS: u32 = 183;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(
            lp_mutex_attributes: *const c_void,
            b_initial_owner: i32,
            lp_name: *const u16,
        ) -> *mut c_void;
        fn GetLastError() -> u32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    pub struct InstanceGuard(*mut c_void);

    impl Drop for InstanceGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    pub fn acquire_or_focus(port: u16) -> Option<InstanceGuard> {
        let name: Vec<u16> = "Local\\LiteLinkDesktopSingleInstance\0"
            .encode_utf16()
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Some(InstanceGuard(std::ptr::null_mut()));
        }
        let err = unsafe { GetLastError() };
        if err == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(handle);
            }
            super::ping_existing_instance(port);
            return None;
        }
        Some(InstanceGuard(handle))
    }
}

#[cfg(target_os = "windows")]
pub use win_single::acquire_or_focus;

#[cfg(target_os = "linux")]
mod linux_single {
    use std::fs::{self, File, OpenOptions};
    use std::os::unix::io::AsRawFd;
    use std::path::PathBuf;

    const LOCK_EX: i32 = 2;
    const LOCK_NB: i32 = 4;

    extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }

    /// Holds the locked file descriptor open for the lifetime of the process.
    /// The kernel releases the lock automatically on normal exit or SIGKILL,
    /// so stale PID/lock files can never block relaunch.
    pub struct InstanceGuard {
        _file: File,
    }

    fn lock_file_path() -> PathBuf {
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
            let dir = PathBuf::from(runtime_dir);
            if !dir.as_os_str().is_empty() && dir.is_dir() {
                return dir.join("litelink.lock");
            }
        }
        if let Some(base) = directories::BaseDirs::new() {
            let dir = base.config_dir().join("litelink");
            if fs::create_dir_all(&dir).is_ok() {
                return dir.join("litelink.lock");
            }
        }
        let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
        PathBuf::from(format!("/tmp/litelink-{user}.lock"))
    }

    pub fn acquire_or_focus(port: u16) -> Option<InstanceGuard> {
        let lock_path = lock_file_path();
        if let Some(parent) = lock_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let file = match OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&lock_path)
        {
            Ok(f) => f,
            Err(err) => {
                eprintln!(
                    "[litelink] Warning: could not open lock file {}: {err}",
                    lock_path.display()
                );
                return Some(InstanceGuard {
                    _file: match File::open("/dev/null") {
                        Ok(f) => f,
                        Err(_) => return None,
                    },
                });
            }
        };

        let rc = unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) };
        if rc != 0 {
            super::ping_existing_instance(port);
            return None;
        }

        Some(InstanceGuard { _file: file })
    }
}

#[cfg(target_os = "linux")]
pub use linux_single::{acquire_or_focus, InstanceGuard};

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub struct InstanceGuard;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn acquire_or_focus(_port: u16) -> Option<InstanceGuard> {
    Some(InstanceGuard)
}
