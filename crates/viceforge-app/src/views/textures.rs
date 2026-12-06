//! Textures View — Full-featured `.ztd` & `.ttpf` (BCPack BC1-BC7 + Gfx10) Night Gallery.

use crate::i18n::tr;
use crate::state::{AppState, ChannelView, PreviewContent};
use crate::theme;
use crate::views::get_or_build_texture;
use egui::{RichText, ScrollArea};
use viceforge_formats::modding::StagedModEntry;

pub fn show(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    super::library::panel(ui, state, crate::catalog::Group::Texture);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(tr("Textures"))
                .strong()
                .size(15.0)
                .color(theme::ACCENT_CYAN),
        );
        ui.separator();
        ui.label(tr("Channel"));
        for (ch, label) in [
            (ChannelView::Rgba, "RGBA"),
            (ChannelView::Rgb, "RGB"),
            (ChannelView::Red, "R"),
            (ChannelView::Green, "G"),
            (ChannelView::Blue, "B"),
            (ChannelView::Alpha, "Alpha"),
            (ChannelView::Channels, tr("Split channels")),
            (ChannelView::NormalRg, tr("Normal RG")),
        ] {
            if ui
                .selectable_label(state.channel_view == ch, label)
                .on_hover_text(match ch {
                    ChannelView::Channels => tr("Compare the stored channels as grayscale."),
                    ChannelView::NormalRg => tr("Reconstruct Z for an RG normal map."),
                    _ => label,
                })
                .clicked()
            {
                state.channel_view = ch;
            }
        }
        ui.separator();
        if ui
            .selectable_label(state.texture_fit, "Sığdır")
            .on_hover_text("Dokuyu ekrana ortalayıp otomatik boyutlandırır")
            .clicked()
        {
            state.texture_fit = true;
        }
        if ui
            .selectable_label(!state.texture_fit && (state.texture_zoom - 1.0).abs() < 0.01, "1:1")
            .on_hover_text("Orijinal piksel boyutu")
            .clicked()
        {
            state.texture_fit = false;
            state.texture_zoom = 1.0;
        }
        ui.label(tr("Zoom"));
        if ui
            .add(egui::Slider::new(&mut state.texture_zoom, 0.1..=16.0).logarithmic(true).suffix("x"))
            .changed()
        {
            state.texture_fit = false;
        }
    });
    ui.add_space(8.0);

    let has_textures = matches!(
        state.selected_entry.as_ref().map(|s| &s.preview),
        Some(PreviewContent::Textures { .. })
    );

    if !has_textures && state.loose_texture.is_none() {
        theme::night_card().show(ui, |ui| {
            ui.label(RichText::new(tr("Select a file to preview it.")).color(theme::TEXT_MUTED));
        });
        return;
    }

    let mut select_idx = None;
    let mut export_png_req = None;
    let mut export_dds_req = None;
    let mut replace_png_req = None;
    let mut mip_req = None;

    if has_textures {
        egui::SidePanel::right("tex_list_panel")
            .resizable(true)
            .default_width(240.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show_inside(ui, |ui| {
                if let Some(sel) = state.selected_entry.as_ref() {
                    if let PreviewContent::Textures { images, selected } = &sel.preview {
                        ui.label(
                            RichText::new(format!("{} ({})", tr("Textures"), images.len()))
                                .size(11.5)
                                .strong()
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(4.0);
                        ScrollArea::vertical().show(ui, |ui| {
                            for (i, img) in images.iter().enumerate() {
                                let active = *selected == i;
                                let label = format!("{}  ({}x{})", img.name, img.width, img.height);
                                if ui
                                    .add_enabled_ui(!state.busy, |ui| {
                                        ui.selectable_label(
                                            active,
                                            RichText::new(label).size(12.0).color(if active {
                                                theme::ACCENT_CYAN
                                            } else {
                                                theme::TEXT_PRIMARY
                                            }),
                                        )
                                    })
                                    .inner
                                    .clicked()
                                {
                                    select_idx = Some(i);
                                }
                            }
                        });
                    }
                }
            });
    }

    if let Some(i) = select_idx {
        if let Some(sel) = state.selected_entry.as_mut() {
            if let PreviewContent::Textures { selected, .. } = &mut sel.preview {
                *selected = i;
                state.cached_egui_tex = None;
                state.texture_mip = None;
            }
        }
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG_DEEP)
                .inner_margin(egui::Margin::same(12)),
        )
        .show_inside(ui, |ui| {
            let active_img = state
                .selected_entry
                .as_ref()
                .and_then(|sel| {
                    if let PreviewContent::Textures { images, selected } = &sel.preview {
                        images.get(*selected).map(|img| {
                            (&sel.row.display_name, *selected, img, sel.row.ext == "ztd")
                        })
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    state
                        .loose_texture
                        .as_ref()
                        .map(|(_, image)| (&image.name, 0, image, false))
                });

            if let Some((entry_name, idx, base, can_replace)) = active_img {
                let img = state.texture_mip.as_ref().unwrap_or(base);
                let mut level = img.mip_level;
                ui.horizontal_wrapped(|ui| {
                    theme::badge_pill(ui, &img.format_label, theme::ACCENT_CYAN);
                    if looks_like_normal_map(img) {
                        theme::badge_pill(ui, "Normal Map (Kabartma)", theme::ACCENT_VIOLET);
                    }
                    ui.label(
                        RichText::new(format!("{} · {} × {}", img.name, img.width, img.height))
                            .strong(),
                    );
                    if img.mips > 1 {
                        ui.add_enabled_ui(!state.busy, |ui| {
                            egui::ComboBox::from_id_salt("texture_mip")
                                .selected_text(format!("Mip {level} / {}", img.mips - 1))
                                .show_ui(ui, |ui| {
                                    for n in 0..img.mips {
                                        ui.selectable_value(&mut level, n, format!("Mip {n}"));
                                    }
                                });
                        });
                        if level != img.mip_level {
                            mip_req = Some(level);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled_ui(!state.busy, |ui| {
                            ui.menu_button(tr("Export"), |ui| {
                                if ui.button("PNG").clicked() {
                                    export_png_req = Some(img.clone());
                                    ui.close_menu();
                                }
                                if ui.button("DDS").clicked() {
                                    export_dds_req = Some((img.name.clone(), img.mip_level));
                                    ui.close_menu();
                                }
                            });
                        });
                        if can_replace
                            && img.mip_level == 0
                            && !state.busy
                            && ui.button(tr("Stage replacement")).clicked()
                        {
                            replace_png_req = Some(img.name.clone());
                        }
                    });
                });
                ui.add_space(8.0);
                if state.channel_view == ChannelView::Channels {
                    ui.label(tr("R / G on top · B / A below"));
                }
                let handle = get_or_build_texture(
                    ctx,
                    &mut state.cached_egui_tex,
                    state.channel_view,
                    img,
                    &format!("gallery:{entry_name}:{idx}:{}", img.mip_level),
                );
                let base_size = handle.size_vec2();
                let avail = ui.available_size();
                let fit_scale = if base_size.x > 0.0 && base_size.y > 0.0 {
                    let sx = (avail.x - 32.0).max(64.0) / base_size.x;
                    let sy = (avail.y - 32.0).max(64.0) / base_size.y;
                    let s = sx.min(sy);
                    // Scale tiny textures (e.g. 16x8) up comfortably, cap huge upscales at 12x
                    s.clamp(0.05, 12.0)
                } else {
                    1.0
                };
                if state.texture_fit {
                    state.texture_zoom = fit_scale;
                }
                let disp_size = base_size * state.texture_zoom;

                // Centered viewport with sleek checkerboard canvas and mouse-wheel zoom
                let canvas_size = egui::vec2(avail.x.max(disp_size.x + 24.0), avail.y.max(disp_size.y + 24.0));
                ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (canvas_rect, resp) =
                            ui.allocate_exact_size(canvas_size, egui::Sense::hover());
                        if resp.hovered() {
                            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                            if scroll.abs() > 0.5 && ui.input(|i| i.modifiers.ctrl) {
                                state.texture_fit = false;
                                let factor = (1.0 + scroll * 0.002).clamp(0.7, 1.4);
                                state.texture_zoom = (state.texture_zoom * factor).clamp(0.1, 16.0);
                            }
                        }
                        let img_rect = egui::Rect::from_center_size(canvas_rect.center(), disp_size);
                        paint_checkerboard(ui.painter(), img_rect);
                        ui.painter().image(
                            handle.id(),
                            img_rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                        ui.painter().rect_stroke(
                            img_rect,
                            2.0,
                            egui::Stroke::new(1.0, theme::BORDER),
                            egui::StrokeKind::Outside,
                        );
                    });
            }
        });

    if let Some(level) = mip_req {
        state.open_texture_mip(level);
    }

    if let Some((name, level)) = export_dds_req {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("DDS", &["dds"])
            .set_file_name(&export_name(&name, level, "dds"))
            .save_file()
        {
            state.export_texture_dds(level, path);
        }
    }

    if let Some(img) = export_png_req {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name(&export_name(&img.name, img.mip_level, "png"))
            .save_file()
        {
            if let Ok(file) = std::fs::File::create(&path) {
                let mut enc = png::Encoder::new(file, img.width, img.height);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                if let Ok(mut w) = enc.write_header() {
                    let _ = w.write_image_data(&img.rgba);
                    state.status_line = format!("PNG kaydedildi: {}", path.display());
                }
            }
        }
    }

    if let Some(tex_name) = replace_png_req {
        if let Some(png_path) = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .pick_file()
        {
            if let (Ok(png_bytes), Some(sel)) =
                (std::fs::read(&png_path), state.selected_entry.as_ref())
            {
                let virt = sel.row.entry.virt as usize;
                if virt > 0 && virt <= sel.raw_bytes.len() {
                    match (
                        viceforge_formats::texture::dictionary(&sel.raw_bytes, virt),
                        viceforge_formats::texture::read_png(&png_bytes),
                    ) {
                        (Ok(texs), Ok(new_img)) => {
                            let mut matching = texs.iter().filter(|tex| tex.name == tex_name);
                            let first = matching.next();
                            if let (Some(target_tex), None) = (first, matching.next()) {
                                let mut patched = sel.raw_bytes.as_ref().clone();
                                match viceforge_formats::texture::replace(
                                    &mut patched,
                                    target_tex,
                                    &new_img,
                                ) {
                                    Ok(_) => {
                                        state.staged_mods.push(StagedModEntry {
                                            archive_path: sel.archive_path.clone(),
                                            archive_label: sel.archive_label.clone(),
                                            entry_name_display: sel.row.display_name.clone(),
                                            name_hash: sel.row.entry.name,
                                            hash32: sel.row.entry.hash32,
                                            ty: sel.row.entry.ty,
                                            bytes: patched,
                                            raw: false,
                                            description: format!(
                                                "Texture '{tex_name}' PNG ile değiştirildi ({})",
                                                png_path.display()
                                            ),
                                        });
                                        state.status_line = format!(
                                            "Texture yamalandı ve Modding Workbench'e eklendi: {tex_name}"
                                        );
                                    }
                                    Err(e) => {
                                        state.status_line = format!("Texture yama hatası: {e:#}");
                                    }
                                }
                            }
                        }
                        (Err(e), _) | (_, Err(e)) => {
                            state.status_line = format!("PNG/ZTD okuma hatası: {e:#}");
                        }
                    }
                }
            }
        }
    }
}

