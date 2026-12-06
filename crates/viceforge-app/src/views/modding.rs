//! Modding & Repack Workbench — Safe RPF9 staging, rebuilding to `mods/`, and verification.

use crate::i18n::tr;
use crate::state::{AppState, BgEvent};
use crate::theme;
use egui::{RichText, ScrollArea};

pub fn show(_ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(tr("Modding"))
                .strong()
                .size(15.0)
                .color(theme::ACCENT_AMBER),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr("Choose folder")).clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    state.mod_output_dir = if dir
                        .file_name()
                        .is_some_and(|n| n.eq_ignore_ascii_case("mods"))
                    {
                        dir
                    } else {
                        dir.join("mods")
                    };
                }
            }
        });
    });

    ui.add_space(6.0);

    theme::night_card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Output folder"));
            ui.add(
                egui::Label::new(
                    RichText::new(state.mod_output_dir.display().to_string())
                        .color(theme::TEXT_MUTED),
                )
                .truncate(),
            )
            .on_hover_text(state.mod_output_dir.display().to_string());
        });
    });

    ui.add_space(10.0);

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "{} · {}",
                tr("Staged changes"),
                state.staged_mods.len()
            ))
            .strong()
            .size(12.5),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let can_repack = !state.staged_mods.is_empty() && state.exe.is_some() && !state.busy;
            if ui
                .add_enabled(can_repack, egui::Button::new(tr("Build and verify")))
                .clicked()
            {
                trigger_repack(state);
            }
            if !state.staged_mods.is_empty() && ui.button(tr("Clear list")).clicked() {
                state.staged_mods.clear();
            }
        });
    });

    ui.add_space(6.0);

    if state.staged_mods.is_empty() {
        theme::night_card().show(ui, |ui| {
            ui.label(
                RichText::new(tr("Stage an edit in Explorer, Textures or UI & Data."))
                    .color(theme::TEXT_MUTED),
            );
        });
    } else {
        let mut remove_idx = None;
        ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for (i, item) in state.staged_mods.iter().enumerate() {
                theme::night_card().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        theme::badge_pill(ui, &item.archive_label, theme::ACCENT_AMBER);
                        ui.label(RichText::new(&item.entry_name_display).strong());
                        ui.label(
                            RichText::new(format!(
                                "({}) — {}",
                                theme::format_bytes(item.bytes.len() as u64),
                                item.description
                            ))
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(tr("Remove")).clicked() {
                                remove_idx = Some(i);
                            }
                        });
                    });
                });
                ui.add_space(4.0);
            }
        });
        if let Some(idx) = remove_idx {
            state.staged_mods.remove(idx);
        }
    }

    if !state.repack_reports.is_empty() {
        ui.add_space(12.0);
        ui.label(
            RichText::new(tr("Verification"))
                .strong()
                .size(12.5)
                .color(theme::ACCENT_EMERALD),
        );
        ui.add_space(4.0);
        ScrollArea::vertical().show(ui, |ui| {
            for rep in state.repack_reports.iter().rev() {
                theme::night_card().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let ok = rep.verify_issues.is_empty();
                        theme::badge_pill(
                            ui,
                            if ok { tr("Verified") } else { tr("Warnings") },
                            if ok {
                                theme::ACCENT_EMERALD
                            } else {
                                theme::ACCENT_AMBER
                            },
                        );
                        ui.label(RichText::new(rep.output_path.display().to_string()).strong());
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                rep.replaced_count,
                                tr("Staged changes")
                            ))
                            .color(theme::TEXT_MUTED),
                        );
                    });
                    for issue in rep.verify_issues.iter().take(10) {
                        ui.label(RichText::new(issue).size(11.5).color(theme::ACCENT_AMBER));
                    }
                });
                ui.add_space(4.0);
            }
        });
    }
}

fn trigger_repack(state: &mut AppState) {
    let Some(exe) = state.exe.clone() else {
        return;
    };
    let Some(first) = state.staged_mods.first() else {
        return;
    };
    let target_path = first.archive_path.clone();
    let target_label = first.archive_label.clone();
    let staged: Vec<_> = state
        .staged_mods
        .iter()
        .filter(|s| s.archive_path == target_path && s.archive_label == target_label)
        .cloned()
        .collect();
    let names = state.names.clone();
    let out_dir = state.mod_output_dir.clone();
    let tx = state.tx.clone();

    state.busy = true;
    state.status_line = format!(
        "Repack yapılıyor: {} ({} değişiklik)...",
        target_path.display(),
        staged.len()
    );

    std::thread::spawn(
        move || match vicerpf_core::rpf::Archive::open(&exe, &target_path) {
            Ok(arc) => match viceforge_formats::modding::repack_archive(
                &exe, &names, &arc, &staged, &out_dir,
            ) {
                Ok(report) => {
                    let _ = tx.send(BgEvent::RepackFinished(report));
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::Error(format!("Repack hatası: {e:#}")));
                }
            },
            Err(e) => {
                let _ = tx.send(BgEvent::Error(format!(
                    "Hedef arşiv açılamadı ({}): {e:#}",
                    target_path.display()
                )));
            }
        },
    );
}
