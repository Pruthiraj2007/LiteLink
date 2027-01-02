use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::state::{unix_now, AppState, BluetoothDeviceInfo};

static SCAN_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct ScanGuard;

impl Drop for ScanGuard {
    fn drop(&mut self) {
        SCAN_IN_FLIGHT.store(false, Ordering::Release);
    }
}

fn try_acquire_scan() -> Option<ScanGuard> {
    SCAN_IN_FLIGHT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .ok()
        .map(|_| ScanGuard)
}

#[cfg(target_os = "windows")]
mod win_bt {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SYSTEMTIME {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }

    #[repr(C)]
    struct BLUETOOTH_DEVICE_SEARCH_PARAMS {
        dw_size: u32,
        f_return_authenticated: i32,
        f_return_remembered: i32,
        f_return_unknown: i32,
        f_return_connected: i32,
        f_issue_inquiry: i32,
        c_timeout_multiplier: u8,
        h_radio: *mut c_void,
    }

    #[repr(C)]
    struct BLUETOOTH_DEVICE_INFO {
        dw_size: u32,
        address: u64,
        ul_classof_device: u32,
        f_connected: i32,
        f_remembered: i32,
        f_authenticated: i32,
        st_last_seen: SYSTEMTIME,
        st_last_used: SYSTEMTIME,
        sz_name: [u16; 248],
    }

    #[link(name = "bthprops")]
    extern "system" {
        fn BluetoothFindFirstDevice(
            p_btsp: *const BLUETOOTH_DEVICE_SEARCH_PARAMS,
            pbtdi: *mut BLUETOOTH_DEVICE_INFO,
        ) -> *mut c_void;
        fn BluetoothFindNextDevice(
            h_find: *mut c_void,
            pbtdi: *mut BLUETOOTH_DEVICE_INFO,
        ) -> i32;
        fn BluetoothFindDeviceClose(h_find: *mut c_void) -> i32;
    }

    pub fn list_bluetooth_devices(include_inquiry: bool) -> Vec<(String, String, u32, bool, bool)> {
        let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dw_size: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            f_return_authenticated: 1,
            f_return_remembered: 1,
            f_return_unknown: if include_inquiry { 1 } else { 0 },
            f_return_connected: 1,
            f_issue_inquiry: if include_inquiry { 1 } else { 0 },
            c_timeout_multiplier: 2,
            h_radio: std::ptr::null_mut(),
        };

        let mut info = BLUETOOTH_DEVICE_INFO {
            dw_size: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
            address: 0,
            ul_classof_device: 0,
            f_connected: 0,
            f_remembered: 0,
            f_authenticated: 0,
            st_last_seen: SYSTEMTIME {
                w_year: 0,
                w_month: 0,
                w_day_of_week: 0,
                w_day: 0,
                w_hour: 0,
                w_minute: 0,
                w_second: 0,
                w_milliseconds: 0,
            },
            st_last_used: SYSTEMTIME {
                w_year: 0,
                w_month: 0,
                w_day_of_week: 0,
                w_day: 0,
                w_hour: 0,
                w_minute: 0,
                w_second: 0,
                w_milliseconds: 0,
            },
            sz_name: [0u16; 248],
        };

        let mut results = Vec::new();
        unsafe {
            let handle = BluetoothFindFirstDevice(&params, &mut info);
            if handle.is_null() {
                return results;
            }
            loop {
                let nul_pos = info
                    .sz_name
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.sz_name.len());
                let name = String::from_utf16_lossy(&info.sz_name[..nul_pos])
                    .trim()
                    .to_string();
                let addr = format_bt_addr(info.address);
                if !name.is_empty() {
                    results.push((
                        name,
                        addr,
                        info.ul_classof_device,
                        info.f_connected != 0,
                        info.f_remembered != 0 || info.f_authenticated != 0,
                    ));
                }
                if BluetoothFindNextDevice(handle, &mut info) == 0 {
                    break;
                }
            }
            let _ = BluetoothFindDeviceClose(handle);
        }
        results
    }

    fn format_bt_addr(addr: u64) -> String {
        format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            (addr >> 40) & 0xFF,
            (addr >> 32) & 0xFF,
            (addr >> 24) & 0xFF,
            (addr >> 16) & 0xFF,
            (addr >> 8) & 0xFF,
            addr & 0xFF,
        )
    }
}

