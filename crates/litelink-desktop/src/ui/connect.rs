use std::time::{Duration, Instant};

use eframe::egui::{self, pos2, Align, Color32, Frame, Layout, Margin, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use qrcode::{Color as QrColor, QrCode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::bluetooth::scan_bluetooth_now;
use crate::clipboard::write_local_clipboard_only;
use crate::discovery::scan_wifi_subnet;
use crate::state::{unix_now, BluetoothDeviceInfo, DiscoveredDevice, PairApprovalState};
use crate::ui::theme::{
    danger_btn, is_invalid_lan_ip, primary_btn, secondary_btn, squircle_card, status_pill,
    Palette, SPACE_MD, SPACE_SM,
};
use crate::ui::LiteLinkApp;

impl LiteLinkApp {
    pub(super) fn refresh_qr_if_needed(&mut self) {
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

    pub(super) fn trigger_qr_refresh(&mut self) {
        self.state.rotate_qr_token();
        self.cached_qr_payload.clear();
        self.refresh_qr_if_needed();
        self.qr_feedback_until = Some(Instant::now() + Duration::from_secs(4));
    }

    pub(super) fn draw_connect(&mut self, ui: &mut egui::Ui, pal: Palette) {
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
        let wide_hero = ui.available_width() >= 700.0;
        let wide_cols = ui.available_width() >= 660.0;

        ui.label(
            RichText::new("Connect & Pair")
                .size(26.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.label(
            RichText::new(
                "Scan the QR code from the LiteLink Android app, enter a 6-digit PIN, or probe a device IP.",
            )
            .size(13.5)
            .color(pal.text_muted),
        );
        ui.add_space(SPACE_MD);

        // Hero QR Pairing Card
        squircle_card(pal.bg_card, pal.border, 20.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if wide_hero {
                ui.horizontal(|ui| {
                    self.draw_hero_qr(ui, pal, 248.0);
                    ui.add_space(20.0);
                    ui.vertical(|ui| {
                        self.draw_qr_details(ui, pal, &lan_ip, ip_invalid, port);
                    });
                });
            } else {
                ui.vertical(|ui| {
                    self.draw_hero_qr(ui, pal, 220.0);
                    ui.add_space(14.0);
                    self.draw_qr_details(ui, pal, &lan_ip, ip_invalid, port);
                });
            }
        });

        ui.add_space(SPACE_MD);
        if self.draw_firewall_banner(ui, pal, port, litelink_core::DISCOVERY_PORT, false) {
            ui.add_space(SPACE_MD);
        }

        if wide_cols {
            ui.columns(2, |cols| {
                self.draw_paired_and_wifi_col(&mut cols[0], pal, paired, &online_ids, discovered, port);
                self.draw_bluetooth_col(&mut cols[1], pal, &bt_devices);
            });
        } else {
            self.draw_paired_and_wifi_col(ui, pal, paired, &online_ids, discovered, port);
            ui.add_space(SPACE_MD);
            self.draw_bluetooth_col(ui, pal, &bt_devices);
        }
    }

    fn draw_hero_qr(&self, ui: &mut egui::Ui, pal: Palette, target_px: f32) {
        if self.cached_qr_size == 0 {
            ui.label(RichText::new("QR unavailable").color(pal.text_muted));
            return;
        }
        // Guaranteed pure-white 4-module ISO quiet zone + exact integer module pixel size
        // so Android scanners read cleanly on dark themes and HiDPI displays.
        let quiet = 4usize;
        let total = self.cached_qr_size + quiet * 2;
        let ppp = ui.ctx().pixels_per_point().max(1.0);
        let target_phys = (target_px * ppp).round();
        let cell_phys = (target_phys / total as f32).floor().max(4.0);
        let cell = cell_phys / ppp;
        let side = cell * total as f32;

        let (raw_rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        let origin = pos2(
            (raw_rect.left() * ppp).round() / ppp,
            (raw_rect.top() * ppp).round() / ppp,
        );
        let rect = Rect::from_min_size(origin, Vec2::splat(side));
        let painter = ui.painter();
        // Always pure white background even in AMOLED/Dark themes.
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
                    painter.rect_filled(
                        Rect::from_min_size(min, Vec2::splat(cell)),
                        Rounding::ZERO,
                        Color32::BLACK,
                    );
                }
            }
        }
    }

    fn draw_qr_details(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        lan_ip: &str,
        ip_invalid: bool,
        port: u16,
    ) {
        status_pill(ui, "Recommended • Instant", pal.nav_active_bg, pal.primary);
        ui.add_space(SPACE_SM);
        ui.label(
            RichText::new("Scan to Pair Instantly")
                .size(20.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Open LiteLink on Android → Connect → Scan PC QR Code.")
                .size(13.0)
                .color(pal.text_muted),
        );

        if ip_invalid {
            ui.add_space(SPACE_SM);
            Frame::none()
                .fill(pal.error_container)
                .rounding(Rounding::same(10.0))
                .stroke(Stroke::new(1.5_f32, pal.error))
                .inner_margin(Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new(format!(
                            "Warning: Detected IP is {lan_ip} (loopback/invalid). Connect to Wi-Fi or Ethernet and click Refresh — your phone cannot scan a 127.0.0.1 QR code."
                        ))
                        .size(12.5)
                        .strong()
                        .color(pal.error),
                    );
                });
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("PC Address:").size(12.5).color(pal.text_muted));
            ui.label(
                RichText::new(format!("{lan_ip}:{port}"))
                    .monospace()
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(12.0);
            ui.label(RichText::new("Pair PIN:").size(12.5).color(pal.text_muted));
            ui.label(
                RichText::new(self.state.generate_or_get_pin())
                    .monospace()
                    .size(15.0)
                    .strong()
                    .color(pal.accent),
            );
        });

        ui.add_space(SPACE_SM);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Phone request code:").size(12.5).color(pal.text_muted))
                .on_hover_text("Only needed when you tap Pair on your phone. To enter the PC PIN on your phone, use Pair PIN above.");
            ui.add(
                egui::TextEdit::singleline(&mut self.pair_code_draft)
                    .hint_text("6-digit code")
                    .desired_width(120.0),
            );
            if primary_btn(ui, pal, "Approve").clicked() {
                let code = self.pair_code_draft.trim().replace(' ', "");
                if !code.is_empty() {
                    let matched_id = self.state.with_lock(|d| {
                        d.pending_pairings
                            .values()
                            .find(|p| {
                                matches!(p.status, PairApprovalState::Pending)
                                    && p.verification_code == code
                            })
                            .map(|p| p.request_id.clone())
                    });
                    if let Some(req_id) = matched_id {
                        self.state.approve_pairing(&req_id);
                        self.pair_code_draft.clear();
                    } else {
                        self.state
                            .push_activity(format!("No pending pairing request matched code {code}"));
                    }
                }
            }
        });

        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if secondary_btn(ui, pal, "Copy QR Payload")
                .on_hover_text(
                    "Contains your pairing secret — copied locally only (not synced to phones)",
                )
                .clicked()
            {
                let payload = self.state.qr_pairing_payload();
                let st = self.state.clone();
                let ctx_bg = ui.ctx().clone();
                let _ = std::thread::Builder::new()
                    .name("litelink-copy-qr".to_string())
                    .spawn(move || {
                        match write_local_clipboard_only(&payload) {
                            Ok(()) => st.push_activity(
                                "Copied QR pairing payload locally (contains pairing secret)",
                            ),
                            Err(err) => st.push_activity(format!(
                                "Failed to copy QR pairing payload: {err}"
                            )),
                        }
                        ctx_bg.request_repaint();
                    });
            }
            if secondary_btn(ui, pal, "Refresh QR").clicked() {
                self.trigger_qr_refresh();
            }
            if secondary_btn(ui, pal, "Scan Wi-Fi").clicked() {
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
            if let Some(until) = self.qr_feedback_until {
                if Instant::now() < until {
                    status_pill(ui, "QR refreshed", pal.success_container, pal.success);
                }
            }
        });
    }

    fn draw_paired_and_wifi_col(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        paired: Vec<litelink_core::config::PairedDevice>,
        online_ids: &[String],
        discovered: Vec<DiscoveredDevice>,
        port: u16,
    ) {
        ui.label(
            RichText::new("Paired Devices")
                .size(16.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(SPACE_SM);
        if paired.is_empty() {
            squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("No paired devices yet. Scan the QR code above with your phone.")
                        .color(pal.text_muted),
                );
            });
        } else {
            let mut to_unpair = None;
            let mut rename_action: Option<(String, Option<String>)> = None;
            let mut start_rename: Option<(String, String)> = None;
            let mut cancel_rename = false;
            for dev in &paired {
                let is_online = online_ids.iter().any(|id| id == &dev.device_id);
                let is_editing = self.renaming_device_id.as_deref() == Some(&dev.device_id);
                let display_name = dev.display_name();
                squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let narrow = ui.available_width() < 340.0;
                    let draw_info = |ui: &mut egui::Ui| {
                        ui.horizontal(|ui| {
                            let max_w = (ui.available_width() - 72.0).max(50.0);
                            ui.scope(|ui| {
                                ui.set_max_width(max_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(display_name)
                                            .size(14.0)
                                            .strong()
                                            .color(pal.text_primary),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(display_name);
                            });
                            status_pill(
                                ui,
                                if is_online { "Online" } else { "Offline" },
                                if is_online {
                                    pal.success_container
                                } else {
                                    pal.bg_card_high
                                },
                                if is_online {
                                    pal.success
                                } else {
                                    pal.text_muted
                                },
                            );
                        });
                        let mut sub = if dev.model.is_empty() {
                            dev.platform.clone()
                        } else {
                            format!("{} • {}", dev.model, dev.platform)
                        };
                        if dev.custom_name.is_some() {
                            sub = format!("{sub} • Original: {}", dev.name);
                        }
                        ui.add(
                            egui::Label::new(RichText::new(&sub).size(12.0).color(pal.text_muted))
                                .truncate(),
                        )
                        .on_hover_text(&sub);
                    };
                    if narrow {
                        ui.vertical(|ui| {
                            draw_info(ui);
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if !is_editing && secondary_btn(ui, pal, "Rename").clicked() {
                                    start_rename =
                                        Some((dev.device_id.clone(), display_name.to_string()));
                                }
                                if danger_btn(ui, pal, "Unpair").clicked() {
                                    to_unpair = Some(dev.device_id.clone());
                                }
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            let info_w = (ui.available_width() - 165.0).max(100.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(info_w, 0.0),
                                Layout::top_down(Align::Min),
                                draw_info,
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if danger_btn(ui, pal, "Unpair").clicked() {
                                    to_unpair = Some(dev.device_id.clone());
                                }
                                if !is_editing && secondary_btn(ui, pal, "Rename").clicked() {
                                    start_rename =
                                        Some((dev.device_id.clone(), display_name.to_string()));
                                }
                            });
                        });
                    }
                    if is_editing {
                        ui.add_space(SPACE_SM);
                        ui.horizontal_wrapped(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.rename_device_draft)
                                    .hint_text(&dev.name)
                                    .char_limit(48)
                                    .desired_width(180.0),
                            );
                            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if primary_btn(ui, pal, "Save").clicked() || enter {
                                let trimmed = self.rename_device_draft.trim().to_string();
                                rename_action = Some((
                                    dev.device_id.clone(),
                                    (!trimmed.is_empty()).then_some(trimmed),
                                ));
                            }
                            if dev.custom_name.is_some() && secondary_btn(ui, pal, "Reset").clicked() {
                                rename_action = Some((dev.device_id.clone(), None));
                            }
                            if secondary_btn(ui, pal, "Cancel").clicked() {
                                cancel_rename = true;
                            }
                        });
                    }
                });
                ui.add_space(SPACE_SM);
            }
            if let Some((id, current)) = start_rename {
                self.renaming_device_id = Some(id);
                self.rename_device_draft = current;
            }
            if let Some((id, new_name)) = rename_action {
                self.state.rename_paired_device(&id, new_name);
                self.renaming_device_id = None;
                self.rename_device_draft.clear();
            }
            if cancel_rename {
                self.renaming_device_id = None;
                self.rename_device_draft.clear();
            }
            if let Some(id) = to_unpair {
                if self.renaming_device_id.as_deref() == Some(&id) {
                    self.renaming_device_id = None;
                    self.rename_device_draft.clear();
                }
                self.state.remove_paired_device(&id);
            }
        }

        ui.add_space(12.0);
        ui.label(
            RichText::new("Nearby on Wi-Fi")
                .size(15.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(6.0);
        if discovered.is_empty() {
            ui.label(
                RichText::new("No UDP beacons heard yet.")
                    .size(12.5)
                    .color(pal.text_muted),
            );
        } else {
            for dev in discovered {
                let is_online = online_ids.iter().any(|id| id == &dev.device_id);
                let is_paired = paired.iter().any(|p| p.device_id == dev.device_id);
                squircle_card(pal.bg_card, pal.border, 12.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let info_w = if is_online || is_paired {
                            (ui.available_width() - 80.0).max(80.0)
                        } else {
                            ui.available_width()
                        };
                        ui.allocate_ui_with_layout(
                            Vec2::new(info_w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&dev.name).strong().color(pal.text_primary),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&dev.name);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{} • {}:{}",
                                            dev.platform, dev.ip, dev.port
                                        ))
                                        .size(12.0)
                                        .monospace()
                                        .color(pal.text_muted),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                        if is_online || is_paired {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                status_pill(
                                    ui,
                                    if is_online { "Online" } else { "Paired" },
                                    pal.success_container,
                                    pal.on_success_container,
                                );
                            });
                        }
                    });
                });
                ui.add_space(6.0);
            }
        }
        ui.add_space(SPACE_SM);
        ui.horizontal_wrapped(|ui| {
            let input_w = (ui.available_width() - 120.0).clamp(180.0, 260.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.manual_ip_draft)
                    .hint_text("Manual IP (e.g. 192.168.1.42)")
                    .desired_width(input_w),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (secondary_btn(ui, pal, "Probe & Add").clicked() || enter)
                && !self.manual_ip_draft.trim().is_empty()
            {
                let ip = self.manual_ip_draft.clone();
                self.probe_and_add_manual_ip(&ip, port);
            }
        });
    }

    fn draw_bluetooth_col(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        bt_devices: &[BluetoothDeviceInfo],
    ) {
        ui.label(
            RichText::new("Bluetooth Devices")
                .size(16.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(SPACE_SM);
        if bt_devices.is_empty() {
            squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("No Bluetooth devices found. Click Scan Bluetooth above.")
                        .color(pal.text_muted),
                );
            });
            return;
        }
        for bt in bt_devices {
            squircle_card(
                pal.bg_card,
                if bt.is_phone {
                    pal.primary_container
                } else {
                    pal.border
                },
                14.0,
            )
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let info_w = (ui.available_width() - 96.0).max(80.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(info_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.horizontal(|ui| {
                                let name_w = if bt.is_phone {
                                    (ui.available_width() - 64.0).max(50.0)
                                } else {
                                    ui.available_width()
                                };
                                ui.scope(|ui| {
                                    ui.set_max_width(name_w);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&bt.name)
                                                .size(14.0)
                                                .strong()
                                                .color(pal.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&bt.name);
                                });
                                if bt.is_phone {
                                    status_pill(ui, "Phone", pal.nav_active_bg, pal.primary);
                                }
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&bt.address)
                                        .size(11.5)
                                        .monospace()
                                        .color(pal.text_muted),
                                )
                                .truncate(),
                            );
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (lbl, bg, fg) = if bt.connected {
                            ("Connected", pal.success_container, pal.success)
                        } else if bt.paired {
                            ("Paired", pal.warning_bg, pal.warning_fg)
                        } else {
                            ("Nearby", pal.bg_card_high, pal.text_muted)
                        };
                        status_pill(ui, lbl, bg, fg);
                    });
                });
            });
            ui.add_space(SPACE_SM);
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
