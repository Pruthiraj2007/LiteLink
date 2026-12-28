mod about;
mod app_info;
mod connect;
mod files;
mod home;
mod onboarding;
mod settings;
mod theme;

use std::sync::atomic::Ordering;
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

use app_info::{detect_firewall, FirewallStatus};
use settings::SettingsTab;
use theme::{
    apply_theme, current_os_name, draw_indeterminate_bar, draw_logo_mark, draw_nav_icon,
    icon_btn_about, icon_btn_refresh, paint_logo_mark, primary_btn, secondary_btn, squircle_card,
    status_pill, truncate_middle, NavTab, Palette, THEME_OPTIONS,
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
    pub(super) clipboard_filter: String,
    pub(super) clipboard_clear_confirm_until: Option<Instant>,
    pub(super) device_name_draft: String,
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
            "dark".to_string()
        };
        let pal = Palette::from_id(&theme_id);
        apply_theme(&cc.egui_ctx, pal);
        crate::single_instance::register_egui_context(cc.egui_ctx.clone());

        let show_onboarding = !cfg.onboarding_completed;
        let firewall_status = detect_firewall();

        let mut app = Self {
            state,
            tray_signals,
            rt_handle,
            tab: NavTab::Home,
            settings_tab: SettingsTab::Appearance,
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
            show_onboarding,
            onboarding_step: 0,
            firewall_status,
            splash_started: Instant::now(),
            is_quitting: false,
            window_hidden: false,
        };
        app.refresh_qr_if_needed();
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

    pub(super) fn refresh_status(&mut self) {
        let st_ip = self.state.clone();
        self.rt_handle.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || st_ip.refresh_lan_ip()).await;
        });
        self.state.broadcast(crate::power::read_pc_telemetry());
        let st_wifi = self.state.clone();
        self.rt_handle.spawn(async move {
            scan_wifi_subnet(st_wifi).await;
        });
        let st_bt = self.state.clone();
        std::thread::spawn(move || scan_bluetooth_now(&st_bt, false));
        self.home_refresh_until = Some(Instant::now() + Duration::from_secs(3));
        self.state
            .push_activity("Refreshed LAN IP, Wi-Fi & Bluetooth status");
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
            squircle_card(pal.bg_card, pal.accent, 16.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("Pairing request from {}", req.device_name))
                                .size(15.0)
                                .strong()
                                .color(pal.text_primary),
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
        let fill = if selected {
            pal.primary_container
        } else {
            Color32::TRANSPARENT
        };
        let icon_fg = if selected {
            Color32::WHITE
        } else {
            pal.text_muted
        };
        let text_fg = if selected {
            Color32::WHITE
        } else {
            pal.text_primary
        };

        let resp = Frame::none()
            .fill(fill)
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    draw_nav_icon(ui, target, icon_fg);
                    ui.add_space(6.0);
                    ui.label(RichText::new(label).size(13.5).strong().color(text_fg));
                    if let Some(count) = badge {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let bfg = if selected {
                                Color32::WHITE
                            } else {
                                pal.text_primary
                            };
                            let bbg = if selected {
                                Color32::from_black_alpha(60)
                            } else {
                                badge_color
                            };
                            status_pill(ui, &count.to_string(), bbg, bfg);
                        });
                    }
                });
            })
            .response
            .interact(Sense::click());

        if resp.clicked() {
            self.tab = target;
        }
        ui.add_space(3.0);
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
        ctx.request_repaint_after(Duration::from_millis(if self.window_hidden {
            500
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
                let phone = d.clients.values().next().map(|c| c.name.clone());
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

        // Top InkMD-style Header Bar: Logo, Title, Connection Pill, single Refresh, About
        egui::TopBottomPanel::top("top_status_bar")
            .frame(
                Frame::none()
                    .fill(pal.bg_rail)
                    .inner_margin(Margin::symmetric(16.0, 10.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    draw_logo_mark(ui, 28.0);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("LiteLink")
                            .size(16.5)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.add_space(10.0);
                    if let Some(ref name) = primary_phone_name {
                        status_pill(
                            ui,
                            &format!("● {name}"),
                            pal.success_container,
                            pal.success,
                        );
                    } else {
                        status_pill(ui, "● Waiting for phone", pal.bg_card_high, pal.text_muted);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_btn_about(ui, pal, self.tab == NavTab::About).clicked() {
                            self.tab = NavTab::About;
                        }
                        let spinning = self
                            .home_refresh_until
                            .map(|t| Instant::now() < t)
                            .unwrap_or(false);
                        if icon_btn_refresh(ui, pal, spinning).clicked() {
                            self.refresh_status();
                        }
                    });
                });
            });

        // Bottom live status strip
        egui::TopBottomPanel::bottom("status_strip")
            .frame(
                Frame::none()
                    .fill(pal.bg_rail)
                    .inner_margin(Margin::symmetric(16.0, 8.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                for t in &transfers {
                    ui.horizontal(|ui| {
                        let dir_label = if t.direction == "sending" {
                            "Sending"
                        } else {
                            "Receiving"
                        };
                        ui.label(
                            RichText::new(format!(
                                "{dir_label}: {}",
                                truncate_middle(&t.file_name, 34)
                            ))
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
                                        .desired_height(9.0)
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
                                draw_indeterminate_bar(ui, pal, Vec2::new(180.0, 9.0));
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

        // Slim Left Navigation Rail (Home, Connect, Files, Settings, About)
        egui::SidePanel::left("nav_rail")
            .exact_width(196.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(pal.bg_rail)
                    .inner_margin(Margin::symmetric(12.0, 14.0))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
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

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    let cfg = self.state.config();
                    let host_text = format!("{} • {}", cfg.device_name, self.state.lan_ip());
                    ui.add(
                        egui::Label::new(
                            RichText::new(&host_text).size(11.0).color(pal.text_muted),
                        )
                        .truncate(),
                    )
                    .on_hover_text(host_text);
                    ui.label(
                        RichText::new(format!("{} • Android", current_os_name()))
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                });
            });

        // Central Fluid Content Area
        egui::CentralPanel::default()
            .frame(Frame::none().fill(pal.bg_canvas).inner_margin(Margin::same(22.0)))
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
