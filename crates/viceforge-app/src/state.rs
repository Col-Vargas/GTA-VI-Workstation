//! Central Application State & Background Worker Messages for ViceForge Studio.

use crate::catalog::{Catalog, Group, Item};

use crate::viewport3d::{Camera3D, SceneMesh, ShadingMode};
use crate::{i18n::tr, materials::Materials};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use viceforge_formats::audio::DecodedAudio;
use viceforge_formats::mapdata::{EntityPlacement, MapPreviewSummary};
use viceforge_formats::modding::{RepackReport, StagedModEntry};
use viceforge_formats::model::Drawable;
use viceforge_formats::video::BinkPlayer;
use viceforge_formats::{AssetKind, DecodedImage};
use vicerpf_core::exe::Exe;
use vicerpf_core::names::Names;
use vicerpf_core::rpf::{Archive, Entry};

pub const DEFAULT_GAME_DIR: &str = r"d:\Games\GTA6\GTA.6.Recomp-InsaneRamZes\Game";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceTab {
    Explorer,
    Textures,
    Viewer,
    World3D,
    UiData,
    Localization,
    Audio,
    Videos,
    Modding,
}

impl WorkspaceTab {
    pub const ALL: [WorkspaceTab; 9] = [
        WorkspaceTab::Explorer,
        WorkspaceTab::Textures,
        WorkspaceTab::Viewer,
        WorkspaceTab::World3D,
        WorkspaceTab::UiData,
        WorkspaceTab::Localization,
        WorkspaceTab::Audio,
        WorkspaceTab::Videos,
        WorkspaceTab::Modding,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Explorer => "Explorer",
            Self::Textures => "Textures",
            Self::Viewer => "3D Viewer",
            Self::World3D => "3D & World",
            Self::UiData => "UI & Data",
            Self::Localization => "Languages",
            Self::Audio => "Audio",
            Self::Videos => "Videos",
            Self::Modding => "Modding",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelView {
    Rgba,
    Rgb,
    Red,
    Green,
    Blue,
    Alpha,
    Channels,
    NormalRg,
}

#[derive(Clone)]
pub struct ArchiveRow {
    pub index: usize,
    pub display_name: String,
    pub ext: String,
    pub kind: AssetKind,
    pub size: u64,
    pub stored: u64,
    pub encrypted: bool,
    pub is_nested_rpf: bool,
    pub entry: Entry,
}

pub struct ArchiveLayer {
    pub title: String,
    pub archive: Arc<Archive>,
    pub rows: Vec<ArchiveRow>,
}

pub enum PreviewContent {
    Error(String),
    Summary(String),
    UiAsset {
        images: Vec<DecodedImage>,
        details: String,
        selected: usize,
    },
    Shader {
        records: Vec<viceforge_formats::shader::Shader>,
        selected: usize,
        filter: String,
    },
    Textures {
        images: Vec<DecodedImage>,
        selected: usize,
    },
    Model3D {
        drawables: Vec<Drawable>,
        mesh: Arc<SceneMesh>,
    },
    Collision {
        mesh: Arc<SceneMesh>,
    },
    MapData {
        summary: MapPreviewSummary,
        mesh: Arc<SceneMesh>,
    },
    XmlText {
        xml: String,
        editable_pso: bool,
    },
    TextTable {
        entries: Vec<(u32, String)>,
        filter: String,
    },
    Audio {
        streams: Vec<(u32, Option<DecodedAudio>)>,
        selected: usize,
    },
    Video {
        info_text: String,
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    HexOnly,
}

pub struct SelectedEntryData {
    pub archive_path: PathBuf,
    pub archive_label: String,
    pub row: ArchiveRow,
    pub raw_bytes: Arc<Vec<u8>>,
    pub preview: PreviewContent,
}

enum TextureSource {
    Loose(Arc<Catalog>, usize, usize),
    Archive(Arc<Vec<u8>>, usize, String),
}

impl TextureSource {
    fn with_archive<T>(
        self,
        ttpf: impl FnOnce(
            &viceforge_formats::bcpack::ttpf::Store,
            &viceforge_formats::bcpack::ttpf::Texture,
        ) -> anyhow::Result<T>,
        ztd: impl FnOnce(&viceforge_formats::texture::Texture) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        use anyhow::Context;
        use viceforge_formats::{bcpack::ttpf::Store, texture};
        let Self::Archive(bytes, virt, name) = self else {
            anyhow::bail!("texture is not in an archive")
        };
        if bytes.starts_with(b"RDS5") {
            let store = Store::from_bytes(Arc::unwrap_or_clone(bytes))?;
            let hash = u64::from_str_radix(name.trim_start_matches("0x"), 16)?;
            let textures = store.textures()?;
            let texture = textures
                .iter()
                .find(|t| t.hash == hash)
                .context("texture missing from store")?;
            ttpf(&store, texture)
        } else {
            let textures = texture::dictionary(&bytes, virt)?;
            let mut matches = textures.iter().filter(|t| t.name == name);
            let tex = matches.next().context("texture missing from dictionary")?;
            anyhow::ensure!(
                matches.next().is_none(),
                "multiple textures share this name"
            );
            ztd(tex)
        }
    }
}

pub enum BgEvent {
    Error(String),
    ExeLoaded {
        exe: Arc<Exe>,
        rpf_files: Vec<PathBuf>,
        elapsed_ms: u128,
        names: Names,
        cached_stats: Option<(usize, usize)>,
    },
    CatalogReady {
        exe: Arc<Exe>,
        catalog: Arc<Catalog>,
        complete: bool,
    },
    LooseTextureLoaded {
        item: Item,
        result: Result<DecodedImage, String>,
    },
    TextureMipLoaded(Result<DecodedImage, String>),
    TextureExported(Result<PathBuf, String>),
    NamesHarvested {
        game: PathBuf,
        result: crate::name_index::Harvest,
    },
    NamesImported {
        game: PathBuf,
        result: Result<Names, String>,
    },
    ArchiveOpened {
        layer: ArchiveLayer,
        push_stack: bool,
    },
    EntryLoaded {
        data: SelectedEntryData,
        video_player: Option<BinkPlayer>,
        video_audio: Option<(Vec<i16>, u32, u16)>,
    },
    LocalizationLoaded {
        lang: String,
        tables: Vec<crate::views::localization::LangTableData>,
    },
    WorldEntitiesScanned {
        entities: Vec<EntityPlacement>,
        map_count: usize,
        mesh: Arc<SceneMesh>,
    },
    RepackFinished(RepackReport),
}

pub struct AppState {
    pub active_tab: WorkspaceTab,
    pub game_dir: PathBuf,
    pub mod_output_dir: PathBuf,
    pub status_line: String,
    pub busy: bool,

    pub exe: Option<Arc<Exe>>,
    materials: Arc<Mutex<Materials>>,
    pub names: Arc<Names>,
    pub name_scan: bool,
    pub name_status: String,
    pub top_rpf_files: Vec<PathBuf>,
    pub archive_stack: Vec<ArchiveLayer>,

    // Explorer filters
    pub search_query: String,
    pub kind_filter: Option<AssetKind>,
    pub selected_entry: Option<SelectedEntryData>,
    pub next_mesh_id: u64,

    // Texture viewer state
    pub channel_view: ChannelView,
    pub texture_zoom: f32,
    pub texture_fit: bool,
    pub cached_egui_tex: Option<(String, egui::TextureHandle)>,
    pub gallery_thumbs: std::collections::HashMap<usize, egui::TextureHandle>,
    pub gallery_full: Option<(usize, egui::TextureHandle)>,
    pub catalog: Option<Arc<Catalog>>,
    pub catalog_scan: bool,
    pub library_filters: std::collections::HashMap<Group, crate::views::library::Filter>,
    pub loose_texture: Option<(Item, DecodedImage)>,
    pub texture_mip: Option<DecodedImage>,
    pub ui_raw: bool,
    pub ui_xml_source: bool,

    // 3D & World viewer state
    pub camera: Camera3D,
    pub shading: ShadingMode,
    pub active_3d_mesh: Option<Arc<SceneMesh>>,
    pub world_entities: Vec<EntityPlacement>,
    pub world_map_count: usize,
    pub world_mesh: Option<Arc<SceneMesh>>,
    pub show_world_2d_overlay: bool,

    // Media state
    pub video_player: Option<BinkPlayer>,
    pub video_playing: bool,
    pub video_play_origin: Option<std::time::Instant>,
    pub video_start_frame: usize,
    pub video_tex: Option<egui::TextureHandle>,
    pub video_audio_pcm: Option<(Vec<i16>, u32, u16)>,
    video_audio_sink: Option<(rodio::OutputStream, rodio::Sink)>,
    pub audio_category: crate::views::media::AudioCategory,
    pub audio_search: String,
    pub video_search: String,
    audio_clip_sink: Option<(rodio::OutputStream, rodio::Sink)>,
    pub audio_playing: bool,
    pub audio_play_started: Option<std::time::Instant>,
    pub audio_paused_elapsed: f32,
    pub audio_duration: f32,
    pub audio_volume: f32,
    pub audio_status: String,

    // Onboarding Tutorial (auto-opens once on first launch; always accessible from top bar)
    pub tutorial_open: bool,
    pub tutorial_step: usize,

    // 360° Showroom Viewer & Global Quick Search (Ctrl+K)
    pub viewer: crate::views::viewer::ViewerState,
    pub quick_search_open: bool,
    pub quick_search_query: String,

    // Localization / Language Patching state
    pub localization: crate::views::localization::LocalizationState,

    // Modding state
    pub staged_mods: Vec<StagedModEntry>,
    pub repack_reports: Vec<RepackReport>,

    // Background worker channel
    pub tx: Sender<BgEvent>,
    pub rx: Receiver<BgEvent>,
}

impl AppState {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let default_path = PathBuf::from(DEFAULT_GAME_DIR);
        let game_dir = if default_path.exists() {
            default_path
        } else {
            PathBuf::new()
        };
        let mod_output_dir = if game_dir.exists() {
            game_dir.join("mods")
        } else {
            PathBuf::from("mods")
        };

        let mut state = Self {
            active_tab: WorkspaceTab::Explorer,
            game_dir: game_dir.clone(),
            mod_output_dir,
            status_line: tr("Working…").to_string(),
            busy: false,
            exe: None,
            materials: Default::default(),
            names: Arc::new(Names::default()),
            name_scan: false,
            name_status: String::new(),
            top_rpf_files: Vec::new(),
            archive_stack: Vec::new(),
            search_query: String::new(),
            kind_filter: None,
            selected_entry: None,
            next_mesh_id: 1,
            channel_view: ChannelView::Rgba,
            texture_zoom: 1.0,
            texture_fit: true,
            cached_egui_tex: None,
            gallery_thumbs: Default::default(),
            gallery_full: None,
            catalog: None,
            catalog_scan: false,
            library_filters: Default::default(),
            loose_texture: None,
            texture_mip: None,
            ui_raw: false,
            ui_xml_source: false,
            camera: Camera3D::default(),
            shading: ShadingMode::NightStudio,
            active_3d_mesh: None,
            world_entities: Vec::new(),
            world_map_count: 0,
            world_mesh: None,
            show_world_2d_overlay: true,
            video_player: None,
            video_playing: false,
            video_play_origin: None,
            video_start_frame: 0,
            video_tex: None,
            video_audio_pcm: None,
            video_audio_sink: None,
            audio_category: crate::views::media::AudioCategory::MusicRadio,
            audio_search: String::new(),
            video_search: String::new(),
            audio_clip_sink: None,
            audio_playing: false,
            audio_play_started: None,
            audio_paused_elapsed: 0.0,
            audio_duration: 0.0,
            audio_volume: 0.85,
            audio_status: tr("Ready").to_string(),
            tutorial_open: !tutorial_seen_path().is_some_and(|p| p.exists()),
            tutorial_step: 0,
            viewer: Default::default(),
            quick_search_open: false,
            quick_search_query: String::new(),
            localization: Default::default(),
            staged_mods: Vec::new(),
            repack_reports: Vec::new(),
            tx,
            rx,
        };

        if game_dir.exists() {
            state.load_game_dir(game_dir);
        } else {
            state.status_line = tr("No game folder selected").to_string();
        }
        state
    }

    pub fn alloc_mesh_id(&mut self) -> u64 {
        let id = self.next_mesh_id;
        self.next_mesh_id += 1;
        id
    }

    pub fn current_layer(&self) -> Option<&ArchiveLayer> {
        self.archive_stack.last()
    }

    pub fn load_game_dir(&mut self, dir: PathBuf) {
        if self.busy || self.exe.is_some() && self.name_scan && dir == self.game_dir {
            return;
        }
        self.game_dir = dir.clone();
        self.materials = Default::default();
        self.exe = None;
        self.top_rpf_files.clear();
        self.archive_stack.clear();
        self.catalog = None;
        self.catalog_scan = false;
        self.library_filters.clear();
        self.loose_texture = None;
        self.texture_mip = None;
        self.selected_entry = None;
        self.active_3d_mesh = None;
        self.viewer.catalog_snapshot = None;
        self.viewer.catalog_version = 0;
        self.viewer.selected_parts_list.clear();
        self.names = Arc::new(Names::default());
        self.name_scan = false;
        self.name_status.clear();
        self.mod_output_dir = dir.join("mods");
        self.busy = true;
        self.status_line = format!("{} · {}", tr("Working…"), dir.display());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            let exe_path = dir.join("game_scarlett_master.exe");
            if !exe_path.exists() {
                let _ = tx.send(BgEvent::Error(format!(
                    "game_scarlett_master.exe · {}",
                    exe_path.display()
                )));
                return;
            }
            match Exe::load(&exe_path) {
                Ok(exe) => {
                    let rpf_files = crate::catalog::archive_paths(&dir);
                    let names = crate::name_index::initial(&dir);
                    let cached_stats = crate::name_index::cached_stats(&dir, &rpf_files, &names);
                    let _ = tx.send(BgEvent::ExeLoaded {
                        exe: Arc::new(exe),
                        rpf_files,
                        elapsed_ms: t0.elapsed().as_millis(),
                        names,
                        cached_stats,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::Error(format!("game_scarlett_master.exe · {e:#}")));
                }
            }
        });
    }

    pub fn open_top_archive(&mut self, path: PathBuf) {
        if self.busy {
            return;
        }
        let Some(exe) = self.exe.clone() else {
            self.status_line = tr("No game folder selected").to_string();
            return;
        };
        let names = self.names.clone();
        let tx = self.tx.clone();
        self.busy = true;
        self.status_line = format!("RPF9 · {}", path.display());
        std::thread::spawn(move || match Archive::open(&exe, &path) {
            Ok(arc) => {
                let title = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("archive.rpf")
                    .to_string();
                let rows = build_archive_rows(&exe, &names, &arc);
                let _ = tx.send(BgEvent::ArchiveOpened {
                    layer: ArchiveLayer {
                        title,
                        archive: Arc::new(arc),
                        rows,
                    },
                    push_stack: false,
                });
            }
            Err(e) => {
                let _ = tx.send(BgEvent::Error(format!("RPF9 · {e:#}")));
            }
        });
    }

    pub fn open_nested_archive(&mut self, entry: Entry, title: String) {
        if self.busy {
            return;
        }
        let (Some(exe), Some(parent)) = (
            self.exe.clone(),
            self.current_layer().map(|l| l.archive.clone()),
        ) else {
            return;
        };
        let names = self.names.clone();
        let tx = self.tx.clone();
        self.busy = true;
        self.status_line = format!("RPF9 · {title}");
        std::thread::spawn(move || {
            let res = parent.nested(&exe, &entry, &title);
            match res {
                Ok(arc) => {
                    let rows = build_archive_rows(&exe, &names, &arc);
                    let _ = tx.send(BgEvent::ArchiveOpened {
                        layer: ArchiveLayer {
                            title,
                            archive: Arc::new(arc),
                            rows,
                        },
                        push_stack: true,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::Error(format!("RPF9 · {e:#}")));
                }
            }
        });
    }

    pub fn select_and_decode_entry(&mut self, row: ArchiveRow) {
        if let Some(archive) = self.current_layer().map(|layer| layer.archive.clone()) {
            self.decode_from(archive, row);
        }
    }

    pub fn decode_from(&mut self, archive: Arc<Archive>, row: ArchiveRow) {
        if self.busy {
            return;
        }
        let Some(exe) = self.exe.clone() else { return };
        let archive_path = archive.path.clone();
        let archive_label = archive.label.clone();
        let mesh_id = self.alloc_mesh_id();
        let tx = self.tx.clone();
        let game = self.game_dir.clone();
        let materials = self.materials.clone();
        let names = self.names.clone();
        let catalog = self.catalog.clone();
        self.busy = true;
        self.status_line = format!("{} · {}", tr("Preview"), row.display_name);

        std::thread::spawn(move || {
            let bytes = match archive.read(&exe, &row.entry) {
                Ok(b) => b,
                Err(e) => {
                    let _ = tx.send(BgEvent::Error(format!("{} · {e:#}", row.display_name)));
                    return;
                }
            };

            let kind = if row.entry.virt != 0
                && (row.kind == AssetKind::Collision
                    || row.kind == AssetKind::Unknown
                        && viceforge_formats::bounds::is_bounds(&bytes))
            {
                AssetKind::Collision
            } else {
                let detected = viceforge_formats::mapdata::resource_kind(&bytes)
                    .or_else(|| {
                        viceforge_formats::script::is_scarlett(&bytes, row.entry.virt as usize)
                            .then_some(AssetKind::Script)
                    })
                    .unwrap_or_else(|| {
                        AssetKind::from_name_and_magic(&row.display_name, Some(&bytes))
                    });
                if detected == AssetKind::Unknown {
                    row.kind
                } else {
                    detected
                }
            };
            let mut row_updated = row;
            row_updated.kind = kind;

            let (preview, video_player) =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let (mut preview, video_player) =
                        decode_preview(&row_updated, &bytes, mesh_id, &names);
                    if let PreviewContent::Model3D { drawables, mesh } = &mut preview {
                        let mut cache = materials
                            .lock()
                            .unwrap_or_else(|poison| poison.into_inner());
                        if let Some(mesh) = Arc::get_mut(mesh) {
                            mesh.diffuse.extend(cache.resolve(
                                &game,
                                &exe,
                                &archive,
                                &row_updated.entry,
                                drawables,
                                catalog.as_deref(),
                            ));
                        }
                    }
                    (preview, video_player)
                }))
                .unwrap_or_else(|_| {
                    (
                        PreviewContent::Error(tr("Invalid asset data.").into()),
                        None,
                    )
                });
            let video_audio = video_player
                .as_ref()
                .and_then(|p| p.decode_audio_track(0));
            let _ = tx.send(BgEvent::EntryLoaded {
                data: SelectedEntryData {
                    archive_path,
                    archive_label,
                    row: row_updated,
                    raw_bytes: Arc::new(bytes),
                    preview,
                },
                video_player,
                video_audio,
            });
        });
    }

    pub fn open_catalog_item(&mut self, item: Item) {
        if self.busy {
            return;
        }
        let Some(catalog) = self.catalog.clone() else {
            return;
        };
        match item {
            Item::Archive(location, kind) => {
                let Some(exe) = self.exe.as_ref() else { return };
                let archive = catalog.archives[location.0].clone();
                let entry = &archive.entries[location.1];
                let ext = entry
                    .ty
                    .and_then(|t| exe.ext(t))
                    .unwrap_or_default()
                    .to_owned();
                let mut row = ArchiveRow {
                    index: location.1,
                    display_name: String::new(),
                    ext,
                    kind,
                    size: entry.size,
                    stored: entry.stored,
                    encrypted: entry.cipher.is_some(),
                    is_nested_rpf: false,
                    entry: entry.clone(),
                };
                resolve_row(&self.names, &mut row);
                self.decode_from(archive, row);
            }
            Item::Texture(store, slot) => {
                self.busy = true;
                self.status_line = tr("Working…").into();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let result = catalog
                        .stores
                        .image_at(store, slot)
                        .map_err(|e| format!("{e:#}"));
                    let _ = tx.send(BgEvent::LooseTextureLoaded { item, result });
                });
            }
        }
    }

    fn selected_texture_source(&self) -> Option<TextureSource> {
        if let Some((Item::Texture(store, slot), _)) = &self.loose_texture {
            return Some(TextureSource::Loose(self.catalog.clone()?, *store, *slot));
        }
        let entry = self.selected_entry.as_ref()?;
        let PreviewContent::Textures { images, selected } = &entry.preview else {
            return None;
        };
        let name = images.get(*selected)?.name.clone();
        Some(TextureSource::Archive(
            entry.raw_bytes.clone(),
            entry.row.entry.virt as usize,
            name,
        ))
    }

    pub fn open_texture_mip(&mut self, level: u32) {
        if self.busy {
            return;
        }
        let Some(source) = self.selected_texture_source() else {
            return;
        };
        let tx = self.tx.clone();
        self.busy = true;
        self.status_line = tr("Working…").into();
        std::thread::spawn(move || {
            use viceforge_formats::texture;
            let result = match source {
                TextureSource::Loose(catalog, store, slot) => {
                    catalog.stores.image_mip_at(store, slot, level)
                }
                TextureSource::Archive(..) => source.with_archive(
                    |store, t| texture::store_rgba_at(store, t, level),
                    |t| viceforge_formats::decode_ztd_texture_rgba(t, level),
                ),
            }
            .map_err(|error| format!("{error:#}"));
            let _ = tx.send(BgEvent::TextureMipLoaded(result));
        });
    }

    pub fn export_texture_dds(&mut self, level: u32, path: PathBuf) {
        if self.busy {
            return;
        }
        let Some(source) = self.selected_texture_source() else {
            return;
        };
        let tx = self.tx.clone();
        self.busy = true;
        self.status_line = tr("Working…").into();
        std::thread::spawn(move || {
            use viceforge_formats::texture;
            let result = match source {
                TextureSource::Loose(catalog, store, slot) => {
                    catalog.stores.dds_at(store, slot, level)
                }
                TextureSource::Archive(..) => source.with_archive(
                    |store, t| texture::store_dds_at(store, t, level),
                    |t| texture::dds_mip(t, level),
                ),
            }
            .and_then(|bytes| {
                std::fs::write(&path, bytes)?;
                Ok(path)
            })
            .map_err(|error| format!("{error:#}"));
            let _ = tx.send(BgEvent::TextureExported(result));
        });
    }

    pub fn open_map_model(&mut self, hash: u32) {
        let path = self
            .selected_entry
            .as_ref()
            .map(|selected| selected.archive_path.as_path());
        if let Some(location) = self.catalog.as_ref().and_then(|cat| cat.model(hash, path)) {
            self.open_catalog_item(Item::Archive(location, AssetKind::Model3D));
        } else {
            self.status_line = format!("{} · {hash:08X}", tr("Unresolved"));
        }
    }

    pub fn choose_dictionary(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Name lists", &["txt", "csv", "tsv", "lst", "gz"])
            .pick_file()
        {
            self.import_names(path);
        }
    }

    pub fn import_names(&mut self, path: PathBuf) {
        if self.name_scan {
            return;
        }
        self.name_scan = true;
        let tx = self.tx.clone();
        let game = self.game_dir.clone();
        let old = self.names.clone();
        std::thread::spawn(move || {
            let mut names = (*old).clone();
            let result = crate::name_index::import(&mut names, &path)
                .map(|_| {
                    if let Some(cache) = crate::name_index::cache_path(&game) {
                        if let Some(link) = path.to_str() {
                            let _ = std::fs::write(cache.with_extension("dictionary"), link);
                        }
                    }
                    names
                })
                .map_err(|error| format!("{}: {error}", path.display()));
            let _ = tx.send(BgEvent::NamesImported { game, result });
        });
    }

    fn apply_names(&mut self, names: Names) {
        self.names = Arc::new(names);
        self.viewer.catalog_snapshot = None;
        for filter in self.library_filters.values_mut() {
            filter.invalidate();
        }
        for layer in &mut self.archive_stack {
            for row in &mut layer.rows {
                resolve_row(&self.names, row);
            }
        }
        if let Some(entry) = &mut self.selected_entry {
            resolve_row(&self.names, &mut entry.row);
        }
    }

    pub fn poll_bg_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                BgEvent::CatalogReady {
                    exe,
                    catalog,
                    complete,
                } => {
                    if self
                        .exe
                        .as_ref()
                        .is_some_and(|active| Arc::ptr_eq(active, &exe))
                    {
                        self.catalog_scan = !complete;
                        self.catalog = Some(catalog);
                        for filter in self.library_filters.values_mut() {
                            filter.invalidate();
                        }
                    }
                }
                BgEvent::LooseTextureLoaded { item, result } => {
                    self.busy = false;
                    match result {
                        Ok(image) => {
                            self.selected_entry = None;
                            self.cached_egui_tex = None;
                            self.status_line =
                                format!("{} · {} × {}", image.name, image.width, image.height);
                            self.loose_texture = Some((item, image));
                            self.texture_mip = None;
                            self.video_playing = false;
                        }
                        Err(error) => self.status_line = error,
                    }
                }
                BgEvent::TextureMipLoaded(result) => {
                    self.busy = false;
                    match result {
                        Ok(image) => {
                            self.status_line = format!("{} · mip {}", image.name, image.mip_level);
                            self.cached_egui_tex = None;
                            self.texture_mip = Some(image);
                        }
                        Err(error) => self.status_line = error,
                    }
                }
                BgEvent::TextureExported(result) => {
                    self.busy = false;
                    self.status_line = match result {
                        Ok(path) => format!("DDS · {}", path.display()),
                        Err(error) => error,
                    };
                }
                BgEvent::Error(e) => {
                    self.busy = false;
                    self.status_line = format!("{e}");
                }
                BgEvent::ExeLoaded {
                    exe,
                    rpf_files,
                    elapsed_ms,
                    names,
                    cached_stats,
                } => {
                    self.busy = false;
                    let count = rpf_files.len();
                    self.exe = Some(exe.clone());
                    self.names = Arc::new(names);
                    self.catalog_scan = true;
                    let catalog_game = self.game_dir.clone();
                    let catalog_exe = exe.clone();
                    let catalog_paths = rpf_files.clone();
                    let catalog_names = self.names.clone();
                    let catalog_tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let catalog = Arc::new(Catalog::scan(
                            &catalog_game,
                            &catalog_exe,
                            &catalog_paths,
                            &catalog_names,
                            |partial| {
                                let _ = catalog_tx.send(BgEvent::CatalogReady {
                                    exe: catalog_exe.clone(),
                                    catalog: Arc::new(partial.clone()),
                                    complete: false,
                                });
                            },
                        ));
                        let _ = catalog_tx.send(BgEvent::CatalogReady {
                            exe: catalog_exe,
                            catalog,
                            complete: true,
                        });
                    });
                    if let Some((matched, total)) = cached_stats {
                        self.name_status = format!("{matched} / {total}");
                    } else {
                        self.name_scan = true;
                        let dirs = rpf_files.clone();
                        let game = self.game_dir.clone();
                        let names = self.names.clone();
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let result =
                                crate::name_index::harvest(&game, &exe, &dirs, (*names).clone());
                            let _ = tx.send(BgEvent::NamesHarvested { game, result });
                        });
                    }
                    self.top_rpf_files = rpf_files
                        .iter()
                        .filter(|path| path.parent() == Some(self.game_dir.as_path()))
                        .cloned()
                        .collect();
                    self.status_line = format!("{count} RPF9 · {elapsed_ms} ms");
                    // Auto-open common.rpf or data.rpf for instant delight
                    if let Some(first) = rpf_files
                        .iter()
                        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("common.rpf"))
                        .or_else(|| rpf_files.first())
                    {
                        self.open_top_archive(first.clone());
                    }
                }
                BgEvent::NamesHarvested { game, result } => {
                    if game == self.game_dir {
                        self.name_scan = false;
                        self.name_status = format!("{} / {}", result.matched, result.total);
                        if let Some(error) = result.cache_error {
                            self.name_status.push_str(&format!(" · Cache: {error}"));
                        }
                        self.apply_names(result.names);
                    }
                }
                BgEvent::NamesImported { game, result } => {
                    if game == self.game_dir {
                        self.name_scan = false;
                        match result {
                            Ok(names) => {
                                self.name_status = names.len().to_string();
                                self.apply_names(names);
                            }
                            Err(error) => self.name_status = error,
                        }
                    }
                }
                BgEvent::ArchiveOpened {
                    mut layer,
                    push_stack,
                } => {
                    for row in &mut layer.rows {
                        resolve_row(&self.names, row);
                    }
                    self.busy = false;
                    self.status_line = format!("{} · {}", layer.title, layer.rows.len());
                    if push_stack {
                        self.archive_stack.push(layer);
                    } else {
                        self.archive_stack.clear();
                        self.archive_stack.push(layer);
                    }
                    self.selected_entry = None;
                    self.loose_texture = None;
                    self.texture_mip = None;
                    self.active_3d_mesh = None;
                    self.video_player = None;
                    self.video_playing = false;
                    self.video_tex = None;
                    self.cached_egui_tex = None;
                    self.gallery_thumbs.clear();
                    self.gallery_full = None;
                    self.ui_raw = false;
                }
                BgEvent::EntryLoaded {
                    mut data,
                    video_player,
                    video_audio,
                } => {
                    resolve_row(&self.names, &mut data.row);
                    self.loose_texture = None;
                    self.texture_mip = None;
                    self.busy = false;
                    self.cached_egui_tex = None;
                    self.gallery_thumbs.clear();
                    self.gallery_full = None;
                    self.ui_raw = false;
                    self.stop_video_audio();
                    self.stop_audio_clip();
                    self.video_player = video_player;
                    self.video_audio_pcm = video_audio;
                    self.video_playing = false;
                    self.video_play_origin = None;
                    self.video_start_frame = 0;
                    self.video_tex = None;
                    match &data.preview {
                        PreviewContent::Model3D { mesh, .. }
                        | PreviewContent::Collision { mesh } => {
                            self.active_3d_mesh = Some(mesh.clone());
                            self.camera.target = mesh.center;
                            self.camera.distance = (mesh.radius * 2.6).max(1.5);
                            self.viewer.explode = 0.0;
                            self.viewer.hidden_parts.clear();
                            self.viewer.style_dirty = false;
                        }
                        PreviewContent::MapData { mesh, .. } => {
                            self.active_3d_mesh = Some(mesh.clone());
                            self.camera.target = mesh.center;
                            self.camera.distance = (mesh.radius * 2.6).max(1.5);
                        }
                        _ => {}
                    }
                    self.status_line = format!(
                        "{} · {}",
                        data.row.display_name,
                        crate::theme::format_bytes(data.raw_bytes.len() as u64)
                    );
                    self.selected_entry = Some(data);
                }
                BgEvent::WorldEntitiesScanned {
                    entities,
                    map_count,
                    mesh,
                } => {
                    self.busy = false;
                    self.status_line = format!("{} / {}", map_count, entities.len());
                    self.world_entities = entities;
                    self.world_map_count = map_count;
                    self.camera.target = mesh.center;
                    self.camera.distance = (mesh.radius * 1.8).max(100.0);
                    self.active_3d_mesh = Some(mesh.clone());
                    self.world_mesh = Some(mesh);
                }
                BgEvent::RepackFinished(rep) => {
                    self.busy = false;
                    self.status_line = format!(
                        "{} · {} / {}",
                        rep.output_path.display(),
                        rep.replaced_count,
                        rep.verify_issues.len()
                    );
                    self.repack_reports.push(rep);
                }
                BgEvent::LocalizationLoaded { lang, tables } => {
                    self.localization.loading = false;
                    let count: usize = tables.iter().map(|t| t.rows.len()).sum();
                    self.localization.tables = tables;
                    self.localization.selected_table = None;
                    self.localization.invalidate_filter();
                    self.status_line = format!("{lang} yüklendi · {count} metin satırı");
                }
            }
        }
    }

    /// Lazily decode an AWC audio stream when the user clicks it in the stream list.
    pub fn select_audio_stream(&mut self, idx: usize) {
        let Some(sel) = self.selected_entry.as_mut() else {
            return;
        };
        let raw = sel.raw_bytes.clone();
        if let PreviewContent::Audio { streams, selected } = &mut sel.preview {
            if idx >= streams.len() {
                return;
            }
            *selected = idx;
            if streams[idx].1.is_none() {
                if let Ok(all) = viceforge_formats::awc::streams(&raw) {
                    if let Some(s) = all.get(idx) {
                        if let Ok(decoded) = viceforge_formats::audio::decode_awc_stream(s) {
                            streams[idx].1 = Some(decoded);
                        }
                    }
                }
            }
        }
    }

    pub fn play_or_resume_video_audio(&mut self) {
        if let Some((_, sink)) = &self.video_audio_sink {
            if !sink.empty() {
                sink.play();
                return;
            }
        }
        let Some((pcm, sr, ch)) = self.video_audio_pcm.clone() else {
            return;
        };
        if let Ok((stream, handle)) = rodio::OutputStream::try_default() {
            if let Ok(sink) = rodio::Sink::try_new(&handle) {
                let buf = rodio::buffer::SamplesBuffer::new(ch, sr, pcm);
                sink.append(buf);
                sink.play();
                self.video_audio_sink = Some((stream, sink));
            }
        }
    }

    pub fn pause_video_audio(&mut self) {
        if let Some((_, sink)) = &self.video_audio_sink {
            sink.pause();
        }
    }

    pub fn stop_video_audio(&mut self) {
        if let Some((_, sink)) = self.video_audio_sink.take() {
            sink.stop();
        }
    }

    pub fn play_audio_clip(
        &mut self,
        channels: u16,
        sample_rate: u32,
        samples: Vec<f32>,
        duration_secs: f32,
    ) {
        self.stop_audio_clip();
        if let Ok((stream, handle)) = rodio::OutputStream::try_default() {
            if let Ok(sink) = rodio::Sink::try_new(&handle) {
                sink.set_volume(self.audio_volume);
                let buf = rodio::buffer::SamplesBuffer::new(channels.max(1), sample_rate, samples);
                sink.append(buf);
                sink.play();
                self.audio_clip_sink = Some((stream, sink));
                self.audio_playing = true;
                self.audio_play_started = Some(std::time::Instant::now());
                self.audio_paused_elapsed = 0.0;
                self.audio_duration = duration_secs.max(0.01);
                self.audio_status = tr("Playing…").to_string();
            }
        }
    }

    pub fn pause_audio_clip(&mut self) {
        if let Some((_, sink)) = &self.audio_clip_sink {
            sink.pause();
        }
        if self.audio_playing {
            if let Some(started) = self.audio_play_started.take() {
                self.audio_paused_elapsed += started.elapsed().as_secs_f32();
            }
            self.audio_playing = false;
            self.audio_status = tr("Pause").to_string();
        }
    }

    pub fn resume_audio_clip(&mut self) {
        if let Some((_, sink)) = &self.audio_clip_sink {
            if !sink.empty() {
                sink.set_volume(self.audio_volume);
                sink.play();
                self.audio_playing = true;
                self.audio_play_started = Some(std::time::Instant::now());
                self.audio_status = tr("Playing…").to_string();
            }
        }
    }

    pub fn set_audio_volume(&mut self, vol: f32) {
        self.audio_volume = vol.clamp(0.0, 1.0);
        if let Some((_, sink)) = &self.audio_clip_sink {
            sink.set_volume(self.audio_volume);
        }
        if let Some((_, sink)) = &self.video_audio_sink {
            sink.set_volume(self.audio_volume);
        }
    }

    pub fn audio_elapsed_secs(&mut self) -> f32 {
        if let Some((_, sink)) = &self.audio_clip_sink {
            if sink.empty() && self.audio_playing {
                self.audio_playing = false;
                self.audio_play_started = None;
                self.audio_paused_elapsed = self.audio_duration;
                self.audio_status = tr("Ready").to_string();
            }
        }
        let live = self
            .audio_play_started
            .map_or(0.0, |t| t.elapsed().as_secs_f32());
        (self.audio_paused_elapsed + live).min(self.audio_duration)
    }

    pub fn has_active_audio_sink(&self) -> bool {
        self.audio_clip_sink
            .as_ref()
            .is_some_and(|(_, s)| !s.empty())
    }

    pub fn stop_audio_clip(&mut self) {
        if let Some((_, sink)) = self.audio_clip_sink.take() {
            sink.stop();
        }
        self.audio_playing = false;
        self.audio_play_started = None;
        self.audio_paused_elapsed = 0.0;
        self.audio_status = tr("Ready").to_string();
    }

    pub fn mark_tutorial_seen(&self) {
        if let Some(path) = tutorial_seen_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, "1");
        }
    }

    /// Load all GXT2/0DRP text tables for a selected game language in the background.
    pub fn load_language_tables(&mut self, lang: String, locs: Vec<crate::catalog::Location>) {
        let (Some(exe), Some(cat)) = (self.exe.clone(), self.catalog.clone()) else {
            return;
        };
        let names = self.names.clone();
        let tx = self.tx.clone();
        self.localization.selected_lang = Some(lang.clone());
        self.localization.loading = true;
        self.localization.tables.clear();
        self.localization.invalidate_filter();
        self.status_line = format!("{lang} dil tabloları yükleniyor...");

        std::thread::spawn(move || {
            let mut tables = Vec::new();
            for loc in locs {
                let Some(arc) = cat.archives.get(loc.0) else {
                    continue;
                };
                let Some(entry) = arc.entries.get(loc.1) else {
                    continue;
                };
                let Ok(bytes) = arc.read(&exe, entry) else {
                    continue;
                };
                if !viceforge_formats::texttable::is_table(&bytes) {
                    continue;
                }
                let Ok(Some(entries)) = viceforge_formats::texttable::entries(&bytes) else {
                    continue;
                };
                if entries.is_empty() {
                    continue;
                }
                let table_name = names
                    .get(entry.name)
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("0x{:016X}", entry.name));
                let rows = entries
                    .into_iter()
                    .map(|(h, text)| (h, text.clone(), text))
                    .collect();
                tables.push(crate::views::localization::LangTableData {
                    archive_path: arc.path.clone(),
                    archive_label: arc.label.clone(),
                    table_name,
                    entry: entry.clone(),
                    raw_bytes: bytes,
                    rows,
                });
            }
            let _ = tx.send(BgEvent::LocalizationLoaded { lang, tables });
        });
    }
}