/// Returns true when the Bluetooth Class of Device indicates a phone / smartphone.
#[cfg(target_os = "windows")]
fn is_phone_class(class_of_device: u32) -> bool {
    // Major Device Class bits [12:8]: 0x02 = Phone
    ((class_of_device >> 8) & 0x1F) == 0x02
}

#[cfg(any(target_os = "linux", test))]
fn is_valid_bt_addr(addr: &str) -> bool {
    let bytes = addr.as_bytes();
    bytes.len() == 17
        && bytes.iter().enumerate().all(|(i, b)| {
            if i % 3 == 2 {
                *b == b':'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

#[cfg(target_os = "linux")]
mod linux_bt {
    use std::collections::HashMap;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use super::is_valid_bt_addr;

    const MAX_STDOUT_BYTES: u64 = 64 * 1024;
    const INFO_CACHE_TTL: Duration = Duration::from_secs(30);
    const MAX_INFO_CACHE_ENTRIES: usize = 64;
    const MAX_DEVICES_QUERIED: usize = 32;

    static INFO_CACHE: OnceLock<Mutex<HashMap<String, (Instant, bool, bool, bool)>>> =
        OnceLock::new();

    fn run_cmd_with_timeout(
        program: &str,
        args: &[&str],
        timeout: Duration,
    ) -> Result<String, String> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("{program} unavailable: {e}"))?;

        let stdout_pipe = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(out) = stdout_pipe {
                let _ = out.take(MAX_STDOUT_BYTES).read_to_end(&mut buf);
            }
            buf
        });

        let deadline = Instant::now() + timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = reader.join();
                        return Err(format!("{program} timed out after {}s", timeout.as_secs()));
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader.join();
                    return Err(format!("{program} wait error: {e}"));
                }
            }
        };

        let bytes = reader.join().unwrap_or_default();
        if !status.success() {
            return Err(format!("{program} exited with status {status}"));
        }
        Ok(String::from_utf8_lossy(&bytes).to_string())
    }

    fn lookup_info_cached(addr: &str, bypass_cache: bool) -> (bool, bool, bool) {
        let cache = INFO_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        let now = Instant::now();
        if !bypass_cache {
            let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(&(fetched_at, is_phone, connected, paired)) = guard.get(addr) {
                if now.saturating_duration_since(fetched_at) < INFO_CACHE_TTL {
                    return (is_phone, connected, paired);
                }
            }
        }

        let info_text = run_cmd_with_timeout("bluetoothctl", &["info", addr], Duration::from_secs(4))
            .unwrap_or_default();
        let connected = info_text.contains("Connected: yes");
        let paired = info_text.contains("Paired: yes");
        let is_phone = info_text.to_lowercase().contains("icon: phone");

        let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|_, (t, _, _, _)| now.saturating_duration_since(*t) < INFO_CACHE_TTL * 2);
        if guard.len() >= MAX_INFO_CACHE_ENTRIES {
            if let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, (t, _, _, _))| *t)
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }
        guard.insert(addr.to_string(), (now, is_phone, connected, paired));
        (is_phone, connected, paired)
    }

    pub fn list_bluetooth_devices(
        include_inquiry: bool,
    ) -> Result<Vec<(String, String, bool, bool, bool)>, String> {
        if include_inquiry {
            let _ = run_cmd_with_timeout(
                "bluetoothctl",
                &["--timeout", "3", "scan", "on"],
                Duration::from_secs(8),
            );
        }
        let text =
            run_cmd_with_timeout("bluetoothctl", &["devices"], Duration::from_secs(5))?;

        let mut results = Vec::new();
        for line in text.lines().take(MAX_DEVICES_QUERIED) {
            // Format: "Device AA:BB:CC:DD:EE:FF vivo T4 5G"
            let Some(rest) = line.strip_prefix("Device ") else {
                continue;
            };
            let mut parts = rest.splitn(2, ' ');
            let Some(addr) = parts.next() else {
                continue;
            };
            if !is_valid_bt_addr(addr) {
                continue;
            }
            let name = parts.next().unwrap_or(addr).trim().to_string();
            let (is_phone, connected, paired) = lookup_info_cached(addr, include_inquiry);
            results.push((name, addr.to_string(), is_phone, connected, paired));
        }
        Ok(results)
    }
}

