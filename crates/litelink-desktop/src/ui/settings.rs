use std::collections::BTreeMap;

use eframe::egui::{self, Align, Layout, RichText, Rounding, Stroke, Vec2};
use litelink_core::config::AppConfig;
use litelink_core::protocol::PhoneNotification;

use crate::autostart::set_start_with_windows;
use crate::state::unix_now;
use crate::ui::app_info::{APP_VERSION, CHANGELOG};
use crate::ui::theme::{
    current_os_name, danger_btn, draw_indeterminate_bar, draw_theme_swatch_grid, primary_btn,
    secondary_btn, squircle_card, status_pill, Palette, SPACE_MD, SPACE_SM,
};
use crate::ui::LiteLinkApp;
use crate::updater::{launch_installer, UpdateState, RELEASES_PAGE_URL};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum SettingsTab {
    Appearance,
    Connection,
    Notifications,
    Transfers,
    Updates,
    Changelog,
}

const SETTINGS_TABS: &[(SettingsTab, &str)] = &[
    (SettingsTab::Appearance, "Appearance"),
    (SettingsTab::Connection, "Connection"),
    (SettingsTab::Notifications, "Notifications"),
    (SettingsTab::Transfers, "Transfers"),
    (SettingsTab::Updates, "Updates"),
    (SettingsTab::Changelog, "Changelog"),
];

impl LiteLinkApp {
    pub(super) fn draw_settings(&mut self, ui: &mut egui::Ui, pal: Palette, ctx: &egui::Context) {
        let mut cfg = self.state.config();
        ui.label(
            RichText::new("Settings")
                .size(26.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(SPACE_SM);

        // InkMD-style horizontal pill sub-tab strip
        ui.horizontal_wrapped(|ui| {
            for &(tab, label) in SETTINGS_TABS {
                let active = self.settings_tab == tab;
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(label)
                            .size(12.5)
                            .strong()
                            .color(if active {
                                pal.on_primary_container
                            } else {
                                pal.text_primary
                            }),
                    )
                    .fill(if active {
                        pal.primary_container
                    } else {
                        pal.bg_card_high
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if active {
                            pal.primary_container
                        } else {
                            pal.border
                        },
                    ))
                    .rounding(Rounding::same(99.0))
                    .min_size(Vec2::new(0.0, 30.0)),
                );
                if resp.clicked() {
                    self.settings_tab = tab;
                }
            }
        });
        ui.add_space(SPACE_MD);

        match self.settings_tab {
            SettingsTab::Appearance => self.draw_settings_appearance(ui, pal, ctx),
            SettingsTab::Connection => self.draw_settings_connection(ui, pal, &cfg),
            SettingsTab::Notifications => self.draw_settings_notifications(ui, pal, &mut cfg),
            SettingsTab::Transfers => self.draw_settings_transfers(ui, pal, ctx, &mut cfg),
            SettingsTab::Updates => self.draw_settings_updates(ui, pal),
            SettingsTab::Changelog => draw_settings_changelog(ui, pal),
        }
    }

