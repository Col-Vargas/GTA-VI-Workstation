//! 360° Interactive Asset Showroom Viewer (adapted from Librett0/vice-lens, MIT).
//! Browse Vehicles, Characters/Wardrobe, Animals, Weapons & Items, and All 3D Models
//! with smooth 360° mouse orbit, auto-turntable, camera angle presets, Explode/Take Apart slider,
//! Paint Color Tint, Per-Part Visibility toggles, and Textured .GLB / .OBJ export!

use crate::catalog::{Item, Location};
use crate::i18n::tr;
use crate::showroom::{ShowroomCategory, ShowroomEntry};
use crate::state::{AppState, PreviewContent};
use crate::theme;
use crate::viewport3d::{SceneMesh, ShadingMode};
use crate::views::show_3d_viewport;
use egui::{Color32, Margin, RichText, ScrollArea, Stroke};
use std::collections::HashMap;
use std::sync::Arc;
use viceforge_formats::AssetKind;

pub struct ViewerState {
    pub category: ShowroomCategory,
    pub search: String,
    pub auto_spin: bool,
    pub spin_speed: f32,
    pub explode: f32,
    pub paint_tint: [f32; 3],
    pub hidden_parts: Vec<bool>,
    pub selected_parts_list: Vec<(String, Location)>,
    pub catalog_snapshot: Option<HashMap<ShowroomCategory, Vec<ShowroomEntry>>>,
    pub catalog_version: usize,
    pub style_dirty: bool,
}

impl Default for ViewerState {
    fn default() -> Self {
        Self {
            category: ShowroomCategory::Vehicles,
            search: String::new(),
            auto_spin: false,
            spin_speed: 0.65,
            explode: 0.0,
            paint_tint: [1.0, 1.0, 1.0],
            hidden_parts: Vec::new(),
            selected_parts_list: Vec::new(),
            catalog_snapshot: None,
            catalog_version: 0,
            style_dirty: false,
        }
    }
}

const PAINT_PRESETS: &[(&str, [f32; 3], Color32)] = &[
    ("Original", [1.0, 1.0, 1.0], Color32::from_rgb(230, 235, 245)),
    ("Vice Pink", [1.0, 0.35, 0.68], Color32::from_rgb(244, 63, 142)),
    ("Miami Cyan", [0.22, 0.88, 0.98], Color32::from_rgb(34, 211, 238)),
    ("Midnight", [0.18, 0.22, 0.32], Color32::from_rgb(45, 55, 80)),
    ("Racing Red", [0.95, 0.18, 0.22], Color32::from_rgb(240, 48, 56)),
    ("Sunset Gold", [1.0, 0.78, 0.24], Color32::from_rgb(251, 191, 36)),
    ("Emerald", [0.22, 0.86, 0.58], Color32::from_rgb(52, 211, 153)),
];

