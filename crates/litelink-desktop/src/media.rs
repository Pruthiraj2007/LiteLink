//! Native cross-platform media key & PC ring helpers (zero extra crates).

#[cfg(target_os = "windows")]
mod win_media {
    #[link(name = "user32")]
    extern "system" {
        fn keybd_event(b_vk: u8, b_scan: u8, dw_flags: u32, dw_extra_info: usize);
        fn MapVirtualKeyW(u_code: u32, u_map_type: u32) -> u32;
        fn MessageBeep(u_type: u32) -> i32;
    }

    // Extended key flag + real scan code are required for Spotify Desktop and
    // Chromium/Electron media players to reliably handle global media keys.
    const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
    const KEYEVENTF_KEYUP: u32 = 0x0002;

    pub fn press_vk(vk: u8) {
        unsafe {
            let scan = MapVirtualKeyW(vk as u32, 0) as u8;
            keybd_event(vk, scan, KEYEVENTF_EXTENDEDKEY, 0);
            std::thread::sleep(std::time::Duration::from_millis(25));
            keybd_event(vk, scan, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
        }
    }

    pub fn play_ring_chime() {
        std::thread::Builder::new()
            .name("litelink-ring".to_string())
            .spawn(|| {
                for _ in 0..5 {
                    unsafe {
                        let _ = MessageBeep(0x30); // MB_ICONEXCLAMATION
                    }
                    std::thread::sleep(std::time::Duration::from_millis(650));
                }
            })
            .ok();
    }
}

/// Dispatch a global media / volume command (Spotify, Chrome, VLC, system volume).
pub fn handle_pc_media_command(action: &str) {
    #[cfg(target_os = "windows")]
    {
        let vk = match action {
            "play_pause" => 0xB3, // VK_MEDIA_PLAY_PAUSE
            "next" => 0xB0,       // VK_MEDIA_NEXT_TRACK
            "prev" => 0xB1,       // VK_MEDIA_PREV_TRACK
            "vol_up" => 0xAF,     // VK_VOLUME_UP
            "vol_down" => 0xAE,   // VK_VOLUME_DOWN
            "mute" => 0xAD,       // VK_VOLUME_MUTE
            _ => return,
        };
        win_media::press_vk(vk);
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        match action {
            "play_pause" => {
                let _ = Command::new("playerctl").arg("play-pause").status();
            }
            "next" => {
                let _ = Command::new("playerctl").arg("next").status();
            }
            "prev" => {
                let _ = Command::new("playerctl").arg("previous").status();
            }
            "vol_up" => {
                if Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", "+5%"]).status().is_err() {
                    let _ = Command::new("amixer").args(["set", "Master", "5%+"]).status();
                }
            }
            "vol_down" => {
                if Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", "-5%"]).status().is_err() {
                    let _ = Command::new("amixer").args(["set", "Master", "5%-"]).status();
                }
            }
            "mute" => {
                if Command::new("pactl").args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"]).status().is_err() {
                    let _ = Command::new("amixer").args(["set", "Master", "toggle"]).status();
                }
            }
            _ => {}
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = action;
    }
}

/// Trigger an audible PC alert so the user can locate their computer from their phone.
pub fn trigger_pc_ring() {
    #[cfg(target_os = "windows")]
    win_media::play_ring_chime();
    #[cfg(target_os = "linux")]
    {
        let _ = std::thread::Builder::new()
            .name("litelink-ring".to_string())
            .spawn(|| {
                for _ in 0..4 {
                    let ok = std::process::Command::new("canberra-gtk-play")
                        .args(["-i", "bell"])
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    if !ok {
                        let _ = std::process::Command::new("paplay")
                            .arg("/usr/share/sounds/freedesktop/stereo/complete.oga")
                            .status();
                    }
                    std::thread::sleep(std::time::Duration::from_millis(650));
                }
            });
    }
}