fn display_name(names: &Names, entry: &Entry, ext: &str) -> String {
    let base = names
        .get(entry.name)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("0x{:016x}", entry.name));
    if ext.is_empty()
        || base
            .rsplit_once('.')
            .is_some_and(|(_, suffix)| suffix.eq_ignore_ascii_case(ext))
    {
        base
    } else {
        format!("{base}.{ext}")
    }
}

fn resolve_row(names: &Names, row: &mut ArchiveRow) {
    row.display_name = display_name(names, &row.entry, &row.ext);
    if row.ext.is_empty() {
        if let Some((_, suffix)) = row.display_name.rsplit_once('.') {
            let inferred = AssetKind::from_extension(suffix);
            if inferred != AssetKind::Unknown {
                row.ext = suffix.to_owned();
                if row.kind == AssetKind::Unknown {
                    row.kind = inferred;
                }
                row.is_nested_rpf |= inferred == AssetKind::Archive;
            }
        }
    }
}

fn build_archive_rows(exe: &Exe, names: &Names, arc: &Archive) -> Vec<ArchiveRow> {
    arc.entries
        .iter()
        .enumerate()
        .map(|(index, e)| {
            let ext = e.ty.and_then(|t| exe.ext(t)).unwrap_or("").to_string();
            let display_name = display_name(names, e, &ext);
            let is_nested_rpf = e.ty == Some(0)
                || ext.eq_ignore_ascii_case("rpf")
                || e.ty.is_none() && e.virt == 0 && arc.is_archive(e);
            let kind = if is_nested_rpf {
                AssetKind::Archive
            } else {
                AssetKind::from_extension(&ext)
            };
            ArchiveRow {
                index,
                display_name,
                ext,
                kind,
                size: e.size,
                stored: e.stored,
                encrypted: e.cipher.is_some(),
                is_nested_rpf,
                entry: e.clone(),
            }
        })
        .collect()
}

