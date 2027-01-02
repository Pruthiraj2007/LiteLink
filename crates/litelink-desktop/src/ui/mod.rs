mod about;
mod app_info;
mod connect;
mod files;
mod home;
mod onboarding;
mod settings;
mod theme;

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Sense, Stroke,
    Vec2,
};
use litelink_core::format_bytes;

use crate::bluetooth::scan_bluetooth_now;
use crate::discovery::scan_wifi_subnet;
use crate::state::{AppState, PairApprovalState};
use crate::tray::{pump_tray_events, TraySignals};
use crate::updater::UpdaterHandle;

use app_info::{apply_firewall_fix, detect_firewall, FirewallStatus, FirewallUpdate};
use settings::SettingsTab;
use theme::{
    apply_theme, draw_indeterminate_bar, draw_logo_mark, draw_theme_toggle_circle,
    paint_logo_mark, paint_nav_icon_at, pill_progress_bar, pill_small_btn, primary_btn,
    secondary_btn, soft_card, status_pill, truncate_middle, NavTab, Palette, THEME_OPTIONS,
};

const SPLASH_DURATION_SECS: f32 = 0.65;

pub struct LiteLinkApp {
    pub(super) state: AppState,
    pub(super) tray_signals: Option<TraySignals>,
    pub(super) rt_handle: tokio::runtime::Handle,
    pub(super) tab: NavTab,
    pub(super) settings_tab: SettingsTab,
    pub(super) theme_id: String,
    pub(super) applied_theme_id: String,
    pub(super) home_refresh_until: Option<Instant>,
    pub(super) home_row2_sig: (usize, bool, bool, usize),
    pub(super) home_row2_height: f32,
    pub(super) clipboard_filter: String,
    pub(super) clipboard_clear_confirm_until: Option<Instant>,
    pub(super) device_name_draft: String,
    pub(super) renaming_device_id: Option<String>,
    pub(super) rename_device_draft: String,
    pub(super) manual_ip_draft: String,
    pub(super) pair_code_draft: String,
    pub(super) updater: UpdaterHandle,
    pub(super) updater_launch_feedback: Option<(String, bool)>,
    pub(super) qr_feedback_until: Option<Instant>,
    pub(super) cached_qr_payload: String,
    pub(super) cached_qr_size: usize,
    pub(super) cached_qr_modules: Vec<bool>,
    pub(super) show_onboarding: bool,
    pub(super) onboarding_step: usize,
    pub(super) firewall_status: FirewallStatus,
    pub(super) firewall_busy: bool,
    pub(super) firewall_feedback: Option<(String, bool)>,
    pub(super) firewall_switch_private: bool,
    firewall_tx: mpsc::Sender<FirewallUpdate>,
    firewall_rx: mpsc::Receiver<FirewallUpdate>,
    pub(super) splash_started: Instant,
    pub(super) is_quitting: bool,
    pub(super) window_hidden: bool,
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
            "light".to_string()
        };
        let pal = Palette::from_id(&theme_id);
        apply_theme(&cc.egui_ctx, pal);
        crate::single_instance::register_egui_context(cc.egui_ctx.clone());

        let show_onboarding = !cfg.onboarding_completed;
        let (firewall_tx, firewall_rx) = mpsc::channel();
        let tcp_port = cfg.port;

        let mut app = Self {
            state,
            tray_signals,
            rt_handle,
            tab: NavTab::Home,
            settings_tab: SettingsTab::Appearance,
            theme_id: theme_id.clone(),
            applied_theme_id: theme_id,
            home_refresh_until: None,
            home_row2_sig: (0, false, false, 0),
            home_row2_height: 224.0,
            clipboard_filter: String::new(),
            clipboard_clear_confirm_until: None,
            device_name_draft: cfg.device_name,
            renaming_device_id: None,
            rename_device_draft: String::new(),
            manual_ip_draft: String::new(),
            pair_code_draft: String::new(),
            updater: UpdaterHandle::default(),
            updater_launch_feedback: None,
            qr_feedback_until: None,
            cached_qr_payload: String::new(),
            cached_qr_size: 0,
            cached_qr_modules: Vec::new(),
            show_onboarding,
            onboarding_step: 0,
            firewall_status: FirewallStatus::Checking,
            firewall_busy: false,
            firewall_feedback: None,
            firewall_switch_private: false,
            firewall_tx,
            firewall_rx,
            splash_started: Instant::now(),
            is_quitting: false,
            window_hidden: false,
        };
        app.refresh_qr_if_needed();
        app.spawn_firewall_check(tcp_port, litelink_core::DISCOVERY_PORT, cc.egui_ctx.clone());
        app
    }

    pub(super) fn palette(&self) -> Palette {
        Palette::from_id(&self.theme_id)
    }

    pub(super) fn set_theme_id(&mut self, ctx: &egui::Context, id: &str) {
        self.theme_id = id.to_string();
        self.applied_theme_id = id.to_string();
        let mode = id.to_string();
        self.state.update_config(|c| c.theme_mode = mode);
        apply_theme(ctx, self.palette());
    }

    pub(super) fn refresh_status(&mut self, ctx: &egui::Context) {
        let st_ip = self.state.clone();
        self.rt_handle.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || st_ip.refresh_lan_ip()).await;
        });
        let port = self.state.config().port;
        self.spawn_firewall_check(port, litelink_core::DISCOVERY_PORT, ctx.clone());
        let st_tel = self.state.clone();
        self.rt_handle.spawn(async move {
            if let Ok(tel) = tokio::task::spawn_blocking(crate::power::read_pc_telemetry).await {
                st_tel.broadcast(tel);
            }
        });
        let st_wifi = self.state.clone();
        self.rt_handle.spawn(async move {
            scan_wifi_subnet(st_wifi).await;
        });
        let st_bt = self.state.clone();
        std::thread::spawn(move || scan_bluetooth_now(&st_bt, false));
        self.home_refresh_until = Some(Instant::now() + Duration::from_secs(3));
        self.state
            .push_activity("Refreshed LAN IP, firewall, Wi-Fi & Bluetooth status");
    }

    pub(super) fn spawn_firewall_check(
        &mut self,
        tcp_port: u16,
        udp_port: u16,
        ctx: egui::Context,
    ) {
        if self.firewall_busy {
            return;
        }
        let tx = self.firewall_tx.clone();
        self.firewall_busy = true;
        let _ = std::thread::Builder::new()
            .name("litelink-fw-check".to_string())
            .spawn(move || {
                let status = detect_firewall(tcp_port, udp_port);
                let _ = tx.send(FirewallUpdate {
                    status,
                    message: None,
                });
                ctx.request_repaint();
            });
    }

    pub(super) fn spawn_firewall_fix(
        &mut self,
        tcp_port: u16,
        udp_port: u16,
        ctx: egui::Context,
    ) {
        if self.firewall_busy {
            return;
        }
        let current = self.firewall_status.clone();
        let switch_to_private = self.firewall_switch_private;
        let tx = self.firewall_tx.clone();
        self.firewall_busy = true;
        self.firewall_feedback = None;
        let _ = std::thread::Builder::new()
            .name("litelink-fw-fix".to_string())
            .spawn(move || {
                let update = apply_firewall_fix(&current, tcp_port, udp_port, switch_to_private);
                let _ = tx.send(update);
                ctx.request_repaint();
            });
    }

    fn poll_firewall_updates(&mut self) {
        while let Ok(upd) = self.firewall_rx.try_recv() {
            self.firewall_status = upd.status;
            self.firewall_busy = false;
            if let Some((msg, ok)) = upd.message {
                self.state.push_activity(msg.clone());
                self.firewall_feedback = Some((msg, ok));
            }
        }
    }

    pub(super) fn draw_firewall_banner(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        tcp_port: u16,
        udp_port: u16,
        show_when_ok: bool,
    ) -> bool {
        match self.firewall_status.clone() {
            FirewallStatus::Checking => {
                if !show_when_ok {
                    return false;
                }
                status_pill(ui, "Checking firewall…", pal.bg_card_high, pal.text_muted);
                true
            }
            FirewallStatus::NoneOrInactive => {
                if !show_when_ok {
                    return false;
                }
                status_pill(
                    ui,
                    "Firewall: None active",
                    pal.success_container,
                    pal.success,
                );
                true
            }
            FirewallStatus::LinuxOk { name } => {
                if !show_when_ok {
                    return false;
                }
                ui.horizontal_wrapped(|ui| {
                    status_pill(
                        ui,
                        &format!("Firewall OK ({name})"),
                        pal.success_container,
                        pal.on_success_container,
                    );
                    let busy = self.firewall_busy;
                    if !busy && secondary_btn(ui, pal, "Re-check").clicked() {
                        self.spawn_firewall_check(tcp_port, udp_port, ui.ctx().clone());
                    }
                });
                true
            }
            FirewallStatus::WindowsOk {
                profile,
                network_name,
                is_public,
                ..
            } => {
                if !is_public {
                    if !show_when_ok {
                        return false;
                    }
                    ui.horizontal_wrapped(|ui| {
                        let net_label = if network_name.is_empty() {
                            profile.clone()
                        } else {
                            format!("{network_name} • {profile}")
                        };
                        status_pill(
                            ui,
                            &format!("Firewall OK ({net_label})"),
                            pal.success_container,
                            pal.on_success_container,
                        );
                        let busy = self.firewall_busy;
                        if !busy && secondary_btn(ui, pal, "Re-check").clicked() {
                            self.spawn_firewall_check(tcp_port, udp_port, ui.ctx().clone());
                        }
                    });
                    return true;
                }
                Frame::none()
                    .fill(pal.warning_bg)
                    .rounding(Rounding::same(12.0))
                    .stroke(Stroke::new(1.0_f32, pal.warning_fg))
                    .inner_margin(Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let net_part = if network_name.is_empty() {
                            "Public Wi-Fi".to_string()
                        } else {
                            format!("'{network_name}' (Public profile)")
                        };
                        ui.label(
                            RichText::new(format!(
                                "Rules are scoped to LiteLink, but {net_part} is active — LAN sync traffic is plaintext HTTP/WS. Switch trusted home Wi-Fi to Private if possible."
                            ))
                            .size(12.5)
                            .strong()
                            .color(pal.warning_fg),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if self.firewall_busy {
                                status_pill(
                                    ui,
                                    "Waiting for Admin prompt…",
                                    pal.bg_card_high,
                                    pal.text_muted,
                                );
                            } else {
                                if primary_btn(ui, pal, "Switch to Private (Admin)").clicked() {
                                    self.firewall_switch_private = true;
                                    self.spawn_firewall_fix(tcp_port, udp_port, ui.ctx().clone());
                                }
                                if secondary_btn(ui, pal, "Re-check").clicked() {
                                    self.spawn_firewall_check(tcp_port, udp_port, ui.ctx().clone());
                                }
                            }
                            if let Some((msg, ok)) = &self.firewall_feedback {
                                ui.label(
                                    RichText::new(msg)
                                        .size(12.0)
                                        .color(if *ok { pal.success } else { pal.error }),
                                );
                            }
                        });
                    });
                true
            }
            FirewallStatus::WindowsNeedsFix {
                profile,
                network_name,
                is_public,
                has_tcp_rule,
                has_udp_rule,
                overly_broad,
                ..
            } => {
                Frame::none()
                    .fill(pal.warning_bg)
                    .rounding(Rounding::same(12.0))
                    .stroke(Stroke::new(1.0_f32, pal.warning_fg))
                    .inner_margin(Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let net_part = if network_name.is_empty() {
                            format!("{profile} profile")
                        } else {
                            format!("'{network_name}' ({profile} profile)")
                        };
                        let missing = match (has_tcp_rule, has_udp_rule) {
                            (false, false) => format!("TCP {tcp_port} & UDP {udp_port}"),
                            (false, true) => format!("TCP {tcp_port}"),
                            (true, false) => format!("UDP {udp_port}"),
                            (true, true) => "active profile".to_string(),
                        };
                        let headline = if overly_broad {
                            format!(
                                "Existing LiteLink firewall rule(s) allow any program (Program: Any) on {net_part} — fix to scope rules to LiteLink only"
                            )
                        } else if is_public {
                            format!(
                                "Windows Firewall may block LiteLink on {net_part} — missing rule for {missing}"
                            )
                        } else {
                            format!("Windows Firewall rule missing for {missing} on {net_part}")
                        };
                        ui.label(
                            RichText::new(headline)
                                .size(12.5)
                                .strong()
                                .color(pal.warning_fg),
                        );
                        if is_public {
                            ui.add_space(4.0);
                            ui.checkbox(
                                &mut self.firewall_switch_private,
                                RichText::new("Also switch this Wi-Fi network to Private (recommended for home Wi-Fi)")
                                    .size(12.0)
                                    .color(pal.text_primary),
                            );
                        }
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if self.firewall_busy {
                                status_pill(
                                    ui,
                                    "Waiting for Admin prompt…",
                                    pal.bg_card_high,
                                    pal.text_muted,
                                );
                            } else {
                                if primary_btn(ui, pal, "Fix Firewall (Admin)").clicked() {
                                    self.spawn_firewall_fix(tcp_port, udp_port, ui.ctx().clone());
                                }
                                if secondary_btn(ui, pal, "Re-check").clicked() {
                                    self.spawn_firewall_check(tcp_port, udp_port, ui.ctx().clone());
                                }
                            }
                            if let Some((msg, ok)) = &self.firewall_feedback {
                                ui.label(
                                    RichText::new(msg)
                                        .size(12.0)
                                        .color(if *ok { pal.success } else { pal.error }),
                                );
                            }
                        });
                    });
                true
            }
            FirewallStatus::UfwActive | FirewallStatus::FirewalldActive => {
                let fw_name = self.firewall_status.name();
                let cmd = self
                    .firewall_status
                    .allow_command(tcp_port, udp_port)
                    .unwrap_or_default();
                Frame::none()
                    .fill(pal.warning_bg)
                    .rounding(Rounding::same(12.0))
                    .stroke(Stroke::new(1.0_f32, pal.warning_fg))
                    .inner_margin(Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            RichText::new(format!(
                                "{fw_name} firewall detected — allow TCP {tcp_port} & UDP {udp_port} to pair:"
                            ))
                            .size(12.5)
                            .strong()
                            .color(pal.warning_fg),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if self.firewall_busy {
                                status_pill(
                                    ui,
                                    "Applying rules…",
                                    pal.bg_card_high,
                                    pal.text_muted,
                                );
                            } else {
                                if primary_btn(ui, pal, "Allow Ports").clicked() {
                                    self.spawn_firewall_fix(tcp_port, udp_port, ui.ctx().clone());
                                }
                                if secondary_btn(ui, pal, "Copy Command")
                                    .on_hover_text("Copied locally only (not synced to phones)")
                                    .clicked()
                                {
                                    let cmd_bg = cmd.clone();
                                    let st = self.state.clone();
                                    let ctx_bg = ui.ctx().clone();
                                    let _ = std::thread::Builder::new()
                                        .name("litelink-copy-fw".to_string())
                                        .spawn(move || {
                                            match crate::clipboard::write_local_clipboard_only(&cmd_bg)
                                            {
                                                Ok(()) => st.push_activity(
                                                    "Copied firewall allow command locally",
                                                ),
                                                Err(err) => st.push_activity(format!(
                                                    "Failed to copy command: {err}"
                                                )),
                                            }
                                            ctx_bg.request_repaint();
                                        });
                                }
                                if secondary_btn(ui, pal, "Re-check").clicked() {
                                    self.spawn_firewall_check(tcp_port, udp_port, ui.ctx().clone());
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(&cmd)
                                .monospace()
                                .size(11.5)
                                .color(pal.text_primary),
                        );
                        if let Some((msg, ok)) = &self.firewall_feedback {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(msg)
                                    .size(12.0)
                                    .color(if *ok { pal.success } else { pal.error }),
                            );
                        }
                    });
                true
            }
        }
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
        if close_requested
            && !self.is_quitting
            && self.state.config().close_to_tray
            && self.tray_signals.is_some()
        {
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

    fn draw_pending_pairing_banner(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let pending: Vec<_> = self.state.with_lock(|d| {
            d.pending_pairings
                .values()
                .filter(|p| matches!(p.status, PairApprovalState::Pending))
                .cloned()
                .collect()
        });

        for req in pending {
            soft_card(pal, pal.bg_card, pal.accent, 18.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let narrow = ui.available_width() < 520.0;
                let draw_text = |ui: &mut egui::Ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Pairing request from {}", req.device_name))
                                .size(15.0)
                                .strong()
                                .color(pal.text_primary),
                        )
                        .wrap(),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Match code on your phone: {}",
                            req.verification_code
                        ))
                        .size(13.5)
                        .strong()
                        .color(pal.accent),
                    );
                };
                if narrow {
                    ui.vertical(|ui| {
                        draw_text(ui);
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if primary_btn(ui, pal, "Approve & Pair").clicked() {
                                self.state.approve_pairing(&req.request_id);
                            }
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
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        let info_w = (ui.available_width() - 220.0).max(120.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(info_w, 0.0),
                            Layout::top_down(Align::Min),
                            draw_text,
                        );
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
                }
            });
            ui.add_space(12.0);
        }
    }

    fn draw_nav_item(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        target: NavTab,
        label: &str,
        badge: Option<usize>,
        badge_color: Color32,
    ) {
        let selected = self.tab == target;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(84.0, 56.0), Sense::click());
        let p = ui.painter();

        let fill = if selected {
            pal.primary_container
        } else if resp.hovered() {
            pal.bg_card_high
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(rect, Rounding::same(14.0), fill);
        if resp.hovered() && !selected {
            p.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, pal.border));
        }

        let fg = if selected {
            pal.on_primary_container
        } else if resp.hovered() {
            pal.text_primary
        } else {
            pal.text_muted
        };

        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.center().x, rect.top() + 20.0),
            Vec2::splat(18.0),
        );
        paint_nav_icon_at(p, icon_rect, target, fg);
        p.text(
            egui::pos2(rect.center().x, rect.bottom() - 14.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.5),
            fg,
        );

        if let Some(count) = badge {
            let dot_center = egui::pos2(rect.right() - 14.0, rect.top() + 12.0);
            p.circle_filled(dot_center, 8.5, badge_color);
            p.text(
                dot_center,
                Align2::CENTER_CENTER,
                count.to_string(),
                FontId::proportional(10.0),
                pal.on_accent,
            );
        }

        let a11y_label = match badge {
            Some(count) => format!("{label} ({count} pending)"),
            None => label.to_string(),
        };
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &a11y_label)
        });
        let resp = resp.on_hover_text(&a11y_label);

        if resp.clicked() {
            self.tab = target;
        }
        ui.add_space(6.0);
    }

    fn draw_drop_overlay(&self, ctx: &egui::Context, pal: Palette, target_phone: Option<&str>) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        let rect = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("drop_overlay"),
        ));
        painter.rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(170));
        let inner = rect.shrink(28.0);
        painter.rect_stroke(
            inner,
            Rounding::same(20.0),
            Stroke::new(3.0_f32, pal.primary),
        );
        let msg = match target_phone {
            Some(name) => format!("Drop to send to {name}"),
            None => "Drop to queue file for your phone".to_string(),
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(24.0),
            Color32::WHITE,
        );
    }

    fn draw_splash_overlay(&self, ctx: &egui::Context, pal: Palette) {
        let elapsed = self.splash_started.elapsed().as_secs_f32();
        if elapsed >= SPLASH_DURATION_SECS {
            return;
        }
        ctx.request_repaint();
        let progress = (elapsed / SPLASH_DURATION_SECS).clamp(0.0, 1.0);
        // Hold full opacity for first 55%, then fade out smoothly
        let alpha = if progress < 0.55 {
            1.0
        } else {
            1.0 - ((progress - 0.55) / 0.45)
        };
        let a = (alpha * 255.0).round() as u8;
        let rect = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("splash_overlay"),
        ));
        let bg = Color32::from_rgba_unmultiplied(
            pal.bg_canvas.r(),
            pal.bg_canvas.g(),
            pal.bg_canvas.b(),
            a,
        );
        painter.rect_filled(rect, Rounding::ZERO, bg);
        let logo_rect = egui::Rect::from_center_size(
            rect.center() - Vec2::new(0.0, 22.0),
            Vec2::splat(64.0),
        );
        paint_logo_mark(&painter, logo_rect);
        painter.text(
            rect.center() + Vec2::new(0.0, 32.0),
            Align2::CENTER_CENTER,
            "LiteLink",
            FontId::proportional(26.0),
            Color32::from_rgba_unmultiplied(
                pal.text_primary.r(),
                pal.text_primary.g(),
                pal.text_primary.b(),
                a,
            ),
        );
        painter.text(
            rect.center() + Vec2::new(0.0, 56.0),
            Align2::CENTER_CENTER,
            "Local-first desktop & Android sync",
            FontId::proportional(13.0),
            Color32::from_rgba_unmultiplied(
                pal.text_muted.r(),
                pal.text_muted.g(),
                pal.text_muted.b(),
                a,
            ),
        );
    }
}

