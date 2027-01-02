//! Single-instance guard so relaunching LiteLink while it is minimized to the
//! system tray focuses the existing window instead of spawning duplicates that
//! conflict over port 47890 and mismatch QR pairing tokens.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);

#[cfg(feature = "gui")]
static EGUI_CTX: OnceLock<Mutex<Option<eframe::egui::Context>>> = OnceLock::new();

#[cfg(feature = "gui")]
pub fn register_egui_context(ctx: eframe::egui::Context) {
    let cell = EGUI_CTX.get_or_init(|| Mutex::new(None));
    *cell.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctx);
}

#[cfg(feature = "gui")]
pub fn wake_egui() {
    if let Some(cell) = EGUI_CTX.get() {
        if let Some(ctx) = cell.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            ctx.request_repaint();
        }
    }
}

#[cfg(not(feature = "gui"))]
pub fn wake_egui() {}

#[cfg(feature = "gui")]
fn restore_egui_viewport() {
    if let Some(cell) = EGUI_CTX.get() {
        if let Some(ctx) = cell.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
            ctx.request_repaint();
        }
    }
}

#[cfg(not(feature = "gui"))]
fn restore_egui_viewport() {}

#[cfg(all(target_os = "windows", feature = "gui"))]
fn restore_win32_window() {
    use std::ffi::c_void;

    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    struct SearchCtx {
        target_pid: u32,
        found_hwnd: *mut c_void,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            lp_enum_func: extern "system" fn(*mut c_void, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
        fn GetWindowTextW(hwnd: *mut c_void, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn ShowWindow(hwnd: *mut c_void, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    }

    extern "system" fn enum_proc(hwnd: *mut c_void, l_param: isize) -> i32 {
        let ctx = unsafe { &mut *(l_param as *mut SearchCtx) };
        let mut pid: u32 = 0;
        unsafe {
            let _ = GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid != ctx.target_pid {
            return 1;
        }
        let mut buf = [0u16; 64];
        let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title == "LiteLink" {
                ctx.found_hwnd = hwnd;
                return 0;
            }
        }
        1
    }

    let mut ctx = SearchCtx {
        target_pid: unsafe { GetCurrentProcessId() },
        found_hwnd: std::ptr::null_mut(),
    };
    unsafe {
        let _ = EnumWindows(enum_proc, &mut ctx as *mut SearchCtx as isize);
        if !ctx.found_hwnd.is_null() {
            let _ = ShowWindow(ctx.found_hwnd, SW_RESTORE);
            let _ = ShowWindow(ctx.found_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(ctx.found_hwnd);
        }
    }
}

#[cfg(not(all(target_os = "windows", feature = "gui")))]
fn restore_win32_window() {}

pub fn request_show() {
    SHOW_REQUESTED.store(true, Ordering::Relaxed);
    restore_egui_viewport();
    restore_win32_window();
}

pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::Relaxed)
}

fn build_loopback_request(port: u16, method: &str, path: &str, secret: Option<&str>) -> String {
    let extra_header = if method == "POST" {
        "Content-Length: 0\r\n"
    } else {
        ""
    };
    let secret_header = secret
        .map(|s| format!("{}: {s}\r\n", crate::security::LOCAL_IPC_SECRET_HEADER))
        .unwrap_or_default();
    format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{secret_header}{extra_header}Connection: close\r\n\r\n"
    )
}

fn loopback_request(port: u16, method: &str, path: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::{Shutdown, SocketAddr, TcpStream};
    use std::time::Duration;

    let addr = format!("127.0.0.1:{port}").parse::<SocketAddr>().ok()?;
    let secret = crate::security::read_local_ipc_secret();
    let req = build_loopback_request(port, method, path, secret.as_deref());

    // Retry briefly in case the existing instance is still finishing HTTP bind.
    for attempt in 0..3 {
        if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(600)) {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(600)));
            let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
            if stream.write_all(req.as_bytes()).is_ok() {
                let _ = stream.flush();
                let _ = stream.shutdown(Shutdown::Write);
                let mut resp = String::new();
                let _ = stream.take(4096).read_to_string(&mut resp);
                return Some(resp);
            }
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(120));
        }
    }
    None
}

