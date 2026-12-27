use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui::{
    self, pos2, Align, Color32, FontId, Frame, Layout, Margin, Rect, RichText, Rounding, Sense,
    Stroke, Vec2,
};
use litelink_core::format_bytes;
use litelink_core::protocol::ServerMessage;
use qrcode::{Color as QrColor, QrCode};

use crate::autostart::set_start_with_windows;
use crate::bluetooth::scan_bluetooth_now;
use crate::clipboard::write_system_clipboard;
use crate::discovery::scan_wifi_subnet;
use crate::state::{unix_now, AppState, ConnectedDevice, PairApprovalState};
use crate::tray::{pump_tray_events, TraySignals};
use crate::updater::{UpdateState, UpdaterHandle, RELEASES_PAGE_URL};

/// Color tokens derived directly from Stitch DESIGN.md ("LiteLink Design System").
#[derive(Clone, Copy)]
struct Palette {
    is_dark: bool,
    primary: Color32,
    primary_container: Color32,
    on_primary_container: Color32,
    accent: Color32,
    success: Color32,
    success_container: Color32,
    error: Color32,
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
            success: Color32::from_rgb(0x74, 0xDC, 0x8D),
            success_container: Color32::from_rgb(0x0D, 0x53, 0x24),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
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
            accent: Color32::from_rgb(0xE0, 0x7A, 0x2B),
            success: Color32::from_rgb(0x14, 0x6C, 0x2E),
            success_container: Color32::from_rgb(0xD7, 0xF5, 0xDF),
            error: Color32::from_rgb(0xBA, 0x1A, 0x1A),
            bg_canvas: Color32::from_rgb(0xFA, 0xF8, 0xFF),
            bg_rail: Color32::from_rgb(0xF3, 0xF3, 0xFD),
            bg_card: Color32::WHITE,
            bg_card_high: Color32::from_rgb(0xE7, 0xE7, 0xF1),
            border: Color32::from_rgb(0xD6, 0xD9, 0xE8),
            text_primary: Color32::from_rgb(0x19, 0x1B, 0x22),
            text_muted: Color32::from_rgb(0x55, 0x59, 0x69),
            nav_active_bg: Color32::from_rgb(0xDF, 0xE7, 0xFD),
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum NavTab {
    Home,
    Notifications,
    Files,
    Clipboard,
    Devices,
    Settings,
}

pub struct LiteLinkApp {
    state: AppState,
    tray_signals: Option<TraySignals>,
    rt_handle: tokio::runtime::Handle,
    tab: NavTab,
    is_dark: bool,
    applied_dark: Option<bool>,
    clipboard_filter: String,
    device_name_draft: String,
    manual_ip_draft: String,
    pair_code_draft: String,
    updater: UpdaterHandle,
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
        let is_dark = cfg.theme_mode != "light";
        let pal = if is_dark { Palette::dark() } else { Palette::light() };
        apply_theme(&cc.egui_ctx, pal);

        let mut app = Self {
            state,
            tray_signals,
            rt_handle,
            tab: NavTab::Home,
            is_dark,
            applied_dark: Some(is_dark),
            clipboard_filter: String::new(),
            device_name_draft: cfg.device_name,
            manual_ip_draft: String::new(),
            pair_code_draft: String::new(),
            updater: UpdaterHandle::default(),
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
        if self.is_dark { Palette::dark() } else { Palette::light() }
    }

