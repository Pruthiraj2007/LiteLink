//! Cross-platform PC/laptop battery & power status reader (zero extra crates).

use litelink_core::protocol::ServerMessage;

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
            let pct = (status.battery_life_percent <= 100).then_some(status.battery_life_percent);
            let on_ac = status.ac_line_status == 1;
            let charging = (status.battery_flag & 8) != 0 || (on_ac && pct.is_some_and(|p| p < 100));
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
                let charging = status.trim().eq_ignore_ascii_case("Charging");
                let on_ac = charging || status.trim().eq_ignore_ascii_case("Full");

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