pub fn show(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    // Rebuild categorized showroom index whenever catalog grows
    let cur_ver = state.catalog.as_ref().map_or(0, |c| {
        c.archives.len()
            + c.groups
                .get(&crate::catalog::Group::World)
                .map_or(0, Vec::len)
    });
    if cur_ver > 0
        && (state.viewer.catalog_snapshot.is_none() || state.viewer.catalog_version != cur_ver)
    {
        if let Some(cat) = state.catalog.as_ref() {
            state.viewer.catalog_snapshot =
                Some(crate::showroom::classify_showroom(cat, &state.names));
            state.viewer.catalog_version = cur_ver;
        }
    }

    // Smooth 360° auto-turntable rotation
    if state.viewer.auto_spin && state.active_3d_mesh.is_some() {
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 0.05);
        state.camera.yaw += dt * state.viewer.spin_speed;
        ctx.request_repaint();
    }

    // Re-bake mesh immediately if Explode / Paint Tint / Part Visibility changed
    if state.viewer.style_dirty {
        state.viewer.style_dirty = false;
        rebuild_styled_mesh(state);
    }

    let mut open_loc: Option<(Location, Vec<(String, Location)>)> = None;

    // Left Categorized Showroom Browser
    egui::SidePanel::left("viewer_showroom_browser")
        .resizable(true)
        .default_width(290.0)
        .width_range(230.0..=400.0)
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("3D Viewer"))
                        .size(13.0)
                        .strong()
                        .color(theme::ACCENT_CYAN),
                );
                if state.catalog_scan {
                    ui.spinner();
                }
            });
            ui.add_space(6.0);

            // Category Pills (Vehicles, Characters, Animals, Weapons & Items, All)
            ui.horizontal_wrapped(|ui| {
                for cat in ShowroomCategory::ALL {
                    let count = state
                        .viewer
                        .catalog_snapshot
                        .as_ref()
                        .and_then(|m| m.get(&cat))
                        .map_or(0, Vec::len);
                    let active = state.viewer.category == cat;
                    let label = format!("{} ({})", tr(cat.label()), count);
                    if ui.selectable_label(active, label).clicked() {
                        state.viewer.category = cat;
                    }
                }
            });

            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.viewer.search)
                    .hint_text(tr("Search models..."))
                    .desired_width(ui.available_width()),
            );
            ui.add_space(6.0);

            let q = state.viewer.search.trim().to_ascii_lowercase();
            let items: Vec<ShowroomEntry> = state
                .viewer
                .catalog_snapshot
                .as_ref()
                .and_then(|m| m.get(&state.viewer.category))
                .map(|list| {
                    list.iter()
                        .filter(|e| {
                            q.is_empty()
                                || e.display.to_ascii_lowercase().contains(&q)
                                || e.sub_group.to_ascii_lowercase().contains(&q)
                                || format!("{:016x}", e.hash).contains(&q)
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            ui.small(
                RichText::new(format!("{}", items.len()))
                    .color(theme::TEXT_MUTED),
            );
            ui.add_space(4.0);

            if items.is_empty() {
                theme::night_card().show(ui, |ui| {
                    ui.label(
                        RichText::new(if state.catalog_scan {
                            tr("Working…")
                        } else {
                            tr("No files match your search.")
                        })
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                    );
                });
            } else {
                ScrollArea::vertical()
                    .id_salt(("showroom_list", state.viewer.category as u8))
                    .auto_shrink([false, false])
                    .show_rows(ui, 28.0, items.len(), |ui, range| {
                        for row_i in range {
                            let entry = &items[row_i];
                            let selected = state.selected_entry.as_ref().is_some_and(|s| {
                                state.catalog.as_ref().is_some_and(|cat| {
                                    let arc = &cat.archives[entry.location.0];
                                    s.archive_path == arc.path
                                        && s.archive_label == arc.label
                                        && s.row.index == entry.location.1
                                })
                            });
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 26.0),
                                egui::Sense::click(),
                            );
                            let bg = if selected {
                                Color32::from_rgba_unmultiplied(34, 211, 238, 30)
                            } else if resp.hovered() {
                                theme::BG_HOVER
                            } else if row_i % 2 == 1 {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 4)
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, 5.0, bg);
                            if selected {
                                let bar = egui::Rect::from_min_max(
                                    rect.left_top() + egui::vec2(0.0, 4.0),
                                    egui::pos2(rect.left() + 3.0, rect.bottom() - 4.0),
                                );
                                ui.painter().rect_filled(bar, 1.5, theme::ACCENT_PINK);
                            }
                            let sub_w = if entry.sub_group.is_empty() { 0.0 } else { 78.0 };
                            let clip = egui::Rect::from_min_max(
                                rect.left_top() + egui::vec2(10.0, 0.0),
                                egui::pos2((rect.right() - sub_w - 8.0).max(rect.left() + 20.0), rect.bottom()),
                            );
                            ui.painter().with_clip_rect(clip).text(
                                egui::pos2(clip.left(), rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &entry.display,
                                egui::FontId::proportional(12.0),
                                if selected {
                                    theme::TEXT_PRIMARY
                                } else {
                                    Color32::from_rgb(212, 222, 240)
                                },
                            );
                            if !entry.sub_group.is_empty() {
                                let translated_sub = match entry.sub_group.as_str() {
                                    "Vehicle" => tr("Vehicle"),
                                    "Mammal" => tr("Mammal"),
                                    "Bird" => tr("Bird"),
                                    "Reptile" => tr("Reptile"),
                                    "Fish" => tr("Fish"),
                                    "Amphibian" => tr("Amphibian"),
                                    "Crustacean" => tr("Crustacean"),
                                    "Insect" => tr("Insect"),
                                    "Creature" => tr("Creature"),
                                    "Main Character" => tr("Main Character"),
                                    "Story / Cutscene" => tr("Story / Cutscene"),
                                    "Head / Face" => tr("Head / Face"),
                                    "Outfit / Ped" => tr("Outfit / Ped"),
                                    "Weapon" => tr("Weapon"),
                                    "Wheel / Tyre" => tr("Wheel / Tyre"),
                                    "Item / Prop" => tr("Item / Prop"),
                                    other => other,
                                };
                                ui.painter().text(
                                    rect.right_center() - egui::vec2(8.0, 0.0),
                                    egui::Align2::RIGHT_CENTER,
                                    translated_sub,
                                    egui::FontId::proportional(10.5),
                                    theme::ACCENT_CYAN,
                                );
                            }
                            if resp
                                .on_hover_text(format!("{}\n0x{:016X}", entry.name, entry.hash))
                                .clicked()
                            {
                                open_loc = Some((entry.location, entry.related_parts.clone()));
                            }
                        }
                    });
            }
        });

    if let Some((loc, related)) = open_loc {
        state.viewer.explode = 0.0;
        state.viewer.hidden_parts.clear();
        state.viewer.selected_parts_list = related;
        state.open_catalog_item(Item::Archive(loc, AssetKind::Model3D));
    }

    // Right Inspector Panel: Paint, Explode (Take Apart), Parts Visibility, Vehicle Tuning Parts & Export
    egui::SidePanel::right("viewer_inspector")
        .resizable(true)
        .default_width(275.0)
        .width_range(220.0..=360.0)
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                ui.label(
                    RichText::new(tr("3D Viewer"))
                        .size(12.0)
                        .strong()
                        .color(theme::ACCENT_PINK),
                );
                ui.add_space(6.0);

                // Turntable & Camera Angles
                theme::night_card().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut state.viewer.auto_spin, tr("Auto 360° Spin"));
                    });
                    if state.viewer.auto_spin {
                        ui.add(
                            egui::Slider::new(&mut state.viewer.spin_speed, 0.1..=2.5)
                                .text(tr("Speed")),
                        );
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr("Camera Angles")).size(11.0).color(theme::TEXT_MUTED));
                    ui.horizontal_wrapped(|ui| {
                        let presets: &[(&str, f32, f32)] = &[
                            ("3/4", 0.72, 0.35),
                            ("Front", 1.57, 0.12),
                            ("Back", -1.57, 0.12),
                            ("Left", 3.14, 0.12),
                            ("Right", 0.0, 0.12),
                            ("Top", 0.72, 1.45),
                        ];
                        for &(label, yaw, pitch) in presets {
                            if ui.small_button(tr(label)).clicked() {
                                state.viewer.auto_spin = false;
                                state.camera.yaw = yaw;
                                state.camera.pitch = pitch;
                            }
                        }
                    });
                });

                ui.add_space(8.0);

                // Explode / Take Apart Slider & Paint Tint
                theme::night_card().show(ui, |ui| {
                    ui.label(
                        RichText::new(tr("Explode (Take It Apart)"))
                            .size(11.0)
                            .strong()
                            .color(theme::ACCENT_CYAN),
                    );
                    if ui
                        .add(
                            egui::Slider::new(&mut state.viewer.explode, 0.0..=1.0)
                                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                        )
                        .changed()
                    {
                        state.viewer.style_dirty = true;
                    }

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr("Paint Color"))
                            .size(11.0)
                            .strong()
                            .color(theme::ACCENT_VIOLET),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for &(pname, rgb, swatch) in PAINT_PRESETS {
                            let selected = (state.viewer.paint_tint[0] - rgb[0]).abs() < 0.02
                                && (state.viewer.paint_tint[1] - rgb[1]).abs() < 0.02
                                && (state.viewer.paint_tint[2] - rgb[2]).abs() < 0.02;
                            let btn = egui::Button::new(
                                RichText::new(tr(pname)).size(11.0).color(if selected {
                                    theme::BG_DEEP
                                } else {
                                    theme::TEXT_PRIMARY
                                }),
                            )
                            .fill(if selected { swatch } else { theme::BG_CARD });
                            if ui.add(btn).clicked() {
                                state.viewer.paint_tint = rgb;
                                state.viewer.style_dirty = true;
                            }
                        }
                    });
                });

                // Model Stats & Export (.GLB with textures + .OBJ)
                if let Some(mesh) = state.active_3d_mesh.clone() {
                    ui.add_space(8.0);
                    theme::night_card().show(ui, |ui| {
                        ui.label(
                            RichText::new(tr("Model Info & Export"))
                                .size(11.0)
                                .strong()
                                .color(theme::ACCENT_EMERALD),
                        );
                        ui.label(format!(
                            "{}: {} · {}: {} · {}: {}",
                            tr("Triangles"),
                            mesh.tri_count,
                            tr("Vertices"),
                            mesh.vert_count,
                            tr("Textures"),
                            mesh.diffuse.len()
                        ));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button(tr("GLB (Textured)")).clicked() {
                                export_active_glb(state);
                            }
                            if ui.button("OBJ").clicked() {
                                export_active_obj(state);
                            }
                        });
                    });
                }

                // Per-Part Visibility Toggles
                let geom_count = state
                    .selected_entry
                    .as_ref()
                    .and_then(|s| match &s.preview {
                        PreviewContent::Model3D { drawables, .. } => Some(
                            drawables.iter().map(|d| d.geometries.len()).sum::<usize>(),
                        ),
                        _ => None,
                    })
                    .unwrap_or(0);

                if geom_count > 1 {
                    if state.viewer.hidden_parts.len() != geom_count {
                        state.viewer.hidden_parts = vec![false; geom_count];
                    }
                    ui.add_space(8.0);
                    theme::night_card().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{} ({geom_count})", tr("Part Visibility")))
                                    .size(11.0)
                                    .strong()
                                    .color(theme::TEXT_MUTED),
                            );
                            if ui.small_button(tr("Show All")).clicked() {
                                state.viewer.hidden_parts.fill(false);
                                state.viewer.style_dirty = true;
                            }
                        });
                        for i in 0..geom_count.min(40) {
                            let mut visible = !state.viewer.hidden_parts[i];
                            if ui.checkbox(&mut visible, format!("#{:02}", i + 1)).changed() {
                                state.viewer.hidden_parts[i] = !visible;
                                state.viewer.style_dirty = true;
                            }
                        }
                    });
                }

                // Related Vehicle Tuning Parts (from vice-lens!)
                if !state.viewer.selected_parts_list.is_empty() {
                    ui.add_space(8.0);
                    let mut load_part = None;
                    theme::night_card().show(ui, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} ({})",
                                tr("Tuning & Related Parts"),
                                state.viewer.selected_parts_list.len()
                            ))
                            .size(11.0)
                            .strong()
                            .color(theme::ACCENT_AMBER),
                        );
                        for (pname, loc) in &state.viewer.selected_parts_list {
                            if ui.selectable_label(false, pname).clicked() {
                                load_part = Some(*loc);
                            }
                        }
                    });
                    if let Some(loc) = load_part {
                        state.viewer.explode = 0.0;
                        state.viewer.hidden_parts.clear();
                        state.open_catalog_item(Item::Archive(loc, AssetKind::Model3D));
                    }
                }
            });
        });

    // Center 360° Viewport
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG_DEEP)
                .inner_margin(Margin::same(8)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let title = state
                    .selected_entry
                    .as_ref()
                    .map(|s| s.row.display_name.as_str())
                    .unwrap_or_else(|| tr("3D Viewer"));
                ui.label(
                    RichText::new(title)
                        .strong()
                        .size(15.0)
                        .color(theme::ACCENT_CYAN),
                );
                ui.separator();
                for (mode, label) in [
                    (ShadingMode::NightStudio, "Textured"),
                    (ShadingMode::Solid, "Solid"),
                    (ShadingMode::Wireframe, "Wireframe"),
                    (ShadingMode::Normals, "Normals"),
                ] {
                    if ui.selectable_label(state.shading == mode, tr(label)).clicked() {
                        state.shading = mode;
                    }
                }
                ui.separator();
                if ui.button(tr("Reset camera")).clicked() {
                    if let Some(m) = &state.active_3d_mesh {
                        state.camera.target = m.center;
                        state.camera.distance = (m.radius * 2.5).max(1.5);
                        state.camera.yaw = 0.72;
                        state.camera.pitch = 0.35;
                    }
                }
            });
            ui.add_space(6.0);

            if let Some(mesh) = state.active_3d_mesh.clone() {
                show_3d_viewport(ui, state, mesh, ui.available_height());
            } else {
                theme::night_card().show(ui, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}\n{}",
                            tr("Select a file to preview it."),
                            tr("Orbit / Pan / Zoom")
                        ))
                        .color(theme::TEXT_MUTED),
                    );
                });
            }
        });
}

