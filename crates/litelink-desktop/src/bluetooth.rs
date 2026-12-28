use std::time::Duration;

use crate::state::{unix_now, AppState, BluetoothDeviceInfo};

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

#[cfg(target_os = "linux")]
mod linux_bt {
    use std::process::Command;

    pub fn list_bluetooth_devices(
        include_inquiry: bool,
    ) -> Result<Vec<(String, String, bool, bool, bool)>, String> {
        if include_inquiry {
            let _ = Command::new("bluetoothctl")
                .args(["--timeout", "3", "scan", "on"])
                .output();
        }
        let out = Command::new("bluetoothctl")
            .arg("devices")
            .output()
            .map_err(|e| format!("bluetoothctl unavailable: {e}"))?;
        if !out.status.success() {
            return Err(format!("bluetoothctl exited with status {}", out.status));
        }

        let text = String::from_utf8_lossy(&out.stdout);
        let mut results = Vec::new();
        for line in text.lines() {
            // Format: "Device AA:BB:CC:DD:EE:FF vivo T4 5G"
            let Some(rest) = line.strip_prefix("Device ") else {
                continue;
            };
            let mut parts = rest.splitn(2, ' ');
            let Some(addr) = parts.next() else {
                continue;
            };
            let name = parts.next().unwrap_or(addr).trim().to_string();

            let info_text = Command::new("bluetoothctl")
                .args(["info", addr])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                .unwrap_or_default();
            let connected = info_text.contains("Connected: yes");
            let paired = info_text.contains("Paired: yes");
            let is_phone = info_text.to_lowercase().contains("icon: phone");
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
pub fn scan_bluetooth_now(state: &AppState, include_inquiry: bool) {
    let _ = scan_bluetooth_inner(state, include_inquiry);
}

/// Spawns a lightweight background thread polling paired/connected Bluetooth devices.
/// Applies exponential backoff on Linux when `bluetoothctl` fails or is missing.
pub fn spawn_bluetooth_watcher(state: AppState) {
    std::thread::Builder::new()
        .name("litelink-bluetooth".to_string())
        .spawn(move || {
            let normal_interval = Duration::from_secs(6);
            let mut backoff = Duration::from_secs(10);
            let max_backoff = Duration::from_secs(300);
            let mut failing = false;

            loop {
                if scan_bluetooth_inner(&state, false) {
                    failing = false;
                    backoff = Duration::from_secs(10);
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
