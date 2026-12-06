//! Languages & Translation Patching Workspace ("Diller & Çeviri").
//! Auto-discovers all GTA VI language archives (`data/lang/*.rpf` & GXT2/0DRP text tables),
//! lets the user browse, search, edit every translated string in that language,
//! export/import JSON translation packs, and stage patched tables straight to Modding Workbench.

use crate::catalog::{Catalog, Group, Item, Location};
use crate::i18n::tr;
use crate::state::AppState;
use crate::theme;
use egui::{Margin, RichText, ScrollArea, Stroke};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use viceforge_formats::modding::StagedModEntry;
use viceforge_formats::AssetKind;
use vicerpf_core::rpf::Entry;

#[derive(Clone)]
pub struct LangTableData {
    pub archive_path: PathBuf,
    pub archive_label: String,
    pub table_name: String,
    pub entry: Entry,
    pub raw_bytes: Vec<u8>,
    pub rows: Vec<(u32, String, String)>, // (hash, original, current)
}

#[derive(Default)]
pub struct LocalizationState {
    pub selected_lang: Option<String>,
    pub loading: bool,
    pub tables: Vec<LangTableData>,
    pub search: String,
    pub only_modified: bool,
    pub selected_table: Option<usize>,
    /// Cached filtered flat indices `(table_idx, row_idx)` for fast virtualized scrolling
    pub filtered_cache: Option<Vec<(usize, usize)>>,
}

impl LocalizationState {
    pub fn invalidate_filter(&mut self) {
        self.filtered_cache = None;
    }

    pub fn modified_count(&self) -> usize {
        self.tables
            .iter()
            .flat_map(|t| t.rows.iter())
            .filter(|(_, orig, cur)| orig != cur)
            .count()
    }

    pub fn total_rows(&self) -> usize {
        self.tables.iter().map(|t| t.rows.len()).sum()
    }
}

/// Detect human-readable language group from an archive label or entry name.
pub fn detect_language_group(archive_label: &str, entry_name: &str) -> String {
    let hay = format!(
        "{}/{}",
        archive_label.to_ascii_lowercase(),
        entry_name.to_ascii_lowercase()
    );
    let known: &[(&str, &str)] = &[
        ("american", "English (American)"),
        ("english", "English"),
        ("french", "Français (French)"),
        ("german", "Deutsch (German)"),
        ("italian", "Italiano (Italian)"),
        ("spanish", "Español (Spain)"),
        ("mexican", "Español (LatAm / Mexican)"),
        ("portuguese", "Português (Brazil)"),
        ("russian", "Русский (Russian)"),
        ("polish", "Polski (Polish)"),
        ("japanese", "日本語 (Japanese)"),
        ("korean", "한국어 (Korean)"),
        ("chinesesimp", "中文 简体 (Chinese Simplified)"),
        ("chinese", "中文 繁體 (Chinese Traditional)"),
        ("turkish", "Türkçe (Turkish)"),
    ];
    for &(needle, label) in known {
        if hay.contains(needle) {
            return label.to_string();
        }
    }
    tr("Other Text Tables (GXT2)").to_string()
}

/// Collect all text-table locations grouped by detected language from the active catalog.
pub fn discover_languages(
    catalog: &Catalog,
    names: &vicerpf_core::names::Names,
) -> BTreeMap<String, Vec<Location>> {
    let mut map: BTreeMap<String, Vec<Location>> = BTreeMap::new();
    let Some(items) = catalog.groups.get(&Group::Data) else {
        return map;
    };
    for &item in items {
        let Item::Archive(loc, AssetKind::TextTable) = item else {
            continue;
        };
        let arc = &catalog.archives[loc.0];
        let entry = &arc.entries[loc.1];
        let name = names.get(entry.name).unwrap_or_default();
        let lang = detect_language_group(&arc.label, name);
        map.entry(lang).or_default().push(loc);
    }
    map
}

