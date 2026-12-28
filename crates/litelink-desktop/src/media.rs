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

    pub fn press_vk(vk: u8) -> bool {
        if vk == 0 {
            return false;
        }
        unsafe {
            let scan = MapVirtualKeyW(vk as u32, 0) as u8;
            keybd_event(vk, scan, KEYEVENTF_EXTENDEDKEY, 0);
            std::thread::sleep(std::time::Duration::from_millis(25));
            keybd_event(vk, scan, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
        }
        true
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

#[cfg(target_os = "linux")]
fn run_cmd(program: &str, args: &[&str]) -> bool {
    match std::process::Command::new(program).args(args).status() {
        Ok(status) => status.success(),
        Err(_) => false,
    }
}

/// Dispatch a global media / volume command (Spotify, Chrome, VLC, system volume).
/// Returns `true` when the underlying OS command succeeded.
pub fn handle_pc_media_command(action: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        let vk = match action {
            "play_pause" => 0xB3, // VK_MEDIA_PLAY_PAUSE
            "next" => 0xB0,       // VK_MEDIA_NEXT_TRACK
            "prev" => 0xB1,       // VK_MEDIA_PREV_TRACK
            "vol_up" => 0xAF,     // VK_VOLUME_UP
            "vol_down" => 0xAE,   // VK_VOLUME_DOWN
            "mute" => 0xAD,       // VK_VOLUME_MUTE
            other => {
                eprintln!("[litelink] Unknown PC media action: {other}");
                return false;
            }
        };
        win_media::press_vk(vk)
    }
    #[cfg(target_os = "linux")]
    {
        let ok = match action {
            "play_pause" => run_cmd("playerctl", &["play-pause"]),
            "next" => run_cmd("playerctl", &["next"]),
            "prev" => run_cmd("playerctl", &["previous"]),
            "vol_up" => {
                run_cmd("pactl", &["set-sink-volume", "@DEFAULT_SINK@", "+5%"])
                    || run_cmd("amixer", &["set", "Master", "5%+"])
            }
            "vol_down" => {
                run_cmd("pactl", &["set-sink-volume", "@DEFAULT_SINK@", "-5%"])
                    || run_cmd("amixer", &["set", "Master", "5%-"])
            }
            "mute" => {
                run_cmd("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
                    || run_cmd("amixer", &["set", "Master", "toggle"])
            }
            other => {
                eprintln!("[litelink] Unknown PC media action: {other}");
                return false;
            }
        };
        if !ok {
            eprintln!("[litelink] Media action '{action}' failed (check playerctl/pactl/amixer)");
        }
        ok
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = action;
        false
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
                    let ok = run_cmd("canberra-gtk-play", &["-i", "bell"])
                        || run_cmd(
                            "paplay",
                            &["/usr/share/sounds/freedesktop/stereo/complete.oga"],
                        );
                    if !ok {
                        eprintln!("[litelink] Ring audio playback failed");
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(650));
                }
            });
    }
}
