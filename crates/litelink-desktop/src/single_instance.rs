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
    use std::io::Write;
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    if let Ok(addr) = format!("127.0.0.1:{port}").parse::<SocketAddr>() {
        if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(600)) {
            let req = format!(
                "GET /api/internal/show HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(req.as_bytes());
            let _ = stream.flush();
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
        let name: Vec<u16> = "Local\\LiteLinkDesktopSingleInstance\0".encode_utf16().collect();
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
pub struct InstanceGuard(std::path::PathBuf);

#[cfg(target_os = "linux")]
impl Drop for InstanceGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(target_os = "linux")]
pub fn acquire_or_focus(port: u16) -> Option<InstanceGuard> {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
    let lock_path = std::path::PathBuf::from(format!("/tmp/litelink-{user}.pid"));
    if lock_path.exists() {
        if let Ok(pid_str) = std::fs::read_to_string(&lock_path) {
            let pid = pid_str.trim();
            if !pid.is_empty() && std::path::Path::new(&format!("/proc/{pid}")).exists() {
                ping_existing_instance(port);
                return None;
            }
        }
    }
    let _ = std::fs::write(&lock_path, std::process::id().to_string());
    Some(InstanceGuard(lock_path))
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub struct InstanceGuard;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn acquire_or_focus(_port: u16) -> Option<InstanceGuard> {
    Some(InstanceGuard)
}