fn decode_preview(
    row: &ArchiveRow,
    bytes: &[u8],
    mesh_id: u64,
    names: &Names,
) -> (PreviewContent, Option<BinkPlayer>) {
    let virt = row.entry.virt as usize;
    match row.kind {
        AssetKind::UiAsset => match viceforge_formats::ui_assets::movie(bytes) {
            Ok(movie) => (
                PreviewContent::UiAsset {
                    images: movie.images,
                    details: movie.details,
                    selected: 0,
                },
                None,
            ),
            Err(err) => (PreviewContent::Error(format!("Scaleform: {err:#}")), None),
        },
        AssetKind::Shader => match viceforge_formats::shader::records(bytes) {
            Ok(records) => (
                PreviewContent::Shader {
                    records,
                    selected: 0,
                    filter: String::new(),
                },
                None,
            ),
            Err(err) => (PreviewContent::Error(format!("SGD5: {err:#}")), None),
        },
        AssetKind::Texture => {
            if matches!(row.ext.as_str(), "png" | "dds" | "jpg" | "jpeg" | "gif")
                || bytes.starts_with(b"DDS ")
                || bytes.starts_with(b"\x89PNG")
            {
                return match viceforge_formats::ui_assets::standalone(bytes, &row.display_name) {
                    Ok(img) => (
                        PreviewContent::Textures {
                            images: vec![img],
                            selected: 0,
                        },
                        None,
                    ),
                    Err(err) => (PreviewContent::Error(format!("Image: {err:#}")), None),
                };
            }
            if bytes.starts_with(b"RDS5") || bytes.starts_with(b"ETPF") {
                match viceforge_formats::bcpack::ttpf::Store::from_bytes(bytes.to_vec()) {
                    Ok(store) => {
                        let mut images = Vec::new();
                        if let Ok(texs) = store.textures() {
                            let mut decoded_bytes = 0;
                            for t in texs.iter().take(256) {
                                if let Ok(image) = viceforge_formats::texture::store_rgba(&store, t)
                                {
                                    decoded_bytes += image.rgba.len();
                                    if decoded_bytes > 128 * 1024 * 1024 {
                                        break;
                                    }
                                    images.push(image);
                                }
                            }
                        }
                        if !images.is_empty() {
                            return (
                                PreviewContent::Textures {
                                    images,
                                    selected: 0,
                                },
                                None,
                            );
                        }
                    }
                    Err(e) => {
                        return (PreviewContent::Error(format!("TTPF · {e:#}")), None);
                    }
                }
            }
            if virt > 0 && virt <= bytes.len() {
                match viceforge_formats::texture::dictionary(bytes, virt) {
                    Ok(texs) => {
                        let mut images = Vec::new();
                        let mut decoded_bytes = 0;
                        for t in texs.iter().take(256) {
                            if let Ok(img) = viceforge_formats::decode_ztd_texture_rgba(t, 0) {
                                decoded_bytes += img.rgba.len();
                                if decoded_bytes > 128 * 1024 * 1024 {
                                    break;
                                }
                                images.push(img);
                            }
                        }
                        if !images.is_empty() {
                            return (
                                PreviewContent::Textures {
                                    images,
                                    selected: 0,
                                },
                                None,
                            );
                        }
                        return (
                            PreviewContent::Error(format!(
                                "{} · {}",
                                tr("This asset contains no supported artwork."),
                                texs.len()
                            )),
                            None,
                        );
                    }
                    Err(e) => {
                        return (PreviewContent::Error(format!("ZTD · {e:#}")), None);
                    }
                }
            }
            (PreviewContent::HexOnly, None)
        }
        AssetKind::Model3D => {
            if virt > 0 && virt <= bytes.len() {
                let parsed = if row.ext == "zvert" {
                    viceforge_formats::model::vertex_sets(bytes, virt)
                        .map(|d| (d, Default::default()))
                } else {
                    viceforge_formats::model::drawables_with_embedded(bytes, virt)
                };
                match parsed {
                    Ok((drawables, embedded)) if !drawables.is_empty() => {
                        let mut mesh = SceneMesh::from_drawables(mesh_id, &drawables);
                        mesh.diffuse = embedded
                            .into_iter()
                            .map(|(key, image)| (key, Arc::new(image)))
                            .collect();
                        let mesh = Arc::new(mesh);
                        return (PreviewContent::Model3D { drawables, mesh }, None);
                    }
                    Ok(_) => {
                        return (PreviewContent::Error("No drawable geometry.".into()), None);
                    }
                    Err(e) => {
                        return (PreviewContent::Error(format!("3D · {e:#}")), None);
                    }
                }
            }
            (PreviewContent::HexOnly, None)
        }
        AssetKind::Collision if row.ext == "zbn" || viceforge_formats::bounds::is_bounds(bytes) => {
            match viceforge_formats::bounds::decode(bytes, virt) {
                Ok(drawable) => {
                    let mesh = Arc::new(SceneMesh::from_drawables(mesh_id, &[drawable]));
                    (PreviewContent::Collision { mesh }, None)
                }
                Err(error) => (PreviewContent::Error(format!("Collision: {error:#}")), None),
            }
        }
        AssetKind::MapData | AssetKind::Archetype => {
            if let Some(summary) =
                viceforge_formats::mapdata::parse_map_resource(bytes, &row.display_name)
            {
                let mesh = Arc::new(if summary.entities.is_empty() {
                    SceneMesh::from_archetypes(mesh_id, &summary.archetypes)
                } else {
                    SceneMesh::from_map_entities(mesh_id, &summary.entities, 20_000)
                });
                return (PreviewContent::MapData { summary, mesh }, None);
            }
            (PreviewContent::HexOnly, None)
        }
        AssetKind::MetadataXml => {
            if bytes.starts_with(b"RBF0") {
                return match viceforge_formats::ui_flow::xml(bytes) {
                    Ok(xml) => (
                        PreviewContent::XmlText {
                            xml,
                            editable_pso: false,
                        },
                        None,
                    ),
                    Err(err) => (PreviewContent::Error(format!("RBF0: {err:#}")), None),
                };
            }
            if bytes.starts_with(b"PSIN") {
                let lookup = |h| {
                    names
                        .get32(h)
                        .filter(|name| {
                            let mut chars = name.chars();
                            chars
                                .next()
                                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                                && chars.all(|c| {
                                    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
                                })
                        })
                        .map(str::to_owned)
                };
                let dict = viceforge_formats::psin::Dict(&lookup);
                if let Ok(Some(xml)) = viceforge_formats::pso::to_xml(bytes, &dict) {
                    return (
                        PreviewContent::XmlText {
                            xml,
                            editable_pso: true,
                        },
                        None,
                    );
                }
                if let Ok(psin) = viceforge_formats::psin::PsinContainer::parse(bytes) {
                    if let Some(dom) = &psin.dom {
                        return (
                            PreviewContent::XmlText {
                                xml: dom.to_xml(&dict),
                                editable_pso: false,
                            },
                            None,
                        );
                    }
                    let mut summary = format!(
                        "PSIN · {} schemas · {} enums\n\n",
                        psin.structs.len(),
                        psin.enums.len()
                    );
                    for section in psin.sections {
                        summary.push_str(&format!("{section}\n"));
                    }
                    return (PreviewContent::Summary(summary), None);
                }
            }
            if let Ok(text) = std::str::from_utf8(bytes) {
                if text
                    .chars()
                    .take(4096)
                    .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
                {
                    return (PreviewContent::HexOnly, None);
                }
                return (
                    PreviewContent::XmlText {
                        xml: text.chars().take(120_000).collect(),
                        editable_pso: false,
                    },
                    None,
                );
            }
            if let Some(summary) =
                viceforge_formats::mapdata::parse_map_resource(bytes, &row.display_name)
            {
                let mut text = format!("0DRP · {} regions\n", summary.block_count);
                for (id, size) in summary.block_hashes {
                    let name = names
                        .get32(id)
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("{id:08X}"));
                    text.push_str(&format!("{name} · {size} B\n"));
                }
                return (PreviewContent::Summary(text), None);
            }
            (PreviewContent::HexOnly, None)
        }
        AssetKind::Script => match viceforge_formats::script::summary(bytes, virt) {
            Ok(summary) => (PreviewContent::Summary(summary), None),
            Err(err) => (PreviewContent::Error(format!("Script: {err:#}")), None),
        },
        AssetKind::TextTable => {
            if viceforge_formats::texttable::is_table(bytes) {
                if let Ok(Some(entries)) = viceforge_formats::texttable::entries(bytes) {
                    return (
                        PreviewContent::TextTable {
                            entries,
                            filter: String::new(),
                        },
                        None,
                    );
                }
            }
            (PreviewContent::HexOnly, None)
        }
        AssetKind::Audio => {
            if bytes.starts_with(b"ADAT") {
                match viceforge_formats::awc::streams(bytes) {
                    Ok(streams) => {
                        // Decode only the first stream up front for instant preview; others decode on-demand.
                        let mut decoded = Vec::with_capacity(streams.len().min(128));
                        for (i, s) in streams.iter().take(128).enumerate() {
                            let audio = if i == 0 {
                                viceforge_formats::audio::decode_awc_stream(s).ok()
                            } else {
                                None
                            };
                            decoded.push((s.hash, audio));
                        }
                        if !decoded.is_empty() {
                            return (
                                PreviewContent::Audio {
                                    streams: decoded,
                                    selected: 0,
                                },
                                None,
                            );
                        }
                    }
                    Err(e) => {
                        return (PreviewContent::Error(format!("AWC · {e:#}")), None);
                    }
                }
            }
            (PreviewContent::HexOnly, None)
        }
        AssetKind::Video => {
            if bytes.starts_with(b"KB2") || bytes.starts_with(b"BIK") {
                match BinkPlayer::open(bytes.to_vec()) {
                    Ok(mut player) => {
                        let info_text = format!(
                            "{} × {} · {} · {:.2} FPS · {} audio",
                            player.info.width,
                            player.info.height,
                            player.info.num_frames,
                            player.info.fps,
                            player.info.audio_tracks
                        );
                        match player.next_frame_rgba() {
                            Ok((w, h, rgba)) => {
                                return (
                                    PreviewContent::Video {
                                        info_text,
                                        width: w,
                                        height: h,
                                        rgba,
                                    },
                                    Some(player),
                                );
                            }
                            Err(e) => {
                                return (PreviewContent::Error(format!("BK2 · {e:#}")), None);
                            }
                        }
                    }
                    Err(e) => {
                        return (PreviewContent::Error(format!("BK2 · {e:#}")), None);
                    }
                }
            }
            (PreviewContent::HexOnly, None)
        }
        _ => (PreviewContent::HexOnly, None),
    }
}

fn tutorial_seen_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("ViceWorkstation").join("tutorial_v1_seen"))
}
