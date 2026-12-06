//! ViceForge Studio — RAGE 9 asset viewer and modding workspace.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod capture;
mod catalog;
mod i18n;
mod materials;
mod name_index;
mod showroom;
mod state;
mod theme;
mod viewport3d;
mod views;

use crate::{
    i18n::tr,
    state::{AppState, WorkspaceTab},
    viewport3d::GpuRendererResources,
};
use egui::{Margin, RichText, Stroke};
use viceforge_formats::AssetKind;

const LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");

struct ViceForgeApp {
    state: AppState,
    settings_open: bool,
    logo_tex: Option<egui::TextureHandle>,
    capture: Option<capture::DocCapture>,
}

fn load_app_icon() -> Option<egui::IconData> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(LOGO_PNG));
    decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => bytes
            .chunks_exact(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        _ => return None,
    };
    Some(egui::IconData {
        rgba,
        width: info.width,
        height: info.height,
    })
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let icon = load_app_icon()?;
    let img = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    Some(ctx.load_texture("vw_logo", img, egui::TextureOptions::LINEAR))
}

impl ViceForgeApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        i18n::init();
        theme::apply_night_theme(&cc.egui_ctx);
        theme::apply_fonts(&cc.egui_ctx, i18n::code());
        if let Some(wgpu) = &cc.wgpu_render_state {
            wgpu.renderer
                .write()
                .callback_resources
                .insert(GpuRendererResources::new(
                    &wgpu.device,
                    &wgpu.queue,
                    wgpu.target_format,
                ));
        }
        let logo_tex = load_logo_texture(&cc.egui_ctx);
        Self {
            state: AppState::new(),
            settings_open: false,
            logo_tex,
            capture: capture::DocCapture::from_args(),
        }
    }

    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("command_bar")
            .exact_height(54.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(tex) = &self.logo_tex {
                        ui.add(
                            egui::Image::new((tex.id(), egui::vec2(28.0, 28.0)))
                                .corner_radius(6.0),
                        );
                        ui.add_space(4.0);
                    }
                    ui.label(
                        RichText::new("VICE")
                            .size(18.0)
                            .strong()
                            .color(theme::ACCENT_CYAN),
                    );
                    ui.label(
                        RichText::new("WORKSTATION")
                            .size(18.0)
                            .strong()
                            .color(theme::ACCENT_PINK),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("·")
                            .size(16.0)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("R A G E  9")
                            .size(11.5)
                            .monospace()
                            .strong()
                            .color(theme::ACCENT_VIOLET),
                    );
                    ui.separator();
                    let qs_btn = egui::Button::new(
                        RichText::new(format!("{} (Ctrl+K)", tr("Quick Search")))
                            .size(12.0)
                            .color(theme::ACCENT_CYAN),
                    )
                    .fill(theme::BG_CARD)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .corner_radius(6.0);
                    if ui.add(qs_btn).clicked() {
                        self.state.quick_search_open = !self.state.quick_search_open;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let caption = if self.settings_open {
                            "Back"
                        } else {
                            "Settings"
                        };
                        if ui.button(tr(caption)).clicked() {
                            self.settings_open = !self.settings_open;
                        }
                        let tut_btn = egui::Button::new(
                            RichText::new(tr("Tutorial"))
                                .size(12.0)
                                .strong()
                                .color(theme::ACCENT_GOLD),
                        )
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0, theme::ACCENT_GOLD))
                        .corner_radius(6.0);
                        if ui.add(tut_btn).clicked() {
                            self.state.tutorial_step = 0;
                            self.state.tutorial_open = true;
                        }
                        if ui
                            .add_enabled(
                                !self.state.busy,
                                egui::Button::new(tr("Select GTA VI Game Folder")),
                            )
                            .on_hover_text("game_scarlett_master.exe + *.rpf")
                            .clicked()
                        {
                            self.choose_game_dir();
                        }
                        ui.separator();
                        let dot = if self.state.exe.is_some() {
                            theme::ACCENT_EMERALD
                        } else {
                            theme::TEXT_MUTED
                        };
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(11.0, 20.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, dot);
                        let path = self.state.game_dir.to_string_lossy();
                        let path = if path.is_empty() {
                            tr("No game folder selected")
                        } else {
                            path.as_ref()
                        };
                        ui.add(
                            egui::Label::new(RichText::new(path).small().color(theme::TEXT_MUTED))
                                .truncate(),
                        )
                        .on_hover_text(path);
                    });
                });
                // Signature 2px Vice City neon sunset accent bar along the bottom of header
                let panel_rect = ui.max_rect();
                let bar = egui::Rect::from_min_max(
                    egui::pos2(panel_rect.left() - 16.0, panel_rect.bottom() + 6.0),
                    egui::pos2(panel_rect.right() + 16.0, panel_rect.bottom() + 8.0),
                );
                theme::paint_vice_accent_bar(ui.painter(), bar);
            });
    }

    fn choose_game_dir(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title(tr("Select GTA VI Game Folder"))
            .pick_folder()
        {
            self.state.load_game_dir(dir);
        }
    }

    fn settings(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading(tr("Settings"));
        ui.add_space(12.0);
        theme::night_card().show(ui, |ui| {
            ui.set_width(ui.available_width().min(540.0));
            let mut selected = i18n::current();
            ui.horizontal_wrapped(|ui| {
                ui.strong(tr("Language"));
                egui::ComboBox::from_id_salt("interface_language")
                    .selected_text(i18n::language_name(i18n::LANGUAGES[selected]))
                    .width(200.0)
                    .height(460.0)
                    .show_ui(ui, |ui| {
                        for (i, &language) in i18n::LANGUAGES.iter().enumerate() {
                            ui.selectable_value(&mut selected, i, i18n::language_name(language));
                        }
                    });
            });
            if selected != i18n::current() {
                let error = i18n::change(selected).err();
                theme::apply_fonts(ctx, i18n::code());
                self.state.status_line = error.map_or_else(String::new, |err| err.to_string());
                ctx.request_repaint();
            }
            ui.separator();
            ui.strong(tr("Game folder"));
            let path = self.state.game_dir.to_string_lossy();
            if !path.is_empty() {
                ui.add(egui::Label::new(path.as_ref()).truncate())
                    .on_hover_text(path.as_ref());
            }
            if ui
                .add_enabled(
                    !self.state.busy,
                    egui::Button::new(tr("Select GTA VI Game Folder")),
                )
                .clicked()
            {
                self.choose_game_dir();
            }
            if ui
                .add_enabled(
                    !self.state.name_scan && self.state.exe.is_some(),
                    egui::Button::new(tr("Import dictionary")),
                )
                .clicked()
            {
                self.state.choose_dictionary();
            }
            ui.hyperlink_to(
                "ViceViewerVI · names.txt.gz",
                "https://github.com/rpfexplorer/ViceViewerVI/blob/main/src/names.txt.gz",
            );
            ui.hyperlink_to(
                "GTA VI Hash Database · TSV",
                "https://github.com/NotHGM/gta6-hash-database/tree/main/data/community",
            );
        });
    }

    fn navigation(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("workspaces")
            .resizable(false)
            .exact_width(169.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .inner_margin(Margin::symmetric(10, 12)),
            )
            .show(ctx, |ui| {
                for (tab, icon) in WorkspaceTab::ALL.into_iter().zip([
                    AssetKind::Archive,
                    AssetKind::Texture,
                    AssetKind::Archetype,
                    AssetKind::Model3D,
                    AssetKind::UiAsset,
                    AssetKind::TextTable,
                    AssetKind::Audio,
                    AssetKind::Video,
                    AssetKind::Script,
                ]) {
                    let active = self.state.active_tab == tab && !self.settings_open;
                    let label = tr(tab.label());
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 36.0),
                        egui::Sense::click(),
                    );
                    let bg = if active {
                        egui::Color32::from_rgba_unmultiplied(34, 211, 238, 26)
                    } else if resp.hovered() {
                        theme::BG_HOVER
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, 7.0, bg);
                    if active {
                        let bar = egui::Rect::from_min_max(
                            rect.left_top() + egui::vec2(0.0, 6.0),
                            egui::pos2(rect.left() + 3.0, rect.bottom() - 6.0),
                        );
                        ui.painter().rect_filled(bar, 1.5, theme::ACCENT_PINK);
                    }
                    let icon_rect = egui::Rect::from_min_size(
                        rect.left_top() + egui::vec2(10.0, 9.0),
                        egui::vec2(18.0, 18.0),
                    );
                    let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(icon_rect));
                    theme::asset_icon(
                        &mut child_ui,
                        icon,
                        if active {
                            theme::ACCENT_CYAN
                        } else {
                            theme::TEXT_MUTED
                        },
                    );
                    let text_clip = egui::Rect::from_min_max(
                        rect.left_top() + egui::vec2(34.0, 0.0),
                        rect.right_bottom() - egui::vec2(8.0, 0.0),
                    );
                    ui.painter().with_clip_rect(text_clip).text(
                        egui::pos2(text_clip.left(), rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(13.0),
                        if active {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_MUTED
                        },
                    );
                    if resp.on_hover_text(label).clicked() {
                        self.state.active_tab = tab;
                        self.settings_open = false;
                    }
                    ui.add_space(2.0);
                }
            });
    }
}

