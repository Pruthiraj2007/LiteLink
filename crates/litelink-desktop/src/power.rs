//! Cross-platform PC/laptop battery & power status reader (zero extra crates).

use litelink_core::protocol::ServerMessage;

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
fn interpret_windows_power(
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
) -> (Option<u8>, bool, bool) {
    let has_battery = battery_flag != 255 && (battery_flag & 128) == 0;
    let pct = (has_battery && battery_life_percent <= 100).then_some(battery_life_percent);
    let on_ac = ac_line_status == 1;
    // Rely strictly on BATTERY_FLAG_CHARGING (0x08) so AC charge-limiters
    // (e.g., capped at 80%) are reported as on AC without falsely showing charging.
    let charging = has_battery && (battery_flag & 8) != 0;
    (pct, charging, on_ac)
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_linux_power_status(status: &str) -> (bool, bool) {
    let trimmed = status.trim();
    let charging = trimmed.eq_ignore_ascii_case("Charging");
    let on_ac = charging
        || trimmed.eq_ignore_ascii_case("Full")
        || trimmed.eq_ignore_ascii_case("Not charging");
    (charging, on_ac)
}

pub fn read_pc_telemetry() -> ServerMessage {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct SYSTEM_POWER_STATUS {
            ac_line_status: u8,
            battery_flag: u8,
            battery_life_percent: u8,
            system_status_flag: u8,
            battery_life_time: u32,
            battery_full_life_time: u32,
        }

        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemPowerStatus(lp_system_power_status: *mut SYSTEM_POWER_STATUS) -> i32;
        }

        let mut status = SYSTEM_POWER_STATUS {
            ac_line_status: 255,
            battery_flag: 255,
            battery_life_percent: 255,
            system_status_flag: 0,
            battery_life_time: 0,
            battery_full_life_time: 0,
        };
        let ok = unsafe { GetSystemPowerStatus(&mut status) } != 0;
        if ok {
            let (pct, charging, on_ac) = interpret_windows_power(
                status.ac_line_status,
                status.battery_flag,
                status.battery_life_percent,
            );
            return ServerMessage::PcTelemetry {
                battery_percent: pct,
                is_charging: charging,
                on_ac_power: on_ac,
            };
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
            let mut best_candidate: Option<(u8, Option<u8>, bool, bool)> = None;

            for entry in entries.flatten() {
                let path = entry.path();
                let kind = std::fs::read_to_string(path.join("type")).unwrap_or_default();
                if kind.trim() != "Battery" {
                    continue;
                }

                // Ignore peripheral batteries (wireless mice, keyboards, headsets).
                let scope = std::fs::read_to_string(path.join("scope")).unwrap_or_default();
                if scope.trim().eq_ignore_ascii_case("Device") {
                    continue;
                }

                let name = entry.file_name().to_string_lossy().to_string();
                let is_bat = name.to_ascii_uppercase().starts_with("BAT");
                let priority = if is_bat { 0 } else { 1 };

                let pct = std::fs::read_to_string(path.join("capacity"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u8>().ok())
                    .filter(|&p| p <= 100);
                let status = std::fs::read_to_string(path.join("status")).unwrap_or_default();
                let (charging, on_ac) = parse_linux_power_status(&status);

                if best_candidate
                    .as_ref()
                    .is_none_or(|(best_prio, _, _, _)| priority < *best_prio)
                {
                    best_candidate = Some((priority, pct, charging, on_ac));
                }
            }

            if let Some((_, pct, charging, on_ac)) = best_candidate {
                return ServerMessage::PcTelemetry {
                    battery_percent: pct,
                    is_charging: charging,
                    on_ac_power: on_ac,
                };
            }
        }
    }

    ServerMessage::PcTelemetry {
        battery_percent: None,
        is_charging: false,
        on_ac_power: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_charge_limiter_not_reported_as_charging() {
        // On AC at 80%, BATTERY_FLAG_HIGH (1) without BATTERY_FLAG_CHARGING (8).
        assert_eq!(interpret_windows_power(1, 1, 80), (Some(80), false, true));
        // On AC at 55%, battery_flag = 0 (not charging).
        assert_eq!(interpret_windows_power(1, 0, 55), (Some(55), false, true));
        // Actually charging: bit 8 set.
        assert_eq!(interpret_windows_power(1, 9, 80), (Some(80), true, true));
        // Desktop with no battery (flag 128).
        assert_eq!(interpret_windows_power(1, 128, 255), (None, false, true));
    }

    #[test]
    fn linux_not_charging_reports_on_ac() {
        assert_eq!(parse_linux_power_status("Not charging\n"), (false, true));
        assert_eq!(parse_linux_power_status("Full"), (false, true));
        assert_eq!(parse_linux_power_status("Charging"), (true, true));
        assert_eq!(parse_linux_power_status("Discharging"), (false, false));
    }
}
