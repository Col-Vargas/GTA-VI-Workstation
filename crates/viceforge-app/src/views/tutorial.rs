//! Interactive 5-step Visual Onboarding Tutorial for Vice Workstation.
//! Shown automatically once on first launch; always accessible from the top bar's "Tutorial" button.

use crate::i18n::tr;
use crate::state::AppState;
use crate::theme;
use egui::{Align2, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Stroke, Vec2};
use viceforge_formats::AssetKind;

const TOTAL_STEPS: usize = 5;

pub fn show(
    ctx: &egui::Context,
    state: &mut AppState,
    logo_tex: Option<&egui::TextureHandle>,
    on_choose_folder: &mut bool,
) {
    if !state.tutorial_open {
        return;
    }

    let mut open = state.tutorial_open;
    let mut close_now = false;

    egui::Window::new(tr("Tutorial"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(620.0, 440.0))
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.5, theme::ACCENT_CYAN))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(22)),
        )
        .show(ctx, |ui| {
            let step = state.tutorial_step.min(TOTAL_STEPS - 1);

            // Visual Hero Illustration Banner for each step
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 178.0),
                egui::Sense::hover(),
            );
            paint_step_illustration(ui, rect, step, logo_tex);

            ui.add_space(16.0);

            // Step Title & Description (100% i18n)
            let (title, body, accent) = match step {
                0 => (
                    tr("Welcome to Vice Workstation"),
                    tr("Select your GTA VI game folder containing game_scarlett_master.exe and .rpf archives. Keys are read locally at runtime — never shipped."),
                    theme::ACCENT_CYAN,
                ),
                1 => (
                    tr("3D Viewer"),
                    tr("Inspect Vehicles, Characters, Animals, Weapons & Items in 360° with real diffuse textures, Explode view, Paint tint, and textured .GLB / .OBJ / .DDS / .PNG export."),
                    theme::ACCENT_PINK,
                ),
                2 => (
                    tr("Audio & Video"),
                    tr("Browse categorized game audio (Music & Radio, Ambience, Dialogue, SFX) with stereo waveform & live play bar, plus real-time 1.0x Bink 2 (.bk2) video playback."),
                    theme::ACCENT_EMERALD,
                ),
                3 => (
                    tr("Languages"),
                    tr("Edit any game language (GXT2/0DRP), export/import JSON translations, inspect Scaleform UI & PSIN XML, and press Ctrl+K anytime for instant global search."),
                    theme::ACCENT_VIOLET,
                ),
                _ => (
                    tr("Modding"),
                    tr("Your original .rpf archives are NEVER modified. All staged replacements and language patches are repacked into a separate mods/ folder and verified automatically."),
                    theme::ACCENT_GOLD,
                ),
            };

            ui.label(RichText::new(title).size(19.0).strong().color(accent));
            ui.add_space(8.0);
            ui.label(
                RichText::new(body)
                    .size(13.5)
                    .color(theme::TEXT_PRIMARY),
            );

            if step == 0 {
                ui.add_space(12.0);
                let btn = egui::Button::new(
                    RichText::new(tr("Select GTA VI Game Folder"))
                        .size(13.0)
                        .strong()
                        .color(theme::BG_DEEP),
                )
                .fill(theme::ACCENT_CYAN)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(220.0, 34.0));
                if ui.add(btn).clicked() {
                    *on_choose_folder = true;
                }
            }

            // Bottom Navigation Bar: Step Dots + Previous / Next / Finish
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.horizontal(|ui| {
                    // Step indicator dots
                    for i in 0..TOTAL_STEPS {
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::click());
                        let col = if i == step {
                            theme::ACCENT_PINK
                        } else if i < step {
                            theme::ACCENT_CYAN
                        } else {
                            theme::BORDER
                        };
                        ui.painter()
                            .circle_filled(r.center(), if i == step { 5.0 } else { 3.5 }, col);
                        if resp.clicked() {
                            state.tutorial_step = i;
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("{} / {}", step + 1, TOTAL_STEPS))
                            .small()
                            .color(theme::TEXT_MUTED),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if step + 1 < TOTAL_STEPS {
                            let next_btn = egui::Button::new(
                                RichText::new(tr("Next"))
                                    .strong()
                                    .color(theme::BG_DEEP),
                            )
                            .fill(theme::ACCENT_CYAN)
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(86.0, 30.0));
                            if ui.add(next_btn).clicked() {
                                state.tutorial_step = (step + 1).min(TOTAL_STEPS - 1);
                            }
                        } else {
                            let done_btn = egui::Button::new(
                                RichText::new(tr("Finish"))
                                    .strong()
                                    .color(theme::BG_DEEP),
                            )
                            .fill(theme::ACCENT_EMERALD)
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(96.0, 30.0));
                            if ui.add(done_btn).clicked() {
                                close_now = true;
                            }
                        }

                        if step > 0 {
                            if ui.button(tr("Previous")).clicked() {
                                state.tutorial_step = step.saturating_sub(1);
                            }
                        } else if ui.button(tr("Skip")).clicked() {
                            close_now = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.separator();
            });
        });

    if !open || close_now {
        state.tutorial_open = false;
        state.mark_tutorial_seen();
    }
}

