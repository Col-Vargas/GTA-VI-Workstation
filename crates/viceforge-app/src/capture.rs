//! Optional `--capture-docs <dir>` automation using `egui::ViewportCommand::Screenshot`
//! to capture real pixel-perfect `wgpu` screenshots across every category for documentation.

use crate::catalog::Item;
use crate::showroom::ShowroomCategory;
use crate::state::{AppState, WorkspaceTab};
use std::path::PathBuf;
use std::time::Instant;
use viceforge_formats::AssetKind;

pub struct DocCapture {
    out_dir: PathBuf,
    stage: usize,
    sub_try: usize,
    wait_frames: u8,
    pending_file: Option<&'static str>,
    stage_started: Instant,
    triggered_load: bool,
}

impl DocCapture {
    pub fn from_args() -> Option<Self> {
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--capture-docs" {
                if let Some(dir) = args.next() {
                    let out_dir = PathBuf::from(dir);
                    let _ = std::fs::create_dir_all(&out_dir);
                    return Some(Self {
                        out_dir,
                        stage: 0,
                        sub_try: 0,
                        wait_frames: 0,
                        pending_file: None,
                        stage_started: Instant::now(),
                        triggered_load: false,
                    });
                }
            }
        }
        None
    }

    pub fn tick(&mut self, ctx: &egui::Context, state: &mut AppState) {
        ctx.request_repaint_after(std::time::Duration::from_millis(60));

        // 1) Collect completed screenshot if one was requested
        if let Some(filename) = self.pending_file {
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|ev| {
                    if let egui::Event::Screenshot { image, .. } = ev {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(img) = shot {
                let w = img.width() as u32;
                let h = img.height() as u32;
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for px in &img.pixels {
                    rgba.extend_from_slice(&px.to_array());
                }
                if let Ok(png) = viceforge_formats::bcpack::ttpf::png_rgba(&rgba, w, h) {
                    let _ = std::fs::write(self.out_dir.join(filename), png);
                }
                self.pending_file = None;
                self.advance();
            }
            return;
        }

        // Wait until EXE & initial catalog exist
        if state.exe.is_none() || state.catalog.is_none() {
            return;
        }

        if self.wait_frames > 0 {
            self.wait_frames -= 1;
            return;
        }

        let timed_out = self.stage_started.elapsed().as_secs() >= 45;

        match self.stage {
            // 0: Textures (re-capture with English "Fit" button)
            0 => {
                let _ = crate::i18n::change(0);
                state.tutorial_open = false;
                state.active_tab = WorkspaceTab::Textures;
                if !self.triggered_load {
                    if let Some(cat) = state.catalog.clone() {
                        let pick = cat
                            .stores
                            .records()
                            .skip(20)
                            .find(|(_, _, rec)| rec.width >= 512 && rec.height >= 512)
                            .map(|(s, slot, _)| Item::Texture(s, slot));
                        if let Some(item) = pick {
                            state.open_catalog_item(item);
                            self.triggered_load = true;
                        }
                    }
                } else if !state.busy && (state.loose_texture.is_some() || timed_out) {
                    self.request_shot(ctx, "shot_textures.png");
                }
            }
            // 1..=3: 3D Viewer Vehicles, Characters, Animals (wait for catalog to populate, prefer textured models)
            1 | 2 | 3 => {
                let (cat_kind, filename) = match self.stage {
                    1 => (ShowroomCategory::Vehicles, "shot_3d_vehicle.png"),
                    2 => (ShowroomCategory::Characters, "shot_3d_character.png"),
                    _ => (ShowroomCategory::Animals, "shot_3d_animal.png"),
                };
                state.active_tab = WorkspaceTab::Viewer;
                state.viewer.category = cat_kind;
                state.viewer.search.clear();

                let list_len = state
                    .viewer
                    .catalog_snapshot
                    .as_ref()
                    .and_then(|m| m.get(&cat_kind))
                    .map_or(0, Vec::len);

                if list_len == 0 {
                    if timed_out {
                        self.advance();
                    }
                    return;
                }

                if !self.triggered_load {
                    let loc_opt = state
                        .viewer
                        .catalog_snapshot
                        .as_ref()
                        .and_then(|m| m.get(&cat_kind))
                        .and_then(|list| {
                            let idx = (self.sub_try * 13) % list.len();
                            Some(list[idx].location)
                        });
                    if let Some(loc) = loc_opt {
                        state.open_catalog_item(Item::Archive(loc, AssetKind::Model3D));
                        self.triggered_load = true;
                    }
                } else if !state.busy {
                    let good_model = state.active_3d_mesh.as_ref().is_some_and(|m| {
                        let has_tex = !m.diffuse.is_empty();
                        let rich_geo = m.tri_count >= 500;
                        (has_tex && rich_geo) || (self.sub_try >= 14 && m.tri_count >= 100)
                    });
                    if good_model || self.sub_try >= 20 || timed_out {
                        state.camera.yaw = 0.72;
                        state.camera.pitch = 0.30;
                        self.request_shot(ctx, filename);
                    } else {
                        self.sub_try += 1;
                        self.triggered_load = false;
                    }
                }
            }
            _ => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn request_shot(&mut self, ctx: &egui::Context, filename: &'static str) {
        self.pending_file = Some(filename);
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
    }

    fn advance(&mut self) {
        self.stage += 1;
        self.sub_try = 0;
        self.wait_frames = 4;
        self.triggered_load = false;
        self.stage_started = Instant::now();
    }
}
