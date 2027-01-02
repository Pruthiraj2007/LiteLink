use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use arboard::Clipboard;
use litelink_core::protocol::ServerMessage;
use litelink_core::security::hash_text;
use litelink_core::MAX_CLIPBOARD_BYTES;

use crate::state::{unix_now, AppState};

enum ClipCmd {
    SetText {
        text: String,
        suppress_sync: bool,
        reply: mpsc::SyncSender<Result<(), arboard::Error>>,
    },
}

static CLIPBOARD_TX: OnceLock<Mutex<Option<mpsc::SyncSender<ClipCmd>>>> = OnceLock::new();
static WATCHER_STATE: OnceLock<AppState> = OnceLock::new();

fn ensure_owner_thread() -> Option<mpsc::SyncSender<ClipCmd>> {
    let cell = CLIPBOARD_TX.get_or_init(|| Mutex::new(None));
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref tx) = *guard {
        return Some(tx.clone());
    }
    let (tx, rx) = mpsc::sync_channel::<ClipCmd>(32);
    match std::thread::Builder::new()
        .name("litelink-clipboard".to_string())
        .spawn(move || run_clipboard_owner(rx))
    {
        Ok(_) => {
            *guard = Some(tx.clone());
            Some(tx)
        }
        Err(err) => {
            eprintln!("[litelink] Failed to spawn litelink-clipboard thread: {err}");
            None
        }
    }
}

fn send_set_text(text: &str, suppress_sync: bool) -> Result<(), arboard::Error> {
    let Some(tx) = ensure_owner_thread() else {
        return Err(arboard::Error::Unknown {
            description: "Clipboard worker thread could not be started".to_string(),
        });
    };
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    tx.send(ClipCmd::SetText {
        text: text.to_string(),
        suppress_sync,
        reply: reply_tx,
    })
    .map_err(|_| {
        if let Some(cell) = CLIPBOARD_TX.get() {
            *cell.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        arboard::Error::Unknown {
            description: "Clipboard worker thread is not running".to_string(),
        }
    })?;

    reply_rx
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or_else(|_| {
            Err(arboard::Error::Unknown {
                description: "Timed out waiting for clipboard write".to_string(),
            })
        })
}

/// Write text received from a phone (or UI button) into the OS clipboard using
/// the long-lived clipboard owner thread so Linux Wayland/X11 ownership is kept.
/// Returns the actual write outcome so callers do not record a hash on failure.
pub fn write_system_clipboard(text: &str) -> Result<(), arboard::Error> {
    send_set_text(text, false)
}

/// Write sensitive/local-only text (such as QR pairing payloads or shell commands)
/// into the OS clipboard while suppressing clipboard history recording and phone
/// broadcast until the user copies something else.
#[allow(dead_code)]
pub fn write_local_clipboard_only(text: &str) -> Result<(), arboard::Error> {
    send_set_text(text, true)
}

/// Start the long-lived clipboard owner & watcher thread.
/// Retries `Clipboard::new()` with backoff instead of exiting permanently, and
/// broadcasts changes only when the SHA-256 hash differs (no echo loops).
/// Calling `write_system_clipboard` before this function cannot break watching.
pub fn spawn_clipboard_watcher(state: AppState) {
    let _ = WATCHER_STATE.set(state);
    let _ = ensure_owner_thread();
}

fn run_clipboard_owner(rx: mpsc::Receiver<ClipCmd>) {
    let mut clipboard: Option<Clipboard> = None;
    let mut backoff = Duration::from_millis(500);
    let max_backoff = Duration::from_secs(10);
    let mut next_init_attempt = Instant::now();
    let mut seeded = false;
    let mut logged_unavailable = false;
    let mut suppressed_hash: Option<String> = None;

    loop {
        // Attempt to initialize clipboard when missing and backoff has elapsed.
        if clipboard.is_none() && Instant::now() >= next_init_attempt {
            match Clipboard::new() {
                Ok(cb) => {
                    backoff = Duration::from_millis(500);
                    logged_unavailable = false;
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

        // Seed initial clipboard once both handle and AppState are available.
        if !seeded {
            if let (Some(cb), Some(st)) = (clipboard.as_mut(), WATCHER_STATE.get()) {
                if let Ok(initial) = cb.get_text() {
                    if !initial.is_empty() && initial.len() <= MAX_CLIPBOARD_BYTES {
                        let _ = st.record_clipboard(initial, "pc".to_string());
                    }
                }
                seeded = true;
            }
        }

        // Wait up to 600ms for a write command; process writes immediately.
        match rx.recv_timeout(Duration::from_millis(600)) {
            Ok(ClipCmd::SetText {
                text,
                suppress_sync,
                reply,
            }) => {
                if clipboard.is_none() {
                    if Instant::now() < next_init_attempt {
                        let _ = reply.send(Err(arboard::Error::Unknown {
                            description: "Clipboard unavailable (retry backoff active)".to_string(),
                        }));
                        continue;
                    }
                    match Clipboard::new() {
                        Ok(cb) => {
                            backoff = Duration::from_millis(500);
                            logged_unavailable = false;
                            clipboard = Some(cb);
                        }
                        Err(err) => {
                            if !logged_unavailable {
                                eprintln!("[litelink] Clipboard unavailable (will retry): {err}");
                                logged_unavailable = true;
                            }
                            next_init_attempt = Instant::now() + backoff;
                            backoff = (backoff * 2).min(max_backoff);
                            let _ = reply.send(Err(err));
                            continue;
                        }
                    }
                }

                let local_hash = suppress_sync.then(|| hash_text(&text));
                let res = if let Some(cb) = clipboard.as_mut() {
                    cb.set_text(text)
                } else {
                    Err(arboard::Error::Unknown {
                        description: "Clipboard handle unavailable".to_string(),
                    })
                };
                if res.is_ok() {
                    suppressed_hash = local_hash;
                } else {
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

        let Some(st) = WATCHER_STATE.get() else {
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
        if let Some(ref suppressed) = suppressed_hash {
            if hash_text(&text) == *suppressed {
                continue;
            }
            suppressed_hash = None;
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
