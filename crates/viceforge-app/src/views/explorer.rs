//! Explorer View — RPF9 Archive Browser + Instant Smart Preview.

use crate::state::{AppState, PreviewContent, WorkspaceTab};
use crate::views::{get_or_build_texture, show_3d_viewport};
use crate::{i18n::tr, theme};
use egui::{RichText, ScrollArea, Vec2};
use egui_extras::{Column, TableBuilder};
use viceforge_formats::modding::StagedModEntry;
use viceforge_formats::AssetKind;

pub fn show(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    // 3-column clean layout: Archives | Entries | Live Preview
    egui::SidePanel::left("rpf_archives_list")
        .resizable(true)
        .default_width(180.0)
        .min_width(145.0)
        .max_width(300.0)
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            ui.label(
                RichText::new(tr("Archives"))
                    .size(11.5)
                    .strong()
                    .color(theme::TEXT_MUTED),
            );
            ui.add_space(4.0);
            if state.top_rpf_files.is_empty() {
                ui.label(
                    RichText::new(tr("No game folder selected"))
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
            } else {
                let mut open_req = None;
                ScrollArea::vertical().show(ui, |ui| {
                    let active_root = state.archive_stack.first().map(|l| l.archive.path.clone());
                    for path in &state.top_rpf_files {
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?.rpf");
                        let selected = active_root.as_ref() == Some(path);
                        let resp = ui
                            .add_enabled(
                                !state.busy,
                                egui::Button::new(name).selected(selected).truncate(),
                            )
                            .on_hover_text(path.display().to_string());
                        if resp.clicked() {
                            open_req = Some(path.clone());
                        }
                    }
                });
                if let Some(p) = open_req {
                    state.open_top_archive(p);
                }
            }
        });

    if state.selected_entry.is_some() {
        let max_width = (ui.available_width() * 0.53).max(205.0);
        egui::SidePanel::right("explorer_preview_pane")
            .resizable(true)
            .default_width(400.0_f32.min(max_width))
            .width_range(205.0..=max_width)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show_inside(ui, |ui| {
                show_preview_pane(ctx, ui, state);
            });
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG_DEEP)
                .inner_margin(egui::Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            show_entry_list(ui, state);
        });
}

fn show_entry_list(ui: &mut egui::Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        if state.archive_stack.len() > 1
            && ui
                .add_enabled(!state.busy, egui::Button::new(tr("Back")))
                .clicked()
        {
            state.archive_stack.pop();
            state.selected_entry = None;
            state.active_3d_mesh = None;
        }
        let breadcrumb = state
            .archive_stack
            .iter()
            .map(|l| l.title.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        let title = if breadcrumb.is_empty() {
            tr("Explorer")
        } else {
            &breadcrumb
        };
        ui.add(egui::Label::new(RichText::new(title).size(18.0).strong()).truncate())
            .on_hover_text(title);
    });

    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.search_query)
                .hint_text(tr("Search files"))
                .desired_width(ui.available_width().min(250.0)),
        );
        if ui
            .add_enabled(
                !state.name_scan && state.exe.is_some(),
                egui::Button::new(tr("Import dictionary")),
            )
            .clicked()
        {
            state.choose_dictionary();
        }
    });
    if state.name_scan {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.small(tr("Matching archive names…"));
        });
    } else if !state.name_status.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(format!("{} · {}", tr("File name"), state.name_status)).small(),
            )
            .truncate(),
        );
    }

    if state.current_layer().is_none() {
        ui.add_space(12.0);
        ui.label(tr("Select an archive"));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(state.kind_filter.is_none(), tr("All"))
            .clicked()
        {
            state.kind_filter = None;
        }
        for kind in [
            AssetKind::Archive,
            AssetKind::Texture,
            AssetKind::Model3D,
            AssetKind::MapData,
            AssetKind::Collision,
            AssetKind::UiAsset,
            AssetKind::MetadataXml,
            AssetKind::TextTable,
            AssetKind::Shader,
            AssetKind::Script,
            AssetKind::Audio,
            AssetKind::Video,
        ] {
            let active = state.kind_filter == Some(kind);
            if ui
                .selectable_label(active, theme::kind_label(kind))
                .clicked()
            {
                state.kind_filter = if active { None } else { Some(kind) };
            }
        }
    });
    ui.separator();

    let layer = state.current_layer().unwrap();
    let q = state.search_query.trim().to_ascii_lowercase();
    let hash_query = q.strip_prefix("0x").unwrap_or(&q);
    let search_hash = !hash_query.is_empty() && hash_query.bytes().all(|b| b.is_ascii_hexdigit());
    let filtered: Vec<_> = layer
        .rows
        .iter()
        .filter(|r| {
            let category = state.kind_filter.is_none_or(|kind| {
                r.kind == kind || kind == AssetKind::MapData && r.kind == AssetKind::Archetype
            });
            category
                && (q.is_empty()
                    || r.display_name.contains(&q)
                    || r.ext.contains(&q)
                    || (search_hash && format!("{:016x}", r.entry.name).contains(hash_query)))
        })
        .collect();
    if filtered.is_empty() {
        ui.label(tr("No files match your search."));
        return;
    }

    let selected = state.selected_entry.as_ref().map(|x| x.row.index);
    let mut requested = None;
    let size_width = if ui.available_width() >= 360.0 {
        85.0
    } else {
        62.0
    };
    TableBuilder::new(ui)
        .id_salt(("archive_table", &layer.archive.path, layer.archive.base))
        .striped(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .sense(egui::Sense::click())
        .column(Column::exact(30.0).clip(true))
        .column(Column::remainder().clip(true))
        .column(Column::exact(62.0).clip(true))
        .column(Column::exact(size_width).clip(true))
        .header(24.0, |mut head| {
            head.col(|ui| {
                ui.add(egui::Label::new(tr("Type")).truncate());
            });
            head.col(|ui| {
                ui.strong(tr("File name"));
            });
            head.col(|ui| {
                ui.add(egui::Label::new(tr("Format")).truncate());
            });
            head.col(|ui| {
                ui.add(egui::Label::new(tr("Size")).truncate());
            });
        })
        .body(|body| {
            body.rows(26.0, filtered.len(), |mut table_row| {
                let row = filtered[table_row.index()];
                table_row.set_selected(selected == Some(row.index));
                table_row.col(|ui| {
                    theme::asset_icon(ui, row.kind, theme::asset_kind_color(row.kind));
                });
                table_row.col(|ui| {
                    if state.names.get(row.entry.name).is_some() {
                        ui.add(egui::Label::new(&row.display_name).truncate());
                    } else {
                        ui.add(
                            egui::Label::new(format!(
                                "{} · {:08x}",
                                tr("Unresolved"),
                                row.entry.name as u32
                            ))
                            .truncate(),
                        );
                    }
                });
                table_row.col(|ui| {
                    ui.monospace(if row.ext.is_empty() { "—" } else { &row.ext });
                });
                table_row.col(|ui| {
                    ui.small(theme::format_bytes(row.size));
                });
                let protection = if row.encrypted { " · AES" } else { "" };
                let response = table_row.response().on_hover_text(format!(
                    "{}\n0x{:016X} · {} / {}{}",
                    row.display_name,
                    row.entry.name,
                    theme::format_bytes(row.size),
                    theme::format_bytes(row.stored),
                    protection
                ));
                if response.clicked() {
                    requested = Some(row.clone());
                }
            })
        });

    if let Some(row) = requested {
        if row.is_nested_rpf {
            state.open_nested_archive(row.entry, row.display_name);
        } else {
            state.select_and_decode_entry(row);
        }
    }
}