pub fn show(_ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    let languages = state
        .catalog
        .as_ref()
        .map(|cat| discover_languages(cat, &state.names))
        .unwrap_or_default();

    let mut load_lang_req: Option<(String, Vec<Location>)> = None;

    // Left Language Selector Panel
    egui::SidePanel::left("localization_langs")
        .resizable(true)
        .default_width(250.0)
        .width_range(200.0..=340.0)
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .inner_margin(Margin::same(12)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("Game Languages"))
                        .size(12.0)
                        .strong()
                        .color(theme::ACCENT_CYAN),
                );
                if state.catalog_scan || state.localization.loading {
                    ui.spinner();
                }
            });
            ui.label(
                RichText::new(tr("Select a language from the left panel."))
                    .size(11.0)
                    .color(theme::TEXT_MUTED),
            );
            ui.add_space(8.0);

            if languages.is_empty() {
                theme::night_card().show(ui, |ui| {
                    ui.label(
                        RichText::new(if state.catalog_scan {
                            tr("Scanning game catalog…")
                        } else {
                            tr("No files match your search.")
                        })
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                    );
                });
            } else {
                ScrollArea::vertical()
                    .id_salt("lang_list_scroll")
                    .show(ui, |ui| {
                        for (lang, locs) in &languages {
                            let active = state.localization.selected_lang.as_deref()
                                == Some(lang.as_str());
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 34.0),
                                egui::Sense::click(),
                            );
                            let bg = if active {
                                egui::Color32::from_rgba_unmultiplied(34, 211, 238, 28)
                            } else if resp.hovered() {
                                theme::BG_HOVER
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, 6.0, bg);
                            if active {
                                let bar = egui::Rect::from_min_max(
                                    rect.left_top() + egui::vec2(0.0, 5.0),
                                    egui::pos2(rect.left() + 3.0, rect.bottom() - 5.0),
                                );
                                ui.painter().rect_filled(bar, 1.5, theme::ACCENT_PINK);
                            }
                            let count_label = format!("{} {}", locs.len(), tr("tables"));
                            let name_clip = egui::Rect::from_min_max(
                                rect.left_top() + egui::vec2(12.0, 0.0),
                                egui::pos2((rect.right() - 82.0).max(rect.left() + 24.0), rect.bottom()),
                            );
                            ui.painter().with_clip_rect(name_clip).text(
                                egui::pos2(name_clip.left(), rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                lang,
                                egui::FontId::proportional(12.5),
                                if active {
                                    theme::TEXT_PRIMARY
                                } else {
                                    theme::TEXT_MUTED
                                },
                            );
                            ui.painter().text(
                                rect.right_center() - egui::vec2(10.0, 0.0),
                                egui::Align2::RIGHT_CENTER,
                                &count_label,
                                egui::FontId::proportional(11.0),
                                theme::ACCENT_CYAN,
                            );
                            if resp.on_hover_text(lang).clicked() && !state.localization.loading {
                                load_lang_req = Some((lang.clone(), locs.clone()));
                            }
                        }
                    });
            }
        });

    if let Some((lang, locs)) = load_lang_req {
        state.load_language_tables(lang, locs);
    }

    // Main Localization Editor Area
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG_DEEP)
                .inner_margin(Margin::same(12)),
        )
        .show_inside(ui, |ui| {
            let Some(active_lang) = state.localization.selected_lang.clone() else {
                theme::night_card().show(ui, |ui| {
                    ui.label(
                        RichText::new(tr("Languages"))
                            .size(16.0)
                            .strong()
                            .color(theme::ACCENT_CYAN),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr("Select a language from the left panel."))
                            .color(theme::TEXT_MUTED),
                    );
                });
                return;
            };

            if state.localization.loading {
                theme::night_card().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(format!("{active_lang} · {}", tr("Working…")))
                                .color(theme::ACCENT_CYAN),
                        );
                    });
                });
                return;
            }

            let total = state.localization.total_rows();
            let modified = state.localization.modified_count();

            // Header + Actions Bar
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&active_lang)
                        .size(16.0)
                        .strong()
                        .color(theme::ACCENT_CYAN),
                );
                theme::badge_pill(
                    ui,
                    &format!(
                        "{} {} · {} {}",
                        total,
                        tr("rows"),
                        state.localization.tables.len(),
                        tr("tables")
                    ),
                    theme::ACCENT_VIOLET,
                );
                if modified > 0 {
                    theme::badge_pill(
                        ui,
                        &format!("{modified} {}", tr("modified")),
                        theme::ACCENT_PINK,
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_stage = modified > 0;
                    if ui
                        .add_enabled(
                            can_stage,
                            egui::Button::new(tr("Stage Language Patch")),
                        )
                        .clicked()
                    {
                        stage_language_patch(state);
                    }
                    if ui.button(tr("Import JSON")).clicked() {
                        import_translation_json(state);
                    }
                    if ui.button(tr("Export JSON")).clicked() {
                        export_translation_json(state, &active_lang);
                    }
                });
            });

            ui.add_space(8.0);

            // Search & Filter Toolbar
            ui.horizontal_wrapped(|ui| {
                let search_changed = ui
                    .add(
                        egui::TextEdit::singleline(&mut state.localization.search)
                            .hint_text(tr("Search key, label or text"))
                            .desired_width(300.0),
                    )
                    .changed();
                if search_changed {
                    state.localization.invalidate_filter();
                }

                if ui
                    .selectable_label(!state.localization.only_modified, tr("All"))
                    .clicked()
                {
                    state.localization.only_modified = false;
                    state.localization.invalidate_filter();
                }
                if ui
                    .selectable_label(state.localization.only_modified, tr("Modified only"))
                    .clicked()
                {
                    state.localization.only_modified = true;
                    state.localization.invalidate_filter();
                }

                if state.localization.tables.len() > 1 {
                    let current_tbl_label = state
                        .localization
                        .selected_table
                        .and_then(|i| state.localization.tables.get(i))
                        .map(|t| t.table_name.as_str())
                        .unwrap_or_else(|| tr("All tables"));
                    let mut chosen = state.localization.selected_table;
                    egui::ComboBox::from_id_salt("loc_table_filter")
                        .selected_text(current_tbl_label)
                        .width(200.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut chosen, None, tr("All tables"));
                            for (i, t) in state.localization.tables.iter().enumerate() {
                                ui.selectable_value(
                                    &mut chosen,
                                    Some(i),
                                    format!("{} ({})", t.table_name, t.rows.len()),
                                );
                            }
                        });
                    if chosen != state.localization.selected_table {
                        state.localization.selected_table = chosen;
                        state.localization.invalidate_filter();
                    }
                }
            });

            ui.add_space(8.0);

            // Build filtered index cache if needed
            if state.localization.filtered_cache.is_none() {
                let q = state.localization.search.trim().to_ascii_lowercase();
                let q_hex = q.strip_prefix("0x").unwrap_or(&q);
                let only_mod = state.localization.only_modified;
                let tbl_filter = state.localization.selected_table;
                let mut hits = Vec::new();
                for (ti, tbl) in state.localization.tables.iter().enumerate() {
                    if tbl_filter.is_some_and(|sel| sel != ti) {
                        continue;
                    }
                    for (ri, (hash, orig, cur)) in tbl.rows.iter().enumerate() {
                        if only_mod && orig == cur {
                            continue;
                        }
                        if !q.is_empty()
                            && !cur.to_ascii_lowercase().contains(&q)
                            && !orig.to_ascii_lowercase().contains(&q)
                            && !format!("{hash:08x}").contains(q_hex)
                        {
                            continue;
                        }
                        hits.push((ti, ri));
                    }
                }
                state.localization.filtered_cache = Some(hits);
            }

            let hits_len = state
                .localization
                .filtered_cache
                .as_ref()
                .map_or(0, Vec::len);

            // Table Header
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(6.0)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [96.0, 16.0],
                            egui::Label::new(
                                RichText::new("HASH").size(11.0).strong().color(theme::TEXT_MUTED),
                            ),
                        );
                        ui.add_sized(
                            [135.0, 16.0],
                            egui::Label::new(
                                RichText::new(tr("Table")).size(11.0).strong().color(theme::TEXT_MUTED),
                            ),
                        );
                        ui.label(
                            RichText::new(format!("{} ({hits_len})", tr("Text / Translation")))
                                .size(11.0)
                                .strong()
                                .color(theme::TEXT_MUTED),
                        );
                    });
                });

            ui.add_space(4.0);

            // Virtualized Editable Rows
            let hits_clone = state
                .localization
                .filtered_cache
                .clone()
                .unwrap_or_default();
            ScrollArea::vertical()
                .id_salt("loc_rows_scroll")
                .auto_shrink([false, false])
                .show_rows(ui, 30.0, hits_clone.len(), |ui, range| {
                    for &(ti, ri) in &hits_clone[range] {
                        let tbl = &mut state.localization.tables[ti];
                        let tbl_name = tbl.table_name.clone();
                        let (hash, orig, cur) = &mut tbl.rows[ri];
                        let is_mod = orig != cur;
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [96.0, 24.0],
                                egui::Label::new(
                                    RichText::new(format!("0x{hash:08X}"))
                                        .monospace()
                                        .size(11.5)
                                        .color(if is_mod {
                                            theme::ACCENT_PINK
                                        } else {
                                            theme::ACCENT_CYAN
                                        }),
                                ),
                            );
                            ui.add_sized(
                                [135.0, 24.0],
                                egui::Label::new(
                                    RichText::new(&tbl_name)
                                        .size(11.0)
                                        .color(theme::TEXT_MUTED),
                                )
                                .truncate(),
                            );
                            let edit_w = (ui.available_width() - 62.0).max(160.0);
                            ui.add_sized(
                                [edit_w, 24.0],
                                egui::TextEdit::singleline(cur),
                            );
                            if is_mod && ui.small_button("Geri Al").clicked() {
                                *cur = orig.clone();
                            }
                        });
                    }
                });
        });
}

