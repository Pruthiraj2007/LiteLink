use std::time::Instant;

use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, RichText, Rounding, Sense, Stroke, Vec2};
use litelink_core::format_bytes;
use litelink_core::protocol::{ClipboardEntry, PhoneNotification, ServerMessage};

use crate::state::{unix_now, ActiveTransfer, ConnectedDevice};
use crate::ui::app_info::FirewallStatus;
use crate::ui::theme::{
    draw_indeterminate_bar, draw_music_badge, file_type_badge, media_icon_btn, paint_dashed_rect,
    pill_progress_bar, pill_small_btn, primary_btn, relative_age, secondary_btn, soft_card,
    status_pill, truncate_middle, MediaIcon, NavTab, Palette, SPACE_LG, SPACE_MD, SPACE_SM,
};
use crate::ui::LiteLinkApp;

const ROW1_MIN_HEIGHT: f32 = 166.0;
const ROW2_MIN_HEIGHT: f32 = 224.0;

impl LiteLinkApp {
    pub(super) fn draw_home(&mut self, ui: &mut egui::Ui, pal: Palette, ctx: &egui::Context) {
        let (
            clients,
            paired_count,
            notifs,
            active_transfers,
            received,
            latest_clip,
            audio_feedback,
            cfg,
        ) = self.state.with_lock(|d| {
            let clients: Vec<_> = d.clients.values().cloned().collect();
            let notifs: Vec<_> = d.notifications.iter().take(3).cloned().collect();
            let transfers: Vec<_> = d.active_transfers.values().cloned().collect();
            let received: Vec<_> = d.received_files.iter().take(2).cloned().collect();
            let clip = d.clipboard_history.front().cloned();
            let af = d.last_audio_feedback.clone();
            (
                clients,
                d.config.paired_devices.len(),
                notifs,
                transfers,
                received,
                clip,
                af,
                d.config.clone(),
            )
        });

        let lan_ip = self.state.lan_ip();
        let spinning = self
            .home_refresh_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);

