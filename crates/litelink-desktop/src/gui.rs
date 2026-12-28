use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, pos2, Align, Color32, FontId, Frame, Layout, Margin, Rect, RichText, Rounding, Sense,
    Stroke, Vec2,
};
use litelink_core::format_bytes;
use litelink_core::protocol::ServerMessage;
use qrcode::{Color as QrColor, QrCode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::autostart::set_start_with_windows;
use crate::bluetooth::scan_bluetooth_now;
use crate::clipboard::write_system_clipboard;
use crate::discovery::scan_wifi_subnet;
use crate::state::{unix_now, AppState, ConnectedDevice, DiscoveredDevice, PairApprovalState};
use crate::tray::{pump_tray_events, TraySignals};
use crate::updater::{launch_installer, UpdateState, UpdaterHandle, RELEASES_PAGE_URL};

/// Color tokens derived directly from Stitch DESIGN.md ("LiteLink Design System").
#[derive(Clone, Copy)]
struct Palette {
    is_dark: bool,
    primary: Color32,
    primary_container: Color32,
    on_primary_container: Color32,
    accent: Color32,
    warning_bg: Color32,
    warning_fg: Color32,
    success: Color32,
    success_container: Color32,
    error: Color32,
    error_container: Color32,
    bg_canvas: Color32,
    bg_rail: Color32,
    bg_card: Color32,
    bg_card_high: Color32,
    border: Color32,
    text_primary: Color32,
    text_muted: Color32,
    nav_active_bg: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0xB3, 0xC5, 0xFF),
            primary_container: Color32::from_rgb(0x1D, 0x56, 0xC9),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xFF, 0xB6, 0x88),
            warning_bg: Color32::from_rgb(0x4A, 0x29, 0x10),
            warning_fg: Color32::from_rgb(0xFF, 0xCA, 0x80),
            success: Color32::from_rgb(0x74, 0xDC, 0x8D),
            success_container: Color32::from_rgb(0x0D, 0x53, 0x24),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x5A, 0x1A, 0x1A),
            bg_canvas: Color32::from_rgb(0x11, 0x13, 0x1A),
            bg_rail: Color32::from_rgb(0x19, 0x1B, 0x22),
            bg_card: Color32::from_rgb(0x1D, 0x1F, 0x27),
            bg_card_high: Color32::from_rgb(0x28, 0x2A, 0x31),
            border: Color32::from_rgb(0x36, 0x39, 0x46),
            text_primary: Color32::from_rgb(0xE2, 0xE2, 0xEC),
            text_muted: Color32::from_rgb(0xA4, 0xA8, 0xB9),
            nav_active_bg: Color32::from_rgb(0x21, 0x30, 0x56),
        }
    }

    fn light() -> Self {
        Self {
            is_dark: false,
            primary: Color32::from_rgb(0x00, 0x3F, 0xA3),
            primary_container: Color32::from_rgb(0x1D, 0x56, 0xC9),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xB8, 0x56, 0x0E),
            warning_bg: Color32::from_rgb(0xFF, 0xEB, 0xCC),
            warning_fg: Color32::from_rgb(0x7A, 0x3B, 0x00),
            success: Color32::from_rgb(0x14, 0x6C, 0x2E),
            success_container: Color32::from_rgb(0xD7, 0xF5, 0xDF),
            error: Color32::from_rgb(0xBA, 0x1A, 0x1A),
            error_container: Color32::from_rgb(0xFF, 0xDA, 0xD6),
            bg_canvas: Color32::from_rgb(0xFA, 0xF8, 0xFF),
            bg_rail: Color32::from_rgb(0xF3, 0xF3, 0xFD),
            bg_card: Color32::WHITE,
            bg_card_high: Color32::from_rgb(0xE7, 0xE7, 0xF1),
            border: Color32::from_rgb(0xCE, 0xD2, 0xE3),
            text_primary: Color32::from_rgb(0x19, 0x1B, 0x22),
            text_muted: Color32::from_rgb(0x4E, 0x52, 0x63),
            nav_active_bg: Color32::from_rgb(0xDF, 0xE7, 0xFD),
        }
    }

    fn amoled() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0x93, 0xC5, 0xFD),
            primary_container: Color32::from_rgb(0x25, 0x63, 0xEB),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xFF, 0xB6, 0x88),
            warning_bg: Color32::from_rgb(0x3D, 0x20, 0x0A),
            warning_fg: Color32::from_rgb(0xFF, 0xCA, 0x80),
            success: Color32::from_rgb(0x74, 0xDC, 0x8D),
            success_container: Color32::from_rgb(0x0B, 0x3D, 0x1A),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x4A, 0x14, 0x14),
            bg_canvas: Color32::BLACK,
            bg_rail: Color32::from_rgb(0x08, 0x09, 0x0C),
            bg_card: Color32::from_rgb(0x10, 0x12, 0x18),
            bg_card_high: Color32::from_rgb(0x19, 0x1C, 0x24),
            border: Color32::from_rgb(0x24, 0x28, 0x33),
            text_primary: Color32::from_rgb(0xEC, 0xEF, 0xF4),
            text_muted: Color32::from_rgb(0xA4, 0xAC, 0xBC),
            nav_active_bg: Color32::from_rgb(0x16, 0x23, 0x3D),
        }
    }

    fn ocean() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0x7D, 0xD3, 0xFC),
            primary_container: Color32::from_rgb(0x02, 0x84, 0xC7),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0x5E, 0xEA, 0xD4),
            warning_bg: Color32::from_rgb(0x3D, 0x29, 0x0E),
            warning_fg: Color32::from_rgb(0xFD, 0xE6, 0x8A),
            success: Color32::from_rgb(0x6E, 0xE7, 0xB7),
            success_container: Color32::from_rgb(0x0C, 0x4A, 0x3D),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x5A, 0x1A, 0x1A),
            bg_canvas: Color32::from_rgb(0x07, 0x16, 0x22),
            bg_rail: Color32::from_rgb(0x0B, 0x20, 0x30),
            bg_card: Color32::from_rgb(0x0F, 0x29, 0x3D),
            bg_card_high: Color32::from_rgb(0x16, 0x35, 0x4E),
            border: Color32::from_rgb(0x1F, 0x42, 0x5E),
            text_primary: Color32::from_rgb(0xE0, 0xF2, 0xFE),
            text_muted: Color32::from_rgb(0x9A, 0xC0, 0xD9),
            nav_active_bg: Color32::from_rgb(0x12, 0x38, 0x56),
        }
    }

    fn nord() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0x88, 0xC0, 0xD0),
            primary_container: Color32::from_rgb(0x5E, 0x81, 0xAC),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xEB, 0xCB, 0x8B),
            warning_bg: Color32::from_rgb(0x45, 0x38, 0x22),
            warning_fg: Color32::from_rgb(0xEB, 0xCB, 0x8B),
            success: Color32::from_rgb(0xA3, 0xBE, 0x8C),
            success_container: Color32::from_rgb(0x2F, 0x3D, 0x2B),
            error: Color32::from_rgb(0xBF, 0x61, 0x6A),
            error_container: Color32::from_rgb(0x4C, 0x24, 0x28),
            bg_canvas: Color32::from_rgb(0x2E, 0x34, 0x40),
            bg_rail: Color32::from_rgb(0x33, 0x39, 0x47),
            bg_card: Color32::from_rgb(0x3B, 0x42, 0x52),
            bg_card_high: Color32::from_rgb(0x43, 0x4C, 0x5E),
            border: Color32::from_rgb(0x4C, 0x56, 0x6A),
            text_primary: Color32::from_rgb(0xEC, 0xEF, 0xF4),
            text_muted: Color32::from_rgb(0xC8, 0xD0, 0xDE),
            nav_active_bg: Color32::from_rgb(0x43, 0x52, 0x6B),
        }
    }

    fn emerald() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0x6E, 0xE7, 0xB7),
            primary_container: Color32::from_rgb(0x05, 0x96, 0x69),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xFC, 0xD3, 0x4D),
            warning_bg: Color32::from_rgb(0x42, 0x30, 0x0C),
            warning_fg: Color32::from_rgb(0xFC, 0xD3, 0x4D),
            success: Color32::from_rgb(0x6E, 0xE7, 0xB7),
            success_container: Color32::from_rgb(0x0D, 0x45, 0x32),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x5A, 0x1A, 0x1A),
            bg_canvas: Color32::from_rgb(0x09, 0x1A, 0x14),
            bg_rail: Color32::from_rgb(0x0E, 0x24, 0x1C),
            bg_card: Color32::from_rgb(0x12, 0x2C, 0x22),
            bg_card_high: Color32::from_rgb(0x19, 0x39, 0x2D),
            border: Color32::from_rgb(0x1E, 0x4A, 0x3A),
            text_primary: Color32::from_rgb(0xEC, 0xFD, 0xF5),
            text_muted: Color32::from_rgb(0x9A, 0xC9, 0xB7),
            nav_active_bg: Color32::from_rgb(0x14, 0x43, 0x33),
        }
    }

    fn sunset() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0xFD, 0xBA, 0x74),
            primary_container: Color32::from_rgb(0xEA, 0x58, 0x0C),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xFD, 0xA4, 0xAF),
            warning_bg: Color32::from_rgb(0x4D, 0x26, 0x10),
            warning_fg: Color32::from_rgb(0xFD, 0xBA, 0x74),
            success: Color32::from_rgb(0x74, 0xDC, 0x8D),
            success_container: Color32::from_rgb(0x12, 0x46, 0x23),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x5A, 0x1A, 0x1A),
            bg_canvas: Color32::from_rgb(0x1B, 0x12, 0x10),
            bg_rail: Color32::from_rgb(0x24, 0x18, 0x15),
            bg_card: Color32::from_rgb(0x2D, 0x1E, 0x1A),
            bg_card_high: Color32::from_rgb(0x3A, 0x27, 0x22),
            border: Color32::from_rgb(0x4A, 0x31, 0x2A),
            text_primary: Color32::from_rgb(0xFF, 0xF1, 0xE6),
            text_muted: Color32::from_rgb(0xD9, 0xB8, 0xAA),
            nav_active_bg: Color32::from_rgb(0x4A, 0x26, 0x18),
        }
    }

    fn from_id(id: &str) -> Self {
        match id {
            "light" => Self::light(),
            "amoled" => Self::amoled(),
            "ocean" => Self::ocean(),
            "nord" => Self::nord(),
            "emerald" => Self::emerald(),
            "sunset" => Self::sunset(),
            _ => Self::dark(),
        }
    }
}

