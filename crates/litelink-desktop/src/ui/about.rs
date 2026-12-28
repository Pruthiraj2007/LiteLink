use eframe::egui::{self, RichText};

use crate::ui::app_info::{APP_VERSION, ISSUES_URL, LICENSE_NAME, REPO_URL};
use crate::ui::theme::{
    draw_logo_mark, primary_btn, secondary_btn, squircle_card, status_pill, Palette, SPACE_MD,
    SPACE_SM,
};
use crate::ui::LiteLinkApp;

impl LiteLinkApp {
    pub(super) fn draw_about(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.label(
            RichText::new("About LiteLink")
                .size(26.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.label(
            RichText::new("Fast, private, local-first ecosystem bridge between desktop and Android.")
                .size(13.5)
                .color(pal.text_muted),
        );
        ui.add_space(SPACE_MD);

        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                draw_logo_mark(ui, 56.0);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("LiteLink Desktop")
                                .size(22.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        status_pill(ui, &format!("v{APP_VERSION}"), pal.nav_active_bg, pal.primary);
                        status_pill(ui, LICENSE_NAME, pal.bg_card_high, pal.text_muted);
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Local Wi-Fi clipboard sync, 64 KB streaming file transfers, media remote, and live notifications.",
                        )
                        .size(13.0)
                        .color(pal.text_muted),
                    );
                });
            });
            ui.add_space(SPACE_MD);
            ui.horizontal_wrapped(|ui| {
                if primary_btn(ui, pal, "Replay Welcome Tour").clicked() {
                    self.onboarding_step = 0;
                    self.show_onboarding = true;
                }
                if secondary_btn(ui, pal, "GitHub Repository").clicked() {
                    let _ = open::that(REPO_URL);
                }
                if secondary_btn(ui, pal, "Report an Issue").clicked() {
                    let _ = open::that(ISSUES_URL);
                }
            });
        });

        ui.add_space(SPACE_MD);

        squircle_card(pal.bg_card, pal.border, 18.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Credits")
                    .size(16.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(SPACE_SM);
            ui.label(
                RichText::new("Created by Pruthiraj Lenka & contributors.")
                    .size(13.5)
                    .color(pal.text_primary),
            );
            ui.label(
                RichText::new("Built with Rust, egui/eframe, Tokio, Axum, and Kotlin / Jetpack Compose.")
                    .size(12.5)
                    .color(pal.text_muted),
            );
        });
    }
}
