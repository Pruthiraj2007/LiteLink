use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui::{
    self, Align, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Stroke, Vec2,
};
use litelink_core::format_bytes;
use litelink_core::protocol::ServerMessage;

use crate::autostart::set_start_with_windows;
use crate::bluetooth::scan_bluetooth_now;
use crate::clipboard::write_system_clipboard;
use crate::discovery::scan_wifi_subnet;
use crate::state::{unix_now, AppState, ConnectedDevice, PairApprovalState};
use crate::tray::TraySignals;

const BG_CANVAS: Color32 = Color32::from_rgb(12, 16, 24);
const BG_RAIL: Color32 = Color32::from_rgb(16, 21, 32);
const BG_CARD: Color32 = Color32::from_rgb(21, 27, 40);
const BG_CARD_ALT: Color32 = Color32::from_rgb(26, 33, 49);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(38, 47, 68);
const ACCENT: Color32 = Color32::from_rgb(79, 140, 255);
const ACCENT_SOFT: Color32 = Color32::from_rgb(29, 49, 88);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(238, 242, 250);
const TEXT_MUTED: Color32 = Color32::from_rgb(142, 156, 182);
const GREEN: Color32 = Color32::from_rgb(46, 204, 113);
const AMBER: Color32 = Color32::from_rgb(245, 158, 11);
const RED: Color32 = Color32::from_rgb(239, 68, 68);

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
    clipboard_filter: String,
    device_name_draft: String,
    manual_ip_draft: String,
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
        apply_ecosystem_theme(&cc.egui_ctx);
        let device_name_draft = state.config().device_name;
        Self {
            state,
            tray_signals,
            rt_handle,
            tab: NavTab::Home,
            clipboard_filter: String::new(),
            device_name_draft,
            manual_ip_draft: String::new(),
            is_quitting: false,
            window_hidden: false,
        }
    }

    fn handle_tray_and_close(&mut self, ctx: &egui::Context) {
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
        self.handle_tray_and_close(ctx);
        // Very low idle polling cadence keeps CPU near 0% and memory flat.
        ctx.request_repaint_after(Duration::from_millis(if self.window_hidden { 1500 } else { 400 }));
        if self.window_hidden {
            return;
        }
        self.handle_dropped_files(ctx);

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

        // Left navigation rail
        egui::SidePanel::left("nav_rail")
            .exact_width(184.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(BG_RAIL)
                    .inner_margin(Margin::symmetric(12.0, 16.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                self.draw_brand_header(ui, connected_count);
                ui.add_space(18.0);

                self.nav_button(ui, NavTab::Home, "Home", None, ACCENT);
                self.nav_button(
                    ui,
                    NavTab::Notifications,
                    "Notifications",
                    (notif_count > 0).then_some(notif_count),
                    ACCENT,
                );
                self.nav_button(ui, NavTab::Files, "Files & Sync", None, ACCENT);
                self.nav_button(ui, NavTab::Clipboard, "Clipboard", None, ACCENT);
                self.nav_button(
                    ui,
                    NavTab::Devices,
                    "Devices",
                    (pending_count > 0).then_some(pending_count),
                    AMBER,
                );
                self.nav_button(ui, NavTab::Settings, "Settings", None, ACCENT);

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    let cfg = self.state.config();
                    ui.label(
                        RichText::new(format!("PC • {}", cfg.device_name))
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                    ui.label(
                        RichText::new("LiteLink Ecosystem v0.2")
                            .size(11.0)
                            .color(Color32::from_rgb(95, 108, 132)),
                    );
                });
            });

        // Bottom live status / transfer bar
        egui::TopBottomPanel::bottom("status_strip")
            .frame(
                Frame::none()
                    .fill(BG_RAIL)
                    .inner_margin(Margin::symmetric(16.0, 7.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                if !transfers.is_empty() {
                    for t in &transfers {
                        let p = match t.total_bytes {
                            Some(total) if total > 0 => {
                                (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0)
                            }
                            _ => 0.4,
                        };
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{} {}", t.direction, t.file_name))
                                    .size(12.0)
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add(egui::ProgressBar::new(p).desired_width(180.0).show_percentage());
                        });
                    }
                }
                ui.horizontal(|ui| {
                    let dot_color = if connected_count > 0 { GREEN } else { AMBER };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.6, dot_color);
                    ui.label(RichText::new(status_msg).size(12.0).color(TEXT_MUTED));
                });
            });

        // Main content workspace
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG_CANVAS).inner_margin(Margin::same(20.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.draw_pending_pairing_banner(ui);
                    match self.tab {
                        NavTab::Home => self.draw_home(ui),
                        NavTab::Notifications => self.draw_notifications(ui),
                        NavTab::Files => self.draw_files(ui),
                        NavTab::Clipboard => self.draw_clipboard(ui),
                        NavTab::Devices => self.draw_devices(ui),
                        NavTab::Settings => self.draw_settings(ui),
                    }
                });
            });
    }
}

