pub mod explorer;
pub mod library;
pub mod localization;
pub mod media;
pub mod modding;
pub mod textures;
pub mod tutorial;
pub mod uidata;
pub mod viewer;
pub mod world3d;

use crate::state::{AppState, ChannelView};
use crate::theme;
use crate::viewport3d::{SceneMesh, ViewportCallback};
use egui::{ColorImage, Sense, TextureOptions, Vec2};
use std::sync::Arc;
use viceforge_formats::DecodedImage;

/// Render an interactive hardware-accelerated `wgpu` 3D viewport inside any egui panel.
pub fn show_3d_viewport(
    ui: &mut egui::Ui,
    state: &mut AppState,
    mesh: Arc<SceneMesh>,
    height: f32,
) {
    let avail = ui.available_width().max(1.0);
    let desired = Vec2::new(avail, height.max(1.0));
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click_and_drag());

    // Orbit on left-drag, pan on right/middle-drag, zoom on scroll
    if response.dragged_by(egui::PointerButton::Primary) {
        let d = ui.input(|input| input.pointer.delta());
        state.camera.orbit(d.x, d.y);
    }
    if response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
    {
        let d = ui.input(|input| input.pointer.delta());
        state.camera.pan(d.x, d.y);
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.01 {
            state.camera.zoom(scroll);
        }
    }

    ui.painter().rect_filled(rect, 8.0, theme::BG_DEEP);
    ui.painter().rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Outside,
    );

    let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
    let mvp = state.camera.view_proj(aspect);
    let cb = egui_wgpu::Callback::new_paint_callback(
        rect,
        ViewportCallback {
            mesh: mesh.clone(),
            mvp,
            rect,
            shading: state.shading,
        },
    );
    ui.painter().add(cb);

    // Subtle HUD overlay in corner
    let hud_pos = rect.left_top() + egui::vec2(10.0, 8.0);
    ui.painter().text(
        hud_pos,
        egui::Align2::LEFT_TOP,
        crate::i18n::tr("Orbit / Pan / Zoom"),
        egui::FontId::proportional(11.0),
        theme::TEXT_MUTED,
    );
}

/// Convert a `DecodedImage` with the selected channel view into an egui `TextureHandle`.
pub fn get_or_build_texture(
    ctx: &egui::Context,
    cache: &mut Option<(String, egui::TextureHandle)>,
    channel: ChannelView,
    img: &DecodedImage,
    key: &str,
) -> egui::TextureHandle {
    let full_key = format!("{key}:{channel:?}");
    if let Some((cached_key, handle)) = cache.as_ref() {
        if cached_key == &full_key {
            return handle.clone();
        }
    }

    let color_image = if channel == ChannelView::Channels {
        split_channels(img)
    } else {
        let mut rgba = img.rgba.clone();
        let gray = match channel {
            ChannelView::Red => Some(0),
            ChannelView::Green => Some(1),
            ChannelView::Blue => Some(2),
            ChannelView::Alpha => Some(3),
            _ => None,
        };
        for px in rgba.chunks_exact_mut(4) {
            if let Some(index) = gray {
                let v = px[index];
                px.copy_from_slice(&[v, v, v, 255]);
            } else if channel == ChannelView::Rgb {
                px[3] = 255;
            } else if channel == ChannelView::NormalRg {
                let x = f32::from(px[0]) / 127.5 - 1.0;
                let y = f32::from(px[1]) / 127.5 - 1.0;
                let z = (1.0 - x * x - y * y).max(0.0).sqrt();
                px[2] = ((z + 1.0) * 127.5).round() as u8;
                px[3] = 255;
            }
        }
        ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &rgba)
    };
    let opts = if img.width <= 64 || img.height <= 64 {
        TextureOptions::NEAREST
    } else {
        TextureOptions::LINEAR
    };
    let handle = ctx.load_texture(full_key.clone(), color_image, opts);
    *cache = Some((full_key, handle.clone()));
    handle
}

/// Format the first `max_bytes` as a clean 16-byte-per-row hex + ASCII dump.
pub fn format_hex_dump(bytes: &[u8], max_bytes: usize) -> String {
    use std::fmt::Write;
    let slice = &bytes[..bytes.len().min(max_bytes)];
    let mut out = String::with_capacity(slice.len() * 4);
    for (i, chunk) in slice.chunks(16).enumerate() {
        let _ = write!(out, "{:08X}  ", i * 16);
        for j in 0..16 {
            if let Some(&b) = chunk.get(j) {
                let _ = write!(out, "{b:02X} ");
            } else {
                out.push_str("   ");
            }
            if j == 7 {
                out.push(' ');
            }
        }
        out.push_str(" |");
        for &b in chunk {
            let c = if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            };
            out.push(c);
        }
        out.push_str("|\n");
    }
    if bytes.len() > max_bytes {
        let _ = writeln!(
            out,
            "\n… +{} B ({} B shown)",
            bytes.len() - max_bytes,
            max_bytes
        );
    }
    out
}

fn leaf(name: &str) -> &str {
    name.rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("asset")
}

fn split_channels(img: &DecodedImage) -> ColorImage {
    let source_width = img.width as usize;
    let source_height = img.height as usize;
    let stride = source_width.max(source_height).div_ceil(512).max(1);
    let width = source_width.div_ceil(stride);
    let height = source_height.div_ceil(stride);
    let mut out = ColorImage::new([2 * width + 1, 2 * height + 1], crate::theme::BORDER);
    for channel in 0..4 {
        let left = channel % 2 * (width + 1);
        let top = channel / 2 * (height + 1);
        for y in 0..height {
            for x in 0..width {
                let sample = (y * stride * source_width + x * stride) * 4 + channel;
                out[(left + x, top + y)] = egui::Color32::from_gray(img.rgba[sample]);
            }
        }
    }
    out
}