    fn draw_settings_appearance(&mut self, ui: &mut egui::Ui, pal: Palette, ctx: &egui::Context) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Theme Palette")
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.label(
                RichText::new("Choose from 7 themes — changes apply instantly and persist.")
                    .size(12.5)
                    .color(pal.text_muted),
            );
            ui.add_space(SPACE_MD);
            if let Some(next_id) = draw_theme_swatch_grid(ui, pal, &self.theme_id) {
                self.set_theme_id(ctx, next_id);
            }
        });
    }

    fn draw_settings_connection(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        cfg: &AppConfig,
    ) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("PC Identity & Network")
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(SPACE_SM);
            ui.horizontal_wrapped(|ui| {
                ui.label("Device name:");
                ui.add(egui::TextEdit::singleline(&mut self.device_name_draft).char_limit(48));
                if primary_btn(ui, pal, "Save").clicked()
                    && !self.device_name_draft.trim().is_empty()
                {
                    let new_name = self.device_name_draft.trim().to_string();
                    self.state.update_config(|c| c.device_name = new_name);
                    self.refresh_qr_if_needed();
                    self.state.push_activity("Updated PC device name");
                }
            });
            ui.add_space(6.0);
            let lan_ip = self.state.lan_ip();
            ui.label(
                RichText::new(format!(
                    "LAN Endpoint: {}:{}  •  Discovery UDP: {}",
                    lan_ip,
                    cfg.port,
                    litelink_core::DISCOVERY_PORT
                ))
                .size(12.0)
                .monospace()
                .color(pal.text_muted),
            );

            ui.add_space(SPACE_SM);
            self.draw_firewall_banner(ui, pal, cfg.port, litelink_core::DISCOVERY_PORT, true);
        });

        ui.add_space(SPACE_MD);

        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Paired Devices")
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(SPACE_SM);
            if cfg.paired_devices.is_empty() {
                ui.label(
                    RichText::new("No paired devices yet.")
                        .size(12.5)
                        .color(pal.text_muted),
                );
            } else {
                let mut to_unpair = None;
                let mut rename_action: Option<(String, Option<String>)> = None;
                let mut start_rename: Option<(String, String)> = None;
                let mut cancel_rename = false;
                for dev in &cfg.paired_devices {
                    let is_editing = self.renaming_device_id.as_deref() == Some(&dev.device_id);
                    let display_name = dev.display_name();
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(display_name)
                                    .size(13.5)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            let mut sub = format!("{} • {}", dev.model, dev.platform);
                            if dev.custom_name.is_some() {
                                sub = format!("{sub} • Original: {}", dev.name);
                            }
                            ui.label(
                                RichText::new(sub)
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if danger_btn(ui, pal, "Unpair").clicked() {
                                to_unpair = Some(dev.device_id.clone());
                            }
                            if !is_editing && secondary_btn(ui, pal, "Rename").clicked() {
                                start_rename = Some((dev.device_id.clone(), display_name.to_string()));
                            }
                        });
                    });
                    if is_editing {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.rename_device_draft)
                                    .hint_text(&dev.name)
                                    .char_limit(48)
                                    .desired_width(200.0),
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
                    ui.add_space(4.0);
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
        });
    }

    fn draw_settings_notifications(
        &self,
        ui: &mut egui::Ui,
        pal: Palette,
        cfg: &mut AppConfig,
    ) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Desktop Alerts")
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(SPACE_SM);
            let toast_label = if cfg!(target_os = "linux") {
                "Show native Linux desktop notifications"
            } else {
                "Show native Windows Toast notifications"
            };
            if ui
                .checkbox(&mut cfg.show_toast_notifications, toast_label)
                .changed()
            {
                let v = cfg.show_toast_notifications;
                self.state.update_config(|c| c.show_toast_notifications = v);
            }
            ui.add_space(SPACE_SM);
            if secondary_btn(ui, pal, "Send Test Alert").clicked() {
                let test = PhoneNotification {
                    id: format!("test-{}", unix_now()),
                    app: "LiteLink".to_string(),
                    package_name: "dev.litelink.desktop".to_string(),
                    title: "Test Notification".to_string(),
                    body: "Your LiteLink desktop notifications are working!".to_string(),
                    timestamp_unix: unix_now(),
                };
                crate::notifier::handle_phone_notification(&self.state, "local-test", test);
            }
        });

        ui.add_space(SPACE_MD);

        let mut muted_map: BTreeMap<String, String> = BTreeMap::new();
        for dev in &cfg.paired_devices {
            for app in &dev.muted_apps {
                muted_map
                    .entry(app.to_ascii_lowercase())
                    .or_insert_with(|| app.clone());
            }
        }
        let muted_apps: Vec<String> = muted_map.into_values().collect();

        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Muted Apps")
                        .size(15.5)
                        .strong()
                        .color(pal.text_primary),
                );
                if !muted_apps.is_empty() {
                    status_pill(
                        ui,
                        &muted_apps.len().to_string(),
                        pal.bg_card_high,
                        pal.text_muted,
                    );
                }
            });
            ui.add_space(SPACE_SM);
            if muted_apps.is_empty() {
                ui.label(
                    RichText::new(
                        "No muted apps. Click Mute on any notification to silence its app.",
                    )
                    .size(12.5)
                    .color(pal.text_muted),
                );
            } else {
                let mut to_unmute: Option<String> = None;
                for app in muted_apps {
                    ui.horizontal(|ui| {
                        status_pill(ui, &app, pal.nav_active_bg, pal.primary);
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
                    self.state
                        .push_activity(format!("Unmuted notifications from {app_name}"));
                }
            }
        });
    }

    fn draw_settings_transfers(
        &mut self,
        ui: &mut egui::Ui,
        pal: Palette,
        ctx: &egui::Context,
        cfg: &mut AppConfig,
    ) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Folders & Sync")
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(SPACE_SM);

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Downloads:").size(12.5).color(pal.text_muted));
                ui.label(
                    RichText::new(&cfg.download_dir)
                        .monospace()
                        .size(12.0)
                        .color(pal.text_primary),
                );
                if secondary_btn(ui, pal, "Change…").clicked() {
                    if let Some(folder) = rfd::FileDialog::new()
                        .set_title("Choose folder for received files")
                        .set_directory(&cfg.download_dir)
                        .pick_folder()
                    {
                        let next_dir = folder.to_string_lossy().to_string();
                        if !next_dir.is_empty() {
                            cfg.download_dir = next_dir.clone();
                            self.state.update_config(|c| c.download_dir = next_dir.clone());
                            self.state
                                .push_activity(format!("Downloads folder set to {next_dir}"));
                        }
                    }
                }
                if secondary_btn(ui, pal, "Open").clicked() {
                    let _ = open::that(&cfg.download_dir);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Outbox:").size(12.5).color(pal.text_muted));
                ui.label(
                    RichText::new(&cfg.outbox_dir)
                        .monospace()
                        .size(12.0)
                        .color(pal.text_primary),
                );
                if secondary_btn(ui, pal, "Change…").clicked() {
                    if let Some(folder) = rfd::FileDialog::new()
                        .set_title("Choose Outbox folder for auto-sending files")
                        .set_directory(&cfg.outbox_dir)
                        .pick_folder()
                    {
                        let next_dir = folder.to_string_lossy().to_string();
                        if !next_dir.is_empty() {
                            cfg.outbox_dir = next_dir.clone();
                            self.state.update_config(|c| c.outbox_dir = next_dir.clone());
                            self.state
                                .push_activity(format!("Outbox folder set to {next_dir}"));
                        }
                    }
                }
                if secondary_btn(ui, pal, "Open").clicked() {
                    let _ = open::that(&cfg.outbox_dir);
                }
            });

            ui.add_space(SPACE_SM);
            if ui
                .checkbox(&mut cfg.auto_sync_clipboard, "Automatically sync clipboard")
                .changed()
            {
                self.state.set_auto_sync_clipboard(cfg.auto_sync_clipboard);
            }
            if ui
                .checkbox(
                    &mut cfg.watch_outbox_folder,
                    "Auto-send files added to Outbox folder",
                )
                .changed()
            {
                let v = cfg.watch_outbox_folder;
                self.state.update_config(|c| c.watch_outbox_folder = v);
            }
        });

        ui.add_space(SPACE_MD);

        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("System Integration")
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(SPACE_SM);
            if ui
                .checkbox(
                    &mut cfg.close_to_tray,
                    "Keep running in system tray when closed (off = quit immediately)",
                )
                .changed()
            {
                let v = cfg.close_to_tray;
                self.state.update_config(|c| c.close_to_tray = v);
            }
            let autostart_label = if cfg!(target_os = "linux") {
                "Start LiteLink automatically at login"
            } else {
                "Start LiteLink automatically with Windows"
            };
            if ui
                .checkbox(&mut cfg.start_with_windows, autostart_label)
                .changed()
            {
                let v = cfg.start_with_windows;
                self.state.update_config(|c| c.start_with_windows = v);
                let st = self.state.clone();
                let ctx_bg = ctx.clone();
                let os_name = current_os_name();
                if let Err(err) = std::thread::Builder::new()
                    .name("litelink-autostart".to_string())
                    .spawn(move || {
                        if set_start_with_windows(v) {
                            st.push_activity(if v {
                                format!("Enabled start with {os_name}")
                            } else {
                                format!("Disabled start with {os_name}")
                            });
                        } else {
                            st.update_config(|c| c.start_with_windows = !v);
                            st.push_activity(format!(
                                "Could not update {os_name} startup setting"
                            ));
                        }
                        ctx_bg.request_repaint();
                    })
                {
                    self.state.update_config(|c| c.start_with_windows = !v);
                    self.state.push_activity(format!(
                        "Could not update {os_name} startup setting: {err}"
                    ));
                }
            }
            ui.add_space(SPACE_SM);
            if danger_btn(ui, pal, "Quit LiteLink Completely").clicked() {
                self.is_quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn draw_settings_updates(&mut self, ui: &mut egui::Ui, pal: Palette) {
        squircle_card(pal.bg_card, pal.border, 16.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Software Updates")
                        .size(15.5)
                        .strong()
                        .color(pal.text_primary),
                );
                status_pill(
                    ui,
                    &format!("v{APP_VERSION}"),
                    pal.nav_active_bg,
                    pal.primary,
                );
            });
            ui.add_space(SPACE_SM);
            match self.updater.state() {
                UpdateState::Idle => {
                    ui.label(
                        RichText::new(
                            "Downloads installers over HTTPS and verifies SHA256SUMS.txt before launching.",
                        )
                        .size(12.5)
                        .color(pal.text_muted),
                    );
                    ui.add_space(SPACE_SM);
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
                    ui.label(
                        RichText::new("Checking GitHub Releases…")
                            .size(13.0)
                            .color(pal.primary),
                    );
                    ui.add_space(6.0);
                    draw_indeterminate_bar(ui, pal, Vec2::new(220.0, 8.0));
                }
                UpdateState::UpToDate { version } => {
                    ui.horizontal_wrapped(|ui| {
                        status_pill(ui, "Up to date", pal.success_container, pal.success);
                        ui.label(
                            RichText::new(format!("You're running the latest release (v{version})."))
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                    });
                    ui.add_space(SPACE_SM);
                    if secondary_btn(ui, pal, "Check Again").clicked() {
                        self.updater_launch_feedback = None;
                        self.updater.check_in_background();
                    }
                }
                UpdateState::Available {
                    version,
                    title,
                    asset_name,
                    download_url,
                    checksums_url,
                    notes,
                } => {
                    status_pill(
                        ui,
                        &format!("Update available • v{version}"),
                        pal.warning_bg,
                        pal.warning_fg,
                    );
                    ui.add_space(4.0);
                    if !title.is_empty() {
                        ui.label(
                            RichText::new(&title)
                                .size(13.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                    }
                    if !notes.is_empty() {
                        ui.label(RichText::new(notes).size(12.0).color(pal.text_muted));
                    }
                    ui.add_space(SPACE_SM);
                    ui.horizontal_wrapped(|ui| {
                        if primary_btn(ui, pal, &format!("Download {asset_name}")).clicked() {
                            self.updater_launch_feedback = None;
                            self.updater
                                .download_and_verify(asset_name, download_url, checksums_url);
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
                UpdateState::ReadyToInstall {
                    asset_name,
                    path,
                    verified,
                } => {
                    ui.horizontal_wrapped(|ui| {
                        if verified {
                            status_pill(ui, "SHA-256 Verified", pal.success_container, pal.success);
                        } else {
                            status_pill(ui, "Unverified", pal.warning_bg, pal.warning_fg);
                        }
                        ui.label(
                            RichText::new(format!("Ready to install: {asset_name}"))
                                .size(13.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                    });
                    ui.add_space(SPACE_SM);
                    if primary_btn(ui, pal, "Launch Setup Wizard").clicked() {
                        match launch_installer(&path) {
                            Ok(None) => {
                                self.updater_launch_feedback =
                                    Some(("Installer launched.".to_string(), false));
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
                    ui.add_space(SPACE_SM);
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
}

fn draw_settings_changelog(ui: &mut egui::Ui, pal: Palette) {
    for entry in CHANGELOG {
        squircle_card(pal.bg_card, pal.border, 14.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                status_pill(
                    ui,
                    &format!("v{}", entry.version),
                    if entry.version == APP_VERSION {
                        pal.nav_active_bg
                    } else {
                        pal.bg_card_high
                    },
                    if entry.version == APP_VERSION {
                        pal.primary
                    } else {
                        pal.text_primary
                    },
                );
                ui.label(
                    RichText::new(entry.date)
                        .size(12.0)
                        .color(pal.text_muted),
                );
            });
            ui.add_space(6.0);
            for item in entry.highlights {
                ui.label(
                    RichText::new(format!("• {item}"))
                        .size(12.5)
                        .color(pal.text_primary),
                );
            }
        });
        ui.add_space(SPACE_SM);
    }
}
