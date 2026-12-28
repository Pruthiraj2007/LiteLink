use std::sync::{mpsc, OnceLock};

use litelink_core::protocol::PhoneNotification;

use crate::state::AppState;

struct ToastMsg {
    title: String,
    body: String,
}

const TOAST_QUEUE_CAPACITY: usize = 16;

static TOAST_TX: OnceLock<mpsc::SyncSender<ToastMsg>> = OnceLock::new();

fn toast_sender() -> &'static mpsc::SyncSender<ToastMsg> {
    TOAST_TX.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<ToastMsg>(TOAST_QUEUE_CAPACITY);
        let _ = std::thread::Builder::new()
            .name("litelink-toast".to_string())
            .spawn(move || {
                while let Ok(msg) = rx.recv() {
                    #[cfg(target_os = "windows")]
                    {
                        use winrt_notification::{Duration, Toast};
                        if let Err(err) = Toast::new(Toast::POWERSHELL_APP_ID)
                            .title(&msg.title)
                            .text1(&msg.body)
                            .duration(Duration::Short)
                            .show()
                        {
                            eprintln!("[litelink] Failed to show Windows toast: {err}");
                        }
                    }
                    #[cfg(target_os = "linux")]
                    {
                        let res = std::process::Command::new("notify-send")
                            .args(["--app-name=LiteLink", &msg.title, &msg.body])
                            .status();
                        if let Err(err) = res {
                            eprintln!("[litelink] notify-send unavailable: {err}");
                        }
                    }
                    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
                    {
                        let _ = msg;
                    }
                }
            });
        tx
    })
}

/// Show a native OS desktop notification (non-blocking) on Windows or Linux
/// using a single worker thread and a bounded queue.
pub fn show_windows_toast(title: &str, body: &str) {
    let tx = toast_sender();
    let _ = tx.try_send(ToastMsg {
        title: title.to_string(),
        body: body.to_string(),
    });
}

/// Handle an incoming phone notification, honoring mute filters and toast settings.
pub fn handle_phone_notification(state: &AppState, device_id: &str, notif: PhoneNotification) {
    if state.is_app_muted(device_id, &notif.app) {
        return;
    }
    let show_toast = state.config().show_toast_notifications;
    let title = format!("{} • {}", notif.app, notif.title);
    let body = notif.body.clone();

    state.record_notification(notif);
    if show_toast {
        show_windows_toast(&title, &body);
    }
}
