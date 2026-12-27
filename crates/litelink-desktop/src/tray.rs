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

/// Generate a crisp 32×32 Warm Cobalt + Amber LiteLink icon in memory (no asset file needed).
fn build_tray_icon() -> Option<Icon> {
    const W: u32 = 32;
    const H: u32 = 32;
    let mut rgba = Vec::with_capacity((W * H * 4) as usize);

    for y in 0..H {
        for x in 0..W {
            let corner = (x < 2 || x >= W - 2) && (y < 2 || y >= H - 2);
            if corner {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let r_dot = ((x as f32 - 23.0).powi(2) + (y as f32 - 8.5).powi(2)).sqrt();
            let dist = (dx * dx + dy * dy).sqrt();
            let on_link = dist >= 6.0 && dist <= 9.6;
            let on_bar = (y >= 14 && y <= 17) && (x >= 11 && x <= 20);
            if r_dot < 3.4 {
                rgba.extend_from_slice(&[0xE0, 0x7A, 0x2B, 255]); // Warm Amber dot
            } else if on_link || on_bar {
                rgba.extend_from_slice(&[248, 250, 255, 255]);
            } else {
                let t = y as f32 / (H - 1) as f32;
                let r = (0x3B as f32 * (1.0 - t) + 0x0F as f32 * t) as u8;
                let g = (0x7B as f32 * (1.0 - t) + 0x3A as f32 * t) as u8;
                let b = (0xFF as f32 * (1.0 - t) + 0x96 as f32 * t) as u8;
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
    }

    Icon::from_rgba(rgba, W, H).ok()
}