impl eframe::App for LiteLinkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        pump_tray_events();
        self.handle_tray_and_close(ctx);
        self.poll_firewall_updates();
        ctx.request_repaint_after(Duration::from_millis(if self.window_hidden {
            if cfg!(target_os = "windows") {
                5000
            } else {
                500
            }
        } else {
            250
        }));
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
        let (pending_count, connected_count, primary_phone_name, status_msg, transfers) =
            self.state.with_lock(|d| {
                let pending = d
                    .pending_pairings
                    .values()
                    .filter(|p| matches!(p.status, PairApprovalState::Pending))
                    .count();
                let phone = d
                    .clients
                    .values()
                    .max_by_key(|c| c.conn_id)
                    .map(|c| c.name.clone());
                let transfers: Vec<_> = d.active_transfers.values().cloned().collect();
                (
                    pending,
                    d.clients.len(),
                    phone,
                    d.last_status_message.clone(),
                    transfers,
                )
            });

        // If first-run onboarding is active, render clean full-screen wizard
        if self.show_onboarding {
            egui::CentralPanel::default()
                .frame(Frame::none().fill(pal.bg_canvas).inner_margin(Margin::same(24.0)))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("onboarding_scroll")
                        .show(ui, |ui| {
                            self.draw_onboarding(ui, pal, ctx);
                        });
                });
            self.draw_splash_overlay(ctx, pal);
            return;
        }

        // Airy 104px Full-Height Left Navigation Rail (declared FIRST so it spans top-to-bottom)
        egui::SidePanel::left("nav_rail")
            .exact_width(104.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(pal.bg_rail)
                    .inner_margin(Margin::symmetric(10.0, 22.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    draw_logo_mark(ui, 46.0);
                });
                ui.add_space(22.0);

                self.draw_nav_item(ui, pal, NavTab::Home, "Home", None, pal.primary_container);
                self.draw_nav_item(
                    ui,
                    pal,
                    NavTab::Connect,
                    "Connect",
                    (pending_count > 0).then_some(pending_count),
                    pal.accent,
                );
                self.draw_nav_item(ui, pal, NavTab::Files, "Files", None, pal.primary_container);
                self.draw_nav_item(
                    ui,
                    pal,
                    NavTab::Settings,
                    "Settings",
                    None,
                    pal.primary_container,
                );
                self.draw_nav_item(ui, pal, NavTab::About, "About", None, pal.primary_container);

                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    if draw_theme_toggle_circle(ui, pal).clicked() {
                        let next = if pal.is_dark { "light" } else { "dark" };
                        self.set_theme_id(ctx, next);
                    }
                });
            });

        // Slim Bottom Live Status Strip (spans workspace area beside the full-height left rail)
        egui::TopBottomPanel::bottom("status_strip")
            .frame(
                Frame::none()
                    .fill(pal.bg_canvas)
                    .inner_margin(Margin::symmetric(28.0, 8.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                for t in &transfers {
                    ui.horizontal_wrapped(|ui| {
                        let dir_label = if t.direction == "sending" {
                            "Sending"
                        } else {
                            "Receiving"
                        };
                        let avail = ui.available_width();
                        let bar_w = (avail * 0.25).clamp(72.0, 180.0);
                        let name_chars = if avail < 520.0 { 20 } else { 34 };
                        ui.label(
                            RichText::new(format!(
                                "{dir_label}: {}",
                                truncate_middle(&t.file_name, name_chars)
                            ))
                            .size(12.0)
                            .strong()
                            .color(pal.text_primary),
                        )
                        .on_hover_text(&t.file_name);

                        match t.total_bytes {
                            Some(total) if total > 0 => {
                                let p = (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0);
                                pill_progress_bar(ui, pal, p, bar_w, 8.0, pal.primary_container);
                                ui.label(
                                    RichText::new(format!(
                                        "{:.0}%  •  {} / {}",
                                        p * 100.0,
                                        format_bytes(t.transferred_bytes),
                                        format_bytes(total)
                                    ))
                                    .size(11.5)
                                    .monospace()
                                    .color(pal.text_muted),
                                );
                            }
                            _ => {
                                draw_indeterminate_bar(ui, pal, Vec2::new(bar_w, 8.0));
                                ui.label(
                                    RichText::new(format!(
                                        "{} sent…",
                                        format_bytes(t.transferred_bytes)
                                    ))
                                    .size(11.5)
                                    .monospace()
                                    .color(pal.text_muted),
                                );
                            }
                        }
                        if pill_small_btn(ui, pal, "Cancel").clicked() {
                            if let Some((name, transfer_id)) =
                                self.state.cancel_transfer_with_meta(t.id)
                            {
                                self.state.broadcast(
                                    litelink_core::protocol::ServerMessage::CancelTransfer {
                                        file_name: name,
                                        transfer_id,
                                    },
                                );
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    let dot = if connected_count > 0 {
                        pal.success
                    } else {
                        pal.accent
                    };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&status_msg).size(11.5).color(pal.text_muted),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&status_msg);
                });
            });

        // Central Fluid Content Area
        egui::CentralPanel::default()
            .frame(Frame::none().fill(pal.bg_canvas).inner_margin(Margin::symmetric(28.0, 22.0)))
            .show(ctx, |ui| {
                if self.tab != NavTab::Home {
                    ui.horizontal(|ui| {
                        if secondary_btn(ui, pal, "← Home").clicked() {
                            self.tab = NavTab::Home;
                        }
                    });
                    ui.add_space(12.0);
                }
                egui::ScrollArea::vertical()
                    .id_salt("main_content_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Small right gutter so scrollbar never hugs card borders
                        ui.set_max_width((ui.available_width() - 8.0).max(200.0));
                        self.draw_pending_pairing_banner(ui, pal);
                        match self.tab {
                            NavTab::Home => self.draw_home(ui, pal, ctx),
                            NavTab::Connect => self.draw_connect(ui, pal),
                            NavTab::Files => self.draw_files(ui, pal),
                            NavTab::Settings => self.draw_settings(ui, pal, ctx),
                            NavTab::About => self.draw_about(ui, pal),
                        }
                    });
            });

        self.draw_drop_overlay(ctx, pal, primary_phone_name.as_deref());
        self.draw_splash_overlay(ctx, pal);
    }
}
