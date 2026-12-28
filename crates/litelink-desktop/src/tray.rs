use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::state::AppState;

/// Flags shared between the OS tray icon callback and the egui UI loop.
#[derive(Clone, Default)]
pub struct TraySignals {
    pub show_window: Arc<AtomicBool>,
    pub quit_app: Arc<AtomicBool>,
}

/// Owns the system tray icon for the lifetime of the app (Windows & Linux).
pub struct TrayHandle {
    _tray: TrayIcon,
    pub signals: TraySignals,
}

impl TrayHandle {
    pub fn init(state: AppState) -> Option<Self> {
        // On Linux, `tray-icon` requires GTK3 to be initialized before creating the menu/icon.
        #[cfg(target_os = "linux")]
        {
            if gtk::init().is_err() {
                eprintln!("[litelink] GTK init failed — continuing without system tray icon");
                return None;
            }
        }

        let icon = build_tray_icon()?;
        let menu = Menu::new();
        let open_item = MenuItem::new("Open LiteLink", true, None);
        let toggle_clip = MenuItem::new("Toggle Clipboard Sync", true, None);
        let open_folder = MenuItem::new("Open Sync Folder", true, None);
        let quit_item = MenuItem::new("Quit LiteLink", true, None);

        let _ = menu.append(&open_item);
        let _ = menu.append(&toggle_clip);
        let _ = menu.append(&open_folder);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("LiteLink — Ecosystem Sync")
            .with_icon(icon)
            .build()
            .ok()?;

        let signals = TraySignals::default();
        let sig_menu = signals.clone();
        let sig_click = signals.clone();

        let open_id = open_item.id().clone();
        let clip_id = toggle_clip.id().clone();
        let folder_id = open_folder.id().clone();
        let quit_id = quit_item.id().clone();

        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == open_id {
                sig_menu.show_window.store(true, Ordering::Relaxed);
            } else if event.id == clip_id {
                let current = state.config().auto_sync_clipboard;
                state.set_auto_sync_clipboard(!current);
            } else if event.id == folder_id {
                let dir = state.config().download_dir;
                let _ = open::that(dir);
            } else if event.id == quit_id {
                sig_menu.quit_app.store(true, Ordering::Relaxed);
            }
        }));

        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = event
            {
                sig_click.show_window.store(true, Ordering::Relaxed);
            }
        }));

        Some(Self {
            _tray: tray,
            signals,
        })
    }
}

/// Non-blocking pump for Linux GTK tray menu events (no-op on Windows).
pub fn pump_tray_events() {
    #[cfg(target_os = "linux")]
    {
        if gtk::is_initialized_main_thread() {
            while gtk::events_pending() {
                gtk::main_iteration_do(false);
            }
        }
    }
}

/// Embedded studio-grade 32×32 RGBA LiteLink icon (shared with the window icon).
fn build_tray_icon() -> Option<Icon> {
    let rgba = include_bytes!("../../../assets/logo-32.rgba").to_vec();
    Icon::from_rgba(rgba, 32, 32).ok()
}
