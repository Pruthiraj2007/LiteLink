use std::sync::{mpsc, OnceLock};
use std::time::{Duration, Instant};

use arboard::Clipboard;
use litelink_core::protocol::ServerMessage;
use litelink_core::MAX_CLIPBOARD_BYTES;

use crate::state::{unix_now, AppState};

enum ClipCmd {
    SetText {
        text: String,
        reply: mpsc::SyncSender<Result<(), arboard::Error>>,
    },
}

static CLIPBOARD_TX: OnceLock<mpsc::SyncSender<ClipCmd>> = OnceLock::new();

fn ensure_owner_thread(state: Option<AppState>) -> &'static mpsc::SyncSender<ClipCmd> {
    CLIPBOARD_TX.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<ClipCmd>(32);
        std::thread::Builder::new()
            .name("litelink-clipboard".to_string())
            .spawn(move || run_clipboard_owner(rx, state))
            .expect("failed to spawn litelink-clipboard thread");
        tx
    })
}

/// Write text received from a phone (or UI button) into the OS clipboard using
/// the long-lived clipboard owner thread so Linux Wayland/X11 ownership is kept.
/// Returns the actual write outcome so callers do not record a hash on failure.
pub fn write_system_clipboard(text: &str) -> Result<(), arboard::Error> {
    let tx = ensure_owner_thread(None);
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    tx.send(ClipCmd::SetText {
        text: text.to_string(),
        reply: reply_tx,
    })
    .map_err(|_| arboard::Error::Unknown {
        description: "Clipboard worker thread is not running".to_string(),
    })?;

    reply_rx
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or_else(|_| {
            Err(arboard::Error::Unknown {
                description: "Timed out waiting for clipboard write".to_string(),
            })
        })
}

/// Start the long-lived clipboard owner & watcher thread.
/// Retries `Clipboard::new()` with backoff instead of exiting permanently, and
/// broadcasts changes only when the SHA-256 hash differs (no echo loops).
pub fn spawn_clipboard_watcher(state: AppState) {
    let _ = ensure_owner_thread(Some(state));
}

fn run_clipboard_owner(rx: mpsc::Receiver<ClipCmd>, state: Option<AppState>) {
    let mut clipboard: Option<Clipboard> = None;
    let mut backoff = Duration::from_millis(500);
    let max_backoff = Duration::from_secs(10);
    let mut next_init_attempt = Instant::now();
    let mut seeded = false;
    let mut logged_unavailable = false;

    loop {
        // Attempt to initialize clipboard when missing and backoff has elapsed.
        if clipboard.is_none() && Instant::now() >= next_init_attempt {
            match Clipboard::new() {
                Ok(mut cb) => {
                    backoff = Duration::from_millis(500);
                    logged_unavailable = false;
                    if !seeded {
                        if let Some(ref st) = state {
                            if let Ok(initial) = cb.get_text() {
                                if !initial.is_empty() && initial.len() <= MAX_CLIPBOARD_BYTES {
                                    let _ = st.record_clipboard(initial, "pc".to_string());
                                }
                            }
                        }
                        seeded = true;
                    }
                    clipboard = Some(cb);
                }
                Err(err) => {
                    if !logged_unavailable {
                        eprintln!("[litelink] Clipboard unavailable (will retry): {err}");
                        logged_unavailable = true;
                    }
                    next_init_attempt = Instant::now() + backoff;
                    backoff = (backoff * 2).min(max_backoff);
                }
            }
        }

        // Wait up to 600ms for a write command; process writes immediately.
        match rx.recv_timeout(Duration::from_millis(600)) {
            Ok(ClipCmd::SetText { text, reply }) => {
                if clipboard.is_none() {
                    match Clipboard::new() {
                        Ok(cb) => {
                            backoff = Duration::from_millis(500);
                            logged_unavailable = false;
                            clipboard = Some(cb);
                        }
                        Err(err) => {
                            next_init_attempt = Instant::now() + backoff;
                            backoff = (backoff * 2).min(max_backoff);
                            let _ = reply.send(Err(err));
                            continue;
                        }
                    }
                }

                let res = if let Some(cb) = clipboard.as_mut() {
                    cb.set_text(text)
                } else {
                    Err(arboard::Error::Unknown {
                        description: "Clipboard handle unavailable".to_string(),
                    })
                };
                if res.is_err() {
                    // Drop handle so the next attempt re-initializes cleanly.
                    clipboard = None;
                    next_init_attempt = Instant::now() + backoff;
                    backoff = (backoff * 2).min(max_backoff);
                }
                let _ = reply.send(res);
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }

        let Some(ref st) = state else {
            continue;
        };
        if !st.config().auto_sync_clipboard {
            continue;
        }
        let Some(ref mut cb) = clipboard else {
            continue;
        };

        let Ok(text) = cb.get_text() else {
            continue;
        };
        if text.is_empty() || text.len() > MAX_CLIPBOARD_BYTES {
            continue;
        }
        if st.is_same_clipboard(&text) {
            continue;
        }

        if let Some(entry) = st.record_clipboard(text, "pc".to_string()) {
            st.broadcast(ServerMessage::ClipboardUpdate {
                text: entry.text,
                source: entry.source,
                timestamp_unix: unix_now(),
            });
        }
    }
}