fn show_preview_pane(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    ui.label(
        RichText::new(tr("Preview"))
            .size(11.5)
            .strong()
            .color(theme::TEXT_MUTED),
    );
    ui.add_space(6.0);

    let Some(sel) = state.selected_entry.as_ref() else {
        theme::night_card().show(ui, |ui| {
            ui.label(RichText::new(tr("Select a file to preview it.")).color(theme::TEXT_MUTED));
        });
        return;
    };

    // Header card with actions
    let entry_name = sel.row.display_name.clone();
    let entry_size = sel.raw_bytes.len();
    let entry_kind = sel.row.kind;
    let archive_path = sel.archive_path.clone();
    let archive_label = sel.archive_label.clone();
    let entry_meta = sel.row.entry.clone();

    theme::night_card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            theme::badge_pill(
                ui,
                theme::kind_label(entry_kind),
                theme::asset_kind_color(entry_kind),
            );
            ui.add(egui::Label::new(RichText::new(&entry_name).strong().size(13.5)).truncate())
                .on_hover_text(&entry_name);
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "Boyut: {} · Virt: {} · Hash: 0x{:016X}",
                theme::format_bytes(entry_size as u64),
                theme::format_bytes(entry_meta.virt),
                entry_meta.name
            ))
            .size(11.5)
            .color(theme::TEXT_MUTED),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Export file")).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(super::leaf(&entry_name))
                    .save_file()
                {
                    if let Some(entry) = &state.selected_entry {
                        state.status_line = match std::fs::write(&path, entry.raw_bytes.as_slice()) {
                            Ok(()) => format!("{} · {}", tr("Export"), path.display()),
                            Err(e) => e.to_string(),
                        };
                    }
                }
            }
            if ui.button(tr("Stage replacement")).clicked() {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    if let Ok(new_bytes) = std::fs::read(&path) {
                        state.staged_mods.push(StagedModEntry {
                            archive_path,
                            archive_label,
                            entry_name_display: entry_name.clone(),
                            name_hash: entry_meta.name,
                            hash32: entry_meta.hash32,
                            ty: entry_meta.ty,
                            bytes: new_bytes,
                            raw: false,
                            description: format!(
                                "{} · {}",
                                tr("Stage replacement"),
                                path.display()
                            ),
                        });
                        state.status_line = format!("Modding Workbench'e eklendi: {entry_name}");
                    }
                }
            }
        });
    });

    ui.add_space(8.0);

    // Content preview
    let mut jump_tab: Option<WorkspaceTab> = None;
    let preview_kind = match &state.selected_entry.as_ref().unwrap().preview {
        PreviewContent::Textures { images, selected } => {
            Some((images.get(*selected), images.len(), *selected))
        }
        _ => None,
    };

    if let Some((Some(img), count, index)) = preview_kind {
        let handle = get_or_build_texture(
            ctx,
            &mut state.cached_egui_tex,
            state.channel_view,
            img,
            &format!("preview:{entry_name}:{index}"),
        );
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} · {}x{} · {} ({count} doku)",
                    img.name, img.width, img.height, img.format_label
                ))
                .size(12.0)
                .color(theme::ACCENT_CYAN),
            );
            if ui.button(tr("Textures")).clicked() {
                jump_tab = Some(WorkspaceTab::Textures);
            }
        });
        ui.add_space(4.0);
        let avail = ui.available_size();
        let scale = (avail.x / img.width.max(1) as f32)
            .min((avail.y - 20.0).max(150.0) / img.height.max(1) as f32)
            .min(1.5);
        ui.image((
            handle.id(),
            Vec2::new(img.width as f32 * scale, img.height as f32 * scale),
        ));
    } else {
        let mesh_opt = match &state.selected_entry.as_ref().unwrap().preview {
            PreviewContent::Model3D { mesh, .. } => Some((mesh.clone(), tr("3D & World"))),
            PreviewContent::MapData { mesh, .. } => Some((mesh.clone(), tr("Map"))),
            PreviewContent::Collision { mesh } => Some((mesh.clone(), tr("Collision"))),
            _ => None,
        };
        if let Some((mesh, label)) = mesh_opt {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).color(theme::ACCENT_VIOLET));
                if ui.button(tr("3D & World")).clicked() {
                    jump_tab = Some(WorkspaceTab::World3D);
                }
            });
            ui.add_space(4.0);
            show_3d_viewport(ui, state, mesh, ui.available_height().max(260.0));
        } else {
            let sel = state.selected_entry.as_ref().unwrap();
            match &sel.preview {
                PreviewContent::XmlText { xml, .. } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("PSIN / XML").color(theme::ACCENT_CYAN));
                        if ui.button(tr("UI & Data")).clicked() {
                            jump_tab = Some(WorkspaceTab::UiData);
                        }
                    });
                    ScrollArea::both().show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut xml.as_str())
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });
                }
                PreviewContent::TextTable { entries, .. } => {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("GXT2 · {}", entries.len()))
                                .color(theme::ACCENT_AMBER),
                        );
                        if ui.button(tr("UI & Data")).clicked() {
                            jump_tab = Some(WorkspaceTab::UiData);
                        }
                    });
                    ScrollArea::vertical().show(ui, |ui| {
                        for (k, v) in entries.iter().take(80) {
                            ui.label(
                                RichText::new(format!("0x{k:08X}  {v}"))
                                    .monospace()
                                    .size(11.5),
                            );
                        }
                    });
                }
                PreviewContent::Audio { streams, .. } => {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("ADAT / AWC · {}", streams.len()))
                                .color(theme::ACCENT_EMERALD),
                        );
                        if ui.button(tr("Audio")).clicked() {
                            jump_tab = Some(WorkspaceTab::Audio);
                        }
                    });
                }
                PreviewContent::Video { info_text, .. } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(info_text).color(theme::ACCENT_ROSE));
                        if ui.button(tr("Videos")).clicked() {
                            jump_tab = Some(WorkspaceTab::Videos);
                        }
                    });
                }
                PreviewContent::Error(err) => {
                    theme::night_card().show(ui, |ui| {
                        ui.label(RichText::new(err).color(theme::ACCENT_ROSE));
                    });
                }
                PreviewContent::UiAsset { images, .. } => {
                    ui.label(format!("{} UI / HUD images", images.len()));
                    if ui.button(tr("UI & Data")).clicked() {
                        jump_tab = Some(WorkspaceTab::UiData);
                    }
                }
                PreviewContent::Summary(text) => {
                    ui.label(text.lines().next().unwrap_or_default());
                    if ui.button(tr("UI & Data")).clicked() {
                        jump_tab = Some(WorkspaceTab::UiData);
                    }
                }
                PreviewContent::Shader { records, .. } => {
                    ui.label(format!("{} shaders", records.len()));
                    if ui.button(tr("UI & Data")).clicked() {
                        jump_tab = Some(WorkspaceTab::UiData);
                    }
                }
                _ => {
                    ui.label(tr("No structured preview is available for this asset."));
                    if ui.button(tr("UI & Data")).clicked() {
                        jump_tab = Some(WorkspaceTab::UiData);
                    }
                }
            }
        }
    }

    if let Some(t) = jump_tab {
        state.active_tab = t;
    }
}