fn stage_language_patch(state: &mut AppState) {
    let mut staged_tables = 0usize;
    let mut staged_strings = 0usize;
    for tbl in &state.localization.tables {
        let edits: Vec<(u32, String)> = tbl
            .rows
            .iter()
            .filter(|(_, orig, cur)| orig != cur)
            .map(|(h, _, cur)| (*h, cur.clone()))
            .collect();
        if edits.is_empty() {
            continue;
        }
        match viceforge_formats::texttable::apply(&tbl.raw_bytes, &edits) {
            Ok(patched) => {
                staged_strings += edits.len();
                staged_tables += 1;
                state.staged_mods.push(StagedModEntry {
                    archive_path: tbl.archive_path.clone(),
                    archive_label: tbl.archive_label.clone(),
                    entry_name_display: tbl.table_name.clone(),
                    name_hash: tbl.entry.name,
                    hash32: tbl.entry.hash32,
                    ty: tbl.entry.ty,
                    bytes: patched,
                    raw: false,
                    description: format!(
                        "Dil yaması ({} satır düzenlendi)",
                        edits.len()
                    ),
                });
            }
            Err(e) => {
                state.status_line = format!("{} yama hatası: {e:#}", tbl.table_name);
                return;
            }
        }
    }
    state.status_line = format!(
        "Dil yaması Mod Atölyesine eklendi: {staged_tables} tablo, {staged_strings} metin."
    );
}