impl LiteLinkApp {
    fn draw_brand_header(&self, ui: &mut egui::Ui, connected_count: usize) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, Rounding::same(8.0), ACCENT);
            painter.circle_stroke(rect.center(), 8.0, Stroke::new(2.0_f32, Color32::WHITE));
            painter.circle_filled(rect.center(), 2.8, Color32::WHITE);

            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("LiteLink").size(16.0).strong().color(TEXT_PRIMARY));
                let status = if connected_count > 0 {
                    RichText::new(format!("{connected_count} synced")).size(11.0).color(GREEN)
                } else {
                    RichText::new("Standby").size(11.0).color(TEXT_MUTED)
                };
                ui.label(status);
            });
        });
    }

    fn nav_button(
        &mut self,
        ui: &mut egui::Ui,
        target: NavTab,
        label: &str,
        badge: Option<usize>,
        badge_color: Color32,
    ) {
        let selected = self.tab == target;
        let fill = if selected { ACCENT_SOFT } else { Color32::TRANSPARENT };
        let fg = if selected { TEXT_PRIMARY } else { TEXT_MUTED };

        let frame = Frame::none()
            .fill(fill)
            .rounding(Rounding::same(9.0))
            .inner_margin(Margin::symmetric(12.0, 9.0));

        let resp = frame
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).size(13.5).color(fg).strong());
                    if let Some(count) = badge {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            Frame::none()
                                .fill(badge_color)
                                .rounding(Rounding::same(99.0))
                                .inner_margin(Margin::symmetric(7.0, 1.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(count.to_string())
                                            .size(11.0)
                                            .color(Color32::WHITE)
                                            .strong(),
                                    );
                                });
                        });
                    }
                });
            })
            .response
            .interact(egui::Sense::click());

        if resp.clicked() {
            self.tab = target;
        }
        ui.add_space(4.0);
    }

    fn draw_pending_pairing_banner(&mut self, ui: &mut egui::Ui) {
        let pending: Vec<_> = self.state.with_lock(|d| {
            d.pending_pairings
                .values()
                .filter(|p| matches!(p.status, PairApprovalState::Pending))
                .cloned()
                .collect()
        });

        for req in pending {
            card_frame(BG_CARD_ALT, AMBER).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("New device wants to join: {}", req.device_name))
                                .size(14.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Verify this 6-digit code matches your phone: {}",
                                req.verification_code
                            ))
                            .size(13.0)
                            .color(AMBER),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("Reject").color(RED)).clicked() {
                            self.state.reject_pairing(&req.request_id);
                        }
                        if primary_button(ui, "Approve & Pair").clicked() {
                            self.state.approve_pairing(&req.request_id);
                        }
                    });
                });
            });
            ui.add_space(12.0);
        }
    }

    fn draw_home(&mut self, ui: &mut egui::Ui) {
        let (clients, paired_count, recent_activity, cfg) = self.state.with_lock(|d| {
            let clients: Vec<_> = d.clients.values().cloned().collect();
            let log: Vec<_> = d.activity_log.iter().take(6).cloned().collect();
            (clients, d.config.paired_devices.len(), log, d.config.clone())
        });

        ui.label(RichText::new("Ecosystem Hub").size(22.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Automatic background sync across your paired phone and PC.")
                .size(13.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(16.0);

        if let Some(dev) = clients.first() {
            self.draw_connected_hero_card(ui, dev);
        } else {
            card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if paired_count == 0 {
                            "No phone paired yet"
                        } else {
                            "Waiting for your paired phone to come online"
                        })
                        .size(16.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(if paired_count == 0 {
                            "Open the LiteLink companion app on your Android phone (same Wi-Fi). It discovers this PC automatically — just approve the 6-digit match code once and it stays synced forever."
                        } else {
                            "As soon as your phone joins the same Wi-Fi network, LiteLink reconnects automatically in the background."
                        })
                        .size(13.0)
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(10.0);
                    if ui.button("Open Devices").clicked() {
                        self.tab = NavTab::Devices;
                    }
                });
            });
        }

        ui.add_space(14.0);

        // Quick sync controls grid
        ui.columns(3, |cols| {
            card_frame(BG_CARD, BORDER_SUBTLE).show(&mut cols[0], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Clipboard Sync").size(13.0).strong().color(TEXT_PRIMARY));
                ui.label(
                    RichText::new(if cfg.auto_sync_clipboard { "Live" } else { "Paused" })
                        .size(12.0)
                        .color(if cfg.auto_sync_clipboard { GREEN } else { TEXT_MUTED }),
                );
                ui.add_space(6.0);
                if ui
                    .button(if cfg.auto_sync_clipboard { "Pause" } else { "Resume" })
                    .clicked()
                {
                    self.state.set_auto_sync_clipboard(!cfg.auto_sync_clipboard);
                }
            });

            card_frame(BG_CARD, BORDER_SUBTLE).show(&mut cols[1], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Auto-Sync Folder").size(13.0).strong().color(TEXT_PRIMARY));
                ui.label(
                    RichText::new(if cfg.watch_outbox_folder { "Watching Outbox" } else { "Off" })
                        .size(12.0)
                        .color(if cfg.watch_outbox_folder { GREEN } else { TEXT_MUTED }),
                );
                ui.add_space(6.0);
                if ui.button("Open Outbox").clicked() {
                    let _ = open::that(&cfg.outbox_dir);
                }
            });

            card_frame(BG_CARD, BORDER_SUBTLE).show(&mut cols[2], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Quick Drop").size(13.0).strong().color(TEXT_PRIMARY));
                ui.label(
                    RichText::new("Drag any file onto window")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
                ui.add_space(6.0);
                if ui.button("Pick File…").clicked() {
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

        // Activity feed
        card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Recent Activity").size(14.0).strong().color(TEXT_PRIMARY));
            ui.add_space(6.0);
            for line in recent_activity {
                ui.label(RichText::new(format!("• {line}")).size(12.5).color(TEXT_MUTED));
            }
        });
    }

    fn draw_connected_hero_card(&mut self, ui: &mut egui::Ui, dev: &ConnectedDevice) {
        card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                // Simple vector phone silhouette
                let (phone_rect, _) = ui.allocate_exact_size(Vec2::new(38.0, 66.0), egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(phone_rect, Rounding::same(7.0), BG_CARD_ALT);
                p.rect_stroke(phone_rect, Rounding::same(7.0), Stroke::new(1.5_f32, ACCENT));
                p.line_segment(
                    [
                        egui::pos2(phone_rect.center().x - 6.0, phone_rect.bottom() - 7.0),
                        egui::pos2(phone_rect.center().x + 6.0, phone_rect.bottom() - 7.0),
                    ],
                    Stroke::new(1.5_f32, TEXT_MUTED),
                );

                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&dev.name).size(18.0).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new("Online").size(12.0).color(GREEN).strong());
                    });
                    let subtitle = if dev.model.is_empty() {
                        format!("{} • {}", dev.platform, dev.addr)
                    } else {
                        format!("{} • {}", dev.model, dev.addr)
                    };
                    ui.label(RichText::new(subtitle).size(12.5).color(TEXT_MUTED));

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if let Some(pct) = dev.telemetry.battery_percent {
                            let color = if dev.telemetry.is_charging {
                                GREEN
                            } else if pct <= 20 {
                                RED
                            } else {
                                TEXT_PRIMARY
                            };
                            let suffix = if dev.telemetry.is_charging { " (Charging)" } else { "" };
                            ui.label(RichText::new(format!("Battery: {pct}%{suffix}")).size(12.5).color(color));
                        }
                        if let Some(ssid) = &dev.telemetry.wifi_ssid {
                            if !ssid.is_empty() {
                                ui.label(RichText::new(format!("• Wi-Fi: {ssid}")).size(12.5).color(TEXT_MUTED));
                            }
                        }
                    });
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "Ring Phone").clicked() {
                        self.state.broadcast(ServerMessage::RingPhone);
                        self.state.push_activity(format!("Ringing {}", dev.name));
                    }
                    if ui.button("Sync Clipboard Now").clicked() {
                        self.state.broadcast(ServerMessage::RequestClipboardPush);
                    }
                });
            });

            if !dev.media.title.is_empty() {
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&dev.media.title).size(13.5).strong().color(TEXT_PRIMARY));
                        if !dev.media.artist.is_empty() {
                            ui.label(RichText::new(&dev.media.artist).size(12.0).color(TEXT_MUTED));
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for (label, action) in [
                            ("Vol+", "vol_up"),
                            ("Vol-", "vol_down"),
                            ("Next", "next"),
                            (if dev.media.playing { "Pause" } else { "Play" }, "play_pause"),
                            ("Prev", "prev"),
                        ] {
                            if ui.button(label).clicked() {
                                self.state.broadcast(ServerMessage::MediaCommand {
                                    action: action.to_string(),
                                });
                            }
                        }
                    });
                });
            }
        });
    }

    fn draw_notifications(&mut self, ui: &mut egui::Ui) {
        let notifs = self
            .state
            .with_lock(|d| d.notifications.iter().cloned().collect::<Vec<_>>());

        ui.horizontal(|ui| {
            ui.label(RichText::new("Notifications").size(22.0).strong().color(TEXT_PRIMARY));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !notifs.is_empty() && ui.button("Dismiss All").clicked() {
                    self.state.dismiss_all_notifications();
                }
            });
        });
        ui.label(
            RichText::new("Mirrored live from your phone. Dismissing here also clears it on Android.")
                .size(13.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(14.0);

        if notifs.is_empty() {
            card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("All caught up — no active phone notifications.").color(TEXT_MUTED));
            });
            return;
        }

        for n in notifs {
            card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&n.app).size(12.0).strong().color(ACCENT));
                            ui.label(RichText::new(relative_age(n.timestamp_unix)).size(11.0).color(TEXT_MUTED));
                        });
                        ui.label(RichText::new(&n.title).size(14.0).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new(&n.body).size(13.0).color(TEXT_MUTED));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Dismiss").clicked() {
                            self.state.dismiss_notification(&n.id, true);
                        }
                        if ui.small_button("Mute App").clicked() {
                            self.state.toggle_muted_app(&n.app);
                            self.state.dismiss_notification(&n.id, false);
                        }
                    });
                });
            });
            ui.add_space(8.0);
        }
    }

    fn draw_files(&mut self, ui: &mut egui::Ui) {
        let cfg = self.state.config();
        ui.label(RichText::new("Files & Sync").size(22.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Zero-buffer 64 KB streaming directly between disk and phone.")
                .size(13.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(14.0);

        card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                if primary_button(ui, "Send File to Phone…").clicked() {
                    if let Some(paths) = rfd::FileDialog::new().pick_files() {
                        for p in paths {
                            let _ = self.state.offer_file(p, true);
                        }
                    }
                }
                if ui.button("Open Outbox (Auto-Sync)").clicked() {
                    let _ = open::that(&cfg.outbox_dir);
                }
                if ui.button("Open Downloads").clicked() {
                    let _ = open::that(&cfg.download_dir);
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Drop files into {} to send automatically, or drag onto this window.", cfg.outbox_dir))
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
        });

        ui.add_space(14.0);
        ui.label(RichText::new("Outgoing Queue").size(15.0).strong().color(TEXT_PRIMARY));
        ui.add_space(6.0);
        let offered = self.state.offered_files_list();
        if offered.is_empty() {
            ui.label(RichText::new("No outgoing files right now.").color(TEXT_MUTED));
        } else {
            let mut remove_id = None;
            for f in offered {
                card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&f.name).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new(format_bytes(f.size)).size(12.0).color(TEXT_MUTED));
                        if f.auto_send {
                            ui.label(RichText::new("auto").size(11.0).color(ACCENT));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Remove").clicked() {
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

        ui.add_space(14.0);
        ui.label(RichText::new("Received from Phone").size(15.0).strong().color(TEXT_PRIMARY));
        ui.add_space(6.0);
        let received = self
            .state
            .with_lock(|d| d.received_files.iter().cloned().collect::<Vec<_>>());
        if received.is_empty() {
            ui.label(RichText::new("No received files yet.").color(TEXT_MUTED));
        } else {
            for f in received {
                card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&f.name).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new(format_bytes(f.size)).size(12.0).color(TEXT_MUTED));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Open").clicked() {
                                let _ = open::that(&f.saved_path);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        }
    }

    fn draw_clipboard(&mut self, ui: &mut egui::Ui) {
        let auto_sync = self.state.config().auto_sync_clipboard;
        ui.label(RichText::new("Clipboard").size(22.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Automatically synced in the background with echo-loop suppression.")
                .size(13.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            let mut toggle = auto_sync;
            if ui.checkbox(&mut toggle, "Auto-sync clipboard").changed() {
                self.state.set_auto_sync_clipboard(toggle);
            }
            ui.add_space(12.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.clipboard_filter)
                    .hint_text("Filter history…")
                    .desired_width(200.0),
            );
            if ui.button("Clear History").clicked() {
                self.state.with_lock(|d| d.clipboard_history.clear());
            }
        });
        ui.add_space(12.0);

        let filter = self.clipboard_filter.to_ascii_lowercase();
        let history = self
            .state
            .with_lock(|d| d.clipboard_history.iter().cloned().collect::<Vec<_>>());
        if history.is_empty() {
            ui.label(RichText::new("Copy text on either device to see it appear here.").color(TEXT_MUTED));
            return;
        }

        for entry in history {
            if !filter.is_empty() && !entry.text.to_ascii_lowercase().contains(&filter) {
                continue;
            }
            card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&entry.source).size(12.0).strong().color(ACCENT));
                    ui.label(RichText::new(relative_age(entry.timestamp_unix)).size(11.0).color(TEXT_MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Copy").clicked() {
                            let _ = write_system_clipboard(&entry.text);
                        }
                    });
                });
                let preview = if entry.text.chars().count() > 280 {
                    let s: String = entry.text.chars().take(280).collect();
                    format!("{s}…")
                } else {
                    entry.text.clone()
                };
                ui.label(RichText::new(preview).color(TEXT_PRIMARY));
            });
            ui.add_space(6.0);
        }
    }

    fn draw_devices(&mut self, ui: &mut egui::Ui) {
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

        ui.label(RichText::new("Devices").size(22.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Auto-discovers phones via Bluetooth and Wi-Fi — pair once, stay connected.")
                .size(13.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(10.0);

        // Quick action bar + PC address info
        card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                if primary_button(ui, "Scan Bluetooth").clicked() {
                    let st = self.state.clone();
                    std::thread::spawn(move || scan_bluetooth_now(&st, true));
                    self.state.push_activity("Scanning nearby Bluetooth devices…");
                }
                if ui.button("Scan Wi-Fi Subnet").clicked() {
                    let st = self.state.clone();
                    self.rt_handle.spawn(async move {
                        scan_wifi_subnet(st).await;
                    });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("This PC: {lan_ip}:{port}"))
                            .size(12.0)
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Tip: If Wi-Fi doesn't find your phone, check that your Wi-Fi network is set to Private in Windows Settings (Public blocks broadcast discovery).")
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        });
        ui.add_space(14.0);

        // Bluetooth section (shows paired/connected phones immediately via Windows bthprops.cpl)
        ui.label(RichText::new("Nearby via Bluetooth").size(15.0).strong().color(TEXT_PRIMARY));
        ui.add_space(6.0);
        if bt_devices.is_empty() {
            card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("No Bluetooth devices detected yet. Turn on Bluetooth and click Scan Bluetooth.")
                        .color(TEXT_MUTED),
                );
            });
        } else {
            for bt in &bt_devices {
                card_frame(BG_CARD, if bt.is_phone { ACCENT } else { BORDER_SUBTLE }).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&bt.name).size(14.0).strong().color(TEXT_PRIMARY));
                                if bt.is_phone {
                                    ui.label(RichText::new("Phone").size(11.0).color(ACCENT).strong());
                                }
                                let (st_label, st_col) = if bt.connected {
                                    ("Connected", GREEN)
                                } else if bt.paired {
                                    ("Paired", AMBER)
                                } else {
                                    ("Nearby", TEXT_MUTED)
                                };
                                ui.label(RichText::new(st_label).size(11.5).color(st_col));
                            });
                            ui.label(
                                RichText::new(format!("Bluetooth • {}", bt.address))
                                    .size(11.5)
                                    .monospace()
                                    .color(TEXT_MUTED),
                            );
                        });
                    });
                });
                ui.add_space(6.0);
            }
        }
        ui.add_space(14.0);

        ui.label(RichText::new("Paired Ecosystem Devices").size(15.0).strong().color(TEXT_PRIMARY));
        ui.add_space(6.0);
        if paired.is_empty() {
            card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("No paired devices yet. Open LiteLink on your Android phone and tap this PC to send a pairing request.")
                        .color(TEXT_MUTED),
                );
            });
        } else {
            let mut to_unpair = None;
            for dev in paired {
                let is_online = online_ids.iter().any(|id| id == &dev.device_id);
                card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&dev.name).size(14.5).strong().color(TEXT_PRIMARY));
                                ui.label(
                                    RichText::new(if is_online { "Connected" } else { "Offline" })
                                        .size(12.0)
                                        .color(if is_online { GREEN } else { TEXT_MUTED }),
                                );
                            });
                            let sub = if dev.model.is_empty() {
                                dev.platform.clone()
                            } else {
                                format!("{} • {}", dev.model, dev.platform)
                            };
                            ui.label(RichText::new(sub).size(12.0).color(TEXT_MUTED));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button(RichText::new("Unpair").color(RED)).clicked() {
                                to_unpair = Some(dev.device_id.clone());
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
            if let Some(id) = to_unpair {
                self.state.remove_paired_device(&id);
            }
        }

        ui.add_space(16.0);
        ui.label(RichText::new("Nearby on Wi-Fi").size(15.0).strong().color(TEXT_PRIMARY));
        ui.add_space(6.0);
        if discovered.is_empty() {
            ui.label(
                RichText::new("Scanning local network via UDP port 47891 (both 255.255.255.255 and subnet broadcast)…")
                    .size(12.5)
                    .color(TEXT_MUTED),
            );
        } else {
            for dev in discovered {
                card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&dev.name).strong().color(TEXT_PRIMARY));
                        ui.label(
                            RichText::new(format!("{} • {}:{}", dev.platform, dev.ip, dev.port))
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    });
                });
                ui.add_space(6.0);
            }
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Manual IP:").size(12.5).color(TEXT_MUTED));
            ui.add(
                egui::TextEdit::singleline(&mut self.manual_ip_draft)
                    .hint_text("e.g. 192.168.31.120")
                    .desired_width(160.0),
            );
            if ui.button("Add Device").clicked() && !self.manual_ip_draft.trim().is_empty() {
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
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        let mut cfg = self.state.config();
        ui.label(RichText::new("Settings").size(22.0).strong().color(TEXT_PRIMARY));
        ui.add_space(14.0);

        card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("PC Identity").size(14.0).strong().color(TEXT_PRIMARY));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Device name:");
                ui.text_edit_singleline(&mut self.device_name_draft);
                if ui.button("Save").clicked() && !self.device_name_draft.trim().is_empty() {
                    let new_name = self.device_name_draft.trim().to_string();
                    self.state.update_config(|c| c.device_name = new_name);
                    self.state.push_activity("Updated PC device name");
                }
            });
            ui.label(
                RichText::new(format!("Service port: {}  •  Discovery UDP: {}", cfg.port, litelink_core::DISCOVERY_PORT))
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
        });

        ui.add_space(12.0);
        card_frame(BG_CARD, BORDER_SUBTLE).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Sync & Behavior").size(14.0).strong().color(TEXT_PRIMARY));
            ui.add_space(6.0);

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
    }
}

fn card_frame(fill: Color32, stroke: Color32) -> Frame {
    Frame::none()
        .fill(fill)
        .rounding(Rounding::same(12.0))
        .stroke(Stroke::new(1.0_f32, stroke))
        .inner_margin(Margin::same(16.0))
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(ACCENT)
            .rounding(Rounding::same(8.0))
            .min_size(Vec2::new(0.0, 30.0)),
    )
}

fn relative_age(ts: u64) -> String {
    let diff = unix_now().saturating_sub(ts);
    if diff < 10 {
        "just now".to_string()
    } else if diff < 60 {
        format!("{diff}s ago")
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else {
        format!("{}h ago", diff / 3600)
    }
}

fn apply_ecosystem_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_CANVAS;
    visuals.panel_fill = BG_CANVAS;
    visuals.faint_bg_color = BG_CARD;
    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_fill = BG_CARD_ALT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 45, 68);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);
    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::proportional(13.5),
    );
    ctx.set_style(style);
}