const THEME_OPTIONS: &[(&str, &str, Color32, Color32)] = &[
    ("dark", "Midnight", Color32::from_rgb(0x11, 0x13, 0x1A), Color32::from_rgb(0x1D, 0x56, 0xC9)),
    ("light", "Daylight", Color32::from_rgb(0xFA, 0xF8, 0xFF), Color32::from_rgb(0x1D, 0x56, 0xC9)),
    ("amoled", "AMOLED", Color32::from_rgb(0x00, 0x00, 0x00), Color32::from_rgb(0x25, 0x63, 0xEB)),
    ("ocean", "Ocean", Color32::from_rgb(0x07, 0x16, 0x22), Color32::from_rgb(0x02, 0x84, 0xC7)),
    ("nord", "Nord", Color32::from_rgb(0x2E, 0x34, 0x40), Color32::from_rgb(0x88, 0xC0, 0xD0)),
    ("emerald", "Emerald", Color32::from_rgb(0x09, 0x1A, 0x14), Color32::from_rgb(0x05, 0x96, 0x69)),
    ("sunset", "Sunset", Color32::from_rgb(0x1B, 0x12, 0x10), Color32::from_rgb(0xEA, 0x58, 0x0C)),
];

#[derive(PartialEq, Eq, Clone, Copy)]
enum NavTab {
    Home,
    Notifications,
    Files,
    Clipboard,
    Devices,
    Settings,
}

#[derive(Clone, Copy)]
enum MediaIcon {
    Prev,
    Play,
    Pause,
    Next,
    VolDown,
    Mute,
    VolUp,
}

pub struct LiteLinkApp {
    state: AppState,
    tray_signals: Option<TraySignals>,
    rt_handle: tokio::runtime::Handle,
    tab: NavTab,
    theme_id: String,
    applied_theme_id: String,
    home_refresh_until: Option<Instant>,
    clipboard_filter: String,
    clipboard_clear_confirm_until: Option<Instant>,
    device_name_draft: String,
    manual_ip_draft: String,
    pair_code_draft: String,
    updater: UpdaterHandle,
    updater_launch_feedback: Option<(String, bool)>,
    qr_feedback_until: Option<Instant>,
    cached_qr_payload: String,
    cached_qr_size: usize,
    cached_qr_modules: Vec<bool>,
    is_quitting: bool,
    window_hidden: bool,
}

impl LiteLinkApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        state: AppState,
        tray_signals: Option<TraySignals>,
        rt_handle: tokio::runtime::Handle,
    ) -> Self {
        let cfg = state.config();
        let theme_id = if THEME_OPTIONS.iter().any(|(id, ..)| *id == cfg.theme_mode) {
            cfg.theme_mode.clone()
        } else {
            "dark".to_string()
        };
        let pal = Palette::from_id(&theme_id);
        apply_theme(&cc.egui_ctx, pal);
        crate::single_instance::register_egui_context(cc.egui_ctx.clone());

        let mut app = Self {
            state,
            tray_signals,
            rt_handle,
            tab: NavTab::Home,
            theme_id: theme_id.clone(),
            applied_theme_id: theme_id,
            home_refresh_until: None,
            clipboard_filter: String::new(),
            clipboard_clear_confirm_until: None,
            device_name_draft: cfg.device_name,
            manual_ip_draft: String::new(),
            pair_code_draft: String::new(),
            updater: UpdaterHandle::default(),
            updater_launch_feedback: None,
            qr_feedback_until: None,
            cached_qr_payload: String::new(),
            cached_qr_size: 0,
            cached_qr_modules: Vec::new(),
            is_quitting: false,
            window_hidden: false,
        };
        app.refresh_qr_if_needed();
        app
    }

    fn palette(&self) -> Palette {
        Palette::from_id(&self.theme_id)
    }

    fn set_theme_id(&mut self, ctx: &egui::Context, id: &str) {
        self.theme_id = id.to_string();
        self.applied_theme_id = id.to_string();
        let mode = id.to_string();
        self.state.update_config(|c| c.theme_mode = mode);
        apply_theme(ctx, self.palette());
    }

    fn refresh_home_status(&mut self) {
        let _ = self.state.lan_ip();
        self.state.broadcast(crate::power::read_pc_telemetry());
        let st_wifi = self.state.clone();
        self.rt_handle.spawn(async move {
            scan_wifi_subnet(st_wifi).await;
        });
        let st_bt = self.state.clone();
        std::thread::spawn(move || scan_bluetooth_now(&st_bt, false));
        self.home_refresh_until = Some(Instant::now() + Duration::from_secs(3));
        self.state.push_activity("Refreshed connection & device status");
    }

    fn refresh_qr_if_needed(&mut self) {
        let payload = self.state.qr_pairing_payload();
        if payload == self.cached_qr_payload {
            return;
        }
        if let Ok(code) = QrCode::new(payload.as_bytes()) {
            self.cached_qr_size = code.width();
            self.cached_qr_modules = code
                .to_colors()
                .into_iter()
                .map(|c| matches!(c, QrColor::Dark))
                .collect();
            self.cached_qr_payload = payload;
        }
    }

    fn trigger_qr_refresh(&mut self) {
        self.state.rotate_qr_token();
        self.cached_qr_payload.clear();
        self.refresh_qr_if_needed();
        self.qr_feedback_until = Some(Instant::now() + Duration::from_secs(4));
    }

    fn restore_window(&mut self, ctx: &egui::Context) {
        self.window_hidden = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn handle_tray_and_close(&mut self, ctx: &egui::Context) {
        if crate::single_instance::take_show_request() {
            self.restore_window(ctx);
        }
        if let Some(sig) = &self.tray_signals {
            if sig.quit_app.swap(false, Ordering::Relaxed) {
                self.is_quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            if sig.show_window.swap(false, Ordering::Relaxed) {
                self.restore_window(ctx);
            }
        }

        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested && !self.is_quitting && self.state.config().close_to_tray && self.tray_signals.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.window_hidden = true;
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            if let Some(path) = file.path {
                if let Err(err) = self.state.offer_file(path, true) {
                    self.state.push_activity(format!("Share failed: {err}"));
                } else {
                    self.tab = NavTab::Files;
                }
            }
        }
    }

    fn probe_and_add_manual_ip(&mut self, raw_ip: &str, default_port: u16) {
        let trimmed = raw_ip.trim();
        if trimmed.is_empty() {
            return;
        }
        let (ip, port) = if let Some((h, p)) = trimmed.rsplit_once(':') {
            if let Ok(parsed) = p.parse::<u16>() {
                (h.trim().to_string(), parsed)
            } else {
                (trimmed.to_string(), default_port)
            }
        } else {
            (trimmed.to_string(), default_port)
        };

        let st = self.state.clone();
        st.push_activity(format!("Probing {ip}:{port}/api/info…"));
        self.manual_ip_draft.clear();

        self.rt_handle.spawn(async move {
            match probe_litelink_info(&ip, port).await {
                Ok(info) => {
                    let device_id = info
                        .get("device_id")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("manual-{ip}"));
                    let name = info
                        .get("device_name")
                        .or_else(|| info.get("name"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("LiteLink ({ip})"));
                    let model = info
                        .get("model")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Verified via /api/info")
                        .to_string();
                    let platform = info
                        .get("platform")
                        .and_then(|v| v.as_str())
                        .unwrap_or("android")
                        .to_string();
                    st.record_discovered(DiscoveredDevice {
                        device_id,
                        name: name.clone(),
                        model,
                        platform,
                        ip: ip.clone(),
                        port,
                        last_seen_unix: unix_now(),
                    });
                    st.push_activity(format!("Verified and added {name} ({ip}:{port})"));
                }
                Err(reason) => {
                    st.push_activity(format!("Manual probe failed for {ip}:{port}: {reason}"));
                }
            }
        });
    }
}

impl eframe::App for LiteLinkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        pump_tray_events();
        self.handle_tray_and_close(ctx);
        ctx.request_repaint_after(Duration::from_millis(if self.window_hidden { 500 } else { 250 }));
        if self.window_hidden {
            return;
        }
        if self.applied_theme_id != self.theme_id {
            apply_theme(ctx, self.palette());
            self.applied_theme_id = self.theme_id.clone();
        }
        self.handle_dropped_files(ctx);
        self.refresh_qr_if_needed();

        let pal = self.palette();

        let (notif_count, pending_count, connected_count, status_msg, transfers) =
            self.state.with_lock(|d| {
                let pending = d
                    .pending_pairings
                    .values()
                    .filter(|p| matches!(p.status, PairApprovalState::Pending))
                    .count();
                let transfers: Vec<_> = d.active_transfers.values().cloned().collect();
                (
                    d.notifications.len(),
                    pending,
                    d.clients.len(),
                    d.last_status_message.clone(),
                    transfers,
                )
            });

        // Persistent left navigation rail: pinned header + scrollable nav + pinned footer
        // so nav items never clip or go blank on resize or theme switch.
        egui::SidePanel::left("nav_rail")
            .exact_width(224.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(pal.bg_rail)
                    .inner_margin(Margin::symmetric(14.0, 18.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                let footer_reserve = 78.0;
                self.draw_brand_header(ui, pal, connected_count);
                ui.add_space(18.0);

                let nav_height = (ui.available_height() - footer_reserve).max(160.0);
                egui::ScrollArea::vertical()
                    .id_salt("nav_rail_scroll")
                    .max_height(nav_height)
                    .show(ui, |ui| {
                        self.nav_item(ui, pal, NavTab::Home, "Home", None, pal.primary_container);
                        self.nav_item(
                            ui,
                            pal,
                            NavTab::Notifications,
                            "Notifications",
                            (notif_count > 0).then_some(notif_count),
                            pal.bg_card_high,
                        );
                        self.nav_item(ui, pal, NavTab::Files, "Files & Sync", None, pal.primary_container);
                        self.nav_item(ui, pal, NavTab::Clipboard, "Clipboard", None, pal.primary_container);
                        self.nav_item(
                            ui,
                            pal,
                            NavTab::Devices,
                            "Devices",
                            (pending_count > 0).then_some(pending_count),
                            pal.accent,
                        );
                        self.nav_item(ui, pal, NavTab::Settings, "Settings", None, pal.primary_container);
                    });

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(2.0);
                    let cfg = self.state.config();
                    let host_text = format!("{} • {}", cfg.device_name, self.state.lan_ip());
                    ui.add(
                        egui::Label::new(RichText::new(&host_text).size(11.0).color(pal.text_muted))
                            .truncate(),
                    )
                    .on_hover_text(host_text);
                    ui.add_space(8.0);

                    let btn_w = ((ui.available_width() - 16.0) / 2.0).max(60.0);
                    Frame::none()
                        .fill(pal.bg_card_high)
                        .rounding(Rounding::same(12.0))
                        .inner_margin(Margin::same(4.0))
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .show(ui, |ui| {
                            ui.set_max_height(36.0);
                            ui.horizontal(|ui| {
                                let dark_sel = self.theme_id != "light";
                                if ui
                                    .add_sized(
                                        [btn_w, 28.0],
                                        egui::Button::new(
                                            RichText::new("Dark")
                                                .size(12.0)
                                                .strong()
                                                .color(if dark_sel { pal.on_primary_container } else { pal.text_primary }),
                                        )
                                        .fill(if dark_sel { pal.primary_container } else { Color32::TRANSPARENT })
                                        .rounding(Rounding::same(9.0)),
                                    )
                                    .clicked()
                                {
                                    self.set_theme_id(ctx, "dark");
                                }
                                let light_sel = self.theme_id == "light";
                                if ui
                                    .add_sized(
                                        [btn_w, 28.0],
                                        egui::Button::new(
                                            RichText::new("Light")
                                                .size(12.0)
                                                .strong()
                                                .color(if light_sel { pal.on_primary_container } else { pal.text_primary }),
                                        )
                                        .fill(if light_sel { pal.primary_container } else { Color32::TRANSPARENT })
                                        .rounding(Rounding::same(9.0)),
                                    )
                                    .clicked()
                                {
                                    self.set_theme_id(ctx, "light");
                                }
                            });
                        });
                });
            });

        // Bottom live status bar with real transfer progress or animated indeterminate bar
        egui::TopBottomPanel::bottom("status_strip")
            .frame(
                Frame::none()
                    .fill(pal.bg_rail)
                    .inner_margin(Margin::symmetric(20.0, 9.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                for t in &transfers {
                    ui.horizontal(|ui| {
                        let dir_label = if t.direction == "sending" { "Sending" } else { "Receiving" };
                        let short_name = truncate_middle(&t.file_name, 34);
                        ui.label(
                            RichText::new(format!("{dir_label}: {short_name}"))
                                .size(12.0)
                                .strong()
                                .color(pal.text_primary),
                        )
                        .on_hover_text(&t.file_name);

                        match t.total_bytes {
                            Some(total) if total > 0 => {
                                let p = (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0);
                                ui.add(
                                    egui::ProgressBar::new(p)
                                        .desired_width(180.0)
                                        .desired_height(10.0)
                                        .show_percentage()
                                        .fill(pal.primary_container),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} / {}",
                                        format_bytes(t.transferred_bytes),
                                        format_bytes(total)
                                    ))
                                    .size(11.5)
                                    .monospace()
                                    .color(pal.text_muted),
                                );
                            }
                            _ => {
                                draw_indeterminate_bar(ui, pal, Vec2::new(180.0, 10.0));
                                ui.label(
                                    RichText::new(format!("{} sent…", format_bytes(t.transferred_bytes)))
                                        .size(11.5)
                                        .monospace()
                                        .color(pal.text_muted),
                                );
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    let dot = if connected_count > 0 { pal.success } else { pal.accent };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot);
                    ui.add(
                        egui::Label::new(RichText::new(&status_msg).size(12.0).color(pal.text_muted))
                            .truncate(),
                    )
                    .on_hover_text(&status_msg);
                });
            });

        // Main fluid content workspace
        egui::CentralPanel::default()
            .frame(Frame::none().fill(pal.bg_canvas).inner_margin(Margin::same(24.0)))
            .show(ctx, |ui| {
                if self.tab != NavTab::Home {
                    ui.horizontal(|ui| {
                        if secondary_btn(ui, pal, "← Home").clicked() {
                            self.tab = NavTab::Home;
                        }
                    });
                    ui.add_space(10.0);
                }
                egui::ScrollArea::vertical()
                    .id_salt("main_content_scroll")
                    .show(ui, |ui| {
                        self.draw_pending_pairing_banner(ui, pal);
                        match self.tab {
                            NavTab::Home => self.draw_home(ui, pal),
                            NavTab::Notifications => self.draw_notifications(ui, pal),
                            NavTab::Files => self.draw_files(ui, pal),
                            NavTab::Clipboard => self.draw_clipboard(ui, pal),
                            NavTab::Devices => self.draw_devices(ui, pal),
                            NavTab::Settings => self.draw_settings(ui, pal, ctx),
                        }
                    });
            });
    }
}