fn export_translation_json(state: &mut AppState, lang: &str) {
    let safe_name: String = lang
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let Some(path) = rfd::FileDialog::new()
        .add_filter("JSON", &["json"])
        .set_file_name(&format!("vice_lang_{safe_name}.json"))
        .save_file()
    else {
        return;
    };
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for tbl in &state.localization.tables {
        for (h, _, cur) in &tbl.rows {
            map.insert(format!("{}|0x{:08X}", tbl.table_name, h), cur.clone());
        }
    }
    match serde_json::to_string_pretty(&map)
        .map_err(anyhow::Error::from)
        .and_then(|s| std::fs::write(&path, s).map_err(anyhow::Error::from))
    {
        Ok(()) => {
            state.status_line = format!(
                "Çeviri JSON dışa aktarıldı ({} kayıt): {}",
                map.len(),
                path.display()
            );
        }
        Err(e) => state.status_line = format!("JSON dışa aktarma hatası: {e:#}"),
    }
}

fn import_translation_json(state: &mut AppState) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("JSON", &["json"])
        .pick_file()
    else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        state.status_line = "JSON dosyası okunamadı.".into();
        return;
    };
    let Ok(map): Result<HashMap<String, String>, _> = serde_json::from_str(&text) else {
        state.status_line = "Geçersiz JSON çeviri biçimi.".into();
        return;
    };
    let mut updated = 0usize;
    for tbl in &mut state.localization.tables {
        for (h, _, cur) in &mut tbl.rows {
            let key = format!("{}|0x{:08X}", tbl.table_name, h);
            if let Some(new_val) = map.get(&key).or_else(|| map.get(&format!("0x{:08X}", h))) {
                if new_val != cur {
                    *cur = new_val.clone();
                    updated += 1;
                }
            }
        }
    }
    state.localization.invalidate_filter();
    state.status_line = format!("JSON çeviri içe aktarıldı: {updated} satır güncellendi.");
}