fn scan_bluetooth_inner(state: &AppState, include_inquiry: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        let raw = win_bt::list_bluetooth_devices(include_inquiry);
        let now = unix_now();
        let mut devices: Vec<BluetoothDeviceInfo> = raw
            .into_iter()
            .map(|(name, address, class, connected, paired)| BluetoothDeviceInfo {
                name,
                address,
                is_phone: is_phone_class(class),
                connected,
                paired,
                last_seen_unix: now,
            })
            .collect();

        devices.sort_by(|a, b| {
            b.is_phone
                .cmp(&a.is_phone)
                .then_with(|| b.connected.cmp(&a.connected))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        let phone_count = devices.iter().filter(|d| d.is_phone).count();
        state.set_bluetooth_devices(devices);
        if include_inquiry {
            state.push_activity(format!("Bluetooth scan complete ({phone_count} phone(s) found)"));
        }
        true
    }
    #[cfg(target_os = "linux")]
    {
        match linux_bt::list_bluetooth_devices(include_inquiry) {
            Ok(raw) => {
                let now = unix_now();
                let mut devices: Vec<BluetoothDeviceInfo> = raw
                    .into_iter()
                    .map(|(name, address, is_phone, connected, paired)| BluetoothDeviceInfo {
                        name,
                        address,
                        is_phone,
                        connected,
                        paired,
                        last_seen_unix: now,
                    })
                    .collect();
                devices.sort_by(|a, b| {
                    b.is_phone
                        .cmp(&a.is_phone)
                        .then_with(|| b.connected.cmp(&a.connected))
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
                let phone_count = devices.iter().filter(|d| d.is_phone).count();
                state.set_bluetooth_devices(devices);
                if include_inquiry {
                    state.push_activity(format!(
                        "Bluetooth scan complete ({phone_count} phone(s) found)"
                    ));
                }
                true
            }
            Err(err) => {
                if include_inquiry {
                    state.push_activity(format!("Bluetooth scan failed: {err}"));
                }
                false
            }
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (state, include_inquiry);
        false
    }
}

/// Perform an immediate Bluetooth scan (uses zero extra crates and minimal RAM).
/// Guarded by a single-flight `AtomicBool` so repeated clicks cannot spawn overlapping scans.
pub fn scan_bluetooth_now(state: &AppState, include_inquiry: bool) {
    let Some(_guard) = try_acquire_scan() else {
        if include_inquiry {
            state.push_activity("Bluetooth scan already in progress…");
        }
        return;
    };
    let _ = scan_bluetooth_inner(state, include_inquiry);
}

/// Spawns a lightweight background thread polling paired/connected Bluetooth devices.
/// Applies exponential backoff on Linux when `bluetoothctl` fails or is missing.
pub fn spawn_bluetooth_watcher(state: AppState) {
    std::thread::Builder::new()
        .name("litelink-bluetooth".to_string())
        .spawn(move || {
            let normal_interval = if cfg!(target_os = "linux") {
                Duration::from_secs(15)
            } else {
                Duration::from_secs(6)
            };
            let mut backoff = Duration::from_secs(15);
            let max_backoff = Duration::from_secs(300);
            let mut failing = false;

            loop {
                let Some(guard) = try_acquire_scan() else {
                    std::thread::sleep(normal_interval);
                    continue;
                };
                let ok = scan_bluetooth_inner(&state, false);
                drop(guard);
                if ok {
                    failing = false;
                    backoff = Duration::from_secs(15);
                    std::thread::sleep(normal_interval);
                } else {
                    if !failing {
                        eprintln!("[litelink] Bluetooth polling unavailable — backing off retries");
                        failing = true;
                    }
                    std::thread::sleep(backoff);
                    backoff = (backoff * 2).min(max_backoff);
                }
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_bluetooth_addresses() {
        assert!(is_valid_bt_addr("AA:BB:CC:DD:EE:FF"));
        assert!(is_valid_bt_addr("01:23:45:67:89:ab"));
        assert!(!is_valid_bt_addr("--help"));
        assert!(!is_valid_bt_addr("AA:BB:CC:DD:EE"));
        assert!(!is_valid_bt_addr("ZZ:BB:CC:DD:EE:FF"));
    }

    #[test]
    fn scan_guard_prevents_overlap() {
        let g1 = try_acquire_scan();
        assert!(g1.is_some());
        assert!(try_acquire_scan().is_none());
        drop(g1);
        assert!(try_acquire_scan().is_some());
    }
}
