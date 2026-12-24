use std::time::Duration;

use arboard::Clipboard;
use litelink_core::protocol::ServerMessage;
use litelink_core::MAX_CLIPBOARD_BYTES;

use crate::state::{unix_now, AppState};

/// Write text received from a phone into the Windows clipboard.
pub fn write_system_clipboard(text: &str) -> Result<(), arboard::Error> {
    let mut clipboard = Clipboard::new()?;
    clipboard.set_text(text.to_string())
}

/// Start a lightweight background thread that polls the PC clipboard every 600 ms
/// and broadcasts changes only when the SHA-256 hash differs (no echo loops).
pub fn spawn_clipboard_watcher(state: AppState) {
    std::thread::Builder::new()
        .name("litelink-clipboard".to_string())
        .spawn(move || {
            let mut clipboard = match Clipboard::new() {
                Ok(cb) => cb,
                Err(err) => {
                    eprintln!("[litelink] Clipboard unavailable: {err}");
                    return;
                }
            };

            // Seed initial clipboard hash so startup doesn't rebroadcast old clipboard text.
            if let Ok(initial) = clipboard.get_text() {
                let capped = cap_utf8(&initial, MAX_CLIPBOARD_BYTES);
                if !capped.is_empty() {
                    let _ = state.record_clipboard(capped, "pc".to_string());
                }
            }

            loop {
                std::thread::sleep(Duration::from_millis(600));

                if !state.config().auto_sync_clipboard {
                    continue;
                }

                let Ok(text) = clipboard.get_text() else {
                    continue;
                };
                if text.is_empty() || text.len() > MAX_CLIPBOARD_BYTES {
                    continue;
                }
                if state.is_same_clipboard(&text) {
                    continue;
                }

                if let Some(entry) = state.record_clipboard(text, "pc".to_string()) {
                    state.broadcast(ServerMessage::ClipboardUpdate {
                        text: entry.text,
                        source: entry.source,
                        timestamp_unix: unix_now(),
                    });
                }
            }
        })
        .ok();
}

fn cap_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut out = String::new();
    for ch in s.chars() {
        if out.len() + ch.len_utf8() > max_bytes {
            break;
        }
        out.push(ch);
    }
    out
}