impl LiteLinkApp {
    fn draw_brand_header(&self, ui: &mut egui::Ui, pal: Palette, connected_count: usize) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            let p = ui.painter();
            // Match assets/logo.svg identically: blue rounded squircle + white interlocking link + amber pulse dot
            p.rect_filled(rect, Rounding::same(11.0), Color32::from_rgb(0x1D, 0x56, 0xC9));
            let c = rect.center();
            let s = Stroke::new(2.2_f32, Color32::WHITE);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-5.0, 0.0), Vec2::new(12.0, 7.5)), 3.75, s);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(5.0, 0.0), Vec2::new(12.0, 7.5)), 3.75, s);
            p.line_segment([c + Vec2::new(-3.0, 0.0), c + Vec2::new(3.0, 0.0)], s);
            let dot = pos2(rect.right() - 8.5, rect.top() + 8.5);
            p.circle_filled(dot, 3.6, Color32::from_rgb(0xE0, 0x7A, 0x2B));
            p.circle_stroke(dot, 3.6, Stroke::new(1.1_f32, Color32::WHITE));

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("LiteLink").size(19.0).strong().color(pal.text_primary));
                if connected_count > 0 {
                    ui.label(RichText::new(format!("{connected_count} synced live")).size(11.5).color(pal.success));
                } else {
                    ui.label(RichText::new(format!("{} • Android", current_os_name())).size(11.5).color(pal.text_muted));
                }
            });
        });
    }

    fn nav_item(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        target: NavTab,
        label: &str,
        badge: Option<usize>,
        badge_color: Color32,
    ) {
        let selected = self.tab == target;
        let fill = if selected { pal.primary_container } else { Color32::TRANSPARENT };
        let icon_fg = if selected { Color32::WHITE } else { pal.text_muted };
        let text_fg = if selected { Color32::WHITE } else { pal.text_primary };

        let resp = Frame::none()
            .fill(fill)
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::symmetric(12.0, 10.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    draw_nav_icon(ui, target, icon_fg);
                    ui.add_space(6.0);
                    ui.label(RichText::new(label).size(13.5).strong().color(text_fg));
                    if let Some(count) = badge {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let bfg = if selected { Color32::WHITE } else { pal.text_primary };
                            let bbg = if selected { Color32::from_black_alpha(60) } else { badge_color };
                            pill_badge(ui, &count.to_string(), bbg, bfg);
                        });
                    }
                });
            })
            .response
            .interact(Sense::click());

        if resp.clicked() {
            self.tab = target;
        }
        ui.add_space(4.0);
    }

    fn draw_pending_pairing_banner(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let pending: Vec<_> = self.state.with_lock(|d| {
            d.pending_pairings
                .values()
                .filter(|p| matches!(p.status, PairApprovalState::Pending))
                .cloned()
                .collect()
        });

        for req in pending {
            squircle_card(pal.bg_card, pal.accent, 18.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("Pairing request from {}", req.device_name))
                                .size(15.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("Match code on your phone: {}", req.verification_code))
                                .size(13.5)
                                .strong()
                                .color(pal.accent),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Reject").color(pal.error))
                                    .fill(pal.bg_card_high)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .rounding(Rounding::same(10.0)),
                            )
                            .clicked()
                        {
                            self.state.reject_pairing(&req.request_id);
                        }
                        if primary_btn(ui, pal, "Approve & Pair").clicked() {
                            self.state.approve_pairing(&req.request_id);
                        }
                    });
                });
            });
            ui.add_space(14.0);
        }
    }

    fn draw_home(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let (clients, paired_count, recent_activity, cfg, outbox_count) = self.state.with_lock(|d| {
            let clients: Vec<_> = d.clients.values().cloned().collect();
            let log: Vec<_> = d.activity_log.iter().take(6).cloned().collect();
            let outbox = d.offered_files.len();
            (clients, d.config.paired_devices.len(), log, d.config.clone(), outbox)
        });
        let lan_ip = self.state.lan_ip();
        let ip_invalid = is_invalid_lan_ip(&lan_ip);
        let wide = ui.available_width() >= 760.0;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Desktop Hub").size(30.0).strong().color(pal.text_primary));
                ui.label(
                    RichText::new(if clients.is_empty() {
                        "Connect your phone over local Wi-Fi to start syncing."
                    } else {
                        "Your phone and PC are linked over local Wi-Fi."
                    })
                    .size(13.5)
                    .color(pal.text_muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if secondary_btn(ui, pal, "Refresh").clicked() {
                    self.refresh_home_status();
                }
                if let Some(until) = self.home_refresh_until {
                    if Instant::now() < until {
                        pill_badge(ui, "Refreshed", pal.success_container, pal.success);
                    }
                }
                if ip_invalid {
                    pill_badge(ui, &format!("{lan_ip} (Check Wi-Fi)"), pal.warning_bg, pal.warning_fg);
                } else {
                    pill_badge(ui, &lan_ip, pal.bg_card_high, pal.text_primary);
                }
            });
        });
        ui.add_space(18.0);

        if let Some(dev) = clients.first() {
            self.draw_connected_hero(ui, pal, dev);
        } else {
            squircle_card(pal.bg_card, pal.border, 24.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if wide {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width(450.0);
                            self.draw_home_pair_copy(ui, pal, paired_count, ip_invalid, &lan_ip);
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.draw_qr(ui, pal, 210.0);
                        });
                    });
                } else {
                    self.draw_home_pair_copy(ui, pal, paired_count, ip_invalid, &lan_ip);
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        self.draw_qr(ui, pal, 200.0);
                    });
                }
            });
        }

        ui.add_space(16.0);

        // Responsive quick sync status cards (stack cleanly on narrow windows)
        if ui.available_width() >= 720.0 {
            ui.columns(3, |cols| {
                let [c0, c1, c2] = cols else { return };
                self.draw_quick_cards(c0, c1, c2, pal, &cfg, outbox_count);
            });
        } else {
            squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                self.draw_clipboard_card_inner(ui, pal, cfg.auto_sync_clipboard);
            });
            ui.add_space(10.0);
            squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                self.draw_outbox_card_inner(ui, pal, cfg.watch_outbox_folder, &cfg.outbox_dir, outbox_count);
            });
            ui.add_space(10.0);
            squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                self.draw_drop_card_inner(ui, pal);
            });
        }

        ui.add_space(16.0);
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Recent Activity").size(15.0).strong().color(pal.text_primary));
            ui.add_space(8.0);
            for line in recent_activity {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 2.8, pal.primary);
                    ui.add(
                        egui::Label::new(RichText::new(&line).size(13.0).color(pal.text_muted))
                            .wrap(),
                    );
                });
            }
        });
    }

    fn draw_home_pair_copy(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        paired_count: usize,
        ip_invalid: bool,
        lan_ip: &str,
    ) {
        pill_badge(
            ui,
            if paired_count == 0 { "First-time setup" } else { "Waiting on Wi-Fi" },
            pal.nav_active_bg,
            pal.primary,
        );
        ui.add_space(10.0);
        ui.label(
            RichText::new(if paired_count == 0 {
                "Pair your phone in 2 seconds"
            } else {
                "Reconnecting to your paired phone"
            })
            .size(21.0)
            .strong()
            .color(pal.text_primary),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new("Open the LiteLink app on your phone, tap Scan PC QR Code, and point your camera here. No manual IP hunting or router glitches.")
                .size(13.5)
                .color(pal.text_muted),
        );
        if ip_invalid {
            ui.add_space(8.0);
            self.draw_invalid_ip_warning(ui, pal, lan_ip);
        }
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            if primary_btn(ui, pal, "Open Devices & QR").clicked() {
                self.tab = NavTab::Devices;
            }
            if secondary_btn(ui, pal, "Refresh QR").clicked() {
                self.trigger_qr_refresh();
            }
            self.draw_qr_feedback(ui, pal);
        });
    }

    fn draw_quick_cards(
        &mut self,
        c0: &mut egui::Ui,
        c1: &mut egui::Ui,
        c2: &mut egui::Ui,
        pal: Palette,
        cfg: &litelink_core::config::AppConfig,
        outbox_count: usize,
    ) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(c0, |ui| {
            self.draw_clipboard_card_inner(ui, pal, cfg.auto_sync_clipboard);
        });
        squircle_card(pal.bg_card, pal.border, 16.0).show(c1, |ui| {
            self.draw_outbox_card_inner(ui, pal, cfg.watch_outbox_folder, &cfg.outbox_dir, outbox_count);
        });
        squircle_card(pal.bg_card, pal.border, 16.0).show(c2, |ui| {
            self.draw_drop_card_inner(ui, pal);
        });
    }

    fn draw_clipboard_card_inner(&mut self, ui: &mut egui::Ui, pal: Palette, auto_sync: bool) {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new("Clipboard Sync").size(14.0).strong().color(pal.text_primary));
        ui.add_space(4.0);
        pill_badge(
            ui,
            if auto_sync { "Live" } else { "Paused" },
            if auto_sync { pal.success_container } else { pal.bg_card_high },
            if auto_sync { pal.success } else { pal.text_muted },
        );
        ui.add_space(10.0);
        if secondary_btn(ui, pal, if auto_sync { "Pause" } else { "Resume" }).clicked() {
            self.state.set_auto_sync_clipboard(!auto_sync);
        }
    }

    fn draw_outbox_card_inner(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        watch_outbox: bool,
        outbox_dir: &str,
        outbox_count: usize,
    ) {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new("Auto-Sync Outbox").size(14.0).strong().color(pal.text_primary));
        ui.add_space(4.0);
        pill_badge(
            ui,
            &format!("{outbox_count} queued"),
            if watch_outbox { pal.success_container } else { pal.bg_card_high },
            if watch_outbox { pal.success } else { pal.text_muted },
        );
        ui.add_space(10.0);
        if secondary_btn(ui, pal, "Open Outbox").clicked() {
            let _ = open::that(outbox_dir);
        }
    }

    fn draw_drop_card_inner(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new("Drop Zone").size(14.0).strong().color(pal.text_primary));
        ui.add_space(4.0);
        ui.label(RichText::new("Drag any file onto this window").size(12.0).color(pal.text_muted));
        ui.add_space(10.0);
        if secondary_btn(ui, pal, "Send File").clicked() {
            if let Some(paths) = rfd::FileDialog::new().pick_files() {
                for p in paths {
                    let _ = self.state.offer_file(p, true);
                }
                self.tab = NavTab::Files;
            }
        }
    }

    fn draw_connected_hero(&mut self, ui: &mut egui::Ui, pal: Palette, dev: &ConnectedDevice) {
        squircle_card(pal.bg_card, pal.border, 24.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (phone_rect, _) = ui.allocate_exact_size(Vec2::new(46.0, 78.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(phone_rect, Rounding::same(10.0), pal.bg_card_high);
                p.rect_stroke(phone_rect, Rounding::same(10.0), Stroke::new(2.0_f32, pal.primary_container));
                p.line_segment(
                    [
                        pos2(phone_rect.center().x - 8.0, phone_rect.bottom() - 8.0),
                        pos2(phone_rect.center().x + 8.0, phone_rect.bottom() - 8.0),
                    ],
                    Stroke::new(2.0_f32, pal.text_muted),
                );

                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&dev.name).size(22.0).strong().color(pal.text_primary));
                        pill_badge(ui, "Online", pal.success_container, pal.success);
                    });
                    let sub = if dev.model.is_empty() {
                        format!("{} • {}", dev.platform, dev.addr)
                    } else {
                        format!("{} • {}", dev.model, dev.addr)
                    };
                    ui.label(RichText::new(sub).size(12.5).color(pal.text_muted));

                    ui.add_space(8.0);
                    let t = &dev.telemetry;
                    if let Some(pct) = t.battery_percent {
                        let bar_color = if t.charging_speed == "fast" {
                            pal.accent
                        } else if t.is_charging {
                            pal.success
                        } else if pct <= 20 {
                            pal.error
                        } else {
                            pal.primary_container
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                egui::ProgressBar::new(pct as f32 / 100.0)
                                    .desired_width(130.0)
                                    .desired_height(9.0)
                                    .fill(bar_color),
                            );
                            ui.label(RichText::new(format!("{pct}% Battery")).size(13.0).strong().color(pal.text_primary));

                            if t.is_charging {
                                let is_fast = t.charging_speed == "fast";
                                let plug = match t.plugged_type.as_deref() {
                                    Some("ac") => "AC",
                                    Some("usb") => "USB",
                                    Some("wireless") => "Wireless",
                                    _ => "",
                                };
                                let watts = t
                                    .charging_watts
                                    .filter(|&w| w >= 1.0)
                                    .map(|w| format!(" • {w:.1}W"))
                                    .unwrap_or_default();
                                let label = if is_fast {
                                    format!("Fast Charging{watts}")
                                } else if !plug.is_empty() {
                                    format!("Charging ({plug}){watts}")
                                } else {
                                    format!("Charging{watts}")
                                };
                                let (bg, fg) = if is_fast {
                                    (pal.warning_bg, pal.warning_fg)
                                } else {
                                    (pal.success_container, pal.success)
                                };
                                pill_badge(ui, &label, bg, fg);
                            } else {
                                pill_badge(ui, "On Battery", pal.bg_card_high, pal.text_muted);
                            }

                            if let Some(temp) = t.temp_c {
                                if temp > 0.0 {
                                    ui.label(RichText::new(format!("{temp:.0}°C")).size(12.0).color(pal.text_muted));
                                }
                            }
                        });
                    } else {
                        ui.label(RichText::new("Waiting for phone battery telemetry…").size(12.0).color(pal.text_muted));
                    }
                });
            });
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if primary_btn(ui, pal, "Ring Phone").clicked() {
                    self.state.broadcast(ServerMessage::RingPhone);
                    self.state.push_activity(format!("Ringing {}", dev.name));
                }
                if secondary_btn(ui, pal, "Sync Clipboard").clicked() {
                    self.state.broadcast(ServerMessage::RequestClipboardPush);
                }
                if secondary_btn(ui, pal, "Send File").clicked() {
                    if let Some(paths) = rfd::FileDialog::new().pick_files() {
                        for p in paths {
                            let _ = self.state.offer_file(p, true);
                        }
                        self.tab = NavTab::Files;
                    }
                }
            });
        });

        ui.add_space(16.0);

        // Standalone Media Remote Card with crisp custom vector icon buttons
        squircle_card(pal.bg_card, pal.border, 20.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Phone Media Remote").size(16.0).strong().color(pal.text_primary));
                pill_badge(ui, &dev.name, pal.nav_active_bg, pal.primary);
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(art_rect, Rounding::same(12.0), pal.nav_active_bg);
                p.circle_filled(art_rect.center() + Vec2::new(-4.0, 6.0), 5.0, pal.primary);
                p.line_segment(
                    [art_rect.center() + Vec2::new(1.0, 6.0), art_rect.center() + Vec2::new(1.0, -9.0)],
                    Stroke::new(2.2_f32, pal.primary),
                );
                p.line_segment(
                    [art_rect.center() + Vec2::new(1.0, -9.0), art_rect.center() + Vec2::new(9.0, -5.0)],
                    Stroke::new(2.2_f32, pal.primary),
                );

                ui.add_space(8.0);
                ui.vertical(|ui| {
                    let title = if dev.media.title.is_empty() {
                        "Phone Media Ready"
                    } else {
                        &dev.media.title
                    };
                    let artist = if dev.media.artist.is_empty() {
                        "Controls Spotify, YouTube & active players on your phone"
                    } else {
                        &dev.media.artist
                    };
                    ui.label(RichText::new(title).size(15.0).strong().color(pal.text_primary));
                    ui.label(RichText::new(artist).size(12.0).color(pal.text_muted));
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if media_icon_btn(ui, pal, MediaIcon::VolUp, false, "Volume Up").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "vol_up".to_string() });
                    }
                    if media_icon_btn(ui, pal, MediaIcon::Mute, false, "Mute / Unmute").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "mute".to_string() });
                    }
                    if media_icon_btn(ui, pal, MediaIcon::VolDown, false, "Volume Down").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "vol_down".to_string() });
                    }
                    ui.add_space(6.0);
                    if media_icon_btn(ui, pal, MediaIcon::Next, false, "Next Track").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "next".to_string() });
                    }
                    let pp_icon = if dev.media.playing { MediaIcon::Pause } else { MediaIcon::Play };
                    let pp_tip = if dev.media.playing { "Pause" } else { "Play" };
                    if media_icon_btn(ui, pal, pp_icon, true, pp_tip).clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "play_pause".to_string() });
                    }
                    if media_icon_btn(ui, pal, MediaIcon::Prev, false, "Previous Track").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "prev".to_string() });
                    }
                });
            });
        });
    }

    fn draw_devices(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let (paired, online_ids, discovered, bt_devices) = self.state.with_lock(|d| {
            let online: Vec<_> = d.clients.values().map(|c| c.device_id.clone()).collect();
            let disc: Vec<_> = d.discovered.values().cloned().collect();
            (
                d.config.paired_devices.clone(),
                online,
                disc,
                d.bluetooth_devices.clone(),
            )
        });
        let lan_ip = self.state.lan_ip();
        let ip_invalid = is_invalid_lan_ip(&lan_ip);
        let port = self.state.config().port;
        let wide_hero = ui.available_width() >= 760.0;
        let wide_cols = ui.available_width() >= 700.0; // central area ~= window - 224px - 48px (~960px total)

        ui.label(RichText::new("Devices & QR Pair").size(28.0).strong().color(pal.text_primary));
        ui.label(
            RichText::new("Scan the QR code from the LiteLink Android app for instant pairing, or use Wi-Fi / Bluetooth.")
                .size(13.5)
                .color(pal.text_muted),
        );
        ui.add_space(16.0);

        // Hero QR Pairing Card
        squircle_card(pal.bg_card, pal.border, 24.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if wide_hero {
                ui.horizontal(|ui| {
                    self.draw_qr(ui, pal, 240.0);
                    ui.add_space(20.0);
                    ui.vertical(|ui| {
                        self.draw_devices_qr_details(ui, pal, &lan_ip, ip_invalid, port);
                    });
                });
            } else {
                ui.vertical(|ui| {
                    self.draw_qr(ui, pal, 210.0);
                    ui.add_space(14.0);
                    self.draw_devices_qr_details(ui, pal, &lan_ip, ip_invalid, port);
                });
            }
        });

        ui.add_space(16.0);

        // Responsive two-column layout (stacks cleanly below ~960px window width)
        if wide_cols {
            ui.columns(2, |cols| {
                self.draw_bluetooth_column(&mut cols[0], pal, &bt_devices);
                self.draw_paired_and_wifi_column(&mut cols[1], pal, paired, &online_ids, discovered, port);
            });
        } else {
            self.draw_bluetooth_column(ui, pal, &bt_devices);
            ui.add_space(14.0);
            self.draw_paired_and_wifi_column(ui, pal, paired, &online_ids, discovered, port);
        }
    }

    fn draw_devices_qr_details(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        lan_ip: &str,
        ip_invalid: bool,
        port: u16,
    ) {
        pill_badge(ui, "Recommended • Instant", pal.nav_active_bg, pal.primary);
        ui.add_space(8.0);
        ui.label(RichText::new("Scan to Pair Instantly").size(20.0).strong().color(pal.text_primary));
        ui.add_space(4.0);
        ui.label(
            RichText::new("Open LiteLink on your Android phone, go to Connect, and tap Scan PC QR Code.")
                .size(13.0)
                .color(pal.text_muted),
        );
        if ip_invalid {
            ui.add_space(8.0);
            self.draw_invalid_ip_warning(ui, pal, lan_ip);
        }
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("PC Address:").size(12.5).color(pal.text_muted));
            ui.label(RichText::new(format!("{lan_ip}:{port}")).monospace().strong().color(pal.text_primary));
            ui.add_space(12.0);
            ui.label(RichText::new("Pair PIN:").size(12.5).color(pal.text_muted));
            ui.label(RichText::new(self.state.generate_or_get_pin()).monospace().strong().color(pal.accent));
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Enter phone code:").size(12.5).color(pal.text_muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.pair_code_draft)
                    .hint_text("6-digit code")
                    .desired_width(120.0),
            );
            if primary_btn(ui, pal, "Pair").clicked() {
                let code = self.pair_code_draft.trim().replace(' ', "");
                if !code.is_empty() {
                    let matched_id = self.state.with_lock(|d| {
                        d.pending_pairings
                            .values()
                            .find(|p| matches!(p.status, PairApprovalState::Pending) && p.verification_code == code)
                            .map(|p| p.request_id.clone())
                    });
                    if let Some(req_id) = matched_id {
                        self.state.approve_pairing(&req_id);
                        self.pair_code_draft.clear();
                    } else {
                        self.state.push_activity(format!("No pending pairing request matched code {code}"));
                    }
                }
            }
        });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if primary_btn(ui, pal, "Scan Wi-Fi").clicked() {
                let st = self.state.clone();
                self.rt_handle.spawn(async move {
                    scan_wifi_subnet(st).await;
                });
            }
            if secondary_btn(ui, pal, "Scan Bluetooth").clicked() {
                let st = self.state.clone();
                std::thread::spawn(move || scan_bluetooth_now(&st, true));
                self.state.push_activity("Scanning nearby Bluetooth devices…");
            }
            if secondary_btn(ui, pal, "Refresh QR").clicked() {
                self.trigger_qr_refresh();
            }
            self.draw_qr_feedback(ui, pal);
        });
        ui.add_space(8.0);
        let tip = if cfg!(target_os = "linux") {
            format!("Tip: Allow TCP {port} and UDP {} through your firewall (ufw/firewalld) on your local network.", litelink_core::DISCOVERY_PORT)
        } else {
            "Tip: Make sure your Wi-Fi profile is set to Private in Windows Settings.".to_string()
        };
        ui.label(RichText::new(tip).size(11.5).color(pal.text_muted));
    }

    fn draw_bluetooth_column(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        bt_devices: &[crate::state::BluetoothDeviceInfo],
    ) {
        ui.label(RichText::new("Bluetooth Devices").size(16.0).strong().color(pal.text_primary));
        ui.add_space(8.0);
        if bt_devices.is_empty() {
            squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("No Bluetooth devices found. Click Scan Bluetooth.").color(pal.text_muted));
            });
        } else {
            for bt in bt_devices {
                squircle_card(
                    pal.bg_card,
                    if bt.is_phone { pal.primary_container } else { pal.border },
                    16.0,
                )
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&bt.name).size(14.0).strong().color(pal.text_primary));
                                if bt.is_phone {
                                    pill_badge(ui, "Phone", pal.nav_active_bg, pal.primary);
                                }
                            });
                            ui.label(RichText::new(&bt.address).size(11.5).monospace().color(pal.text_muted));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (lbl, bg, fg) = if bt.connected {
                                ("Connected", pal.success_container, pal.success)
                            } else if bt.paired {
                                ("Paired", pal.warning_bg, pal.warning_fg)
                            } else {
                                ("Nearby", pal.bg_card_high, pal.text_muted)
                            };
                            pill_badge(ui, lbl, bg, fg);
                        });
                    });
                });
                ui.add_space(8.0);
            }
        }
    }

    fn draw_paired_and_wifi_column(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        paired: Vec<litelink_core::config::PairedDevice>,
        online_ids: &[String],
        discovered: Vec<DiscoveredDevice>,
        port: u16,
    ) {
        ui.label(RichText::new("Paired Ecosystem Devices").size(16.0).strong().color(pal.text_primary));
        ui.add_space(8.0);
        if paired.is_empty() {
            squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("No paired devices yet. Scan the QR code above with your phone.").color(pal.text_muted));
            });
        } else {
            let mut to_unpair = None;
            for dev in paired {
                let is_online = online_ids.iter().any(|id| id == &dev.device_id);
                squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&dev.name).size(14.5).strong().color(pal.text_primary));
                                pill_badge(
                                    ui,
                                    if is_online { "Online" } else { "Offline" },
                                    if is_online { pal.success_container } else { pal.bg_card_high },
                                    if is_online { pal.success } else { pal.text_muted },
                                );
                            });
                            let sub = if dev.model.is_empty() {
                                dev.platform.clone()
                            } else {
                                format!("{} • {}", dev.model, dev.platform)
                            };
                            ui.label(RichText::new(sub).size(12.0).color(pal.text_muted));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Unpair").size(12.0).color(pal.error))
                                        .fill(pal.bg_card_high)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .rounding(Rounding::same(8.0)),
                                )
                                .clicked()
                            {
                                to_unpair = Some(dev.device_id.clone());
                            }
                        });
                    });
                });
                ui.add_space(8.0);
            }
            if let Some(id) = to_unpair {
                self.state.remove_paired_device(&id);
            }
        }

        ui.add_space(12.0);
        ui.label(RichText::new("Nearby on Wi-Fi").size(15.0).strong().color(pal.text_primary));
        ui.add_space(6.0);
        if discovered.is_empty() {
            ui.label(RichText::new("No UDP beacons heard yet.").size(12.5).color(pal.text_muted));
        } else {
            for dev in discovered {
                squircle_card(pal.bg_card, pal.border, 12.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new(&dev.name).strong().color(pal.text_primary));
                    ui.label(
                        RichText::new(format!("{} • {}:{}", dev.platform, dev.ip, dev.port))
                            .size(12.0)
                            .monospace()
                            .color(pal.text_muted),
                    );
                });
                ui.add_space(6.0);
            }
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.manual_ip_draft)
                    .hint_text("Manual IP (e.g. 192.168.31.120)")
                    .desired_width(260.0),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (secondary_btn(ui, pal, "Add").clicked() || enter)
                && !self.manual_ip_draft.trim().is_empty()
            {
                let ip = self.manual_ip_draft.clone();
                self.probe_and_add_manual_ip(&ip, port);
            }
        });
    }

    fn draw_notifications(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let notifs = self.state.with_lock(|d| d.notifications.iter().cloned().collect::<Vec<_>>());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Notifications").size(28.0).strong().color(pal.text_primary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !notifs.is_empty() && secondary_btn(ui, pal, "Dismiss All").clicked() {
                    self.state.dismiss_all_notifications();
                }
            });
        });
        ui.label(
            RichText::new("Mirrored live from your phone. Dismissing here also clears it on Android.")
                .size(13.5)
                .color(pal.text_muted),
        );
        ui.add_space(16.0);

        if notifs.is_empty() {
            squircle_card(pal.bg_card, pal.border, 20.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(18.0);
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                    let p = ui.painter();
                    p.circle_filled(icon_rect.center(), 24.0, pal.nav_active_bg);
                    let c = icon_rect.center();
                    let s = Stroke::new(2.0_f32, pal.primary);
                    p.circle_stroke(pos2(c.x, c.y - 2.0), 8.0, s);
                    p.line_segment([pos2(c.x - 10.0, c.y + 7.0), pos2(c.x + 10.0, c.y + 7.0)], s);
                    p.circle_filled(pos2(c.x, c.y + 11.0), 2.2, pal.primary);

                    ui.add_space(12.0);
                    ui.label(RichText::new("All caught up").size(18.0).strong().color(pal.text_primary));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("No active phone notifications right now. You can manage muted apps in Settings.")
                            .size(13.0)
                            .color(pal.text_muted),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if primary_btn(ui, pal, "Send Test Alert").clicked() {
                            let test = litelink_core::protocol::PhoneNotification {
                                id: format!("test-{}", unix_now()),
                                app: "LiteLink".to_string(),
                                package_name: "dev.litelink.desktop".to_string(),
                                title: "Test Notification".to_string(),
                                body: "Your LiteLink Notification panel and native alerts are working!".to_string(),
                                timestamp_unix: unix_now(),
                            };
                            crate::notifier::handle_phone_notification(&self.state, "local-test", test);
                        }
                        if secondary_btn(ui, pal, "Manage Muted Apps").clicked() {
                            self.tab = NavTab::Settings;
                        }
                    });
                    ui.add_space(14.0);
                });
            });
            return;
        }

        for n in notifs {
            squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            pill_badge(ui, &n.app, pal.nav_active_bg, pal.primary);
                            ui.label(RichText::new(relative_age(n.timestamp_unix)).size(11.5).color(pal.text_muted));
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(&n.title).size(14.5).strong().color(pal.text_primary));
                        ui.label(RichText::new(&n.body).size(13.0).color(pal.text_muted));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if secondary_btn(ui, pal, "Dismiss").clicked() {
                            self.state.dismiss_notification(&n.id, true);
                        }
                        if secondary_btn(ui, pal, "Mute").clicked() {
                            self.state.toggle_muted_app(&n.app);
                            self.state.dismiss_notification(&n.id, false);
                        }
                    });
                });
            });
            ui.add_space(10.0);
        }
    }

    fn draw_files(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let cfg = self.state.config();
        ui.label(RichText::new("Files & Sync").size(28.0).strong().color(pal.text_primary));
        ui.label(
            RichText::new("Fast 64 KB disk-to-network streaming — flat RAM even for multi-GB videos.")
                .size(13.5)
                .color(pal.text_muted),
        );
        ui.add_space(16.0);

        // Redesigned Drop-Zone Upload Card
        Frame::none()
            .fill(pal.bg_card)
            .rounding(Rounding::same(20.0))
            .stroke(Stroke::new(1.5_f32, pal.primary_container))
            .inner_margin(Margin::same(22.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let (drop_rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(drop_rect, Rounding::same(14.0), pal.nav_active_bg);
                    let c = drop_rect.center();
                    let s = Stroke::new(2.2_f32, pal.primary);
                    p.line_segment([pos2(c.x, c.y + 9.0), pos2(c.x, c.y - 8.0)], s);
                    p.line_segment([pos2(c.x - 6.0, c.y - 2.0), pos2(c.x, c.y - 8.0)], s);
                    p.line_segment([pos2(c.x + 6.0, c.y - 2.0), pos2(c.x, c.y - 8.0)], s);
                    p.line_segment([pos2(c.x - 10.0, c.y + 12.0), pos2(c.x + 10.0, c.y + 12.0)], s);

                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Drop files here to send").size(16.0).strong().color(pal.text_primary));
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("Or place them inside {}", cfg.outbox_dir))
                                    .size(12.0)
                                    .color(pal.text_muted),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&cfg.outbox_dir);
                    });
                });
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if primary_btn(ui, pal, "Send File to Phone").clicked() {
                        if let Some(paths) = rfd::FileDialog::new().pick_files() {
                            for p in paths {
                                let _ = self.state.offer_file(p, true);
                            }
                        }
                    }
                    if secondary_btn(ui, pal, "Open Outbox").clicked() {
                        let _ = open::that(&cfg.outbox_dir);
                    }
                    if secondary_btn(ui, pal, "Open Downloads").clicked() {
                        let _ = open::that(&cfg.download_dir);
                    }
                });
            });

        let active_transfers: Vec<_> = self.state.with_lock(|d| d.active_transfers.values().cloned().collect());
        if !active_transfers.is_empty() {
            ui.add_space(16.0);
            ui.label(RichText::new("Active Transfers").size(16.0).strong().color(pal.text_primary));
            ui.add_space(8.0);
            for t in active_transfers {
                squircle_card(pal.bg_card, pal.primary_container, 16.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        pill_badge(
                            ui,
                            if t.direction == "sending" { "Uploading" } else { "Downloading" },
                            pal.nav_active_bg,
                            pal.primary,
                        );
                        ui.add(
                            egui::Label::new(RichText::new(&t.file_name).strong().color(pal.text_primary))
                                .truncate(),
                        )
                        .on_hover_text(&t.file_name);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let detail = match t.total_bytes {
                                Some(total) if total > 0 => format!(
                                    "{} / {}",
                                    format_bytes(t.transferred_bytes),
                                    format_bytes(total)
                                ),
                                _ => format_bytes(t.transferred_bytes),
                            };
                            ui.label(RichText::new(detail).size(12.0).monospace().color(pal.text_muted));
                        });
                    });
                    ui.add_space(8.0);
                    match t.total_bytes {
                        Some(total) if total > 0 => {
                            let p = (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0);
                            ui.add(
                                egui::ProgressBar::new(p)
                                    .desired_height(10.0)
                                    .show_percentage()
                                    .fill(pal.primary_container),
                            );
                        }
                        _ => {
                            let w = ui.available_width();
                            draw_indeterminate_bar(ui, pal, Vec2::new(w, 10.0));
                        }
                    }
                });
                ui.add_space(8.0);
            }
        }

        ui.add_space(18.0);
        ui.label(RichText::new("Outgoing Queue").size(16.0).strong().color(pal.text_primary));
        ui.add_space(8.0);
        let offered_with_paths = self.state.with_lock(|d| {
            d.offered_files
                .iter()
                .map(|r| (r.info.clone(), r.path.clone()))
                .collect::<Vec<_>>()
        });
        if offered_with_paths.is_empty() {
            squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("No outgoing files right now.").color(pal.text_muted));
            });
        } else {
            let mut remove_id = None;
            for (f, path) in offered_with_paths {
                squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        file_type_badge(ui, pal, &f.name);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let short = truncate_middle(&f.name, 42);
                                ui.label(RichText::new(short).strong().color(pal.text_primary))
                                    .on_hover_text(&f.name);
                                if f.auto_send {
                                    pill_badge(ui, "Auto", pal.nav_active_bg, pal.primary);
                                }
                            });
                            ui.label(
                                RichText::new(format!("{} • {}", format_bytes(f.size), relative_age(f.added_unix)))
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_btn(ui, pal, "Remove").clicked() {
                                remove_id = Some(f.id.clone());
                            }
                            if secondary_btn(ui, pal, "Open Folder").clicked() {
                                if let Some(parent) = path.parent() {
                                    let _ = open::that(parent);
                                }
                            }
                            if secondary_btn(ui, pal, "Open").clicked() {
                                let _ = open::that(&path);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
            if let Some(id) = remove_id {
                self.state.remove_offered_file(&id);
            }
        }

        ui.add_space(18.0);
        ui.label(RichText::new("Received from Phone").size(16.0).strong().color(pal.text_primary));
        ui.add_space(8.0);
        let received = self.state.with_lock(|d| d.received_files.iter().cloned().collect::<Vec<_>>());
        if received.is_empty() {
            squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("No received files yet.").color(pal.text_muted));
            });
        } else {
            for f in received {
                squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        file_type_badge(ui, pal, &f.name);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            let short = truncate_middle(&f.name, 42);
                            ui.label(RichText::new(short).strong().color(pal.text_primary))
                                .on_hover_text(&f.name);
                            let from = if f.from_device.is_empty() {
                                String::new()
                            } else {
                                format!(" • from {}", f.from_device)
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{} • {}{}",
                                    format_bytes(f.size),
                                    relative_age(f.received_unix),
                                    from
                                ))
                                .size(11.5)
                                .color(pal.text_muted),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_btn(ui, pal, "Open Folder").clicked() {
                                if let Some(parent) = Path::new(&f.saved_path).parent() {
                                    let _ = open::that(parent);
                                }
                            }
                            if secondary_btn(ui, pal, "Open").clicked() {
                                let _ = open::that(&f.saved_path);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        }
    }

    fn draw_clipboard(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let auto_sync = self.state.config().auto_sync_clipboard;
        let confirm_active = self
            .clipboard_clear_confirm_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        if !confirm_active {
            self.clipboard_clear_confirm_until = None;
        }

        ui.label(RichText::new("Clipboard").size(28.0).strong().color(pal.text_primary));
        ui.label(RichText::new("Synced automatically between your phone and PC.").size(13.5).color(pal.text_muted));
        ui.add_space(14.0);

        ui.horizontal_wrapped(|ui| {
            let mut toggle = auto_sync;
            if ui.checkbox(&mut toggle, "Auto-sync clipboard").changed() {
                self.state.set_auto_sync_clipboard(toggle);
            }
            ui.add_space(12.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.clipboard_filter)
                    .hint_text("Search history…")
                    .desired_width(220.0),
            );
            if confirm_active {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Confirm Clear?").color(pal.error).strong().size(12.5))
                            .fill(pal.error_container)
                            .stroke(Stroke::new(1.0_f32, pal.error))
                            .rounding(Rounding::same(12.0))
                            .min_size(Vec2::new(0.0, 32.0)),
                    )
                    .clicked()
                {
                    self.state.with_lock(|d| d.clipboard_history.clear());
                    self.state.push_activity("Cleared clipboard history");
                    self.clipboard_clear_confirm_until = None;
                }
                if secondary_btn(ui, pal, "Cancel").clicked() {
                    self.clipboard_clear_confirm_until = None;
                }
            } else if secondary_btn(ui, pal, "Clear").clicked() {
                self.clipboard_clear_confirm_until = Some(Instant::now() + Duration::from_secs(4));
            }
        });
        ui.add_space(14.0);

        let filter = self.clipboard_filter.to_ascii_lowercase();
        let history = self.state.with_lock(|d| d.clipboard_history.iter().cloned().collect::<Vec<_>>());
        if history.is_empty() {
            squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Copy text on either device to see it appear here.").color(pal.text_muted));
            });
            return;
        }
        for entry in history {
            if !filter.is_empty() && !entry.text.to_ascii_lowercase().contains(&filter) {
                continue;
            }
            squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    pill_badge(ui, &entry.source, pal.nav_active_bg, pal.primary);
                    ui.label(RichText::new(relative_age(entry.timestamp_unix)).size(11.5).color(pal.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if secondary_btn(ui, pal, "Copy").clicked() {
                            let _ = write_system_clipboard(&entry.text);
                        }
                    });
                });
                ui.add_space(4.0);
                let preview = if entry.text.chars().count() > 280 {
                    let s: String = entry.text.chars().take(280).collect();
                    format!("{s}…")
                } else {
                    entry.text.clone()
                };
                ui.label(RichText::new(preview).color(pal.text_primary));
            });
            ui.add_space(8.0);
        }
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui, pal: Palette, ctx: &egui::Context) {
        let mut cfg = self.state.config();
        ui.label(RichText::new("Settings").size(28.0).strong().color(pal.text_primary));
        ui.add_space(16.0);

        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Appearance & Theme").size(15.0).strong().color(pal.text_primary));
            ui.add_space(8.0);
            let mut picked_theme: Option<&'static str> = None;
            ui.horizontal_wrapped(|ui| {
                for &(id, label, bg_swatch, accent_swatch) in THEME_OPTIONS {
                    let selected = self.theme_id == id;
                    let card_fill = if selected { pal.nav_active_bg } else { pal.bg_card_high };
                    let stroke = Stroke::new(
                        if selected { 2.0_f32 } else { 1.0_f32 },
                        if selected { pal.primary } else { pal.border },
                    );
                    let resp = Frame::none()
                        .fill(card_fill)
                        .stroke(stroke)
                        .rounding(Rounding::same(12.0))
                        .inner_margin(Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 7.5, bg_swatch);
                                ui.painter().circle_stroke(r.center(), 7.5, Stroke::new(2.2_f32, accent_swatch));
                                ui.label(
                                    RichText::new(label)
                                        .size(12.5)
                                        .strong()
                                        .color(if selected { pal.primary } else { pal.text_primary }),
                                );
                            });
                        })
                        .response
                        .interact(Sense::click());
                    if resp.clicked() {
                        picked_theme = Some(id);
                    }
                }
            });
            if let Some(next_id) = picked_theme {
                self.set_theme_id(ctx, next_id);
            }
        });
        ui.add_space(12.0);

        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("PC Identity").size(15.0).strong().color(pal.text_primary));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Device name:");
                ui.text_edit_singleline(&mut self.device_name_draft);
                if primary_btn(ui, pal, "Save").clicked() && !self.device_name_draft.trim().is_empty() {
                    let new_name = self.device_name_draft.trim().to_string();
                    self.state.update_config(|c| c.device_name = new_name);
                    self.refresh_qr_if_needed();
                    self.state.push_activity("Updated PC device name");
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "LAN Endpoint: {}:{}  •  Discovery UDP: {}",
                    self.state.lan_ip(),
                    cfg.port,
                    litelink_core::DISCOVERY_PORT
                ))
                .size(12.0)
                .monospace()
                .color(pal.text_muted),
            );
        });
        ui.add_space(12.0);

        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Sync & Behavior").size(15.0).strong().color(pal.text_primary));
            ui.add_space(8.0);

            if ui.checkbox(&mut cfg.auto_sync_clipboard, "Automatically sync clipboard").changed() {
                self.state.set_auto_sync_clipboard(cfg.auto_sync_clipboard);
            }
            let toast_label = if cfg!(target_os = "linux") {
                "Show native Linux desktop notifications"
            } else {
                "Show native Windows Toast notifications"
            };
            if ui.checkbox(&mut cfg.show_toast_notifications, toast_label).changed() {
                let v = cfg.show_toast_notifications;
                self.state.update_config(|c| c.show_toast_notifications = v);
            }
            if ui.checkbox(&mut cfg.watch_outbox_folder, "Auto-send files added to Outbox folder").changed() {
                let v = cfg.watch_outbox_folder;
                self.state.update_config(|c| c.watch_outbox_folder = v);
            }
            if ui.checkbox(&mut cfg.close_to_tray, "Keep running in system tray when closed (off = quit immediately)").changed() {
                let v = cfg.close_to_tray;
                self.state.update_config(|c| c.close_to_tray = v);
            }
            ui.add_space(4.0);
            if secondary_btn(ui, pal, "Quit LiteLink Completely").clicked() {
                self.is_quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            let autostart_label = if cfg!(target_os = "linux") {
                "Start LiteLink automatically at login"
            } else {
                "Start LiteLink automatically with Windows"
            };
            if ui.checkbox(&mut cfg.start_with_windows, autostart_label).changed() {
                let v = cfg.start_with_windows;
                if set_start_with_windows(v) {
                    self.state.update_config(|c| c.start_with_windows = v);
                } else {
                    self.state.push_activity(format!(
                        "Could not update {} startup setting",
                        current_os_name()
                    ));
                }
            }
        });
        ui.add_space(12.0);

        // Muted Apps Management Card (U4)
        let mut muted_map: BTreeMap<String, String> = BTreeMap::new();
        for dev in &cfg.paired_devices {
            for app in &dev.muted_apps {
                muted_map
                    .entry(app.to_ascii_lowercase())
                    .or_insert_with(|| app.clone());
            }
        }
        let muted_apps: Vec<String> = muted_map.into_values().collect();
        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Muted Apps").size(15.0).strong().color(pal.text_primary));
                if !muted_apps.is_empty() {
                    pill_badge(ui, &muted_apps.len().to_string(), pal.bg_card_high, pal.text_muted);
                }
            });
            ui.add_space(6.0);
            if muted_apps.is_empty() {
                ui.label(
                    RichText::new("No muted apps. Click Mute on any notification to silence its app.")
                        .size(12.5)
                        .color(pal.text_muted),
                );
            } else {
                let mut to_unmute: Option<String> = None;
                for app in muted_apps {
                    ui.horizontal(|ui| {
                        pill_badge(ui, &app, pal.nav_active_bg, pal.primary);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_btn(ui, pal, "Unmute").clicked() {
                                to_unmute = Some(app.clone());
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
                if let Some(app_name) = to_unmute {
                    self.state.update_config(|c| {
                        for dev in &mut c.paired_devices {
                            dev.muted_apps.retain(|a| !a.eq_ignore_ascii_case(&app_name));
                        }
                    });
                    self.state.push_activity(format!("Unmuted notifications from {app_name}"));
                }
            }
        });
        ui.add_space(12.0);

        // In-App GitHub Updater Card (strict SHA-256 verified)
        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Software Updates").size(15.0).strong().color(pal.text_primary));
                pill_badge(ui, &format!("v{}", env!("CARGO_PKG_VERSION")), pal.nav_active_bg, pal.primary);
            });
            ui.add_space(6.0);
            match self.updater.state() {
                UpdateState::Idle => {
                    ui.label(
                        RichText::new("Downloads installers over HTTPS and verifies SHA256SUMS.txt before launching.")
                            .size(12.5)
                            .color(pal.text_muted),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if primary_btn(ui, pal, "Check for Updates").clicked() {
                            self.updater_launch_feedback = None;
                            self.updater.check_in_background();
                        }
                        if secondary_btn(ui, pal, "Open Releases").clicked() {
                            let _ = open::that(RELEASES_PAGE_URL);
                        }
                    });
                }
                UpdateState::Checking => {
                    ui.label(RichText::new("Checking GitHub Releases…").size(13.0).color(pal.primary));
                    ui.add_space(6.0);
                    draw_indeterminate_bar(ui, pal, Vec2::new(220.0, 8.0));
                }
                UpdateState::UpToDate { version } => {
                    ui.horizontal_wrapped(|ui| {
                        pill_badge(ui, "Up to date", pal.success_container, pal.success);
                        ui.label(
                            RichText::new(format!("You're running the latest release (v{version})."))
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                    });
                    ui.add_space(8.0);
                    if secondary_btn(ui, pal, "Check Again").clicked() {
                        self.updater_launch_feedback = None;
                        self.updater.check_in_background();
                    }
                }
                UpdateState::Available { version, title, asset_name, download_url, checksums_url, notes } => {
                    pill_badge(ui, &format!("Update available • v{version}"), pal.warning_bg, pal.warning_fg);
                    ui.add_space(4.0);
                    if !title.is_empty() {
                        ui.label(RichText::new(&title).size(13.5).strong().color(pal.text_primary));
                    }
                    if !notes.is_empty() {
                        ui.label(RichText::new(notes).size(12.0).color(pal.text_muted));
                    }
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if primary_btn(ui, pal, &format!("Download {asset_name}")).clicked() {
                            self.updater_launch_feedback = None;
                            self.updater.download_and_verify(asset_name, download_url, checksums_url);
                        }
                        if secondary_btn(ui, pal, "View Notes").clicked() {
                            let _ = open::that(RELEASES_PAGE_URL);
                        }
                    });
                }
                UpdateState::Downloading { asset_name, stage } => {
                    ui.label(
                        RichText::new(format!("{stage} ({asset_name})"))
                            .size(12.5)
                            .color(pal.primary),
                    );
                    ui.add_space(6.0);
                    let w = ui.available_width().min(360.0);
                    draw_indeterminate_bar(ui, pal, Vec2::new(w, 8.0));
                }
                UpdateState::ReadyToInstall { asset_name, path, verified } => {
                    ui.horizontal_wrapped(|ui| {
                        if verified {
                            pill_badge(ui, "SHA-256 Verified", pal.success_container, pal.success);
                        } else {
                            pill_badge(ui, "Unverified", pal.warning_bg, pal.warning_fg);
                        }
                        ui.label(
                            RichText::new(format!("Ready to install: {asset_name}"))
                                .size(13.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                    });
                    ui.add_space(8.0);
                    if primary_btn(ui, pal, "Launch Setup Wizard").clicked() {
                        match launch_installer(&path) {
                            Ok(None) => {
                                self.updater_launch_feedback = Some(("Installer launched.".to_string(), false));
                            }
                            Ok(Some(note)) => {
                                self.updater_launch_feedback = Some((note, false));
                            }
                            Err(err) => {
                                self.updater_launch_feedback = Some((err, true));
                            }
                        }
                    }
                    if let Some((msg, is_err)) = &self.updater_launch_feedback {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(msg)
                                .size(12.0)
                                .color(if *is_err { pal.error } else { pal.text_muted }),
                        );
                    }
                }
                UpdateState::Error(msg) => {
                    ui.label(RichText::new(msg).size(12.5).color(pal.error));
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if secondary_btn(ui, pal, "Retry").clicked() {
                            self.updater_launch_feedback = None;
                            self.updater.check_in_background();
                        }
                        if secondary_btn(ui, pal, "Open Releases").clicked() {
                            let _ = open::that(RELEASES_PAGE_URL);
                        }
                    });
                }
            }
        });
    }

    fn draw_qr(&self, ui: &mut egui::Ui, pal: Palette, target_px: f32) {
        if self.cached_qr_size == 0 {
            ui.label("QR unavailable");
            return;
        }
        // ISO-standard 4-module white quiet zone + exact integer module size on both themes.
        let quiet = 4usize;
        let total = self.cached_qr_size + quiet * 2;
        let cell = (target_px / total as f32).floor().max(4.0);
        let side = cell * total as f32;

        let (raw_rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        let origin = pos2(raw_rect.left().round(), raw_rect.top().round());
        let rect = Rect::from_min_size(origin, Vec2::splat(side));
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(8.0), Color32::WHITE);
        if !pal.is_dark {
            painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, pal.border));
        }

        for y in 0..self.cached_qr_size {
            for x in 0..self.cached_qr_size {
                if self.cached_qr_modules[y * self.cached_qr_size + x] {
                    let min = pos2(
                        rect.left() + (x + quiet) as f32 * cell,
                        rect.top() + (y + quiet) as f32 * cell,
                    );
                    painter.rect_filled(Rect::from_min_size(min, Vec2::splat(cell)), 0.0, Color32::BLACK);
                }
            }
        }
    }

    fn draw_qr_feedback(&self, ui: &mut egui::Ui, pal: Palette) {
        if let Some(until) = self.qr_feedback_until {
            if Instant::now() < until {
                pill_badge(ui, "QR refreshed", pal.success_container, pal.success);
            }
        }
    }

    fn draw_invalid_ip_warning(&self, ui: &mut egui::Ui, pal: Palette, lan_ip: &str) {
        Frame::none()
            .fill(pal.warning_bg)
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Warning: Detected IP ({lan_ip}) is not a valid Wi-Fi/LAN address. Connect to a local network and click Refresh QR."
                    ))
                    .size(12.0)
                    .color(pal.warning_fg),
                );
            });
    }
}