fn parse_show_response_mode(raw: &str) -> Option<String> {
    let body = raw
        .split_once("\r\n\r\n")
        .map(|(_, b)| b)
        .unwrap_or("")
        .trim();
    if body.is_empty() {
        return None;
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(mode) = val.get("mode").and_then(|v| v.as_str()) {
            return Some(mode.trim().to_ascii_lowercase());
        }
    }
    if let (Some(start), Some(end)) = (body.find('{'), body.rfind('}')) {
        if start < end {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body[start..=end]) {
                if let Some(mode) = val.get("mode").and_then(|v| v.as_str()) {
                    return Some(mode.trim().to_ascii_lowercase());
                }
            }
        }
    }
    None
}

fn ping_existing_instance(port: u16) -> Option<String> {
    let resp = loopback_request(port, "GET", "/api/internal/show")?;
    parse_show_response_mode(&resp)
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn request_headless_handoff(port: u16) {
    let _ = loopback_request(port, "POST", "/api/internal/handoff");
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

    pub fn acquire_or_focus(port: u16, is_headless: bool) -> Option<InstanceGuard> {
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
            if is_headless {
                return None;
            }
            let mode = super::ping_existing_instance(port);
            if mode.as_deref() != Some("headless") {
                return None;
            }

            // Existing instance is headless: ask it to exit cleanly (code 0)
            // and wait up to 2s (50ms poll) to acquire the mutex and open GUI.
            super::request_headless_handoff(port);
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                let retry_handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
                if retry_handle.is_null() {
                    return Some(InstanceGuard(std::ptr::null_mut()));
                }
                let retry_err = unsafe { GetLastError() };
                if retry_err != ERROR_ALREADY_EXISTS {
                    return Some(InstanceGuard(retry_handle));
                }
                unsafe {
                    let _ = CloseHandle(retry_handle);
                }
            }
            eprintln!("[litelink] Timed out waiting for headless instance handoff.");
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
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::os::unix::io::AsRawFd;
    use std::path::{Path, PathBuf};

    const LOCK_EX: i32 = 2;
    const LOCK_NB: i32 = 4;

    #[cfg(target_arch = "x86_64")]
    const O_NOFOLLOW: i32 = 0x20000;
    #[cfg(target_arch = "aarch64")]
    const O_NOFOLLOW: i32 = 0x8000;

    extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
        fn geteuid() -> u32;
    }

    fn current_euid() -> u32 {
        unsafe { geteuid() }
    }

    /// Holds the locked file descriptor open for the lifetime of the process.
    /// The kernel releases the lock automatically on normal exit or SIGKILL,
    /// so stale PID/lock files can never block relaunch.
    pub struct InstanceGuard {
        _file: File,
    }

    fn ensure_private_dir(dir: &Path) -> Result<(), String> {
        if let Ok(meta) = fs::symlink_metadata(dir) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!("Refused invalid lock directory {}", dir.display()));
            }
            if meta.uid() != current_euid() {
                return Err(format!("Lock directory {} not owned by user", dir.display()));
            }
        } else {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)
                .map_err(|e| format!("Failed creating lock dir {}: {e}", dir.display()))?;
        }
        let meta = fs::symlink_metadata(dir)
            .map_err(|e| format!("Failed inspecting lock dir {}: {e}", dir.display()))?;
        if meta.file_type().is_symlink() || !meta.is_dir() || meta.uid() != current_euid() {
            return Err(format!("Lock directory {} failed safety check", dir.display()));
        }
        if (meta.permissions().mode() & 0o077) != 0 {
            let mut perms = meta.permissions();
            perms.set_mode(0o700);
            fs::set_permissions(dir, perms)
                .map_err(|e| format!("Failed restricting lock dir {}: {e}", dir.display()))?;
        }
        Ok(())
    }

    fn lock_file_path() -> Result<PathBuf, String> {
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
            let dir = PathBuf::from(runtime_dir);
            if dir.is_absolute() {
                if let Ok(meta) = fs::symlink_metadata(&dir) {
                    if !meta.file_type().is_symlink()
                        && meta.is_dir()
                        && meta.uid() == current_euid()
                        && (meta.permissions().mode() & 0o077) == 0
                    {
                        return Ok(dir.join("litelink.lock"));
                    }
                }
            }
        }
        if let Some(base) = directories::BaseDirs::new() {
            let dir = base.config_dir().join("litelink");
            if ensure_private_dir(&dir).is_ok() {
                return Ok(dir.join("litelink.lock"));
            }
        }
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            let dir = PathBuf::from(home).join(".cache").join("litelink");
            ensure_private_dir(&dir)?;
            return Ok(dir.join("litelink.lock"));
        }
        Err("No private per-user runtime or config directory available for lock file".to_string())
    }

    fn write_lock_mode(file: &mut File, is_headless: bool) {
        use std::io::{Seek, SeekFrom, Write};
        let mode = if is_headless { "headless\n" } else { "gui\n" };
        let _ = file.set_len(0);
        let _ = file.seek(SeekFrom::Start(0));
        let _ = file.write_all(mode.as_bytes());
        let _ = file.flush();
    }

    pub fn acquire_or_focus(port: u16, is_headless: bool) -> Option<InstanceGuard> {
        let lock_path = match lock_file_path() {
            Ok(p) => p,
            Err(err) => {
                eprintln!("[litelink] Error: {err}");
                return None;
            }
        };

        let pre_meta = match fs::symlink_metadata(&lock_path) {
            Ok(m) => {
                if m.file_type().is_symlink() || !m.is_file() || m.uid() != current_euid() {
                    eprintln!(
                        "[litelink] Refused unsafe lock file {}",
                        lock_path.display()
                    );
                    return None;
                }
                Some(m)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                eprintln!(
                    "[litelink] Could not inspect lock file {}: {e}",
                    lock_path.display()
                );
                return None;
            }
        };

        let mut opts = OpenOptions::new();
        opts.create(true).read(true).write(true).mode(0o600);
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            opts.custom_flags(O_NOFOLLOW);
        }

        let mut file = match opts.open(&lock_path) {
            Ok(f) => f,
            Err(err) => {
                eprintln!(
                    "[litelink] Error: could not open lock file {}: {err}",
                    lock_path.display()
                );
                return None;
            }
        };

        let post_meta = match file.metadata() {
            Ok(m) => m,
            Err(err) => {
                eprintln!("[litelink] Error: could not stat lock file: {err}");
                return None;
            }
        };
        if !post_meta.is_file() || post_meta.uid() != current_euid() {
            eprintln!(
                "[litelink] Refused lock file {} after open verification",
                lock_path.display()
            );
            return None;
        }
        if let Some(pre) = pre_meta {
            if pre.dev() != post_meta.dev() || pre.ino() != post_meta.ino() {
                eprintln!(
                    "[litelink] Refused lock file {}: path changed during open",
                    lock_path.display()
                );
                return None;
            }
        }
        if (post_meta.permissions().mode() & 0o777) != 0o600 {
            let mut perms = post_meta.permissions();
            perms.set_mode(0o600);
            let _ = file.set_permissions(perms);
        }

        let rc = unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) };
        if rc != 0 {
            if is_headless {
                return None;
            }
            let mode = super::ping_existing_instance(port);
            if mode.as_deref() != Some("headless") {
                return None;
            }

            // Existing instance is headless: ask it to exit cleanly (code 0)
            // and wait up to 2s (50ms poll) to acquire the lock and open GUI.
            super::request_headless_handoff(port);
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } == 0 {
                    write_lock_mode(&mut file, false);
                    return Some(InstanceGuard { _file: file });
                }
            }
            eprintln!("[litelink] Timed out waiting for headless instance handoff.");
            return None;
        }

        write_lock_mode(&mut file, is_headless);
        Some(InstanceGuard { _file: file })
    }
}

#[cfg(target_os = "linux")]
pub use linux_single::acquire_or_focus;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub struct InstanceGuard;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn acquire_or_focus(_port: u16, _is_headless: bool) -> Option<InstanceGuard> {
    Some(InstanceGuard)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_loopback_request_with_secret_and_no_csrf_headers() {
        let req = build_loopback_request(47890, "POST", "/api/internal/handoff", Some("abcd"));
        assert!(req.starts_with("POST /api/internal/handoff HTTP/1.1\r\n"));
        assert!(req.contains("Host: 127.0.0.1:47890\r\n"));
        assert!(req.contains("x-litelink-local-secret: abcd\r\n"));
        assert!(req.contains("Content-Length: 0\r\n"));
        assert!(!req.to_ascii_lowercase().contains("origin:"));
        assert!(!req.to_ascii_lowercase().contains("sec-fetch-site:"));
    }

    #[test]
    fn parses_show_mode_json() {
        let raw = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"mode\":\"headless\"}";
        assert_eq!(parse_show_response_mode(raw).as_deref(), Some("headless"));
    }
}