impl eframe::App for ViceForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.state.poll_bg_events();
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K)) {
            self.state.quick_search_open = !self.state.quick_search_open;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && self.state.quick_search_open {
            self.state.quick_search_open = false;
        }
        if self.state.busy || self.state.name_scan || self.state.catalog_scan {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
        self.header(ctx);
        egui::TopBottomPanel::bottom("status")
            .exact_height(30.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .inner_margin(Margin::symmetric(14, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let left_text = if self.state.status_line.is_empty() {
                        tr("Ready")
                    } else {
                        &self.state.status_line
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(left_text).small().color(theme::TEXT_MUTED),
                        )
                        .truncate(),
                    )
                    .on_hover_text(left_text);

                    // Bottom-Right Live Gold Status Indicator
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (gold_label, active) = if self.state.busy {
                            (tr("Loading asset…"), true)
                        } else if self.state.catalog_scan {
                            (tr("Scanning game catalog…"), true)
                        } else if self.state.name_scan {
                            (tr("Matching archive names…"), true)
                        } else if self.state.audio_playing || self.state.video_playing {
                            (tr("Playing…"), true)
                        } else {
                            (tr("Ready"), false)
                        };
                        ui.label(
                            RichText::new(gold_label)
                                .small()
                                .strong()
                                .color(theme::ACCENT_GOLD),
                        );
                        if active {
                            ui.add(egui::Spinner::new().size(12.0).color(theme::ACCENT_GOLD));
                        } else {
                            let (r, _) = ui.allocate_exact_size(
                                egui::vec2(10.0, 14.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().circle_filled(r.center(), 3.5, theme::ACCENT_GOLD);
                        }
                    });
                });
            });
        self.navigation(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_DEEP)
                    .inner_margin(Margin::same(10)),
            )
            .show(ctx, |ui| {
                if self.settings_open {
                    self.settings(ctx, ui);
                    return;
                }
                match self.state.active_tab {
                    WorkspaceTab::Explorer => views::explorer::show(ctx, ui, &mut self.state),
                    WorkspaceTab::Textures => views::textures::show(ctx, ui, &mut self.state),
                    WorkspaceTab::Viewer => views::viewer::show(ctx, ui, &mut self.state),
                    WorkspaceTab::World3D => views::world3d::show(ctx, ui, &mut self.state),
                    WorkspaceTab::UiData => views::uidata::show(ctx, ui, &mut self.state),
                    WorkspaceTab::Localization => {
                        views::localization::show(ctx, ui, &mut self.state)
                    }
                    WorkspaceTab::Audio => views::media::show_audio(ctx, ui, &mut self.state),
                    WorkspaceTab::Videos => views::media::show_videos(ctx, ui, &mut self.state),
                    WorkspaceTab::Modding => views::modding::show(ctx, ui, &mut self.state),
                }
            });

        if self.state.quick_search_open {
            self.show_quick_search(ctx);
        }

        let mut pick_folder_from_tutorial = false;
        views::tutorial::show(
            ctx,
            &mut self.state,
            self.logo_tex.as_ref(),
            &mut pick_folder_from_tutorial,
        );
        if pick_folder_from_tutorial {
            self.choose_game_dir();
        }
        if let Some(cap) = self.capture.as_mut() {
            cap.tick(ctx, &mut self.state);
        }
    }
}