async fn probe_litelink_info(ip: &str, port: u16) -> Result<serde_json::Value, String> {
    let addr = format!("{ip}:{port}");
    let mut stream = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::TcpStream::connect(&addr),
    )
    .await
    .map_err(|_| "connection timed out".to_string())?
    .map_err(|e| format!("unreachable ({e})"))?;

    let req = format!(
        "GET /api/info HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nAccept: application/json\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| format!("write failed ({e})"))?;

    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let _ = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match stream.read(&mut chunk).await {
                Ok(0) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if buf.len() > 16 * 1024 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    })
    .await;

    let raw = String::from_utf8_lossy(&buf);
    let body = raw
        .split_once("\r\n\r\n")
        .or_else(|| raw.split_once("\n\n"))
        .map(|(_, b)| b.trim())
        .ok_or_else(|| "invalid HTTP response".to_string())?;

    let val: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "endpoint did not return LiteLink JSON".to_string())?;
    let service = val.get("service").and_then(|v| v.as_str()).unwrap_or("");
    if service != "litelink" {
        return Err("host is not a LiteLink service".to_string());
    }
    Ok(val)
}

fn current_os_name() -> &'static str {
    if cfg!(target_os = "linux") {
        "Linux"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Windows"
    }
}

fn is_invalid_lan_ip(ip: &str) -> bool {
    let t = ip.trim();
    t.is_empty() || t == "127.0.0.1" || t == "0.0.0.0" || t == "::1"
}

