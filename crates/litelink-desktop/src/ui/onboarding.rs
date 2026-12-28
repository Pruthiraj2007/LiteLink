use eframe::egui::{self, Align, Layout, RichText, Rounding, Stroke, Vec2};

use crate::clipboard::write_system_clipboard;
use crate::ui::app_info::FirewallStatus;
use crate::ui::theme::{
    draw_logo_mark, draw_theme_swatch_grid, primary_btn, secondary_btn, squircle_card, status_pill,
    NavTab, Palette, SPACE_LG, SPACE_MD, SPACE_SM,
};
use crate::ui::LiteLinkApp;

const TOTAL_STEPS: usize = 4;

impl LiteLinkApp {
    pub(super) fn draw_onboarding(&mut self, ui: &mut egui::Ui, pal: Palette, ctx: &egui::Context) {
        let step = self.onboarding_step.min(TOTAL_STEPS - 1);
        let max_w = 680.0_f32.min(ui.available_width());

        ui.vertical_centered(|ui| {
            ui.add_space(SPACE_LG);
            ui.allocate_ui(Vec2::new(max_w, 0.0), |ui| {
                // Step progress header
                ui.horizontal(|ui| {
                    draw_logo_mark(ui, 30.0);
                    ui.add_space(SPACE_SM);
                    ui.label(
                        RichText::new("LiteLink Setup")
                            .size(16.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        status_pill(
                            ui,
                            &format!("Step {} of {TOTAL_STEPS}", step + 1),
                            pal.nav_active_bg,
                            pal.primary,
                        );
                    });
                });
                ui.add_space(10.0);

                // Segmented step bar
                ui.horizontal(|ui| {
                    let gap = 6.0;
                    let seg_w = ((ui.available_width() - gap * (TOTAL_STEPS as f32 - 1.0))
                        / TOTAL_STEPS as f32)
                        .max(20.0);
                    for i in 0..TOTAL_STEPS {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(seg_w, 5.0), egui::Sense::hover());
                        let fill = if i <= step {
                            pal.primary_container
                        } else {
                            pal.bg_card_high
                        };
                        ui.painter().rect_filled(r, Rounding::same(3.0), fill);
                        if i + 1 < TOTAL_STEPS {
                            ui.add_space(gap);
                        }
                    }
                });

                ui.add_space(SPACE_MD);

                squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    match step {
                        0 => draw_step_welcome(ui, pal),
                        1 => {
                            ui.label(
                                RichText::new("Pick Your Theme")
                                    .size(24.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Choose a palette — changes apply live across the entire app.")
                                    .size(13.5)
                                    .color(pal.text_muted),
                            );
                            ui.add_space(SPACE_MD);
                            if let Some(next_id) = draw_theme_swatch_grid(ui, pal, &self.theme_id) {
                                self.set_theme_id(ctx, next_id);
                            }
                        }
                        2 => self.draw_step_firewall(ui, pal),
                        _ => draw_step_pair(ui, pal, &self.state.lan_ip(), self.state.config().port),
                    }
                });

                ui.add_space(SPACE_MD);

                // Navigation footer
                ui.horizontal(|ui| {
                    if step > 0 {
                        if secondary_btn(ui, pal, "← Back").clicked() {
                            self.onboarding_step = step.saturating_sub(1);
                        }
                    } else if secondary_btn(ui, pal, "Skip Setup").clicked() {
                        self.finish_onboarding(NavTab::Home);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if step + 1 < TOTAL_STEPS {
                            if primary_btn(ui, pal, "Next →").clicked() {
                                self.onboarding_step = step + 1;
                            }
                        } else {
                            if primary_btn(ui, pal, "Open Connect (Pair Now)").clicked() {
                                self.finish_onboarding(NavTab::Connect);
                            }
                            if secondary_btn(ui, pal, "Finish & Open Home").clicked() {
                                self.finish_onboarding(NavTab::Home);
                            }
                        }
                    });
                });
            });
        });
    }

    fn finish_onboarding(&mut self, dest: NavTab) {
        self.state.update_config(|c| c.onboarding_completed = true);
        self.show_onboarding = false;
        self.onboarding_step = 0;
        self.tab = dest;
    }

    fn draw_step_firewall(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let port = self.state.config().port;
        let udp_port = litelink_core::DISCOVERY_PORT;
        ui.label(
            RichText::new("System & Firewall Check")
                .size(24.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("LiteLink connects directly over your local Wi-Fi using TCP and UDP.")
                .size(13.5)
                .color(pal.text_muted),
        );
        ui.add_space(SPACE_MD);

        match &self.firewall_status {
            FirewallStatus::UfwActive | FirewallStatus::FirewalldActive => {
                let fw_name = self.firewall_status.name();
                let cmd = self
                    .firewall_status
                    .allow_command(port, udp_port)
                    .unwrap_or_default();
                egui::Frame::none()
                    .fill(pal.warning_bg)
                    .rounding(Rounding::same(12.0))
                    .stroke(Stroke::new(1.0_f32, pal.warning_fg))
                    .inner_margin(egui::Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            RichText::new(format!("{fw_name} firewall is active"))
                                .size(14.0)
                                .strong()
                                .color(pal.warning_fg),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "Allow TCP {port} and UDP {udp_port} so your phone can reach this PC:"
                            ))
                            .size(12.5)
                            .color(pal.warning_fg),
                        );
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&cmd)
                                    .monospace()
                                    .size(12.0)
                                    .color(pal.text_primary),
                            );
                            if secondary_btn(ui, pal, "Copy Command").clicked() {
                                let _ = write_system_clipboard(&cmd);
                                self.state.push_activity("Copied firewall allow command");
                            }
                        });
                    });
            }
            FirewallStatus::WindowsTip => {
                status_pill(ui, "Windows Firewall Tip", pal.nav_active_bg, pal.primary);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "Set your Wi-Fi network profile to Private in Windows Settings, and allow LiteLink through Windows Defender Firewall (TCP {port}, UDP {udp_port})."
                    ))
                    .size(13.0)
                    .color(pal.text_primary),
                );
            }
            FirewallStatus::NoneOrInactive => {
                status_pill(ui, "All Clear", pal.success_container, pal.success);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "No active ufw or firewalld service detected. LiteLink will listen on TCP {port} and UDP {udp_port} on your LAN."
                    ))
                    .size(13.0)
                    .color(pal.text_primary),
                );
            }
        }
    }
}

