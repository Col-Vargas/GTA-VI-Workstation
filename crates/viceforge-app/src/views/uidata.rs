//! Static UI artwork, metadata and editable localization resources.

use crate::i18n::tr;
use crate::state::{AppState, PreviewContent, SelectedEntryData, WorkspaceTab};
use crate::{theme, views::format_hex_dump};
use egui::{ColorImage, RichText, ScrollArea, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;
use viceforge_formats::{modding::StagedModEntry, DecodedImage};

pub fn show(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    egui::SidePanel::left("ui_asset_browser")
        .default_width(240.0)
        .width_range(170.0..=340.0)
        .show_inside(ui, |ui| browser(ui, state));

    let Some(sel) = state.selected_entry.as_mut() else {
        ui.heading(tr("UI & Data"));
        ui.label(tr(
            "Select an asset to inspect its artwork or structured data.",
        ));
        return;
    };
    let mut stage = None;
    let mut status = None;
    ui.add(egui::Label::new(RichText::new(&sel.row.display_name).size(18.0).strong()).truncate())
        .on_hover_text(&sel.row.display_name);
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut state.ui_raw, false, tr("Preview"));
        ui.selectable_value(&mut state.ui_raw, true, tr("Raw bytes"));
        ui.label(theme::format_bytes(sel.raw_bytes.len() as u64));
    });
    ui.separator();
    if state.ui_raw {
        let hex = format_hex_dump(&sel.raw_bytes, 8192);
        ScrollArea::both().show(ui, |ui| {
            ui.monospace(hex);
        });
        return;
    }

    match &mut sel.preview {
        PreviewContent::UiAsset {
            images,
            details,
            selected,
        } => {
            ScrollArea::vertical().show(ui, |ui| {
                gallery(
                    ctx,
                    ui,
                    images,
                    selected,
                    &mut state.gallery_thumbs,
                    &mut state.gallery_full,
                );
                ui.collapsing(tr("Scaleform tags and symbols"), |ui| {
                    ui.monospace(details);
                });
            });
        }
        PreviewContent::Textures { images, selected } => {
            ScrollArea::vertical().show(ui, |ui| {
                gallery(
                    ctx,
                    ui,
                    images,
                    selected,
                    &mut state.gallery_thumbs,
                    &mut state.gallery_full,
                );
            });
        }
        PreviewContent::XmlText { xml, editable_pso } => {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut state.ui_xml_source, false, tr("Tree"));
                ui.selectable_value(&mut state.ui_xml_source, true, tr("Source"));
                if ui.button(tr("Save")).clicked() {
                    let filename = sel
                        .row
                        .display_name
                        .rsplit('/')
                        .next()
                        .unwrap_or(&sel.row.display_name);
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(format!("{filename}.xml"))
                        .save_file()
                    {
                        status = Some(match std::fs::write(&path, xml.as_bytes()) {
                            Ok(()) => format!("Saved {}", path.display()),
                            Err(err) => format!("{} · {err}", path.display()),
                        });
                    }
                }
                if *editable_pso && ui.button(tr("Stage PSO edit")).clicked() {
                    stage = Some(viceforge_formats::pso::apply(&sel.raw_bytes, xml));
                }
            });
            ScrollArea::both()
                .max_width(ui.available_width())
                .show(ui, |ui| {
                    if !state.ui_xml_source {
                        if let Ok(doc) = roxmltree::Document::parse(xml) {
                            let mut visible = 0;
                            xml_node(ui, doc.root_element(), 0, &mut visible);
                            return;
                        }
                    }
                    ui.add(
                        egui::TextEdit::multiline(xml)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(ui.available_width())
                            .desired_rows(28),
                    );
                });
        }
        PreviewContent::TextTable { entries, filter } => {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(filter)
                        .hint_text(tr("Search key, label or text"))
                        .desired_width(220.0),
                );
                if ui.button(tr("Stage text edits")).clicked() {
                    stage = Some(viceforge_formats::texttable::apply(&sel.raw_bytes, entries));
                }
            });
            let q = filter.to_lowercase();
            let filtered: Vec<_> = (0..entries.len())
                .filter(|&i| {
                    let (hash, text) = &entries[i];
                    q.is_empty()
                        || text.to_lowercase().contains(&q)
                        || format!("{hash:08x}").contains(q.trim_start_matches("0x"))
                        || state
                            .names
                            .get32(*hash)
                            .is_some_and(|label| label.contains(&q))
                })
                .collect();
            ui.label(format!("{} / {}", filtered.len(), entries.len()));
            ScrollArea::vertical().id_salt("gxt_entries").show_rows(
                ui,
                30.0,
                filtered.len(),
                |ui, range| {
                    for &i in &filtered[range] {
                        let (hash, text) = &mut entries[i];
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [92.0, 26.0],
                                    egui::Label::new(
                                        RichText::new(format!("{hash:08X}")).monospace(),
                                    )
                                    .truncate(),
                                );
                                let label = state.names.get32(*hash).unwrap_or("—");
                                ui.add_sized(
                                    [ui.available_width().min(160.0) * 0.75, 26.0],
                                    egui::Label::new(label).truncate(),
                                )
                                .on_hover_text(label);
                                ui.add(
                                    egui::TextEdit::singleline(text)
                                        .desired_width(ui.available_width()),
                                );
                            });
                        });
                    }
                },
            );
        }
        PreviewContent::Shader {
            records,
            selected,
            filter,
        } => {
            ui.add(
                egui::TextEdit::singleline(filter)
                    .hint_text(tr("Search shaders"))
                    .desired_width(220.0),
            );
            let q = filter.to_ascii_lowercase();
            let items: Vec<_> = records
                .iter()
                .enumerate()
                .filter(|(_, s)| s.name.to_ascii_lowercase().contains(&q))
                .collect();
            ScrollArea::vertical()
                .id_salt("shader_list")
                .max_height(280.0)
                .show_rows(ui, 23.0, items.len(), |ui, range| {
                    for &(i, shader) in &items[range] {
                        let name = format!("{}   {}", shader.stage, shader.name);
                        if ui.selectable_label(*selected == i, name).clicked() {
                            *selected = i;
                        }
                    }
                });
            if let Some(shader) = records.get(*selected) {
                ui.separator();
                ui.heading(&shader.name);
                ui.label(format!(
                    "{} compressed · {} decoded",
                    theme::format_bytes(shader.packed.len() as u64),
                    theme::format_bytes(u64::from(shader.unpacked))
                ));
                let key = ui.id().with(("dxbc", sel.row.entry.name, *selected));
                ui.collapsing("DXBC chunks", |ui| {
                    let parts = ctx.data_mut(|mem| {
                        mem.get_temp_mut_or_insert_with(key, || {
                            viceforge_formats::shader::parts(&sel.raw_bytes, shader)
                                .map_err(|e| e.to_string())
                        })
                        .clone()
                    });
                    match parts {
                        Ok(parts) => {
                            for (name, bytes) in parts {
                                ui.monospace(format!(
                                    "{name:>4}   {}",
                                    theme::format_bytes(u64::from(bytes))
                                ));
                            }
                        }
                        Err(err) => {
                            ui.label(err);
                        }
                    }
                });
            }
        }
        PreviewContent::Summary(text) => {
            ScrollArea::both().show(ui, |ui| {
                ui.monospace(text.as_str());
            });
        }
        PreviewContent::Error(err) => {
            ui.colored_label(theme::ACCENT_ROSE, err.as_str());
        }
        PreviewContent::Model3D { .. }
        | PreviewContent::MapData { .. }
        | PreviewContent::Collision { .. } => {
            if ui.button(tr("3D & World")).clicked() {
                state.active_tab = WorkspaceTab::World3D;
            }
        }
        PreviewContent::Audio { .. } => {
            if ui.button(tr("Audio")).clicked() {
                state.active_tab = WorkspaceTab::Audio;
            }
        }
        PreviewContent::Video { .. } => {
            if ui.button(tr("Videos")).clicked() {
                state.active_tab = WorkspaceTab::Videos;
            }
        }
        PreviewContent::HexOnly => {
            ui.label(tr("No structured preview is available for this asset."));
        }
    }

    if let Some(result) = stage {
        match result {
            Ok(bytes) => {
                let entry = staged(sel, bytes);
                if let Some(existing) = state.staged_mods.iter_mut().find(|m| {
                    m.archive_path == entry.archive_path
                        && m.archive_label == entry.archive_label
                        && m.name_hash == entry.name_hash
                        && m.ty == entry.ty
                }) {
                    *existing = entry;
                } else {
                    state.staged_mods.push(entry);
                }
                status = Some("Edit staged".into());
            }
            Err(err) => status = Some(format!("Edit could not be staged · {err:#}")),
        }
    }
    if let Some(status) = status {
        state.status_line = status;
    }
}