fn truncate_middle(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars || max_chars < 6 {
        return s.to_string();
    }
    let head_len = (max_chars - 1) * 2 / 3;
    let tail_len = max_chars - 1 - head_len;
    let head: String = s.chars().take(head_len).collect();
    let tail: String = s.chars().skip(count - tail_len).collect();
    format!("{head}…{tail}")
}

fn file_type_badge(ui: &mut egui::Ui, pal: Palette, file_name: &str) {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (label, bg, fg) = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => (
            "IMG",
            if pal.is_dark { Color32::from_rgb(0x1E, 0x3A, 0x5F) } else { Color32::from_rgb(0xD9, 0xEB, 0xFF) },
            if pal.is_dark { Color32::from_rgb(0x90, 0xCA, 0xF9) } else { Color32::from_rgb(0x0D, 0x47, 0xA1) },
        ),
        "mp4" | "mkv" | "mov" | "avi" | "webm" => (
            "VID",
            if pal.is_dark { Color32::from_rgb(0x3D, 0x22, 0x54) } else { Color32::from_rgb(0xEE, 0xDF, 0xFF) },
            if pal.is_dark { Color32::from_rgb(0xCE, 0x93, 0xD8) } else { Color32::from_rgb(0x6A, 0x1B, 0x9A) },
        ),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => (
            "AUD",
            if pal.is_dark { Color32::from_rgb(0x1A, 0x47, 0x3F) } else { Color32::from_rgb(0xD2, 0xF4, 0xEC) },
            if pal.is_dark { Color32::from_rgb(0x80, 0xCB, 0xC4) } else { Color32::from_rgb(0x00, 0x69, 0x5C) },
        ),
        "pdf" => ("PDF", pal.error_container, pal.error),
        "zip" | "tar" | "gz" | "7z" | "rar" => ("ZIP", pal.warning_bg, pal.warning_fg),
        "apk" => ("APK", pal.success_container, pal.success),
        "doc" | "docx" | "txt" | "md" | "rtf" => ("DOC", pal.nav_active_bg, pal.primary),
        _ => ("FILE", pal.bg_card_high, pal.text_muted),
    };

    let (rect, _) = ui.allocate_exact_size(Vec2::new(40.0, 28.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::monospace(10.5),
        fg,
    );
}