fn draw_step_welcome(ui: &mut egui::Ui, pal: Palette) {
    ui.horizontal(|ui| {
        draw_logo_mark(ui, 44.0);
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Welcome to LiteLink")
                    .size(26.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.label(
                RichText::new("Your phone & PC, seamlessly connected on local Wi-Fi.")
                    .size(13.5)
                    .color(pal.text_muted),
            );
        });
    });
    ui.add_space(SPACE_MD);

    for (title, desc) in [
        ("Local-First & Zero Cloud", "Everything stays on your Wi-Fi — no accounts, no telemetry, no third-party servers."),
        ("64 KB Streaming Transfers", "Send multi-GB videos and photos between PC and Android with flat RAM usage."),
        ("Live Clipboard, Media & Alerts", "Mirror notifications, control phone media, and sync copied text automatically."),
    ] {
        egui::Frame::none()
            .fill(pal.bg_card_high)
            .rounding(Rounding::same(12.0))
            .inner_margin(egui::Margin::symmetric(14.0, 10.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(title).size(13.5).strong().color(pal.text_primary));
                ui.label(RichText::new(desc).size(12.5).color(pal.text_muted));
            });
        ui.add_space(SPACE_SM);
    }
}

fn draw_step_pair(ui: &mut egui::Ui, pal: Palette, lan_ip: &str, port: u16) {
    ui.label(
        RichText::new("Pair Your First Device")
            .size(24.0)
            .strong()
            .color(pal.text_primary),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new("You're ready to link your Android phone via QR code or 6-digit PIN.")
            .size(13.5)
            .color(pal.text_muted),
    );
    ui.add_space(SPACE_MD);

    egui::Frame::none()
        .fill(pal.bg_card_high)
        .rounding(Rounding::same(12.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("1. Make sure your phone is on the same Wi-Fi network.")
                    .size(13.0)
                    .color(pal.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("2. Open LiteLink on Android → Connect → Scan PC QR Code.")
                    .size(13.0)
                    .color(pal.text_primary),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("PC Endpoint: {lan_ip}:{port}"))
                    .monospace()
                    .size(12.5)
                    .color(pal.primary),
            );
        });
}
