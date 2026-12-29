//! Native cross-platform media key, now-playing metadata & PC ring helpers.

/// Now-playing metadata reported by the desktop OS to connected phones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PcMediaInfo {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
}

/// Map raw OS player identifiers (Windows AUMIDs / Linux MPRIS names) to friendly labels.
pub fn friendly_app_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    let mapped = [
        ("spotify", "Spotify"),
        ("ymusic", "YMusic"),
        ("youtube music", "YouTube Music"),
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("brave", "Brave"),
        ("opera", "Opera"),
        ("vlc", "VLC"),
        ("applemusic", "Apple Music"),
        ("itunes", "iTunes"),
        ("tidal", "Tidal"),
        ("deezer", "Deezer"),
        ("zune", "Media Player"),
        ("media.player", "Media Player"),
        ("wmplayer", "Media Player"),
        ("discord", "Discord"),
        ("telegram", "Telegram"),
    ];
    for (needle, label) in mapped {
        if lower.contains(needle) {
            return label.to_string();
        }
    }
    let stripped = trimmed
        .strip_suffix(".exe")
        .or_else(|| trimmed.strip_suffix(".EXE"))
        .unwrap_or(trimmed);
    let candidate = stripped
        .split('!')
        .next()
        .unwrap_or(stripped)
        .split('_')
        .next()
        .unwrap_or(stripped);
    let parts: Vec<&str> = candidate.split('.').filter(|s| !s.is_empty()).collect();
    let best = if parts.len() >= 3
        && matches!(
            parts[0].to_ascii_lowercase().as_str(),
            "com" | "org" | "io" | "net" | "app" | "dev"
        )
    {
        parts[1]
    } else {
        parts.last().copied().unwrap_or(candidate)
    };
    let mut chars = best.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Parse pipe-separated `status|app|title|artist` output from Linux `playerctl`.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub fn parse_playerctl_output(raw: &str) -> Option<PcMediaInfo> {
    let line = raw.lines().find(|l| !l.trim().is_empty())?;
    let mut parts = line.splitn(4, '|');
    let status = parts.next()?.trim();
    let app_raw = parts.next().unwrap_or("").trim();
    let title = parts.next().unwrap_or("").trim().to_string();
    let artist = parts.next().unwrap_or("").trim().to_string();
    if title.is_empty() && artist.is_empty() {
        return None;
    }
    Some(PcMediaInfo {
        title,
        artist,
        app: friendly_app_name(app_raw),
        playing: status.eq_ignore_ascii_case("playing"),
    })
}

/// Read the active desktop media session (track title, artist, source app, play state).
/// Must be called on a blocking thread (never on the UI frame loop).
pub fn read_pc_media_info() -> Option<PcMediaInfo> {
    #[cfg(target_os = "windows")]
    {
        win_media::read_current_session()
    }
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("playerctl")
            .args([
                "metadata",
                "--format",
                "{{status}}|{{playerName}}|{{title}}|{{artist}}",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        parse_playerctl_output(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

#[cfg(target_os = "windows")]
mod win_media {
    use super::{friendly_app_name, PcMediaInfo};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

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

    pub fn read_current_session() -> Option<PcMediaInfo> {
        // Safe to call repeatedly on a thread; S_FALSE / RPC_E_CHANGED_MODE are harmless.
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .ok()?
            .get()
            .ok()?;
        let session = mgr.GetCurrentSession().ok()?;
        let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
        let title = title.trim().to_string();
        let artist = artist.trim().to_string();
        if title.is_empty() && artist.is_empty() {
            return None;
        }
        let app_raw = session
            .SourceAppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let playing = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            .unwrap_or(false);
        Some(PcMediaInfo {
            title,
            artist,
            app: friendly_app_name(&app_raw),
            playing,
        })
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_app_identifiers() {
        assert_eq!(friendly_app_name("io.ymusic.windows"), "YMusic");
        assert_eq!(
            friendly_app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
        assert_eq!(friendly_app_name("chrome.exe"), "Chrome");
        assert_eq!(friendly_app_name("Microsoft.ZuneMusic"), "Media Player");
        assert_eq!(friendly_app_name("org.videolan.vlc"), "VLC");
        assert_eq!(friendly_app_name("com.acme.player"), "Acme");
        assert_eq!(friendly_app_name(""), "");
    }

    #[test]
    fn parses_playerctl_metadata() {
        let playing = parse_playerctl_output("Playing|spotify|Midnight City|M83\n").unwrap();
        assert_eq!(
            playing,
            PcMediaInfo {
                title: "Midnight City".to_string(),
                artist: "M83".to_string(),
                app: "Spotify".to_string(),
                playing: true,
            }
        );
        let paused = parse_playerctl_output("Paused|chromium|Demo|Artist|Extra");
        assert!(paused.is_some());
        assert!(!paused.unwrap().playing);
        assert!(parse_playerctl_output("Stopped|vlc||").is_none());
    }
}