fn draw_indeterminate_bar(ui: &mut egui::Ui, pal: Palette, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(size.y / 2.0), pal.bg_card_high);
    let t = ui.ctx().input(|i| i.time) as f32;
    let phase = (t * 0.9) % 1.0;
    let seg_w = rect.width() * 0.32;
    let start_x = rect.left() - seg_w + phase * (rect.width() + seg_w);
    let seg = Rect::from_min_max(
        pos2(start_x.max(rect.left()), rect.top()),
        pos2((start_x + seg_w).min(rect.right()), rect.bottom()),
    );
    if seg.width() > 0.0 {
        p.rect_filled(seg, Rounding::same(size.y / 2.0), pal.primary_container);
    }
    ui.ctx().request_repaint();
}

fn media_icon_btn(
    ui: &mut egui::Ui,
    pal: Palette,
    icon: MediaIcon,
    primary: bool,
    tooltip: &str,
) -> egui::Response {
    let size = if primary { Vec2::splat(40.0) } else { Vec2::splat(34.0) };
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if primary {
        if resp.hovered() {
            pal.primary
        } else {
            pal.primary_container
        }
    } else if resp.hovered() {
        pal.nav_active_bg
    } else {
        pal.bg_card_high
    };
    let fg = if primary {
        if resp.hovered() && pal.is_dark {
            Color32::BLACK
        } else {
            pal.on_primary_container
        }
    } else {
        pal.text_primary
    };

    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(size.y / 2.0), fill);
    if !primary {
        p.rect_stroke(rect, Rounding::same(size.y / 2.0), Stroke::new(1.0_f32, pal.border));
    }

    let c = rect.center();
    let s = Stroke::new(1.8_f32, fg);
    match icon {
        MediaIcon::Prev => {
            p.line_segment([pos2(c.x - 6.0, c.y - 6.0), pos2(c.x - 6.0, c.y + 6.0)], s);
            p.add(egui::Shape::convex_polygon(
                vec![pos2(c.x - 4.0, c.y), pos2(c.x + 6.0, c.y - 6.0), pos2(c.x + 6.0, c.y + 6.0)],
                fg,
                Stroke::NONE,
            ));
        }
        MediaIcon::Play => {
            p.add(egui::Shape::convex_polygon(
                vec![pos2(c.x - 4.5, c.y - 7.0), pos2(c.x - 4.5, c.y + 7.0), pos2(c.x + 7.5, c.y)],
                fg,
                Stroke::NONE,
            ));
        }
        MediaIcon::Pause => {
            p.rect_filled(Rect::from_center_size(pos2(c.x - 4.0, c.y), Vec2::new(4.0, 14.0)), 1.0, fg);
            p.rect_filled(Rect::from_center_size(pos2(c.x + 4.0, c.y), Vec2::new(4.0, 14.0)), 1.0, fg);
        }
        MediaIcon::Next => {
            p.add(egui::Shape::convex_polygon(
                vec![pos2(c.x - 6.0, c.y - 6.0), pos2(c.x - 6.0, c.y + 6.0), pos2(c.x + 4.0, c.y)],
                fg,
                Stroke::NONE,
            ));
            p.line_segment([pos2(c.x + 6.0, c.y - 6.0), pos2(c.x + 6.0, c.y + 6.0)], s);
        }
        MediaIcon::VolDown => {
            draw_speaker(p, c - Vec2::new(3.0, 0.0), fg);
            p.line_segment([pos2(c.x + 3.0, c.y), pos2(c.x + 8.5, c.y)], s);
        }
        MediaIcon::VolUp => {
            draw_speaker(p, c - Vec2::new(3.0, 0.0), fg);
            p.line_segment([pos2(c.x + 3.0, c.y), pos2(c.x + 9.0, c.y)], s);
            p.line_segment([pos2(c.x + 6.0, c.y - 3.0), pos2(c.x + 6.0, c.y + 3.0)], s);
        }
        MediaIcon::Mute => {
            draw_speaker(p, c - Vec2::new(3.0, 0.0), fg);
            p.line_segment([pos2(c.x + 3.0, c.y - 3.0), pos2(c.x + 8.5, c.y + 3.0)], s);
            p.line_segment([pos2(c.x + 8.5, c.y - 3.0), pos2(c.x + 3.0, c.y + 3.0)], s);
        }
    }

    resp.on_hover_text(tooltip)
}

