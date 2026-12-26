use litelink_core::protocol::PhoneNotification;

use crate::state::AppState;

/// Show a native OS desktop notification (non-blocking) on Windows or Linux.
pub fn show_windows_toast(title: &str, body: &str) {
    let title = title.to_string();
    let body = body.to_string();
    let _ = std::thread::Builder::new()
        .name("litelink-toast".to_string())
        .spawn(move || {
            #[cfg(target_os = "windows")]
            {
                use winrt_notification::{Duration, Toast};
                let _ = Toast::new(Toast::POWERSHELL_APP_ID)
                    .title(&title)
                    .text1(&body)
                    .duration(Duration::Short)
                    .show();
            }
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("notify-send")
                    .args(["--app-name=LiteLink", &title, &body])
                    .status();
            }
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