impl ViceForgeApp {
    fn show_quick_search(&mut self, ctx: &egui::Context) {
        let mut open = self.state.quick_search_open;
        let mut pick: Option<(crate::catalog::Item, WorkspaceTab)> = None;

        egui::Window::new(tr("Quick Asset Search (Ctrl+K)"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(600.0)
            .default_height(460.0)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 72.0))
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_CARD)
                    .stroke(Stroke::new(1.2, theme::ACCENT_CYAN))
                    .corner_radius(10.0)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                let edit = ui.add_sized(
                    egui::vec2(ui.available_width(), 32.0),
                    egui::TextEdit::singleline(&mut self.state.quick_search_query)
                        .hint_text(tr("Search vehicles, characters, animals, weapons, textures, audio...")),
                );
                if edit.gained_focus() || self.state.quick_search_query.is_empty() {
                    edit.request_focus();
                }
                ui.add_space(8.0);

                let q = self.state.quick_search_query.trim().to_ascii_lowercase();
                if q.len() < 2 {
                    ui.label(
                        RichText::new(tr("Type at least 2 characters to search."))
                            .small()
                            .color(theme::TEXT_MUTED),
                    );
                    return;
                }

                let Some(cat) = self.state.catalog.clone() else {
                    ui.label(RichText::new(tr("Catalog not loaded yet.")).color(theme::TEXT_MUTED));
                    return;
                };