fn staged(sel: &SelectedEntryData, bytes: Vec<u8>) -> StagedModEntry {
    StagedModEntry {
        archive_path: sel.archive_path.clone(),
        archive_label: sel.archive_label.clone(),
        entry_name_display: sel.row.display_name.clone(),
        name_hash: sel.row.entry.name,
        hash32: sel.row.entry.hash32,
        ty: sel.row.entry.ty,
        bytes,
        raw: false,
        description: "UI & Data edit".into(),
    }
}

fn browser(ui: &mut egui::Ui, state: &mut AppState) {
    super::library::show(ui, state, crate::catalog::Group::Data);
}

fn xml_node(ui: &mut egui::Ui, node: roxmltree::Node<'_, '_>, depth: usize, visible: &mut usize) {
    if depth > 64 || *visible >= 3000 {
        return;
    }
    *visible += 1;
    let label = node.tag_name().name();
    if node.first_element_child().is_none() && node.attributes().len() == 0 {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(label).color(theme::ACCENT_CYAN));
            if let Some(text) = node.text() {
                ui.label(text);
            }
        });
        return;
    }
    egui::CollapsingHeader::new(label)
        .id_salt(node.id())
        .default_open(depth == 0)
        .show(ui, |ui| {
            for attr in node.attributes() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(attr.name()).color(theme::ACCENT_CYAN));
                    ui.label(attr.value());
                });
            }
            for child in node.children() {
                if child.is_element() {
                    xml_node(ui, child, depth + 1, visible);
                } else if let Some(text) = child.text().filter(|t| !t.trim().is_empty()) {
                    ui.label(text);
                }
            }
        });
}