fn rebuild_styled_mesh(state: &mut AppState) {
    let mesh_id = state.alloc_mesh_id();
    let explode = state.viewer.explode;
    let tint = state.viewer.paint_tint;
    let hidden = state.viewer.hidden_parts.clone();

    if let Some(sel) = state.selected_entry.as_mut() {
        if let PreviewContent::Model3D { drawables, mesh } = &mut sel.preview {
            let old_diffuse = mesh.diffuse.clone();
            let mut next = SceneMesh::from_drawables_styled(mesh_id, drawables, explode, tint, &hidden);
            next.diffuse = old_diffuse;
            let arc = Arc::new(next);
            *mesh = arc.clone();
            state.active_3d_mesh = Some(arc);
        }
    }
}

fn export_active_glb(state: &mut AppState) {
    let Some(sel) = state.selected_entry.as_ref() else {
        return;
    };
    let PreviewContent::Model3D { drawables, mesh } = &sel.preview else {
        return;
    };
    let name = super::leaf(&sel.row.display_name);
    let Some(path) = rfd::FileDialog::new()
        .add_filter("glTF Binary", &["glb"])
        .set_file_name(&format!("{name}.glb"))
        .save_file()
    else {
        return;
    };
    let diffuse = &mesh.diffuse;
    match viceforge_formats::model::glb(name, drawables, &mut |h| {
        let img = diffuse.get(&h)?;
        viceforge_formats::bcpack::ttpf::png_rgba(&img.rgba, img.width, img.height).ok()
    }) {
        Ok(bytes) => {
            state.status_line = match std::fs::write(&path, bytes) {
                Ok(()) => format!("GLB dışa aktarıldı: {}", path.display()),
                Err(e) => format!("GLB yazma hatası: {e}"),
            };
        }
        Err(e) => state.status_line = format!("GLB oluşturma hatası: {e:#}"),
    }
}

fn export_active_obj(state: &mut AppState) {
    let Some(sel) = state.selected_entry.as_ref() else {
        return;
    };
    let PreviewContent::Model3D { drawables, .. } = &sel.preview else {
        return;
    };
    let name = super::leaf(&sel.row.display_name);
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Wavefront OBJ", &["obj"])
        .set_file_name(&format!("{name}.obj"))
        .save_file()
    else {
        return;
    };
    let obj = viceforge_formats::drawables_to_obj(drawables);
    state.status_line = match std::fs::write(&path, obj) {
        Ok(()) => format!("OBJ dışa aktarıldı: {}", path.display()),
        Err(e) => format!("OBJ yazma hatası: {e}"),
    };
}
