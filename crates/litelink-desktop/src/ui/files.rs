use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, pos2, Align, Frame, Layout, Margin, RichText, Rounding, Sense, Stroke, Vec2};
use litelink_core::format_bytes;

use crate::clipboard::write_system_clipboard;
use crate::ui::theme::{
    danger_btn, draw_indeterminate_bar, file_type_badge, paint_dashed_rect, pill_progress_bar,
    primary_btn, relative_age, secondary_btn, squircle_card, status_pill, truncate_middle,
    Palette, SPACE_MD, SPACE_SM,
};
use crate::ui::LiteLinkApp;

impl LiteLinkApp {
    pub(super) fn draw_files(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let cfg = self.state.config();
        ui.label(
            RichText::new("Files & Clipboard")
                .size(26.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.label(
            RichText::new("Fast 64 KB disk-to-network streaming and real-time clipboard sync.")
                .size(13.5)
                .color(pal.text_muted),
        );
        ui.add_space(SPACE_MD);

        // Outbox / Send File Dropzone
        let dz_resp = Frame::none()
            .fill(pal.bg_card)
            .rounding(Rounding::same(18.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let (drop_rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(drop_rect, Rounding::same(12.0), pal.nav_active_bg);
                    let c = drop_rect.center();
                    let s = Stroke::new(2.0_f32, pal.primary);
                    p.line_segment([pos2(c.x, c.y + 8.0), pos2(c.x, c.y - 7.0)], s);
                    p.line_segment([pos2(c.x - 5.5, c.y - 1.5), pos2(c.x, c.y - 7.0)], s);
                    p.line_segment([pos2(c.x + 5.5, c.y - 1.5), pos2(c.x, c.y - 7.0)], s);
                    p.line_segment([pos2(c.x - 9.0, c.y + 11.0), pos2(c.x + 9.0, c.y + 11.0)], s);

                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Drop files anywhere to send")
                                .size(15.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("Outbox: {}", cfg.outbox_dir))
                                    .size(12.0)
                                    .color(pal.text_muted),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&cfg.outbox_dir);
                    });
                });
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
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
            });
        paint_dashed_rect(ui.painter(), dz_resp.response.rect, pal.primary_container, 18.0);

        // Active Transfers
        let active_transfers: Vec<_> = self
            .state
            .with_lock(|d| d.active_transfers.values().cloned().collect());
        if !active_transfers.is_empty() {
            ui.add_space(SPACE_MD);
            ui.label(
                RichText::new("Active Transfers")
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(SPACE_SM);
            for t in active_transfers {
                squircle_card(pal.bg_card, pal.primary_container, 14.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        status_pill(
                            ui,
                            if t.direction == "sending" {
                                "Uploading"
                            } else {
                                "Downloading"
                            },
                            pal.nav_active_bg,
                            pal.primary,
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&t.file_name).strong().color(pal.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&t.file_name);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if danger_btn(ui, pal, "Cancel").clicked() {
                                if let Some(name) = self.state.cancel_transfer(t.id) {
                                    self.state.broadcast(
                                        litelink_core::protocol::ServerMessage::CancelTransfer {
                                            file_name: name,
                                        },
                                    );
                                }
                            }
                            let detail = match t.total_bytes {
                                Some(total) if total > 0 => format!(
                                    "{} / {}",
                                    format_bytes(t.transferred_bytes),
                                    format_bytes(total)
                                ),
                                _ => format_bytes(t.transferred_bytes),
                            };
                            ui.label(
                                RichText::new(detail)
                                    .size(12.0)
                                    .monospace()
                                    .color(pal.text_muted),
                            );
                        });
                    });
                    ui.add_space(SPACE_SM);
                    match t.total_bytes {
                        Some(total) if total > 0 => {
                            let p = (t.transferred_bytes as f32 / total as f32).clamp(0.0, 1.0);
                            let w = ui.available_width();
                            pill_progress_bar(ui, pal, p, w, 10.0, pal.primary_container);
                        }
                        _ => {
                            let w = ui.available_width();
                            draw_indeterminate_bar(ui, pal, Vec2::new(w, 10.0));
                        }
                    }
                });
                ui.add_space(SPACE_SM);
            }
        }

        // Offered Queue
        ui.add_space(SPACE_MD);
        ui.label(
            RichText::new("Outgoing Queue")
                .size(15.5)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(SPACE_SM);
        let offered_with_paths = self.state.with_lock(|d| {
            d.offered_files
                .iter()
                .map(|r| (r.info.clone(), r.path.clone()))
                .collect::<Vec<_>>()
        });
        if offered_with_paths.is_empty() {
            squircle_card(pal.bg_card, pal.border, 12.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("No outgoing files right now.").color(pal.text_muted),
                );
            });
        } else {
            let mut remove_id = None;
            for (f, path) in offered_with_paths {
                squircle_card(pal.bg_card, pal.border, 12.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        file_type_badge(ui, pal, &f.name);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(truncate_middle(&f.name, 40))
                                        .strong()
                                        .color(pal.text_primary),
                                )
                                .on_hover_text(&f.name);
                                if f.auto_send {
                                    status_pill(ui, "Auto", pal.nav_active_bg, pal.primary);
                                }
                            });
                            ui.label(
                                RichText::new(format!(
                                    "{} • {}",
                                    format_bytes(f.size),
                                    relative_age(f.added_unix)
                                ))
                                .size(11.5)
                                .color(pal.text_muted),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_btn(ui, pal, "Remove").clicked() {
                                remove_id = Some(f.id.clone());
                            }
                            if secondary_btn(ui, pal, "Open Folder").clicked() {
                                if let Some(parent) = path.parent() {
                                    let _ = open::that(parent);
                                }
                            }
                            if secondary_btn(ui, pal, "Open").clicked() {
                                let _ = open::that(&path);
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

        // Received Files
        ui.add_space(SPACE_MD);
        ui.label(
            RichText::new("Received from Phone")
                .size(15.5)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(SPACE_SM);
        let received = self
            .state
            .with_lock(|d| d.received_files.iter().cloned().collect::<Vec<_>>());
        if received.is_empty() {
            squircle_card(pal.bg_card, pal.border, 12.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("No received files yet.").color(pal.text_muted));
            });
        } else {
            for f in received {
                squircle_card(pal.bg_card, pal.border, 12.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        file_type_badge(ui, pal, &f.name);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(truncate_middle(&f.name, 40))
                                    .strong()
                                    .color(pal.text_primary),
                            )
                            .on_hover_text(&f.name);
                            let from = if f.from_device.is_empty() {
                                String::new()
                            } else {
                                format!(" • from {}", f.from_device)
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{} • {}{}",
                                    format_bytes(f.size),
                                    relative_age(f.received_unix),
                                    from
                                ))
                                .size(11.5)
                                .color(pal.text_muted),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_btn(ui, pal, "Open Folder").clicked() {
                                if let Some(parent) = Path::new(&f.saved_path).parent() {
                                    let _ = open::that(parent);
                                }
                            }
                            if secondary_btn(ui, pal, "Open").clicked() {
                                let _ = open::that(&f.saved_path);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        }

        // Clipboard History Section
        ui.add_space(20.0);
        self.draw_clipboard_section(ui, pal, cfg.auto_sync_clipboard);
    }

    fn draw_clipboard_section(&mut self, ui: &mut egui::Ui, pal: Palette, auto_sync: bool) {
        let confirm_active = self
            .clipboard_clear_confirm_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        if !confirm_active {
            self.clipboard_clear_confirm_until = None;
        }

        ui.label(
            RichText::new("Clipboard History")
                .size(18.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(SPACE_SM);

        ui.horizontal_wrapped(|ui| {
            let mut toggle = auto_sync;
            if ui.checkbox(&mut toggle, "Auto-sync clipboard").changed() {
                self.state.set_auto_sync_clipboard(toggle);
            }
            ui.add_space(12.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.clipboard_filter)
                    .hint_text("Search history…")
                    .desired_width(220.0),
            );
            if confirm_active {
                if danger_btn(ui, pal, "Confirm Clear?").clicked() {
                    self.state.with_lock(|d| d.clipboard_history.clear());
                    self.state.push_activity("Cleared clipboard history");
                    self.clipboard_clear_confirm_until = None;
                }
                if secondary_btn(ui, pal, "Cancel").clicked() {
                    self.clipboard_clear_confirm_until = None;
                }
            } else if secondary_btn(ui, pal, "Clear").clicked() {
                self.clipboard_clear_confirm_until = Some(Instant::now() + Duration::from_secs(4));
            }
        });
        ui.add_space(SPACE_SM);

        let filter = self.clipboard_filter.to_ascii_lowercase();
        let history = self
            .state
            .with_lock(|d| d.clipboard_history.iter().cloned().collect::<Vec<_>>());
        if history.is_empty() {
            squircle_card(pal.bg_card, pal.border, 12.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("Copy text on either device to see it appear here.")
                        .color(pal.text_muted),
                );
            });
            return;
        }
        for entry in history {
            if !filter.is_empty() && !entry.text.to_ascii_lowercase().contains(&filter) {
                continue;
            }
            squircle_card(pal.bg_card, pal.border, 12.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    status_pill(ui, &entry.source, pal.nav_active_bg, pal.primary);
                    ui.label(
                        RichText::new(relative_age(entry.timestamp_unix))
                            .size(11.5)
                            .color(pal.text_muted),
                    );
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
            ui.add_space(6.0);
        }
    }
}
