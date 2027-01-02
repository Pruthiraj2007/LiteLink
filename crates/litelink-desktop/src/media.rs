//! Native cross-platform media key, now-playing metadata & PC ring helpers.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const RING_COOLDOWN: Duration = Duration::from_secs(2);
static RING_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_RING_AT: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();

struct RingGuard;

impl Drop for RingGuard {
    fn drop(&mut self) {
        if let Some(cell) = LAST_RING_AT.get() {
            *cell.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        }
        RING_ACTIVE.store(false, Ordering::Release);
    }
}

fn try_acquire_ring_guard() -> Option<RingGuard> {
    if RING_ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return None;
    }
    let cell = LAST_RING_AT.get_or_init(|| Mutex::new(None));
    let mut last = cell.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if let Some(prev) = *last {
        if now.saturating_duration_since(prev) < RING_COOLDOWN {
            RING_ACTIVE.store(false, Ordering::Release);
            return None;
        }
    }
    *last = Some(now);
    drop(last);
    Some(RingGuard)
}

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

/// Parse `status\x1fapp\x1ftitle\x1fartist` (preferred unit-separator format from Linux
/// `playerctl`) or legacy pipe-separated `status|app|title|artist` output.
/// When falling back to `|`, splits from the right for `artist` so `|` inside a song
/// title does not shift into the artist field.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub fn parse_playerctl_output(raw: &str) -> Option<PcMediaInfo> {
    let line = raw.lines().find(|l| !l.trim().is_empty())?;
    let (status, app_raw, title, artist) = if line.contains('\x1f') {
        let mut parts = line.splitn(4, '\x1f');
        let status = parts.next()?.trim();
        let app_raw = parts.next().unwrap_or("").trim();
        let title = parts.next().unwrap_or("").trim().to_string();
        let artist = parts.next().unwrap_or("").trim().to_string();
        (status, app_raw, title, artist)
    } else {
        let mut parts = line.splitn(3, '|');
        let status = parts.next()?.trim();
        let app_raw = parts.next().unwrap_or("").trim();
        let rest = parts.next().unwrap_or("");
        let (title, artist) = match rest.rsplit_once('|') {
            Some((t, a)) => (t.trim().to_string(), a.trim().to_string()),
            None => (rest.trim().to_string(), String::new()),
        };
        (status, app_raw, title, artist)
    };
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
                "{{status}}\x1f{{playerName}}\x1f{{title}}\x1f{{artist}}",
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

    const INPUT_KEYBOARD: u32 = 1;
    // Extended key flag + real scan code are required for Spotify Desktop and
    // Chromium/Electron media players to reliably handle global media keys.
    const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
    const KEYEVENTF_KEYUP: u32 = 0x0002;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MOUSEINPUT {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KEYBDINPUT {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct HARDWAREINPUT {
        u_msg: u32,
        w_param_l: u16,
        w_param_h: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union INPUT_0 {
        mi: MOUSEINPUT,
        ki: KEYBDINPUT,
        hi: HARDWAREINPUT,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct INPUT {
        r#type: u32,
        anonymous: INPUT_0,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SendInput(c_inputs: u32, p_inputs: *const INPUT, cb_size: i32) -> u32;
        fn MapVirtualKeyW(u_code: u32, u_map_type: u32) -> u32;
        fn MessageBeep(u_type: u32) -> i32;
    }

    fn keyboard_input(vk: u16, scan: u16, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    w_vk: vk,
                    w_scan: scan,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        }
    }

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
            let scan = MapVirtualKeyW(vk as u32, 0) as u16;
            let down = keyboard_input(vk as u16, scan, KEYEVENTF_EXTENDEDKEY);
            let up = keyboard_input(vk as u16, scan, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP);
            let cb_size = std::mem::size_of::<INPUT>() as i32;
            let sent_down = SendInput(1, &down, cb_size);
            std::thread::sleep(std::time::Duration::from_millis(25));
            let sent_up = SendInput(1, &up, cb_size);
            sent_down == 1 && sent_up == 1
        }
    }

    pub fn play_ring_chime(guard: super::RingGuard) {
        let _ = std::thread::Builder::new()
            .name("litelink-ring".to_string())
            .spawn(move || {
                let _guard = guard;
                for _ in 0..5 {
                    unsafe {
                        let _ = MessageBeep(0x30); // MB_ICONEXCLAMATION
                    }
                    std::thread::sleep(std::time::Duration::from_millis(650));
                }
            });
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
/// Protected by a single-flight guard and 2s cooldown so repeated WS requests cannot
/// spawn overlapping chimes or unbounded threads.
pub fn trigger_pc_ring() {
    let Some(guard) = try_acquire_ring_guard() else {
        return;
    };
    #[cfg(target_os = "windows")]
    win_media::play_ring_chime(guard);
    #[cfg(target_os = "linux")]
    {
        let _ = std::thread::Builder::new()
            .name("litelink-ring".to_string())
            .spawn(move || {
                let _guard = guard;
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
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        drop(guard);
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
        let piped_title =
            parse_playerctl_output("Playing|spotify|Track | Live Edit|Artist Name\n").unwrap();
        assert_eq!(piped_title.title, "Track | Live Edit");
        assert_eq!(piped_title.artist, "Artist Name");

        let us_fmt =
            parse_playerctl_output("Playing\x1fspotify\x1fSong | Part 1\x1fBand | Duo\n").unwrap();
        assert_eq!(us_fmt.title, "Song | Part 1");
        assert_eq!(us_fmt.artist, "Band | Duo");

        let paused = parse_playerctl_output("Paused|chromium|Demo|Artist|Extra");
        assert!(paused.is_some());
        assert!(!paused.unwrap().playing);
        assert!(parse_playerctl_output("Stopped|vlc||").is_none());
    }

    #[test]
    fn ring_guard_is_single_flight() {
        let first = try_acquire_ring_guard();
        assert!(first.is_some());
        assert!(try_acquire_ring_guard().is_none());
        drop(first);
        // Immediate re-trigger is rejected by the 2s cooldown.
        assert!(try_acquire_ring_guard().is_none());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn send_input_struct_matches_win32_size() {
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::size_of::<win_media::INPUT>(), 40);
        #[cfg(target_pointer_width = "32")]
        assert_eq!(std::mem::size_of::<win_media::INPUT>(), 28);
    }
}
