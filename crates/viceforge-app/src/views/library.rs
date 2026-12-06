use crate::{
    catalog::{Group, Item},
    i18n::tr,
    state::AppState,
    theme,
};
use egui::ScrollArea;
use viceforge_formats::AssetKind;

#[derive(Default)]
pub struct Filter {
    search: String,
    kind: Option<AssetKind>,
    hits: Option<Vec<Item>>,
}

impl Filter {
    pub fn invalidate(&mut self) {
        self.hits = None;
    }
}

pub fn panel(ui: &mut egui::Ui, state: &mut AppState, group: Group) {
    egui::SidePanel::left(egui::Id::new(("asset_library", group as u8)))
        .default_width(275.0)
        .width_range(190.0..=400.0)
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .inner_margin(egui::Margin::same(10)),
        )
        .show_inside(ui, |ui| show(ui, state, group));
}

pub fn show(ui: &mut egui::Ui, state: &mut AppState, group: Group) {
    let Some(catalog) = state.catalog.as_ref() else {
        if state.catalog_scan {
            ui.spinner();
            ui.label(tr("Working…"));
        } else {
            ui.label(tr("No game folder selected"));
        }
        return;
    };
    let assets = catalog.groups.get(&group).map_or(&[][..], Vec::as_slice);
    let Some(title) = ["3D & World", "Textures", "UI & Data", "Audio & Video"].get(group as usize)
    else {
        return;
    };
    ui.heading(tr(title));
    if state.catalog_scan {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.small(tr("Working…"));
        });
    }
    let filter = state.library_filters.entry(group).or_default();
    if ui
        .add(
            egui::TextEdit::singleline(&mut filter.search)
                .hint_text(tr("Search files"))
                .desired_width(ui.available_width()),
        )
        .changed()
    {
        filter.hits = None;
    }
    let kinds: &[AssetKind] = match group {
        Group::World => &[
            AssetKind::Model3D,
            AssetKind::MapData,
            AssetKind::Archetype,
            AssetKind::Collision,
        ],
        Group::Media => &[AssetKind::Audio, AssetKind::Video],
        _ => &[],
    };
    if !kinds.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for &kind in kinds {
                let label = if kind == AssetKind::Archetype {
                    "Archetype"
                } else if kind == AssetKind::Model3D {
                    "3D Model"
                } else {
                    theme::kind_label(kind)
                };
                if ui
                    .selectable_label(filter.kind == Some(kind), label)
                    .clicked()
                {
                    filter.kind = if filter.kind == Some(kind) {
                        None
                    } else {
                        Some(kind)
                    };
                    filter.hits = None;
                }
            }
        });
    }

    let query = filter.search.trim().to_ascii_lowercase();
    let hash_query = query.strip_prefix("0x").unwrap_or(&query);
    let search_hash = !hash_query.is_empty() && hash_query.bytes().all(|b| b.is_ascii_hexdigit());
    let hits = if query.is_empty() && filter.kind.is_none() {
        assets
    } else {
        filter.hits.get_or_insert_with(|| {
            assets
                .iter()
                .copied()
                .filter(|&item| {
                    let (kind, id, container) = identity(catalog, item);
                    if filter.kind.is_some_and(|selected| selected != kind) {
                        return false;
                    }
                    query.is_empty()
                        || state
                            .names
                            .get(id)
                            .is_some_and(|name| name.contains(&query))
                        || container.contains(&query)
                        || (search_hash && format!("{id:016x}").contains(hash_query))
                })
                .collect()
        })
    };

    ui.small(format!("{} / {}", hits.len(), assets.len()));
    if hits.is_empty() {
        ui.label(tr("No files match your search."));
    }
    let mut request = None;
    ScrollArea::vertical()
        .id_salt(("library_items", group as u8))
        .auto_shrink([false, false])
        .show_rows(ui, 28.0, hits.len(), |ui, range| {
            for row_idx in range {
                let item = hits[row_idx];
                let (kind, hash, container) = identity(catalog, item);
                let (name, meta) = match state.names.get(hash) {
                    Some(n) => {
                        let meta = match item {
                            Item::Texture(store, slot) => catalog
                                .stores
                                .record(store, slot)
                                .map(|(_, r)| format!("{}×{}", r.width, r.height))
                                .unwrap_or_default(),
                            Item::Archive(_, _) => theme::kind_label(kind).to_string(),
                        };
                        (n.to_owned(), meta)
                    }
                    None => match item {
                        Item::Texture(store, slot) => {
                            let (path, record) = catalog.stores.record(store, slot).unwrap();
                            let store = path.file_stem().unwrap_or_default().to_string_lossy();
                            (
                                format!("{store} · #{}", slot + 1),
                                format!("{}×{}", record.width, record.height),
                            )
                        }
                        Item::Archive(_, _) => (
                            format!("{hash:016X}"),
                            theme::kind_label(kind).to_string(),
                        ),
                    },
                };
                let selected = match item {
                    Item::Archive(loc, _) => state.selected_entry.as_ref().is_some_and(|s| {
                        let arc = &catalog.archives[loc.0];
                        s.archive_path == arc.path
                            && s.archive_label == arc.label
                            && s.row.index == loc.1
                    }),
                    Item::Texture(_, _) => {
                        state.loose_texture.as_ref().is_some_and(|x| x.0 == item)
                    }
                };

                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 26.0),
                    egui::Sense::click(),
                );
                let bg = if selected {
                    egui::Color32::from_rgba_unmultiplied(34, 211, 238, 30)
                } else if resp.hovered() {
                    theme::BG_HOVER
                } else if row_idx % 2 == 1 {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 4)
                } else {
                    egui::Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, 5.0, bg);
                if selected {
                    let bar = egui::Rect::from_min_max(
                        rect.left_top() + egui::vec2(0.0, 4.0),
                        egui::pos2(rect.left() + 3.0, rect.bottom() - 4.0),
                    );
                    ui.painter().rect_filled(bar, 1.5, theme::ACCENT_CYAN);
                }

                let meta_w = if meta.is_empty() { 0.0 } else { 68.0 };
                let name_clip = egui::Rect::from_min_max(
                    rect.left_top() + egui::vec2(10.0, 0.0),
                    egui::pos2((rect.right() - meta_w - 8.0).max(rect.left() + 20.0), rect.bottom()),
                );
                ui.painter().with_clip_rect(name_clip).text(
                    egui::pos2(name_clip.left(), rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &name,
                    egui::FontId::proportional(12.0),
                    if selected {
                        theme::TEXT_PRIMARY
                    } else {
                        egui::Color32::from_rgb(208, 218, 236)
                    },
                );
                if !meta.is_empty() {
                    ui.painter().text(
                        rect.right_center() - egui::vec2(8.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        &meta,
                        egui::FontId::monospace(10.5),
                        if selected {
                            theme::ACCENT_CYAN
                        } else {
                            theme::TEXT_MUTED
                        },
                    );
                }

                if resp
                    .on_hover_text(format!("{name}\n{container}\n0x{hash:016X}"))
                    .clicked()
                {
                    request = Some(item);
                }
            }
        });
    if let Some(item) = request {
        state.open_catalog_item(item);
    }
}

fn identity(catalog: &crate::catalog::Catalog, item: Item) -> (AssetKind, u64, &str) {
    match item {
        Item::Archive(loc, kind) => {
            let arc = &catalog.archives[loc.0];
            (kind, arc.entries[loc.1].name, &arc.label)
        }
        Item::Texture(store, slot) => {
            let (path, record) = catalog
                .stores
                .record(store, slot)
                .expect("catalog texture reference");
            (
                AssetKind::Texture,
                record.hash,
                path.to_str().unwrap_or_default(),
            )
        }
    }
}