fn gallery(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    images: &[DecodedImage],
    selected: &mut usize,
    thumbs: &mut HashMap<usize, TextureHandle>,
    full: &mut Option<(usize, TextureHandle)>,
) {
    let Some(image) = images.get(*selected) else {
        ui.label(tr("This asset contains no supported artwork."));
        return;
    };
    theme::night_card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.strong(&image.name);
            ui.label(format!(
                "{} × {} · {}",
                image.width, image.height, image.format_label
            ));
        });
        if full.as_ref().is_some_and(|(index, _)| *index != *selected) {
            *full = None;
        }
        let handle = &full
            .get_or_insert_with(|| (*selected, image_handle(ctx, image, None)))
            .1;
        let size = Vec2::new(image.width as f32, image.height as f32);
        let scale = (ui.available_width() / size.x).min(360.0 / size.y).min(2.0);
        ui.image((handle.id(), size * scale));
    });
    if images.len() < 2 {
        return;
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        for (i, image) in images.iter().enumerate() {
            let thumb = thumbs
                .entry(i)
                .or_insert_with(|| image_handle(ctx, image, Some(112)));
            let size = thumb.size_vec2();
            let label = egui::Image::new((thumb.id(), size));
            if ui
                .add(
                    egui::Button::image(label)
                        .selected(*selected == i)
                        .min_size(Vec2::new(118.0, 92.0)),
                )
                .on_hover_text(&image.name)
                .clicked()
            {
                *selected = i;
                *full = None;
            }
        }
    });
}

fn image_handle(ctx: &egui::Context, img: &DecodedImage, limit: Option<u32>) -> TextureHandle {
    let limit = limit.unwrap_or(img.width.max(img.height));
    let longest = img.width.max(img.height).max(1);
    let step = longest.div_ceil(limit.max(1));
    let w = img.width.div_ceil(step);
    let h = img.height.div_ceil(step);
    let color = if step == 1 {
        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img.rgba)
    } else {
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let start = ((y * step * img.width + x * step) * 4) as usize;
                pixels.extend_from_slice(&img.rgba[start..start + 4]);
            }
        }
        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels)
    };
    ctx.load_texture(&img.name, color, TextureOptions::LINEAR)
}