                let mut matches: Vec<(String, String, crate::catalog::Item, WorkspaceTab, egui::Color32)> = Vec::new();
                let groups = [
                    (crate::catalog::Group::World, tr("3D Viewer"), WorkspaceTab::Viewer, theme::ACCENT_CYAN),
                    (crate::catalog::Group::Texture, tr("Textures"), WorkspaceTab::Textures, theme::ACCENT_PINK),
                    (crate::catalog::Group::Data, tr("UI & Data"), WorkspaceTab::UiData, theme::ACCENT_VIOLET),
                    (crate::catalog::Group::Media, tr("Audio"), WorkspaceTab::Audio, theme::ACCENT_AMBER),
                ];

                'outer: for (grp, badge, tab, color) in groups {
                    let Some(items) = cat.groups.get(&grp) else {
                        continue;
                    };
                    for item in items {
                        let (label, target_tab, item_badge) = match *item {
                            crate::catalog::Item::Archive(loc, kind) => {
                                let Some(arc) = cat.archives.get(loc.0) else {
                                    continue;
                                };
                                let Some(entry) = arc.entries.get(loc.1) else {
                                    continue;
                                };
                                let name = self
                                    .state
                                    .names
                                    .get(entry.name)
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| format!("0x{:016x}", entry.name));
                                let (t, b) = match kind {
                                    AssetKind::Model3D => (WorkspaceTab::Viewer, tr("3D Viewer")),
                                    AssetKind::MapData | AssetKind::Collision => (WorkspaceTab::World3D, tr("3D & World")),
                                    AssetKind::Audio => (WorkspaceTab::Audio, tr("Audio")),
                                    AssetKind::Video => (WorkspaceTab::Videos, tr("Videos")),
                                    _ => (tab, badge),
                                };
                                (name, t, b)
                            }
                            crate::catalog::Item::Texture(store, slot) => {
                                let name = cat
                                    .stores
                                    .record(store, slot)
                                    .map(|(p, rec)| {
                                        if let Some(n) = self.state.names.get(rec.hash) {
                                            n.to_owned()
                                        } else {
                                            let stem = p
                                                .file_stem()
                                                .and_then(|s| s.to_str())
                                                .unwrap_or("tex");
                                            format!("{stem} · 0x{:016x}", rec.hash)
                                        }
                                    })
                                    .unwrap_or_else(|| format!("tex_{store}_{slot}"));
                                (name, WorkspaceTab::Textures, tr("Textures"))
                            }
                        };
                        if label.to_ascii_lowercase().contains(&q) {
                            matches.push((label, item_badge.to_string(), *item, target_tab, color));
                            if matches.len() >= 120 {
                                break 'outer;
                            }
                        }
                    }
                }

                ui.label(
                    RichText::new(format!("{}", matches.len()))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
                ui.separator();

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (label, badge, item, tab, color) in matches {
                            ui.horizontal(|ui| {
                                theme::badge_pill(ui, &badge, color);
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(&label).size(12.5))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    pick = Some((item, tab));
                                }
                            });
                        }
                    });
            });

        self.state.quick_search_open = open;
        if let Some((item, tab)) = pick {
            self.state.quick_search_open = false;
            self.settings_open = false;
            self.state.active_tab = tab;
            self.state.open_catalog_item(item);
        }
    }
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Vice Workstation — GTA VI / RAGE 9")
        .with_inner_size([1440.0, 880.0])
        .with_min_inner_size([980.0, 650.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    eframe::run_native(
        "Vice Workstation",
        eframe::NativeOptions {
            viewport,
            renderer: eframe::Renderer::Wgpu,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(ViceForgeApp::new(cc)))),
    )
}