    fn set_theme(&mut self, ctx: &egui::Context, dark: bool) {
        self.is_dark = dark;
        self.applied_dark = Some(dark);
        let mode = if dark { "dark" } else { "light" }.to_string();
        self.state.update_config(|c| c.theme_mode = mode);
        apply_theme(ctx, self.palette());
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

    fn handle_tray_and_close(&mut self, ctx: &egui::Context) {
        if crate::single_instance::take_show_request() {
            self.window_hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if let Some(sig) = &self.tray_signals {
            if sig.quit_app.swap(false, Ordering::Relaxed) {
                self.is_quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            if sig.show_window.swap(false, Ordering::Relaxed) {
                self.window_hidden = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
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
}

impl eframe::App for LiteLinkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        pump_tray_events();
        self.handle_tray_and_close(ctx);
        ctx.request_repaint_after(Duration::from_millis(if self.window_hidden { 1500 } else { 400 }));
        if self.window_hidden {
            return;
        }
        if self.applied_dark != Some(self.is_dark) {
            apply_theme(ctx, self.palette());
            self.applied_dark = Some(self.is_dark);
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

        // Persistent left navigation rail matching the Stitch design
        egui::SidePanel::left("nav_rail")
            .exact_width(224.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(pal.bg_rail)
                    .inner_margin(Margin::symmetric(14.0, 20.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                self.draw_brand_header(ui, pal, connected_count);
                ui.add_space(22.0);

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

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    let cfg = self.state.config();
                    ui.label(
                        RichText::new(format!("{} • {}", cfg.device_name, self.state.lan_ip()))
                            .size(11.5)
                            .color(pal.text_muted),
                    );
                    ui.add_space(10.0);

                    // Sleek Dark / Light Theme Segmented Switch (fixed height so it never expands!)
                    let btn_w = ((ui.available_width() - 16.0) / 2.0).max(60.0);
                    Frame::none()
                        .fill(pal.bg_card_high)
                        .rounding(Rounding::same(12.0))
                        .inner_margin(Margin::same(4.0))
                        .show(ui, |ui| {
                            ui.set_max_height(36.0);
                            ui.horizontal(|ui| {
                                let dark_sel = self.is_dark;
                                if ui
                                    .add_sized(
                                        [btn_w, 28.0],
                                        egui::Button::new(
                                            RichText::new("Dark")
                                                .size(12.0)
                                                .strong()
                                                .color(if dark_sel { pal.on_primary_container } else { pal.text_muted }),
                                        )
                                        .fill(if dark_sel { pal.primary_container } else { Color32::TRANSPARENT })
                                        .rounding(Rounding::same(9.0)),
                                    )
                                    .clicked()
                                {
                                    self.set_theme(ctx, true);
                                }
                                let light_sel = !self.is_dark;
                                if ui
                                    .add_sized(
                                        [btn_w, 28.0],
                                        egui::Button::new(
                                            RichText::new("Light")
                                                .size(12.0)
                                                .strong()
                                                .color(if light_sel { pal.on_primary_container } else { pal.text_muted }),
                                        )
                                        .fill(if light_sel { pal.primary_container } else { Color32::TRANSPARENT })
                                        .rounding(Rounding::same(9.0)),
                                    )
                                    .clicked()
                                {
                                    self.set_theme(ctx, false);
                                }
                            });
                        });
                });
            });

        // Bottom live status bar
        egui::TopBottomPanel::bottom("status_strip")
            .frame(
                Frame::none()
                    .fill(pal.bg_rail)
                    .inner_margin(Margin::symmetric(20.0, 9.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                for t in &transfers {
                    let (p, detail) = match t.total_bytes {
                        Some(total) if total > 0 => (
                            (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0),
                            format!("{} / {}", format_bytes(t.transferred_bytes), format_bytes(total)),
                        ),
                        _ => (0.4, format_bytes(t.transferred_bytes)),
                    };
                    ui.horizontal(|ui| {
                        let dir_label = if t.direction == "sending" { "Sending" } else { "Receiving" };
                        ui.label(RichText::new(format!("{dir_label}: {}", t.file_name)).size(12.0).strong().color(pal.text_primary));
                        ui.add(egui::ProgressBar::new(p).desired_width(200.0).show_percentage().fill(pal.primary_container));
                        ui.label(RichText::new(detail).size(11.5).monospace().color(pal.text_muted));
                    });
                }
                ui.horizontal(|ui| {
                    let dot = if connected_count > 0 { pal.success } else { pal.accent };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot);
                    ui.label(RichText::new(status_msg).size(12.0).color(pal.text_muted));
                });
            });

        // Main fluid content workspace
        egui::CentralPanel::default()
            .frame(Frame::none().fill(pal.bg_canvas).inner_margin(Margin::same(26.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.tab != NavTab::Home {
                        ui.horizontal(|ui| {
                            if secondary_btn(ui, pal, "← Home").clicked() {
                                self.tab = NavTab::Home;
                            }
                        });
                        ui.add_space(10.0);
                    }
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
            p.rect_filled(rect, Rounding::same(11.0), pal.primary_container);
            // Crisp white interlocking link-chain icon matching Stitch brand badge
            let c = rect.center();
            let s = Stroke::new(2.2_f32, Color32::WHITE);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-5.0, 0.0), Vec2::new(12.0, 7.5)), 3.75, s);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(5.0, 0.0), Vec2::new(12.0, 7.5)), 3.75, s);
            p.line_segment([c + Vec2::new(-3.0, 0.0), c + Vec2::new(3.0, 0.0)], s);

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("LiteLink").size(19.0).strong().color(pal.text_primary));
                if connected_count > 0 {
                    ui.label(RichText::new(format!("{connected_count} synced live")).size(11.5).color(pal.success));
                } else {
                    ui.label(RichText::new("Windows • Android").size(11.5).color(pal.text_muted));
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
        // Solid Cobalt rounded pill for active item (matches user's Stitch screenshot!)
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
                        if ui.add(egui::Button::new(RichText::new("Reject").color(pal.error)).fill(pal.bg_card_high).rounding(Rounding::same(10.0))).clicked() {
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
                pill_badge(ui, &self.state.lan_ip(), pal.bg_card_high, pal.text_primary);
            });
        });
        ui.add_space(18.0);

