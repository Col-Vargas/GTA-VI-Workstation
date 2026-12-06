//! 3D Studio & World Map View — Hardware-accelerated `wgpu` 3D Model Inspector + 3D World Map.

use crate::i18n::tr;
use crate::state::{AppState, BgEvent, PreviewContent};
use crate::theme;
use crate::viewport3d::{SceneMesh, ShadingMode};
use crate::views::show_3d_viewport;
use egui::{Pos2, RichText, ScrollArea, Stroke};
use std::sync::Arc;
use viceforge_formats::AssetKind;

pub fn show(_ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    super::library::panel(ui, state, crate::catalog::Group::World);
    let mut requested_model = None;
    // Top toolbar for 3D Studio
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(tr("3D & World"))
                .strong()
                .size(15.0)
                .color(theme::ACCENT_VIOLET),
        );
        ui.separator();

        for (mode, label) in [
            (ShadingMode::NightStudio, tr("Textured")),
            (ShadingMode::Normals, tr("Normals")),
            (ShadingMode::Solid, tr("Solid")),
            (ShadingMode::Wireframe, tr("Wireframe")),
        ] {
            if ui.selectable_label(state.shading == mode, label).clicked() {
                state.shading = mode;
            }
        }
        ui.separator();
        if ui.button(tr("Reset camera")).clicked() {
            if let Some(m) = &state.active_3d_mesh {
                state.camera.target = m.center;
                state.camera.distance = (m.radius * 2.4).max(2.0);
                state.camera.yaw = 0.7;
                state.camera.pitch = 0.45;
            }
        }
        if ui.button(tr("Scan maps")).clicked() {
            scan_current_archive_maps(state);
        }
        ui.checkbox(&mut state.show_world_2d_overlay, tr("2D map"));

        // Export OBJ if a 3D model is active
        if let Some(sel) = state.selected_entry.as_ref() {
            if let PreviewContent::Model3D { drawables, .. } = &sel.preview {
                let obj_name = format!("{}.obj", sel.row.display_name);
                if ui.button(tr("Export")).clicked() {
                    let obj_text = viceforge_formats::drawables_to_obj(drawables);
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(super::leaf(&obj_name))
                        .save_file()
                    {
                        state.status_line = match std::fs::write(&path, obj_text) {
                            Ok(()) => format!("OBJ · {}", path.display()),
                            Err(e) => e.to_string(),
                        };
                    }
                }
            }
        }
    });

    ui.add_space(8.0);

    // Right inspector panel for entity/map details or 2D radar
    egui::SidePanel::right("world3d_inspector")
        .resizable(true)
        .default_width(300.0)
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            ui.label(
                RichText::new(tr("Scene"))
                    .size(11.5)
                    .strong()
                    .color(theme::TEXT_MUTED),
            );
            ui.add_space(6.0);

            if let Some(mesh) = &state.active_3d_mesh {
                theme::night_card().show(ui, |ui| {
                    ui.label(format!("{} · {}", tr("Triangles"), mesh.tri_count));
                    ui.label(format!("{} · {}", tr("Vertices"), mesh.vert_count));
                    if !mesh.diffuse.is_empty() {
                        ui.label(format!("{} · {}", tr("Textures"), mesh.diffuse.len()));
                    }
                    ui.label(format!(
                        "{} · ({:.1}, {:.1}, {:.1})",
                        tr("Center"),
                        mesh.center.x,
                        mesh.center.y,
                        mesh.center.z
                    ));
                    ui.label(format!("{} · {:.1} m", tr("Radius"), mesh.radius));
                });
            }

            if let Some(PreviewContent::MapData { summary, .. }) =
                state.selected_entry.as_ref().map(|s| &s.preview)
            {
                if !summary.archetypes.is_empty() {
                    ui.strong("Archetype");
                    ScrollArea::vertical()
                        .id_salt("archetype_models")
                        .show_rows(ui, 26.0, summary.archetypes.len(), |ui, range| {
                            for object in &summary.archetypes[range] {
                                let name = state.names.get32(object.name_hash).map_or_else(
                                    || format!("{:08X}", object.name_hash),
                                    str::to_owned,
                                );
                                if ui
                                    .add(egui::Button::new(&name).truncate())
                                    .on_hover_text(&name)
                                    .clicked()
                                {
                                    requested_model = Some(object.name_hash);
                                }
                            }
                        });
                }
            }

            // 2D Top-Down Map Radar if entities exist
            let entities_for_radar = state
                .selected_entry
                .as_ref()
                .and_then(|s| match &s.preview {
                    PreviewContent::MapData { summary, .. } => Some(summary.entities.as_slice()),
                    _ => None,
                })
                .unwrap_or(&state.world_entities);

            if state.show_world_2d_overlay && !entities_for_radar.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("{} · {}", tr("2D map"), entities_for_radar.len()))
                        .size(11.5)
                        .strong()
                        .color(theme::ACCENT_EMERALD),
                );
                let (rect, radar) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 200.0),
                    egui::Sense::click(),
                );
                let p = ui.painter();
                p.rect_filled(rect, 8.0, theme::BG_DEEP);
                p.rect_stroke(
                    rect,
                    8.0,
                    Stroke::new(1.0, theme::BORDER),
                    egui::StrokeKind::Outside,
                );

                let mut min_x = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for e in entities_for_radar {
                    min_x = min_x.min(e.pos[0]);
                    max_x = max_x.max(e.pos[0]);
                    min_y = min_y.min(e.pos[1]);
                    max_y = max_y.max(e.pos[1]);
                }
                let span_x = (max_x - min_x).max(1.0);
                let span_y = (max_y - min_y).max(1.0);
                let step = (entities_for_radar.len() / 3000).max(1);
                let pointer = radar.hover_pos();
                let mut nearest = None;
                for e in entities_for_radar.iter().step_by(step) {
                    let nx = (e.pos[0] - min_x) / span_x;
                    let ny = 1.0 - (e.pos[1] - min_y) / span_y;
                    let pt = Pos2::new(
                        rect.left() + 8.0 + nx * (rect.width() - 16.0),
                        rect.top() + 8.0 + ny * (rect.height() - 16.0),
                    );
                    p.circle_filled(pt, 1.5, theme::ACCENT_CYAN);
                    if let Some(pointer) = pointer {
                        let distance = pointer.distance_sq(pt);
                        if distance <= 36.0 && nearest.is_none_or(|(best, _)| distance < best) {
                            nearest = Some((distance, e.archetype_hash));
                        }
                    }
                }
                if let Some((_, hash)) = nearest {
                    let display = state
                        .names
                        .get32(hash)
                        .map_or_else(|| format!("{hash:08X}"), str::to_owned);
                    if radar.clicked() {
                        requested_model = Some(hash);
                    }
                    radar.on_hover_text(display);
                }
            }

            if !entities_for_radar.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(tr("Map"))
                        .size(11.0)
                        .strong()
                        .color(theme::TEXT_MUTED),
                );
                ScrollArea::vertical().id_salt("map_placements").show_rows(
                    ui,
                    26.0,
                    entities_for_radar.len(),
                    |ui, range| {
                        for ent in &entities_for_radar[range] {
                            let display = state.names.get32(ent.archetype_hash).map_or_else(
                                || format!("{:08X}", ent.archetype_hash),
                                str::to_owned,
                            );
                            let label = format!(
                                "{display} · {:.0}, {:.0}, {:.0}",
                                ent.pos[0], ent.pos[1], ent.pos[2]
                            );
                            if ui
                                .add(egui::Button::new(&label).truncate())
                                .on_hover_text(&label)
                                .clicked()
                            {
                                requested_model = Some(ent.archetype_hash);
                            }
                        }
                    },
                );
            }
        });

    if let Some(hash) = requested_model {
        state.open_map_model(hash);
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG_DEEP)
                .inner_margin(egui::Margin::same(6)),
        )
        .show_inside(ui, |ui| {
            if let Some(mesh) = state.active_3d_mesh.clone() {
                show_3d_viewport(ui, state, mesh, ui.available_height());
            } else {
                theme::night_card().show(ui, |ui| {
                    ui.label(
                        RichText::new(tr("Select a file to preview it."))
                            .color(theme::TEXT_MUTED),
                    );
                });
            }
        });
}

