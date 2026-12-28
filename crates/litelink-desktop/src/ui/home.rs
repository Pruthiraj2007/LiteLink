use eframe::egui::{self, pos2, Align, Layout, Margin, RichText, Rounding, Sense, Stroke, Vec2};
use litelink_core::format_bytes;
use litelink_core::protocol::{PhoneNotification, ServerMessage};

use crate::clipboard::write_system_clipboard;
use crate::state::{unix_now, ConnectedDevice};
use crate::ui::app_info::FirewallStatus;
use crate::ui::theme::{
    draw_indeterminate_bar, file_type_badge, media_icon_btn, primary_btn, relative_age,
    secondary_btn, squircle_card, status_pill, truncate_middle, MediaIcon, NavTab, Palette,
    SPACE_MD, SPACE_SM,
};
use crate::ui::LiteLinkApp;

impl LiteLinkApp {
    pub(super) fn draw_home(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let (clients, paired_count, notifs, active_transfers, received, cfg) =
            self.state.with_lock(|d| {
                let clients: Vec<_> = d.clients.values().cloned().collect();
                let notifs: Vec<_> = d.notifications.iter().take(4).cloned().collect();
                let transfers: Vec<_> = d.active_transfers.values().cloned().collect();
                let received: Vec<_> = d.received_files.iter().take(4).cloned().collect();
                (
                    clients,
                    d.config.paired_devices.len(),
                    notifs,
                    transfers,
                    received,
                    d.config.clone(),
                )
            });

        // Smart firewall warning banner ONLY when detected on Linux & no paired devices yet
        if cfg!(target_os = "linux")
            && paired_count == 0
            && matches!(
                self.firewall_status,
                FirewallStatus::UfwActive | FirewallStatus::FirewalldActive
            )
        {
            let udp_port = litelink_core::DISCOVERY_PORT;
            let cmd = self
                .firewall_status
                .allow_command(cfg.port, udp_port)
                .unwrap_or_default();
            egui::Frame::none()
                .fill(pal.warning_bg)
                .rounding(Rounding::same(12.0))
                .stroke(Stroke::new(1.0_f32, pal.warning_fg))
                .inner_margin(Margin::symmetric(14.0, 10.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} firewall detected — allow TCP {} & UDP {} to pair:",
                                self.firewall_status.name(),
                                cfg.port,
                                udp_port
                            ))
                            .size(12.5)
                            .strong()
                            .color(pal.warning_fg),
                        );
                        ui.label(
                            RichText::new(&cmd)
                                .monospace()
                                .size(11.5)
                                .color(pal.text_primary),
                        );
                        if secondary_btn(ui, pal, "Copy").clicked() {
                            let _ = write_system_clipboard(&cmd);
                            self.state.push_activity("Copied firewall allow command");
                        }
                    });
                });
            ui.add_space(SPACE_MD);
        }

        // Hero Card: Connected Phone (or clean empty prompt pointing to Connect — NO duplicate QR here)
        let primary_dev = clients.first().cloned();
        if let Some(ref dev) = primary_dev {
            self.draw_connected_hero_card(ui, pal, dev);
        } else {
            squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 4.5, pal.accent);
                            ui.label(
                                RichText::new(if paired_count > 0 {
                                    "Phone Offline"
                                } else {
                                    "No Phone Paired Yet"
                                })
                                .size(20.0)
                                .strong()
                                .color(pal.text_primary),
                            );
                        });
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(if paired_count > 0 {
                                "Open LiteLink on your phone over the same Wi-Fi to reconnect automatically."
                            } else {
                                "Pair your Android phone with a QR code or 6-digit PIN from the Connect tab."
                            })
                            .size(13.0)
                            .color(pal.text_muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_btn(ui, pal, "Open Connect →").clicked() {
                            self.tab = NavTab::Connect;
                        }
                    });
                });
            });
        }

        ui.add_space(SPACE_MD);

        // 2x2 Bento Dashboard Grid (stacks cleanly on narrow windows)
        let wide = ui.available_width() >= 660.0;
        if wide {
            ui.columns(2, |cols| {
                self.draw_bento_quick_actions(&mut cols[0], pal, primary_dev.is_some());
                self.draw_bento_media_remote(&mut cols[1], pal, primary_dev.as_ref());
            });
            ui.add_space(SPACE_MD);
            ui.columns(2, |cols| {
                self.draw_bento_notifications(&mut cols[0], pal, &notifs);
                self.draw_bento_transfers(
                    &mut cols[1],
                    pal,
                    &active_transfers,
                    &received,
                    &cfg.download_dir,
                );
            });
        } else {
            self.draw_bento_quick_actions(ui, pal, primary_dev.is_some());
            ui.add_space(SPACE_MD);
            self.draw_bento_media_remote(ui, pal, primary_dev.as_ref());
            ui.add_space(SPACE_MD);
            self.draw_bento_notifications(ui, pal, &notifs);
            ui.add_space(SPACE_MD);
            self.draw_bento_transfers(
                ui,
                pal,
                &active_transfers,
                &received,
                &cfg.download_dir,
            );
        }
    }

    fn draw_connected_hero_card(&self, ui: &mut egui::Ui, pal: Palette, dev: &ConnectedDevice) {
        squircle_card(pal.bg_card, pal.primary_container, 20.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (phone_rect, _) = ui.allocate_exact_size(Vec2::new(42.0, 68.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(phone_rect, Rounding::same(9.0), pal.bg_card_high);
                p.rect_stroke(
                    phone_rect,
                    Rounding::same(9.0),
                    Stroke::new(2.0_f32, pal.primary_container),
                );
                p.line_segment(
                    [
                        pos2(phone_rect.center().x - 7.0, phone_rect.bottom() - 7.0),
                        pos2(phone_rect.center().x + 7.0, phone_rect.bottom() - 7.0),
                    ],
                    Stroke::new(2.0_f32, pal.text_muted),
                );

                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 4.5, pal.success);
                        ui.label(
                            RichText::new(&dev.name)
                                .size(22.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        status_pill(ui, "Online", pal.success_container, pal.success);
                    });
                    let sub = if dev.model.is_empty() {
                        format!("{} • {}", dev.platform, dev.addr)
                    } else {
                        format!("{} • {}", dev.model, dev.addr)
                    };
                    ui.label(RichText::new(sub).size(12.5).color(pal.text_muted));

                    ui.add_space(6.0);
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
                            ui.label(
                                RichText::new(format!("{pct}%"))
                                    .size(13.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );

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
                                status_pill(ui, &label, bg, fg);
                            } else {
                                status_pill(ui, "On Battery", pal.bg_card_high, pal.text_muted);
                            }

                            if let Some(temp) = t.temp_c {
                                if temp > 0.0 {
                                    ui.label(
                                        RichText::new(format!("{temp:.0}°C"))
                                            .size(12.0)
                                            .color(pal.text_muted),
                                    );
                                }
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new("Waiting for phone battery telemetry…")
                                .size(12.0)
                                .color(pal.text_muted),
                        );
                    }
                });
            });
        });
    }

    fn draw_bento_quick_actions(&mut self, ui: &mut egui::Ui, pal: Palette, has_phone: bool) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(112.0);
            ui.label(
                RichText::new("Quick Actions")
                    .size(15.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(SPACE_SM);
            ui.horizontal_wrapped(|ui| {
                if primary_btn(ui, pal, "Send File").clicked() {
                    if let Some(paths) = rfd::FileDialog::new().pick_files() {
                        for p in paths {
                            let _ = self.state.offer_file(p, true);
                        }
                        self.tab = NavTab::Files;
                    }
                }
                if secondary_btn(ui, pal, "Ring Phone").clicked() {
                    self.state.broadcast(ServerMessage::RingPhone);
                    self.state.push_activity(if has_phone {
                        "Ringing connected phone"
                    } else {
                        "Sent ring signal (no phone online)"
                    });
                }
                if secondary_btn(ui, pal, "Push Clipboard").clicked() {
                    self.state.broadcast(ServerMessage::RequestClipboardPush);
                    self.state.push_activity("Requested clipboard sync");
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Tip: Drag & drop any file anywhere on this window to send.")
                    .size(11.5)
                    .color(pal.text_muted),
            );
        });
    }

    fn draw_bento_media_remote(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        dev: Option<&ConnectedDevice>,
    ) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(112.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Media Remote")
                        .size(15.0)
                        .strong()
                        .color(pal.text_primary),
                );
                if let Some(d) = dev {
                    status_pill(ui, &d.name, pal.nav_active_bg, pal.primary);
                }
            });
            ui.add_space(SPACE_SM);

            let (title, artist, playing) = match dev {
                Some(d) => (
                    if d.media.title.is_empty() {
                        "Phone Media Ready"
                    } else {
                        &d.media.title
                    },
                    if d.media.artist.is_empty() {
                        "Spotify, YouTube & active players"
                    } else {
                        &d.media.artist
                    },
                    d.media.playing,
                ),
                None => (
                    "No Active Session",
                    "Connect your phone to control media",
                    false,
                ),
            };
            ui.label(
                RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.label(RichText::new(artist).size(11.5).color(pal.text_muted));
            ui.add_space(SPACE_SM);

            ui.horizontal_wrapped(|ui| {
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
                if media_icon_btn(ui, pal, pp_icon, true, if playing { "Pause" } else { "Play" })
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
                ui.add_space(6.0);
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

    fn draw_bento_notifications(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        notifs: &[PhoneNotification],
    ) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Recent Notifications")
                        .size(15.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !notifs.is_empty() && secondary_btn(ui, pal, "Clear").clicked() {
                        self.state.dismiss_all_notifications();
                    } else if notifs.is_empty() && secondary_btn(ui, pal, "Test Alert").clicked() {
                        let test = PhoneNotification {
                            id: format!("test-{}", unix_now()),
                            app: "LiteLink".to_string(),
                            package_name: "dev.litelink.desktop".to_string(),
                            title: "Test Notification".to_string(),
                            body: "Native alerts and notification mirroring are working!"
                                .to_string(),
                            timestamp_unix: unix_now(),
                        };
                        crate::notifier::handle_phone_notification(&self.state, "local-test", test);
                    }
                });
            });
            ui.add_space(SPACE_SM);

            if notifs.is_empty() {
                ui.label(
                    RichText::new("All caught up — no recent phone notifications.")
                        .size(12.5)
                        .color(pal.text_muted),
                );
                return;
            }

            for n in notifs {
                egui::Frame::none()
                    .fill(pal.bg_card_high)
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            status_pill(ui, &n.app, pal.nav_active_bg, pal.primary);
                            ui.label(
                                RichText::new(relative_age(n.timestamp_unix))
                                    .size(11.0)
                                    .color(pal.text_muted),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Dismiss").clicked() {
                                    self.state.dismiss_notification(&n.id, true);
                                }
                                if ui.small_button("Mute").clicked() {
                                    self.state.toggle_muted_app(&n.app);
                                    self.state.dismiss_notification(&n.id, false);
                                }
                            });
                        });
                        ui.label(
                            RichText::new(&n.title)
                                .size(13.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(truncate_middle(&n.body, 72))
                                .size(12.0)
                                .color(pal.text_muted),
                        );
                    });
                ui.add_space(6.0);
            }
        });
    }

    fn draw_bento_transfers(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        active: &[crate::state::ActiveTransfer],
        received: &[litelink_core::protocol::ReceivedFileInfo],
        download_dir: &str,
    ) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Active & Recent Transfers")
                        .size(15.0)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_btn(ui, pal, "Open Folder").clicked() {
                        let _ = open::that(download_dir);
                    }
                    if secondary_btn(ui, pal, "View All").clicked() {
                        self.tab = NavTab::Files;
                    }
                });
            });
            ui.add_space(SPACE_SM);

            if active.is_empty() && received.is_empty() {
                ui.label(
                    RichText::new("No transfers yet. Send a file or drop one on this window.")
                        .size(12.5)
                        .color(pal.text_muted),
                );
                return;
            }

            for t in active {
                egui::Frame::none()
                    .fill(pal.bg_card_high)
                    .rounding(Rounding::same(10.0))
                    .stroke(Stroke::new(1.0_f32, pal.primary_container))
                    .inner_margin(Margin::symmetric(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            status_pill(
                                ui,
                                if t.direction == "sending" { "Sending" } else { "Receiving" },
                                pal.nav_active_bg,
                                pal.primary,
                            );
                            ui.label(
                                RichText::new(truncate_middle(&t.file_name, 26))
                                    .size(12.5)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                        });
                        ui.add_space(4.0);
                        match t.total_bytes {
                            Some(total) if total > 0 => {
                                let p = (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0);
                                ui.add(
                                    egui::ProgressBar::new(p)
                                        .desired_height(8.0)
                                        .show_percentage()
                                        .fill(pal.primary_container),
                                );
                            }
                            _ => {
                                let w = ui.available_width();
                                draw_indeterminate_bar(ui, pal, Vec2::new(w, 8.0));
                            }
                        }
                    });
                ui.add_space(6.0);
            }

            for f in received {
                ui.horizontal(|ui| {
                    file_type_badge(ui, pal, &f.name);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(truncate_middle(&f.name, 30))
                                .size(12.5)
                                .strong()
                                .color(pal.text_primary),
                        )
                        .on_hover_text(&f.name);
                        ui.label(
                            RichText::new(format!(
                                "{} • {}",
                                format_bytes(f.size),
                                relative_age(f.received_unix)
                            ))
                            .size(11.0)
                            .color(pal.text_muted),
                        );
                    });
                });
                ui.add_space(4.0);
            }
        });
    }
}
