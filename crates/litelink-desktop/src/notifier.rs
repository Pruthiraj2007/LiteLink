use litelink_core::protocol::PhoneNotification;
use winrt_notification::{Duration, Toast};

use crate::state::AppState;

/// Show a native Windows Toast notification (non-blocking).
pub fn show_windows_toast(title: &str, body: &str) {
    let title = title.to_string();
    let body = body.to_string();
    let _ = std::thread::Builder::new()
        .name("litelink-toast".to_string())
        .spawn(move || {
            let _ = Toast::new(Toast::POWERSHELL_APP_ID)
                .title(&title)
                .text1(&body)
                .duration(Duration::Short)
                .show();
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