fn scan_current_archive_maps(state: &mut AppState) {
    if state.busy {
        return;
    }
    let (Some(exe), Some(layer)) = (state.exe.clone(), state.current_layer()) else {
        state.status_line =
            "Harita taramak için önce bir RPF9 arşivi açın (ör. levels.rpf).".into();
        return;
    };
    let archive = layer.archive.clone();
    let map_rows: Vec<_> = layer
        .rows
        .iter()
        .filter(|r| r.kind == AssetKind::MapData || r.ext.eq_ignore_ascii_case("zmap"))
        .take(250)
        .cloned()
        .collect();
    if map_rows.is_empty() {
        state.status_line =
            "Bu arşiv seviyesinde doğrudan `.zmap` bulunamadı — bir alt RPF9 klasörüne girip tekrar deneyin."
                .into();
        return;
    }

    let mesh_id = state.alloc_mesh_id();
    let tx = state.tx.clone();
    state.busy = true;
    state.status_line = format!("{} adet harita dosyası 3D taranıyor...", map_rows.len());

    std::thread::spawn(move || {
        let mut all_entities = Vec::new();
        let mut map_count = 0usize;
        for row in map_rows {
            if let Ok(bytes) = archive.read(&exe, &row.entry) {
                if let Some(summary) =
                    viceforge_formats::mapdata::parse_map_resource(&bytes, &row.display_name)
                {
                    if !summary.entities.is_empty() {
                        map_count += 1;
                        all_entities.extend(summary.entities);
                    }
                }
            }
        }
        let mesh = Arc::new(SceneMesh::from_map_entities(mesh_id, &all_entities, 25_000));
        let _ = tx.send(BgEvent::WorldEntitiesScanned {
            entities: all_entities,
            map_count,
            mesh,
        });
    });
}
