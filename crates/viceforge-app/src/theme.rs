//! Vice Workstation — Vice City Neon Night Theme & UI Primitives.
//! Deep Miami midnight obsidian surfaces, hairline borders, electric cyan & Vice neon pink accents.

use egui::{Color32, CornerRadius, Margin, Stroke, Style, Visuals};
use viceforge_formats::AssetKind;

pub const BG_DEEP: Color32 = Color32::from_rgb(9, 11, 18);
pub const BG_PANEL: Color32 = Color32::from_rgb(14, 18, 30);
pub const BG_CARD: Color32 = Color32::from_rgb(20, 26, 43);
pub const BG_HOVER: Color32 = Color32::from_rgb(28, 37, 60);
pub const BORDER: Color32 = Color32::from_rgb(35, 45, 70);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 241, 250);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(138, 154, 184);

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(34, 211, 238);
pub const ACCENT_PINK: Color32 = Color32::from_rgb(244, 63, 142);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(168, 85, 247);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(52, 211, 153);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(250, 204, 21);
pub const ACCENT_ROSE: Color32 = Color32::from_rgb(251, 113, 133);

/// Paints a subtle 2px Vice City neon gradient accent line (Cyan -> Violet -> Neon Pink).
pub fn paint_vice_accent_bar(painter: &egui::Painter, rect: egui::Rect) {
    let steps = 24;
    let w = rect.width() / steps as f32;
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let col = if t < 0.5 {
            lerp_color(ACCENT_CYAN, ACCENT_VIOLET, t * 2.0)
        } else {
            lerp_color(ACCENT_VIOLET, ACCENT_PINK, (t - 0.5) * 2.0)
        };
        let seg = egui::Rect::from_min_max(
            egui::pos2(rect.left() + i as f32 * w, rect.top()),
            egui::pos2(rect.left() + (i + 1) as f32 * w + 0.5, rect.bottom()),
        );
        painter.rect_filled(seg, 0.0, col);
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).clamp(0.0, 255.0) as u8 };
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub fn apply_night_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_DEEP;
    visuals.extreme_bg_color = BG_DEEP;
    visuals.faint_bg_color = BG_CARD;
    visuals.code_bg_color = Color32::from_rgb(13, 17, 26);

    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(10);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    visuals.widgets.inactive.bg_fill = BG_CARD;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.2, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = Color32::from_rgb(24, 48, 72);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(24, 48, 72);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2, ACCENT_CYAN);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(56, 189, 248, 42);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_CYAN);

    let mut style = Style::default();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(20.0));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(12.5));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = Margin::same(12);
    ctx.set_style(style);
}

pub fn apply_fonts(ctx: &egui::Context, lang: &str) {
    use egui::{FontData, FontDefinitions, FontFamily};
    let mut fonts = FontDefinitions::default();
    let inter: &[u8] = include_bytes!("fonts/Inter.ttf");
    let jetbrains: &[u8] = include_bytes!("fonts/JetBrainsMono.ttf");
    let arabic: &[u8] = include_bytes!("fonts/NotoArabic.ttf");
    for (name, bytes) in [
        ("Inter", inter),
        ("JetBrains Mono", jetbrains),
        ("Noto Arabic", arabic),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
    }
    let proportional = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    proportional.insert(0, "Inter".into());
    let mono = fonts.families.get_mut(&FontFamily::Monospace).unwrap();
    mono.insert(0, "JetBrains Mono".into());
    let mut cjk: Vec<(&str, &[u8])> = vec![
        ("zh-CN", include_bytes!("fonts/CJK-SC.otf")),
        ("zh-TW", include_bytes!("fonts/CJK-TC.otf")),
        ("ja", include_bytes!("fonts/CJK-JP.otf")),
        ("ko", include_bytes!("fonts/CJK-KR.otf")),
    ];
    cjk.sort_by_key(|(code, _)| *code != lang);
    for (name, bytes) in cjk {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        for family in fonts.families.values_mut() {
            family.push(name.into());
        }
    }
    for family in fonts.families.values_mut() {
        family.push("Noto Arabic".into());
    }
    if cfg!(windows) {
        let font = match lang {
            "zh-TW" => "msjh.ttc",
            "ja" => "YuGothM.ttc",
            "ko" => "malgun.ttf",
            _ => "msyh.ttc",
        };
        if let Some(root) = std::env::var_os("SystemRoot") {
            if let Ok(bytes) =
                std::fs::read(std::path::PathBuf::from(root).join("Fonts").join(font))
            {
                fonts
                    .font_data
                    .insert("System CJK".into(), FontData::from_owned(bytes).into());
                for family in fonts.families.values_mut() {
                    family.push("System CJK".into());
                }
            }
        }
    }
    ctx.set_fonts(fonts);
}