        // Spacious Soft-Depth / Airy Bento Header (strict 2-column horizontal bar)
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("LiteLink")
                        .size(28.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.label(
                    RichText::new(format!("{lan_ip}:{}  •  Local Wi-Fi", cfg.port))
                        .size(12.0)
                        .monospace()
                        .color(pal.text_muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let refresh_label = if spinning { "Refreshing…" } else { "Refresh" };
                if secondary_btn(ui, pal, refresh_label).clicked() {
                    self.refresh_status(ctx);
                }
                ui.add_space(4.0);
                match &self.firewall_status {
                    FirewallStatus::WindowsOk { is_public: false, .. }
                    | FirewallStatus::LinuxOk { .. }
                    | FirewallStatus::NoneOrInactive => {
                        status_pill(
                            ui,
                            "● Firewall OK",
                            pal.success_container,
                            pal.on_success_container,
                        );
                    }
                    FirewallStatus::WindowsOk { is_public: true, .. } => {
                        status_pill(
                            ui,
                            "● Public Wi-Fi",
                            pal.warning_bg,
                            pal.warning_fg,
                        );
                    }
                    FirewallStatus::Checking => {
                        status_pill(ui, "Checking…", pal.bg_card_high, pal.text_muted);
                    }
                    FirewallStatus::WindowsNeedsFix {
                        overly_broad: true, ..
                    } => {
                        status_pill(ui, "● Firewall Broad", pal.warning_bg, pal.warning_fg);
                    }
                    FirewallStatus::WindowsNeedsFix { .. }
                    | FirewallStatus::UfwActive
                    | FirewallStatus::FirewalldActive => {
                        status_pill(ui, "● Firewall Check", pal.warning_bg, pal.warning_fg);
                    }
                }
            });
        });

        ui.add_space(SPACE_MD + 4.0);

        // Non-blocking firewall banner when rules are missing/overly broad or on Public Wi-Fi
        let show_fw_banner = matches!(
            self.firewall_status,
            FirewallStatus::WindowsNeedsFix { .. }
                | FirewallStatus::WindowsOk {
                    is_public: true,
                    ..
                }
        ) || (cfg!(target_os = "linux")
            && paired_count == 0
            && matches!(
                self.firewall_status,
                FirewallStatus::UfwActive | FirewallStatus::FirewalldActive
            ));
        if show_fw_banner
            && self.draw_firewall_banner(ui, pal, cfg.port, litelink_core::DISCOVERY_PORT, false)
        {
            ui.add_space(SPACE_MD);
        }

        let primary_dev = clients.first().cloned();
        let avail = ui.available_width();

        // Row 1: Calm Hero Tile + Soft Media Playback Tile (matched heights, exact width sum)
        if avail >= 740.0 {
            let gap = 20.0;
            let media_w = ((avail - gap) * 0.36).clamp(296.0, 380.0).floor();
            let hero_w = (avail - gap - media_w).floor().max(320.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(
                    Vec2::new(hero_w, ROW1_MIN_HEIGHT),
                    Layout::top_down(Align::Min),
                    |ui| {
                        self.draw_hero_tile(ui, pal, primary_dev.as_ref(), paired_count);
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(media_w, ROW1_MIN_HEIGHT),
                    Layout::top_down(Align::Min),
                    |ui| {
                        self.draw_media_tile(
                            ui,
                            pal,
                            primary_dev.as_ref(),
                            audio_feedback.as_ref(),
                        );
                    },
                );
            });
        } else {
            self.draw_hero_tile(ui, pal, primary_dev.as_ref(), paired_count);
            ui.add_space(SPACE_MD);
            self.draw_media_tile(ui, pal, primary_dev.as_ref(), audio_feedback.as_ref());
        }

        ui.add_space(SPACE_LG);

        // Row 2: Active Transfer + Synced Clipboard + Notifications (3 equal-width, equal-height Bento cards)
        if avail >= 760.0 {
            let gap = 20.0;
            let col_w = ((avail - gap * 2.0) / 3.0).floor().max(220.0);
            let row2_sig = (
                active_transfers.len(),
                !received.is_empty(),
                latest_clip.is_some(),
                notifs.len(),
            );
            if row2_sig != self.home_row2_sig {
                self.home_row2_sig = row2_sig;
                self.home_row2_height = ROW2_MIN_HEIGHT;
            }
            let target_h = self.home_row2_height.max(ROW2_MIN_HEIGHT);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let h1 = ui
                    .allocate_ui_with_layout(
                        Vec2::new(col_w, target_h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            self.draw_transfer_tile(
                                ui,
                                pal,
                                &active_transfers,
                                &received,
                                &cfg.download_dir,
                                target_h,
                            )
                        },
                    )
                    .inner;
                let h2 = ui
                    .allocate_ui_with_layout(
                        Vec2::new(col_w, target_h),
                        Layout::top_down(Align::Min),
                        |ui| self.draw_clipboard_tile(ui, pal, latest_clip.as_ref(), target_h),
                    )
                    .inner;
                let h3 = ui
                    .allocate_ui_with_layout(
                        Vec2::new(col_w, target_h),
                        Layout::top_down(Align::Min),
                        |ui| self.draw_notifications_tile(ui, pal, &notifs, target_h),
                    )
                    .inner;
                let max_h = h1.max(h2).max(h3).max(ROW2_MIN_HEIGHT);
                if (max_h - self.home_row2_height).abs() > 1.0 {
                    self.home_row2_height = max_h;
                    ctx.request_repaint();
                }
            });
        } else {
            self.draw_transfer_tile(
                ui,
                pal,
                &active_transfers,
                &received,
                &cfg.download_dir,
                ROW2_MIN_HEIGHT,
            );
            ui.add_space(SPACE_MD);
            self.draw_clipboard_tile(ui, pal, latest_clip.as_ref(), ROW2_MIN_HEIGHT);
            ui.add_space(SPACE_MD);
            self.draw_notifications_tile(ui, pal, &notifs, ROW2_MIN_HEIGHT);
        }
    }

    fn draw_hero_tile(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        dev: Option<&ConnectedDevice>,
        paired_count: usize,
    ) {
        soft_card(pal, pal.bg_card, pal.border, 20.0).show(ui, |ui| {
            let inner_w = ui.available_width();
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.set_min_height(ROW1_MIN_HEIGHT - 40.0);

            if let Some(d) = dev {
                ui.horizontal(|ui| {
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(icon_rect, Rounding::same(15.0), pal.bg_card_high);
                    let ph = egui::Rect::from_center_size(icon_rect.center(), Vec2::new(19.0, 30.0));
                    p.rect_stroke(ph, Rounding::same(4.0), Stroke::new(2.0_f32, pal.primary));
                    p.circle_filled(
                        egui::pos2(ph.center().x, ph.bottom() - 4.5),
                        1.5,
                        pal.primary,
                    );

                    ui.add_space(8.0);
                    let right_reserve = if d.telemetry.battery_percent.is_some() {
                        116.0
                    } else {
                        0.0
                    };
                    let info_w = (ui.available_width() - right_reserve - 8.0).max(120.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(info_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.horizontal(|ui| {
                                let max_name_w = (ui.available_width() - 72.0).max(50.0);
                                ui.scope(|ui| {
                                    ui.set_max_width(max_name_w);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&d.name)
                                                .size(21.0)
                                                .strong()
                                                .color(pal.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&d.name);
                                });
                                status_pill(
                                    ui,
                                    "Online",
                                    pal.success_container,
                                    pal.on_success_container,
                                );
                            });
                            let t = &d.telemetry;
                            let summary = if let Some(pct) = t.battery_percent {
                                let mut parts = vec![format!("{pct}%")];
                                if t.is_charging {
                                    parts.push(if t.charging_speed == "fast" {
                                        "Fast Charging".to_string()
                                    } else {
                                        "Charging".to_string()
                                    });
                                    if let Some(w) = t.charging_watts.filter(|&w| w >= 1.0) {
                                        parts.push(format!("{w:.0}W"));
                                    }
                                } else {
                                    parts.push("On Battery".to_string());
                                }
                                if let Some(temp) = t.temp_c.filter(|&c| c > 0.0) {
                                    parts.push(format!("{temp:.0}°C"));
                                }
                                parts.join(" • ")
                            } else if !d.model.is_empty() {
                                format!("{} • {}", d.model, d.addr)
                            } else {
                                format!("{} • {}", d.platform, d.addr)
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(summary).size(12.5).color(if t.is_charging {
                                        pal.accent
                                    } else {
                                        pal.text_muted
                                    }),
                                )
                                .truncate(),
                            );
                        },
                    );

                    if let Some(pct) = d.telemetry.battery_percent {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.vertical(|ui| {
                                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                    ui.label(
                                        RichText::new(format!("{pct}%"))
                                            .size(19.0)
                                            .strong()
                                            .color(pal.text_primary),
                                    );
                                });
                                let bar_color = if d.telemetry.charging_speed == "fast" {
                                    pal.accent
                                } else if d.telemetry.is_charging || pct > 20 {
                                    pal.success
                                } else {
                                    pal.error
                                };
                                pill_progress_bar(ui, pal, pct as f32 / 100.0, 104.0, 9.0, bar_color);
                            });
                        });
                    }
                });

                ui.add_space(20.0);
                let (sep, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(sep, Rounding::ZERO, pal.border);
                ui.add_space(14.0);

                ui.horizontal(|ui| {
                    if primary_btn(ui, pal, "Send File").clicked() {
                        if let Some(paths) = rfd::FileDialog::new().pick_files() {
                            for p in paths {
                                let _ = self.state.offer_file(p, true);
                            }
                            self.tab = NavTab::Files;
                        }
                    }
                    ui.add_space(4.0);
                    if secondary_btn(ui, pal, "Ring Phone").clicked() {
                        self.state.broadcast(ServerMessage::RingPhone);
                        self.state.push_activity("Ringing connected phone");
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(icon_rect, Rounding::same(15.0), pal.bg_card_high);
                    p.circle_filled(icon_rect.center(), 6.5, pal.accent);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(if paired_count > 0 {
                                "Phone Offline"
                            } else {
                                "No Phone Paired Yet"
                            })
                            .size(21.0)
                            .strong()
                            .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(if paired_count > 0 {
                                "Open LiteLink on your phone over the same Wi-Fi to reconnect."
                            } else {
                                "Pair your Android phone via QR code or 6-digit PIN in Connect."
                            })
                            .size(12.5)
                            .color(pal.text_muted),
                        );
                    });
                });
                ui.add_space(20.0);
                let (sep, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(sep, Rounding::ZERO, pal.border);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if primary_btn(ui, pal, "Open Connect").clicked() {
                        self.tab = NavTab::Connect;
                    }
                    ui.add_space(4.0);
                    if secondary_btn(ui, pal, "Send File").clicked() {
                        if let Some(paths) = rfd::FileDialog::new().pick_files() {
                            for p in paths {
                                let _ = self.state.offer_file(p, true);
                            }
                            self.tab = NavTab::Files;
                        }
                    }
                });
            }
        });
    }

    fn draw_media_tile(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        dev: Option<&ConnectedDevice>,
        audio_feedback: Option<&(String, bool, u64)>,
    ) {
        soft_card(pal, pal.bg_card, pal.border, 20.0).show(ui, |ui| {
            let inner_w = ui.available_width();
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.set_min_height(ROW1_MIN_HEIGHT - 40.0);

            let (title, subtitle, playing) = match dev {
                Some(d) => (
                    if d.media.title.is_empty() {
                        "Phone Media Ready".to_string()
                    } else {
                        d.media.title.clone()
                    },
                    if d.media.artist.is_empty() {
                        format!("{} • Spotify / YouTube", d.name)
                    } else {
                        format!("{} • {}", d.media.artist, d.name)
                    },
                    d.media.playing,
                ),
                None => (
                    "No Active Session".to_string(),
                    "Connect phone to control media".to_string(),
                    false,
                ),
            };

            ui.horizontal(|ui| {
                draw_music_badge(ui, pal, 46.0);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(title)
                                .size(14.5)
                                .strong()
                                .color(pal.text_primary),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(RichText::new(subtitle).size(12.0).color(pal.text_muted))
                            .truncate(),
                    );
                });
            });

            // Show live phone volume feedback when recent (< 15s)
            if let Some((msg, ok, ts)) = audio_feedback {
                if unix_now().saturating_sub(*ts) < 15 {
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(msg).size(11.0).color(if *ok {
                                pal.success
                            } else {
                                pal.warning_fg
                            }),
                        )
                        .truncate(),
                    )
                    .on_hover_text(msg);
                } else {
                    ui.add_space(20.0);
                }
            } else {
                ui.add_space(20.0);
            }

            // Single non-wrapping row of 6 crisp circular icon-only buttons
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                if media_icon_btn(ui, pal, MediaIcon::Prev, false, "Previous Track").clicked() {
                    self.state.broadcast(ServerMessage::MediaCommand {
                        action: "prev".to_string(),
                    });
                }
                let pp_icon = if playing {
                    MediaIcon::Pause
                } else {
                    MediaIcon::Play
                };
                if media_icon_btn(
                    ui,
                    pal,
                    pp_icon,
                    true,
                    if playing { "Pause" } else { "Play" },
                )
                .clicked()
                {
                    self.state.broadcast(ServerMessage::MediaCommand {
                        action: "play_pause".to_string(),
                    });
                }
                if media_icon_btn(ui, pal, MediaIcon::Next, false, "Next Track").clicked() {
                    self.state.broadcast(ServerMessage::MediaCommand {
                        action: "next".to_string(),
                    });
                }
                if media_icon_btn(ui, pal, MediaIcon::VolDown, false, "Volume Down").clicked() {
                    self.state.broadcast(ServerMessage::MediaCommand {
                        action: "vol_down".to_string(),
                    });
                }
                if media_icon_btn(ui, pal, MediaIcon::Mute, false, "Mute / Unmute").clicked() {
                    self.state.broadcast(ServerMessage::MediaCommand {
                        action: "mute".to_string(),
                    });
                }
                if media_icon_btn(ui, pal, MediaIcon::VolUp, false, "Volume Up").clicked() {
                    self.state.broadcast(ServerMessage::MediaCommand {
                        action: "vol_up".to_string(),
                    });
                }
            });
        });
    }

    fn draw_transfer_tile(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        active: &[ActiveTransfer],
        received: &[litelink_core::protocol::ReceivedFileInfo],
        download_dir: &str,
        target_h: f32,
    ) -> f32 {
        soft_card(pal, pal.bg_card, pal.border, 20.0)
            .show(ui, |ui| {
                let inner_w = ui.available_width();
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_min_height((target_h - 40.0).max(ROW2_MIN_HEIGHT - 40.0));

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Active Transfer")
                        .size(16.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(t) = active.first() {
                        let pct = t
                            .total_bytes
                            .filter(|&tot| tot > 0)
                            .map(|tot| {
                                format!(
                                    "{:.0}%",
                                    (t.transferred_bytes as f32 / tot as f32 * 100.0)
                                        .clamp(0.0, 100.0)
                                )
                            })
                            .unwrap_or_else(|| "…".to_string());
                        ui.label(RichText::new(pct).size(12.5).strong().color(pal.primary));
                    } else if pill_small_btn(ui, pal, "View All").clicked() {
                        self.tab = NavTab::Files;
                    }
                });
            });
            ui.add_space(SPACE_SM);

            if let Some(t) = active.first() {
                ui.add(
                    egui::Label::new(
                        RichText::new(truncate_middle(&t.file_name, 26))
                            .size(13.5)
                            .strong()
                            .color(pal.text_primary),
                    )
                    .truncate(),
                );
                ui.add_space(6.0);
                let w = ui.available_width();
                match t.total_bytes {
                    Some(total) if total > 0 => {
                        let p = (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0);
                        pill_progress_bar(ui, pal, p, w, 9.0, pal.primary_container);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "{} / {}",
                                format_bytes(t.transferred_bytes),
                                format_bytes(total)
                            ))
                            .size(11.5)
                            .color(pal.text_muted),
                        );
                    }
                    _ => {
                        draw_indeterminate_bar(ui, pal, Vec2::new(w, 9.0));
                    }
                }
                ui.add_space(6.0);
                if pill_small_btn(ui, pal, "Cancel").clicked() {
                    if let Some((name, transfer_id)) = self.state.cancel_transfer_with_meta(t.id) {
                        self.state.broadcast(ServerMessage::CancelTransfer {
                            file_name: name,
                            transfer_id,
                        });
                    }
                }
            } else if let Some(f) = received.first() {
                ui.horizontal(|ui| {
                    file_type_badge(ui, pal, &f.name);
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(truncate_middle(&f.name, 22))
                                    .size(13.0)
                                    .strong()
                                    .color(pal.text_primary),
                            )
                            .truncate(),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} • {}",
                                format_bytes(f.size),
                                relative_age(f.received_unix)
                            ))
                            .size(11.5)
                            .color(pal.text_muted),
                        );
                    });
                });
                ui.add_space(8.0);
                if pill_small_btn(ui, pal, "Open Downloads").clicked() {
                    let _ = open::that(download_dir);
                }
            } else {
                ui.label(
                    RichText::new("No active transfer right now.")
                        .size(12.5)
                        .color(pal.text_muted),
                );
            }

            // Bottom dashed drop zone
            let rem = (ui.available_height() - 40.0).max(12.0);
            ui.add_space(rem);
            let (dz_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
            ui.painter()
                .rect_filled(dz_rect, Rounding::same(12.0), pal.bg_card_inner);
            paint_dashed_rect(ui.painter(), dz_rect, pal.border, 12.0);
            ui.painter().text(
                dz_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Drop files here to send",
                egui::FontId::proportional(12.0),
                pal.text_muted,
            );
        })
        .response
        .rect
        .height()
    }

    fn draw_clipboard_tile(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        latest: Option<&ClipboardEntry>,
        target_h: f32,
    ) -> f32 {
        soft_card(pal, pal.bg_card, pal.border, 20.0)
            .show(ui, |ui| {
                let inner_w = ui.available_width();
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_min_height((target_h - 40.0).max(ROW2_MIN_HEIGHT - 40.0));

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Synced Clipboard")
                        .size(16.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    status_pill(
                        ui,
                        "Ready",
                        pal.success_container,
                        pal.on_success_container,
                    );
                });
            });
            ui.add_space(SPACE_SM);

            Frame::none()
                .fill(pal.bg_card_inner)
                .rounding(Rounding::same(12.0))
                .inner_margin(Margin::symmetric(12.0, 12.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let text = latest
                        .map(|c| c.text.replace(['\r', '\n'], " "))
                        .unwrap_or_else(|| "Copy text on either device".to_string());
                    ui.add(
                        egui::Label::new(
                            RichText::new(truncate_middle(&text, 44))
                                .size(12.0)
                                .monospace()
                                .color(if latest.is_some() {
                                    pal.text_primary
                                } else {
                                    pal.text_muted
                                }),
                        )
                        .truncate(),
                    );
                });

            if let Some(c) = latest {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{} • {}", c.source, relative_age(c.timestamp_unix)))
                        .size(11.5)
                        .color(pal.text_muted),
                );
            }

            let rem = (ui.available_height() - 38.0).max(12.0);
            ui.add_space(rem);
            let resp = ui
                .add_sized(
                    Vec2::new(ui.available_width(), 36.0),
                    egui::Button::new(
                        RichText::new("Pull Phone Clip")
                            .size(13.0)
                            .strong()
                            .color(pal.text_primary),
                    )
                    .fill(pal.bg_card_high)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .rounding(Rounding::same(99.0)),
                )
                .on_hover_text("Request latest clipboard text from connected phone");
            if resp.clicked() {
                self.state.broadcast(ServerMessage::RequestClipboardPush);
                self.state
                    .push_activity("Requested latest clipboard text from connected phone");
            }
        })
        .response
        .rect
        .height()
    }

    fn draw_notifications_tile(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        notifs: &[PhoneNotification],
        target_h: f32,
    ) -> f32 {
        soft_card(pal, pal.bg_card, pal.border, 20.0)
            .show(ui, |ui| {
                let inner_w = ui.available_width();
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.set_min_height((target_h - 40.0).max(ROW2_MIN_HEIGHT - 40.0));

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Notifications")
                        .size(16.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !notifs.is_empty() {
                        if pill_small_btn(ui, pal, "Clear").clicked() {
                            self.state.dismiss_all_notifications();
                        }
                    } else {
                        ui.label(
                            RichText::new("Mirrored")
                                .size(11.5)
                                .strong()
                                .color(pal.text_muted),
                        );
                    }
                });
            });
            ui.add_space(SPACE_SM);

            if notifs.is_empty() {
                ui.label(
                    RichText::new("All caught up — no recent alerts.")
                        .size(12.5)
                        .color(pal.text_muted),
                );
                ui.add_space(SPACE_SM);
                if secondary_btn(ui, pal, "Send Test Alert").clicked() {
                    let test = PhoneNotification {
                        id: format!("test-{}", unix_now()),
                        app: "LiteLink".to_string(),
                        package_name: "dev.litelink.desktop".to_string(),
                        title: "Test Notification".to_string(),
                        body: "Notification mirroring is working!".to_string(),
                        timestamp_unix: unix_now(),
                    };
                    crate::notifier::handle_phone_notification(&self.state, "local-test", test);
                }
                return;
            }

            for (idx, n) in notifs.iter().enumerate() {
                if idx > 0 {
                    let (sep, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(
                        sep,
                        Rounding::ZERO,
                        Color32::from_rgba_unmultiplied(
                            pal.border.r(),
                            pal.border.g(),
                            pal.border.b(),
                            140,
                        ),
                    );
                    ui.add_space(6.0);
                }
                // Line 1: App name + time on right (never crushes body text)
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&n.app)
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        )
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(relative_age(n.timestamp_unix).replace(" ago", ""))
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                    });
                });
                // Line 2: Full-width title & body snippet
                ui.add(
                    egui::Label::new(
                        RichText::new(truncate_middle(&format!("{}: {}", n.title, n.body), 46))
                            .size(11.5)
                            .color(pal.text_muted),
                    )
                    .truncate(),
                );
                // Line 3: Compact right-aligned pill actions
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_small_btn(ui, pal, "Dismiss").clicked() {
                            self.state.dismiss_notification(&n.id, true);
                        }
                        if pill_small_btn(ui, pal, "Mute").clicked() {
                            self.state.toggle_muted_app(&n.app);
                            self.state.dismiss_notification(&n.id, false);
                        }
                    });
                });
                ui.add_space(4.0);
            }
        })
        .response
        .rect
        .height()
    }
}
