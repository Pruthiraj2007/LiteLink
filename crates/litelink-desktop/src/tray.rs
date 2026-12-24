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

/// Owns the Windows system tray icon for the lifetime of the app.
pub struct TrayHandle {
    _tray: TrayIcon,
    pub signals: TraySignals,
}

impl TrayHandle {
    pub fn init(state: AppState) -> Option<Self> {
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

/// Generate a crisp 16×16 rounded-square LiteLink icon in memory (no .ico asset needed).
fn build_tray_icon() -> Option<Icon> {
    const W: u32 = 16;
    const H: u32 = 16;
    let mut rgba = Vec::with_capacity((W * H * 4) as usize);

    for y in 0..H {
        for x in 0..W {
            let corner = (x == 0 || x == 15) && (y == 0 || y == 15);
            if corner {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            // Diagonal white sync stripe inside an accent blue rounded square.
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let ring_dist = (dx * dx + dy * dy).sqrt();
            let on_ring = ring_dist >= 3.2 && ring_dist <= 5.0 && (x + y > 10 && x + y < 21);
            let on_dot = ring_dist < 1.8;
            if on_ring || on_dot {
                rgba.extend_from_slice(&[245, 249, 255, 255]);
            } else {
                // Subtle vertical gradient blue (#4F8CFF -> #3668D6)
                let t = y as f32 / 15.0;
                let r = (79.0 * (1.0 - t) + 54.0 * t) as u8;
                let g = (140.0 * (1.0 - t) + 104.0 * t) as u8;
                let b = (255.0 * (1.0 - t) + 214.0 * t) as u8;
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
    }

    Icon::from_rgba(rgba, W, H).ok()
}