fn export_name(name: &str, level: u32, ext: &str) -> String {
    if level == 0 {
        format!("{name}.{ext}")
    } else {
        format!("{name}_mip{level}.{ext}")
    }
}

/// Heuristic check for tangent-space normal maps (blue-dominant, R/G centered near 128).
fn looks_like_normal_map(img: &viceforge_formats::DecodedImage) -> bool {
    let pixels = img.rgba.chunks_exact(4);
    let total = pixels.len();
    if total < 16 {
        return false;
    }
    let step = (total / 256).max(1);
    let (mut sr, mut sg, mut sb, mut n) = (0u64, 0u64, 0u64, 0u64);
    for px in img.rgba.chunks_exact(4).step_by(step) {
        sr += px[0] as u64;
        sg += px[1] as u64;
        sb += px[2] as u64;
        n += 1;
    }
    if n == 0 {
        return false;
    }
    let (ar, ag, ab) = (sr / n, sg / n, sb / n);
    ab >= 200 && (90..=165).contains(&ar) && (90..=165).contains(&ag)
}

/// Paints a dark transparency checkerboard behind texture previews.
fn paint_checkerboard(painter: &egui::Painter, rect: egui::Rect) {
    let dark = egui::Color32::from_rgb(16, 20, 30);
    let light = egui::Color32::from_rgb(24, 30, 44);
    painter.rect_filled(rect, 0.0, dark);
    let cell = 12.0;
    let cols = (rect.width() / cell).ceil().min(200.0) as i32;
    let rows = (rect.height() / cell).ceil().min(200.0) as i32;
    let clip = painter.with_clip_rect(rect);
    for y in 0..rows {
        for x in 0..cols {
            if (x + y) % 2 == 0 {
                let c = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + x as f32 * cell, rect.top() + y as f32 * cell),
                    egui::vec2(cell, cell),
                );
                clip.rect_filled(c, 0.0, light);
            }
        }
    }
}