fn draw_speaker(p: &egui::Painter, c: egui::Pos2, fg: Color32) {
    p.rect_filled(Rect::from_center_size(pos2(c.x - 4.0, c.y), Vec2::new(4.0, 5.5)), 0.5, fg);
    p.add(egui::Shape::convex_polygon(
        vec![
            pos2(c.x - 2.5, c.y - 2.5),
            pos2(c.x + 2.5, c.y - 6.0),
            pos2(c.x + 2.5, c.y + 6.0),
            pos2(c.x - 2.5, c.y + 2.5),
        ],
        fg,
        Stroke::NONE,
    ));
}

fn draw_nav_icon(ui: &mut egui::Ui, tab: NavTab, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let p = ui.painter();
    let s = Stroke::new(1.6_f32, color);
    let c = r.center();
    match tab {
        NavTab::Home => {
            p.line_segment([pos2(c.x, r.top() + 2.0), pos2(r.left() + 2.0, c.y)], s);
            p.line_segment([pos2(c.x, r.top() + 2.0), pos2(r.right() - 2.0, c.y)], s);
            p.rect_stroke(Rect::from_min_max(pos2(r.left() + 4.0, c.y), pos2(r.right() - 4.0, r.bottom() - 2.0)), 1.0, s);
        }
        NavTab::Notifications => {
            p.circle_stroke(pos2(c.x, c.y - 1.0), 4.5, s);
            p.line_segment([pos2(r.left() + 3.0, c.y + 4.0), pos2(r.right() - 3.0, c.y + 4.0)], s);
            p.circle_filled(pos2(c.x, r.bottom() - 2.0), 1.3, color);
        }
        NavTab::Files => {
            p.rect_stroke(Rect::from_min_max(pos2(r.left() + 2.0, r.top() + 4.0), pos2(r.right() - 2.0, r.bottom() - 2.0)), 2.0, s);
            p.line_segment([pos2(r.left() + 2.0, r.top() + 4.0), pos2(c.x, r.top() + 4.0)], s);
        }
        NavTab::Clipboard => {
            p.rect_stroke(Rect::from_min_max(pos2(r.left() + 3.0, r.top() + 3.5), pos2(r.right() - 3.0, r.bottom() - 1.5)), 2.0, s);
            p.rect_filled(Rect::from_center_size(pos2(c.x, r.top() + 3.5), Vec2::new(6.0, 2.5)), 1.0, color);
        }
        NavTab::Devices => {
            p.rect_stroke(Rect::from_min_max(pos2(r.left() + 1.5, r.top() + 3.0), pos2(r.right() - 4.5, r.bottom() - 4.5)), 1.5, s);
            p.rect_filled(Rect::from_min_max(pos2(r.right() - 6.0, c.y - 1.0), pos2(r.right() - 1.0, r.bottom() - 1.0)), 1.5, color);
        }
        NavTab::Settings => {
            p.circle_stroke(c, 4.5, s);
            p.circle_filled(c, 1.8, color);
        }
    }
}