        if let Some(dev) = clients.first() {
            self.draw_connected_hero(ui, pal, dev);
        } else {
            squircle_card(pal.bg_card, pal.border, 24.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width(470.0);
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
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if primary_btn(ui, pal, "Open Devices & QR").clicked() {
                                self.tab = NavTab::Devices;
                            }
                            if secondary_btn(ui, pal, "Refresh QR").clicked() {
                                self.state.rotate_qr_token();
                                self.refresh_qr_if_needed();
                            }
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.draw_qr(ui, 210.0);
                    });
                });
            });
        }

        ui.add_space(16.0);

        // Quick sync status cards
        ui.columns(3, |cols| {
            squircle_card(pal.bg_card, pal.border, 16.0).show(&mut cols[0], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Clipboard Sync").size(14.0).strong().color(pal.text_primary));
                ui.add_space(4.0);
                pill_badge(
                    ui,
                    if cfg.auto_sync_clipboard { "Live" } else { "Paused" },
                    if cfg.auto_sync_clipboard { pal.success_container } else { pal.bg_card_high },
                    if cfg.auto_sync_clipboard { pal.success } else { pal.text_muted },
                );
                ui.add_space(10.0);
                if secondary_btn(ui, pal, if cfg.auto_sync_clipboard { "Pause" } else { "Resume" }).clicked() {
                    self.state.set_auto_sync_clipboard(!cfg.auto_sync_clipboard);
                }
            });

            squircle_card(pal.bg_card, pal.border, 16.0).show(&mut cols[1], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Auto-Sync Outbox").size(14.0).strong().color(pal.text_primary));
                ui.add_space(4.0);
                pill_badge(
                    ui,
                    &format!("{outbox_count} queued"),
                    if cfg.watch_outbox_folder { pal.success_container } else { pal.bg_card_high },
                    if cfg.watch_outbox_folder { pal.success } else { pal.text_muted },
                );
                ui.add_space(10.0);
                if secondary_btn(ui, pal, "Open Outbox").clicked() {
                    let _ = open::that(&cfg.outbox_dir);
                }
            });

            squircle_card(pal.bg_card, pal.border, 16.0).show(&mut cols[2], |ui| {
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
            });
        });

        ui.add_space(16.0);
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Recent Activity").size(15.0).strong().color(pal.text_primary));
            ui.add_space(8.0);
            for line in recent_activity {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 2.8, pal.primary);
                    ui.label(RichText::new(line).size(13.0).color(pal.text_muted));
                });
            }
        });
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
                    ui.horizontal(|ui| {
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
                        ui.horizontal(|ui| {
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
                                    format!("⚡ Fast Charging{watts}")
                                } else if !plug.is_empty() {
                                    format!("Normal Charging ({plug}){watts}")
                                } else {
                                    format!("Normal Charging{watts}")
                                };
                                let (bg, fg) = if is_fast {
                                    (Color32::from_rgb(0x4A, 0x29, 0x10), pal.accent)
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

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
        });

        ui.add_space(16.0);

        // Standalone Stitch Media Remote Card (ALWAYS visible when a phone is connected!)
        squircle_card(pal.bg_card, pal.border, 20.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Phone Media Remote").size(16.0).strong().color(pal.text_primary));
                pill_badge(ui, &dev.name, pal.nav_active_bg, pal.primary);
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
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

                ui.add_space(10.0);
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
                    if secondary_btn(ui, pal, "Vol+").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "vol_up".to_string() });
                    }
                    if secondary_btn(ui, pal, "Mute").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "mute".to_string() });
                    }
                    if secondary_btn(ui, pal, "Vol-").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "vol_down".to_string() });
                    }
                    if secondary_btn(ui, pal, "Next").clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "next".to_string() });
                    }
                    if primary_btn(ui, pal, if dev.media.playing { "Pause" } else { "Play / Pause" }).clicked() {
                        self.state.broadcast(ServerMessage::MediaCommand { action: "play_pause".to_string() });
                    }
                    if secondary_btn(ui, pal, "Prev").clicked() {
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
        let port = self.state.config().port;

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
            ui.horizontal(|ui| {
                self.draw_qr(ui, 240.0);
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    pill_badge(ui, "Recommended • Instant", pal.nav_active_bg, pal.primary);
                    ui.add_space(8.0);
                    ui.label(RichText::new("Scan to Pair Instantly").size(20.0).strong().color(pal.text_primary));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Open LiteLink on your Android phone, go to Connect, and tap Scan PC QR Code.")
                            .size(13.0)
                            .color(pal.text_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("PC Address:").size(12.5).color(pal.text_muted));
                        ui.label(RichText::new(format!("{lan_ip}:{port}")).monospace().strong().color(pal.text_primary));
                        ui.add_space(12.0);
                        ui.label(RichText::new("Pair PIN:").size(12.5).color(pal.text_muted));
                        ui.label(RichText::new(self.state.generate_or_get_pin()).monospace().strong().color(pal.accent));
                    });
                    ui.add_space(8.0);
                    // Direct 6-digit pairing code input box for approving a phone's displayed code
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Enter phone code:").size(12.5).color(pal.text_muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.pair_code_draft)
                                .hint_text("6-digit code")
                                .desired_width(110.0),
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
                    ui.horizontal(|ui| {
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
                            self.state.rotate_qr_token();
                            self.refresh_qr_if_needed();
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Tip: Make sure your Wi-Fi profile is set to Private in Windows Settings.")
                            .size(11.5)
                            .color(pal.text_muted),
                    );
                });
            });
        });

        ui.add_space(16.0);

        // Two-column layout for Bluetooth + Paired Devices
        ui.columns(2, |cols| {
            cols[0].label(RichText::new("Bluetooth Devices").size(16.0).strong().color(pal.text_primary));
            cols[0].add_space(8.0);
            if bt_devices.is_empty() {
                squircle_card(pal.bg_card, pal.border, 16.0).show(&mut cols[0], |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new("No Bluetooth devices found. Click Scan Bluetooth.").color(pal.text_muted));
                });
            } else {
                for bt in &bt_devices {
                    squircle_card(pal.bg_card, if bt.is_phone { pal.primary_container } else { pal.border }, 16.0).show(&mut cols[0], |ui| {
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
                                    ("Paired", pal.bg_card_high, pal.accent)
                                } else {
                                    ("Nearby", pal.bg_card_high, pal.text_muted)
                                };
                                pill_badge(ui, lbl, bg, fg);
                            });
                        });
                    });
                    cols[0].add_space(8.0);
                }
            }

            cols[1].label(RichText::new("Paired Ecosystem Devices").size(16.0).strong().color(pal.text_primary));
            cols[1].add_space(8.0);
            if paired.is_empty() {
                squircle_card(pal.bg_card, pal.border, 16.0).show(&mut cols[1], |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new("No paired devices yet. Scan the QR code above with your phone.").color(pal.text_muted));
                });
            } else {
                let mut to_unpair = None;
                for dev in paired {
                    let is_online = online_ids.iter().any(|id| id == &dev.device_id);
                    squircle_card(pal.bg_card, pal.border, 16.0).show(&mut cols[1], |ui| {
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
                                let sub = if dev.model.is_empty() { dev.platform.clone() } else { format!("{} • {}", dev.model, dev.platform) };
                                ui.label(RichText::new(sub).size(12.0).color(pal.text_muted));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add(egui::Button::new(RichText::new("Unpair").size(12.0).color(pal.error)).fill(pal.bg_card_high).rounding(Rounding::same(8.0))).clicked() {
                                    to_unpair = Some(dev.device_id.clone());
                                }
                            });
                        });
                    });
                    cols[1].add_space(8.0);
                }
                if let Some(id) = to_unpair {
                    self.state.remove_paired_device(&id);
                }
            }

            cols[1].add_space(12.0);
            cols[1].label(RichText::new("Nearby on Wi-Fi").size(15.0).strong().color(pal.text_primary));
            cols[1].add_space(6.0);
            if discovered.is_empty() {
                cols[1].label(RichText::new("No UDP beacons heard yet.").size(12.5).color(pal.text_muted));
            } else {
                for dev in discovered {
                    squircle_card(pal.bg_card, pal.border, 12.0).show(&mut cols[1], |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new(&dev.name).strong().color(pal.text_primary));
                        ui.label(RichText::new(format!("{} • {}:{}", dev.platform, dev.ip, dev.port)).size(12.0).monospace().color(pal.text_muted));
                    });
                    cols[1].add_space(6.0);
                }
            }
            cols[1].add_space(8.0);
            cols[1].horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.manual_ip_draft)
                        .hint_text("Manual IP (e.g. 192.168.31.120)")
                        .desired_width(190.0),
                );
                if secondary_btn(ui, pal, "Add").clicked() && !self.manual_ip_draft.trim().is_empty() {
                    let ip = self.manual_ip_draft.trim().to_string();
                    self.state.record_discovered(crate::state::DiscoveredDevice {
                        device_id: format!("manual-{ip}"),
                        name: format!("Phone ({ip})"),
                        model: "Manual Wi-Fi".to_string(),
                        platform: "android".to_string(),
                        ip: ip.clone(),
                        port,
                        last_seen_unix: unix_now(),
                    });
                    self.state.push_activity(format!("Added manual device {ip}:{port}"));
                    self.manual_ip_draft.clear();
                }
            });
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
        ui.label(RichText::new("Mirrored live from your phone. Dismissing here also clears it on Android.").size(13.5).color(pal.text_muted));
        ui.add_space(16.0);

        if notifs.is_empty() {
            squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("All caught up — no active phone notifications.").color(pal.text_muted));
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
        ui.label(RichText::new("Fast 64 KB disk-to-network streaming — flat RAM even for multi-GB videos.").size(13.5).color(pal.text_muted));
        ui.add_space(16.0);

        squircle_card(pal.bg_card, pal.border, 20.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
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
            ui.add_space(8.0);
            ui.label(RichText::new(format!("Drop files into {} or drag directly onto this window.", cfg.outbox_dir)).size(12.0).color(pal.text_muted));
        });

        let active_transfers: Vec<_> = self.state.with_lock(|d| d.active_transfers.values().cloned().collect());
        if !active_transfers.is_empty() {
            ui.add_space(14.0);
            ui.label(RichText::new("Active Transfers").size(16.0).strong().color(pal.text_primary));
            ui.add_space(8.0);
            for t in active_transfers {
                let (p, detail) = match t.total_bytes {
                    Some(total) if total > 0 => (
                        (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0),
                        format!("{} / {}", format_bytes(t.transferred_bytes), format_bytes(total)),
                    ),
                    _ => (0.4, format_bytes(t.transferred_bytes)),
                };
                squircle_card(pal.bg_card, pal.primary_container, 16.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        pill_badge(
                            ui,
                            if t.direction == "sending" { "Uploading" } else { "Downloading" },
                            pal.nav_active_bg,
                            pal.primary,
                        );
                        ui.label(RichText::new(&t.file_name).strong().color(pal.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(detail).size(12.0).monospace().color(pal.text_muted));
                        });
                    });
                    ui.add_space(8.0);
                    ui.add(
                        egui::ProgressBar::new(p)
                            .desired_height(10.0)
                            .show_percentage()
                            .fill(pal.primary_container),
                    );
                });
                ui.add_space(8.0);
            }
        }

        ui.add_space(16.0);
        ui.label(RichText::new("Outgoing Queue").size(16.0).strong().color(pal.text_primary));
        ui.add_space(8.0);
        let offered = self.state.offered_files_list();
        if offered.is_empty() {
            ui.label(RichText::new("No outgoing files right now.").color(pal.text_muted));
        } else {
            let mut remove_id = None;
            for f in offered {
                squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&f.name).strong().color(pal.text_primary));
                        ui.label(RichText::new(format_bytes(f.size)).size(12.0).color(pal.text_muted));
                        if f.auto_send {
                            pill_badge(ui, "Auto", pal.nav_active_bg, pal.primary);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_btn(ui, pal, "Remove").clicked() {
                                remove_id = Some(f.id.clone());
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

        ui.add_space(16.0);
        ui.label(RichText::new("Received from Phone").size(16.0).strong().color(pal.text_primary));
        ui.add_space(8.0);
        let received = self.state.with_lock(|d| d.received_files.iter().cloned().collect::<Vec<_>>());
        if received.is_empty() {
            ui.label(RichText::new("No received files yet.").color(pal.text_muted));
        } else {
            for f in received {
                squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&f.name).strong().color(pal.text_primary));
                        ui.label(RichText::new(format_bytes(f.size)).size(12.0).color(pal.text_muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
        ui.label(RichText::new("Clipboard").size(28.0).strong().color(pal.text_primary));
        ui.label(RichText::new("Synced automatically between your phone and PC.").size(13.5).color(pal.text_muted));
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            let mut toggle = auto_sync;
            if ui.checkbox(&mut toggle, "Auto-sync clipboard").changed() {
                self.state.set_auto_sync_clipboard(toggle);
            }
            ui.add_space(12.0);
            ui.add(egui::TextEdit::singleline(&mut self.clipboard_filter).hint_text("Search history…").desired_width(220.0));
            if secondary_btn(ui, pal, "Clear").clicked() {
                self.state.with_lock(|d| d.clipboard_history.clear());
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
            ui.label(RichText::new("Appearance").size(15.0).strong().color(pal.text_primary));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Dark Theme").color(if self.is_dark { pal.on_primary_container } else { pal.text_primary }))
                            .fill(if self.is_dark { pal.primary_container } else { pal.bg_card_high })
                            .rounding(Rounding::same(10.0)),
                    )
                    .clicked()
                {
                    self.set_theme(ctx, true);
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("Light Theme").color(if !self.is_dark { pal.on_primary_container } else { pal.text_primary }))
                            .fill(if !self.is_dark { pal.primary_container } else { pal.bg_card_high })
                            .rounding(Rounding::same(10.0)),
                    )
                    .clicked()
                {
                    self.set_theme(ctx, false);
                }
            });
        });
        ui.add_space(12.0);

        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("PC Identity").size(15.0).strong().color(pal.text_primary));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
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
                RichText::new(format!("LAN Endpoint: {}:{}  •  Discovery UDP: {}", self.state.lan_ip(), cfg.port, litelink_core::DISCOVERY_PORT))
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
            if ui.checkbox(&mut cfg.show_toast_notifications, "Show native Windows Toast notifications").changed() {
                let v = cfg.show_toast_notifications;
                self.state.update_config(|c| c.show_toast_notifications = v);
            }
            if ui.checkbox(&mut cfg.watch_outbox_folder, "Auto-send files added to Outbox folder").changed() {
                let v = cfg.watch_outbox_folder;
                self.state.update_config(|c| c.watch_outbox_folder = v);
            }
            if ui.checkbox(&mut cfg.close_to_tray, "Keep running in system tray when closed").changed() {
                let v = cfg.close_to_tray;
                self.state.update_config(|c| c.close_to_tray = v);
            }
            if ui.checkbox(&mut cfg.start_with_windows, "Start LiteLink automatically with Windows").changed() {
                let v = cfg.start_with_windows;
                if set_start_with_windows(v) {
                    self.state.update_config(|c| c.start_with_windows = v);
                } else {
                    self.state.push_activity("Could not update Windows startup setting");
                }
            }
        });
        ui.add_space(12.0);

        // InkMD-style In-App GitHub Updater Card (SHA-256 verified)
        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Software Updates").size(15.0).strong().color(pal.text_primary));
                pill_badge(ui, &format!("v{}", env!("CARGO_PKG_VERSION")), pal.nav_active_bg, pal.primary);
            });
            ui.add_space(6.0);
            match self.updater.state() {
                UpdateState::Idle => {
                    ui.label(RichText::new("Downloads installers over HTTPS and verifies SHA256SUMS.txt before launching.").size(12.5).color(pal.text_muted));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if primary_btn(ui, pal, "Check for Updates").clicked() {
                            self.updater.check_in_background();
                        }
                        if secondary_btn(ui, pal, "Open Releases").clicked() {
                            let _ = open::that(RELEASES_PAGE_URL);
                        }
                    });
                }
                UpdateState::Checking => {
                    ui.label(RichText::new("Checking GitHub Releases…").size(13.0).color(pal.primary));
                }
                UpdateState::UpToDate { version } => {
                    ui.horizontal(|ui| {
                        pill_badge(ui, "Up to date", pal.success_container, pal.success);
                        ui.label(RichText::new(format!("You're running the latest release (v{version}).")).size(12.5).color(pal.text_muted));
                    });
                    ui.add_space(8.0);
                    if secondary_btn(ui, pal, "Check Again").clicked() {
                        self.updater.check_in_background();
                    }
                }
                UpdateState::Available { version, title, asset_name, download_url, checksums_url, notes } => {
                    pill_badge(ui, &format!("Update available • v{version}"), pal.bg_card_high, pal.accent);
                    ui.add_space(4.0);
                    if !title.is_empty() {
                        ui.label(RichText::new(&title).size(13.5).strong().color(pal.text_primary));
                    }
                    if !notes.is_empty() {
                        ui.label(RichText::new(notes).size(12.0).color(pal.text_muted));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if primary_btn(ui, pal, &format!("Download {asset_name}")).clicked() {
                            self.updater.download_and_verify(asset_name, download_url, checksums_url);
                        }
                        if secondary_btn(ui, pal, "View Notes").clicked() {
                            let _ = open::that(RELEASES_PAGE_URL);
                        }
                    });
                }
                UpdateState::Downloading { asset_name, stage } => {
                    ui.label(RichText::new(format!("{stage} ({asset_name})")).size(12.5).color(pal.primary));
                    ui.add_space(6.0);
                    ui.add(egui::ProgressBar::new(0.6).desired_height(8.0).animate(true));
                }
                UpdateState::ReadyToInstall { asset_name, path, verified } => {
                    ui.horizontal(|ui| {
                        if verified {
                            pill_badge(ui, "SHA-256 Verified", pal.success_container, pal.success);
                        }
                        ui.label(RichText::new(format!("Ready to install: {asset_name}")).size(13.0).strong().color(pal.text_primary));
                    });
                    ui.add_space(8.0);
                    if primary_btn(ui, pal, "Launch Setup Wizard").clicked() {
                        let _ = open::that(&path);
                    }
                }
                UpdateState::Error(msg) => {
                    ui.label(RichText::new(msg).size(12.5).color(pal.error));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if secondary_btn(ui, pal, "Retry").clicked() {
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

    fn draw_qr(&self, ui: &mut egui::Ui, target_px: f32) {
        if self.cached_qr_size == 0 {
            ui.label("QR unavailable");
            return;
        }
        // Use ISO-standard 4-module quiet zone and exact integer pixel sizes
        // so camera scanners never see blurry sub-pixel seams.
        let quiet = 4usize;
        let total = self.cached_qr_size + quiet * 2;
        let cell = (target_px / total as f32).floor().max(4.0);
        let side = cell * total as f32;

        let (raw_rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        let origin = pos2(raw_rect.left().round(), raw_rect.top().round());
        let rect = Rect::from_min_size(origin, Vec2::splat(side));
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(8.0), Color32::WHITE);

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