/// Glyphs painted as paths, independent of the installed text fonts.
pub fn asset_icon(ui: &mut egui::Ui, kind: AssetKind, color: Color32) {
    use egui::{pos2, vec2, Shape, StrokeKind};
    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
    let p = ui.painter();
    let stroke = Stroke::new(1.25, color);
    let at = |x, y| pos2(r.left() + x, r.top() + y);
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    match kind {
        AssetKind::Archive => {
            line(&[
                (2., 14.),
                (2., 5.),
                (7., 5.),
                (9., 7.),
                (16., 7.),
                (16., 14.),
                (2., 14.),
            ]);
        }
        AssetKind::Texture => {
            p.rect_stroke(
                egui::Rect::from_min_max(at(2., 3.), at(16., 15.)),
                2.,
                stroke,
                StrokeKind::Inside,
            );
            p.circle_filled(at(12., 7.), 1.25, color);
            line(&[(3., 12.), (7., 8.), (12., 14.)]);
        }
        AssetKind::Model3D | AssetKind::Archetype | AssetKind::Collision => {
            line(&[
                (9., 2.),
                (15., 6.),
                (15., 12.),
                (9., 16.),
                (3., 12.),
                (3., 6.),
                (9., 2.),
            ]);
            line(&[(3., 6.), (9., 10.), (15., 6.)]);
            line(&[(9., 10.), (9., 16.)]);
        }
        AssetKind::MapData => {
            line(&[
                (2., 5.),
                (7., 3.),
                (11., 5.),
                (16., 3.),
                (16., 13.),
                (11., 15.),
                (7., 13.),
                (2., 15.),
                (2., 5.),
            ]);
            line(&[(7., 3.), (7., 13.)]);
            line(&[(11., 5.), (11., 15.)]);
        }
        AssetKind::UiAsset => {
            p.rect_stroke(
                egui::Rect::from_min_max(at(2., 3.), at(16., 15.)),
                2.,
                stroke,
                StrokeKind::Inside,
            );
            line(&[(3., 7.), (15., 7.)]);
            line(&[(7., 7.), (7., 14.)]);
        }
        AssetKind::Audio => {
            line(&[
                (2., 9.),
                (5., 9.),
                (7., 5.),
                (10., 14.),
                (12., 7.),
                (14., 9.),
                (16., 9.),
            ]);
        }
        AssetKind::Video => {
            line(&[(5., 3.), (15., 9.), (5., 15.), (5., 3.)]);
        }
        AssetKind::Shader => {
            line(&[(9., 2.), (13., 6.), (9., 10.), (5., 6.), (9., 2.)]);
            line(&[(5., 10.), (9., 14.), (13., 10.)]);
        }
        AssetKind::Script => {
            line(&[(6., 5.), (2., 9.), (6., 13.)]);
            line(&[(12., 5.), (16., 9.), (12., 13.)]);
        }
        _ => {
            line(&[
                (4., 2.),
                (10., 2.),
                (14., 6.),
                (14., 16.),
                (4., 16.),
                (4., 2.),
            ]);
            line(&[(10., 2.), (10., 6.), (14., 6.)]);
            line(&[(6., 10.), (12., 10.)]);
            line(&[(6., 13.), (12., 13.)]);
        }
    }
}

pub fn kind_label(kind: AssetKind) -> &'static str {
    use crate::i18n::tr;
    tr(match kind {
        AssetKind::Archive => "Archives",
        AssetKind::Texture => "Textures",
        AssetKind::UiAsset => "UI & Data",
        AssetKind::Model3D => "3D & World",
        AssetKind::MapData | AssetKind::Archetype => "Map",
        AssetKind::Collision => "Collision",
        AssetKind::MetadataXml => "Metadata",
        AssetKind::TextTable => "Text tables",
        AssetKind::Audio => "Audio",
        AssetKind::Video => "Video",
        AssetKind::Shader => "Shader",
        AssetKind::Script => "Script",
        AssetKind::Unknown => "Other",
    })
}

pub fn night_card() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

pub fn badge_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
    let stroke = Stroke::new(
        1.0,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 95),
    );
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).strong().color(color));
        });
}

pub fn asset_kind_color(kind: AssetKind) -> Color32 {
    match kind {
        AssetKind::Archive => ACCENT_AMBER,
        AssetKind::Texture => ACCENT_CYAN,
        AssetKind::UiAsset => ACCENT_VIOLET,
        AssetKind::Model3D => ACCENT_VIOLET,
        AssetKind::MapData | AssetKind::Archetype => ACCENT_EMERALD,
        AssetKind::Collision => Color32::from_rgb(244, 114, 182),
        AssetKind::MetadataXml => Color32::from_rgb(147, 197, 253),
        AssetKind::TextTable => Color32::from_rgb(253, 224, 71),
        AssetKind::Audio => Color32::from_rgb(52, 211, 153),
        AssetKind::Video => ACCENT_ROSE,
        AssetKind::Shader => Color32::from_rgb(192, 132, 252),
        AssetKind::Script => Color32::from_rgb(251, 146, 60),
        AssetKind::Unknown => TEXT_MUTED,
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