/// Draw a rich, studio-grade visual preview card for each tutorial step.
fn paint_step_illustration(
    ui: &mut egui::Ui,
    rect: Rect,
    step: usize,
    logo_tex: Option<&egui::TextureHandle>,
) {
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(12), theme::BG_DEEP);
    p.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );

    // Subtle neon horizon grid lines
    let grid_col = Color32::from_rgba_unmultiplied(34, 211, 238, 16);
    for i in 1..6 {
        let y = rect.top() + rect.height() * (i as f32 / 6.0);
        p.line_segment([Pos2::new(rect.left() + 8.0, y), Pos2::new(rect.right() - 8.0, y)], Stroke::new(1.0, grid_col));
    }
    for i in 1..10 {
        let x = rect.left() + rect.width() * (i as f32 / 10.0);
        p.line_segment([Pos2::new(x, rect.top() + 8.0), Pos2::new(x, rect.bottom() - 8.0)], Stroke::new(1.0, grid_col));
    }

    // Top 2px Vice City gradient bar
    let bar = Rect::from_min_max(
        Pos2::new(rect.left() + 12.0, rect.top() + 1.0),
        Pos2::new(rect.right() - 12.0, rect.top() + 3.0),
    );
    theme::paint_vice_accent_bar(p, bar);

    match step {
        0 => {
            // Logo + Brand + RPF9 folder pill visual
            if let Some(tex) = logo_tex {
                let logo_rect = Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.center().y - 18.0),
                    Vec2::splat(78.0),
                );
                p.image(
                    tex.id(),
                    logo_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            p.text(
                Pos2::new(rect.center().x, rect.bottom() - 40.0),
                Align2::CENTER_CENTER,
                "VICE WORKSTATION  ·  R A G E  9",
                egui::FontId::monospace(13.0),
                theme::ACCENT_CYAN,
            );
            p.text(
                Pos2::new(rect.center().x, rect.bottom() - 20.0),
                Align2::CENTER_CENTER,
                "game_scarlett_master.exe  +  *.rpf  +  *.ttpf",
                egui::FontId::monospace(11.0),
                theme::ACCENT_GOLD,
            );
        }
        1 => {
            // 3D Wireframe Cube + Category Chips visual
            let c = Pos2::new(rect.center().x - 105.0, rect.center().y);
            let r = 42.0;
            let f_tl = Pos2::new(c.x - r, c.y - r * 0.65);
            let f_tr = Pos2::new(c.x + r, c.y - r * 0.65);
            let f_br = Pos2::new(c.x + r, c.y + r * 0.65);
            let f_bl = Pos2::new(c.x - r, c.y + r * 0.65);
            let off = Vec2::new(22.0, -18.0);
            let b_tl = f_tl + off;
            let b_tr = f_tr + off;
            let b_br = f_br + off;
            let b_bl = f_bl + off;
            let s_cyan = Stroke::new(1.6, theme::ACCENT_CYAN);
            let s_pink = Stroke::new(1.4, theme::ACCENT_PINK);
            for (a, b) in [
                (f_tl, f_tr), (f_tr, f_br), (f_br, f_bl), (f_bl, f_tl),
                (b_tl, b_tr), (b_tr, b_br), (b_br, b_bl), (b_bl, b_tl),
            ] {
                p.line_segment([a, b], s_cyan);
            }
            for (a, b) in [(f_tl, b_tl), (f_tr, b_tr), (f_br, b_br), (f_bl, b_bl)] {
                p.line_segment([a, b], s_pink);
            }
            // Right feature pills
            let chips = [
                ("360° Orbit · Explode · Paint", theme::ACCENT_PINK),
                ("Vehicles · Characters · Animals", theme::ACCENT_CYAN),
                ("Textured .GLB · .OBJ · .DDS · .PNG", theme::ACCENT_EMERALD),
            ];
            for (idx, (txt, col)) in chips.iter().enumerate() {
                let cr = Rect::from_min_size(
                    Pos2::new(rect.center().x - 20.0, rect.top() + 34.0 + idx as f32 * 40.0),
                    Vec2::new(260.0, 28.0),
                );
                p.rect_filled(cr, CornerRadius::same(6), theme::BG_CARD);
                p.rect_stroke(cr, CornerRadius::same(6), Stroke::new(1.0, *col), egui::StrokeKind::Inside);
                p.text(cr.center(), Align2::CENTER_CENTER, *txt, egui::FontId::proportional(12.0), theme::TEXT_PRIMARY);
            }
        }
        2 => {
            // Stereo Waveform + Play Bar Visual
            let mid_y = rect.center().y - 12.0;
            for i in 0..48 {
                let x = rect.left() + 40.0 + i as f32 * 10.5;
                let phase = (i as f32 * 0.45).sin().abs() * 0.7 + (i as f32 * 1.1).cos().abs() * 0.3;
                let h = 10.0 + phase * 42.0;
                let col = if i < 26 { theme::ACCENT_EMERALD } else { theme::BORDER };
                p.line_segment([Pos2::new(x, mid_y - h), Pos2::new(x, mid_y + h)], Stroke::new(4.0, col));
            }
            // Playhead
            let px = rect.left() + 40.0 + 26.0 * 10.5;
            p.line_segment([Pos2::new(px, mid_y - 54.0), Pos2::new(px, mid_y + 54.0)], Stroke::new(2.0, theme::ACCENT_GOLD));
            // Progress bar
            let bar_r = Rect::from_min_size(Pos2::new(rect.left() + 40.0, rect.bottom() - 34.0), Vec2::new(rect.width() - 80.0, 8.0));
            p.rect_filled(bar_r, CornerRadius::same(4), theme::BG_CARD);
            let fill_r = Rect::from_min_size(bar_r.min, Vec2::new(bar_r.width() * 0.55, 8.0));
            p.rect_filled(fill_r, CornerRadius::same(4), theme::ACCENT_CYAN);
        }
        3 => {
            // Languages & Ctrl+K Search Visual
            let search_r = Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 52.0), Vec2::new(360.0, 34.0));
            p.rect_filled(search_r, CornerRadius::same(8), theme::BG_CARD);
            p.rect_stroke(search_r, CornerRadius::same(8), Stroke::new(1.2, theme::ACCENT_VIOLET), egui::StrokeKind::Inside);
            p.text(
                Pos2::new(search_r.left() + 14.0, search_r.center().y),
                Align2::LEFT_CENTER,
                "Ctrl+K  ·  Global Quick Search",
                egui::FontId::monospace(12.5),
                theme::ACCENT_CYAN,
            );
            let langs = ["English", "Türkçe", "Deutsch", "Español", "日本語", "한국어", "Русский"];
            for (i, lang) in langs.iter().enumerate() {
                let x = rect.left() + 34.0 + i as f32 * 74.0;
                let lr = Rect::from_min_size(Pos2::new(x, rect.center().y + 18.0), Vec2::new(66.0, 26.0));
                p.rect_filled(lr, CornerRadius::same(6), theme::BG_CARD);
                p.rect_stroke(lr, CornerRadius::same(6), Stroke::new(1.0, theme::BORDER), egui::StrokeKind::Inside);
                p.text(lr.center(), Align2::CENTER_CENTER, *lang, egui::FontId::proportional(11.0), theme::TEXT_PRIMARY);
            }
        }
        _ => {
            // Safe Modding Pipeline: Original .RPF (Protected) -> Stage -> mods/*.rpf (Verified)
            let boxes = [
                ("Original .RPF", "READ-ONLY", theme::ACCENT_CYAN, AssetKind::Archive),
                ("Stage Edits", "JSON / DDS / XML", theme::ACCENT_PINK, AssetKind::Script),
                ("mods/*.rpf", "VERIFIED ✓", theme::ACCENT_GOLD, AssetKind::Archive),
            ];
            for (i, (t, sub, col, _)) in boxes.iter().enumerate() {
                let x = rect.left() + 32.0 + i as f32 * 184.0;
                let br = Rect::from_min_size(Pos2::new(x, rect.center().y - 34.0), Vec2::new(152.0, 68.0));
                p.rect_filled(br, CornerRadius::same(8), theme::BG_CARD);
                p.rect_stroke(br, CornerRadius::same(8), Stroke::new(1.2, *col), egui::StrokeKind::Inside);
                p.text(Pos2::new(br.center().x, br.center().y - 10.0), Align2::CENTER_CENTER, *t, egui::FontId::proportional(13.0), theme::TEXT_PRIMARY);
                p.text(Pos2::new(br.center().x, br.center().y + 12.0), Align2::CENTER_CENTER, *sub, egui::FontId::monospace(10.5), *col);
                if i < 2 {
                    p.text(Pos2::new(br.right() + 16.0, br.center().y), Align2::CENTER_CENTER, "→", egui::FontId::proportional(20.0), theme::TEXT_MUTED);
                }
            }
        }
    }
}