fn squircle_card(fill: Color32, stroke: Color32, radius: f32) -> Frame {
    Frame::none()
        .fill(fill)
        .rounding(Rounding::same(radius))
        .stroke(Stroke::new(1.0_f32, stroke))
        .inner_margin(Margin::same(18.0))
}

fn pill_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::none()
        .fill(bg)
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(9.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

fn primary_btn(ui: &mut egui::Ui, pal: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(pal.on_primary_container).strong().size(13.0))
            .fill(pal.primary_container)
            .rounding(Rounding::same(12.0))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

fn secondary_btn(ui: &mut egui::Ui, pal: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(pal.text_primary).size(12.5))
            .fill(pal.bg_card_high)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .rounding(Rounding::same(12.0))
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

fn relative_age(ts: u64) -> String {
    let diff = unix_now().saturating_sub(ts);
    if diff < 10 {
        "Just now".to_string()
    } else if diff < 60 {
        format!("{diff}s ago")
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else {
        format!("{}h ago", diff / 3600)
    }
}

fn apply_theme(ctx: &egui::Context, pal: Palette) {
    let mut visuals = if pal.is_dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.window_fill = pal.bg_canvas;
    visuals.panel_fill = pal.bg_canvas;
    visuals.faint_bg_color = pal.bg_card;
    visuals.override_text_color = Some(pal.text_primary);
    visuals.widgets.noninteractive.bg_fill = pal.bg_card;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.inactive.bg_fill = pal.bg_card_high;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.rounding = Rounding::same(10.0);
    visuals.widgets.hovered.bg_fill = pal.nav_active_bg;
    visuals.widgets.hovered.rounding = Rounding::same(10.0);
    visuals.widgets.active.bg_fill = pal.nav_active_bg;
    visuals.selection.bg_fill = pal.nav_active_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.primary);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.5));
    ctx.set_style(style);
}
