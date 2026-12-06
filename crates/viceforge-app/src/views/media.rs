//! Audio (Categorized: Music & Radio, Ambience, Dialogue, SFX) & Bink 2 Video Player
//! with true 1.0x real-time wall-clock pacing and full multi-language (`i18n::tr`) support.

use crate::catalog::{Group, Item, Location};
use crate::i18n::tr;
use crate::state::{AppState, PreviewContent};
use crate::theme;
use egui::{Color32, ColorImage, Margin, Pos2, RichText, ScrollArea, Stroke, TextureOptions, Vec2};
use std::time::{Duration, Instant};
use viceforge_formats::AssetKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AudioCategory {
    #[default]
    MusicRadio,
    Ambience,
    Dialogue,
    Sfx,
    All,
}

impl AudioCategory {
    pub const ALL: [AudioCategory; 5] = [
        AudioCategory::MusicRadio,
        AudioCategory::Ambience,
        AudioCategory::Dialogue,
        AudioCategory::Sfx,
        AudioCategory::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MusicRadio => "Music & Radio",
            Self::Ambience => "Ambience",
            Self::Dialogue => "Dialogue & Speech",
            Self::Sfx => "Sound Effects (SFX)",
            Self::All => "All Audio",
        }
    }
}

pub fn classify_audio(archive_label: &str, name: &str) -> AudioCategory {
    let hay = format!(
        "{}/{}",
        archive_label.to_ascii_lowercase(),
        name.to_ascii_lowercase()
    );
    if hay.contains("radio")
        || hay.contains("music")
        || hay.contains("song")
        || hay.contains("score")
        || hay.contains("soundtrack")
        || hay.contains("club")
        || hay.contains("dj_")
        || hay.contains("_dj")
        || hay.contains("station")
        || hay.contains("theme")
        || hay.contains("intro_mix")
        || hay.contains("mix_")
        || hay.contains("track_")
        || hay.contains("interactive_music")
        || hay.contains("loading_")
    {
        return AudioCategory::MusicRadio;
    }
    if hay.contains("ambien")
        || hay.contains("amb_")
        || hay.contains("_amb")
        || hay.contains("weather")
        || hay.contains("wind")
        || hay.contains("rain")
        || hay.contains("ocean")
        || hay.contains("beach")
        || hay.contains("crowd")
        || hay.contains("traffic")
        || hay.contains("nature")
        || hay.contains("world_zone")
        || hay.contains("city_")
        || hay.contains("env_")
        || hay.contains("exterior")
        || hay.contains("interior")
        || hay.contains("roomtone")
    {
        return AudioCategory::Ambience;
    }
    if hay.contains("speech")
        || hay.contains("dialogue")
        || hay.contains("dialog")
        || hay.contains("voice")
        || hay.contains("cutscene")
        || hay.contains("conv_")
        || hay.contains("ped_")
        || hay.contains("s_f_")
        || hay.contains("s_m_")
        || hay.contains("a_f_")
        || hay.contains("a_m_")
        || hay.contains("g_m_")
        || hay.contains("g_f_")
        || hay.contains("ig_")
        || hay.contains("cs_")
        || hay.contains("phone")
        || hay.contains("narrat")
        || hay.contains("player_")
    {
        return AudioCategory::Dialogue;
    }
    AudioCategory::Sfx
}

/// Dedicated Audio tab: Music & Radio, Ambience, Dialogue, Sound Effects (SFX), All.
pub fn show_audio(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    let mut open_loc: Option<Location> = None;

    egui::SidePanel::left("audio_browser")
        .resizable(true)
        .default_width(300.0)
        .width_range(230.0..=420.0)
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("Audio"))
                        .size(13.0)
                        .strong()
                        .color(theme::ACCENT_EMERALD),
                );
                if state.catalog_scan {
                    ui.spinner();
                }
            });
            ui.add_space(6.0);

            // Count per category & build filtered list
            let mut counts = [0usize; 5];
            let mut filtered: Vec<(String, String, u64, Location)> = Vec::new();
            let q = state.audio_search.trim().to_ascii_lowercase();

            if let Some(cat) = state.catalog.as_ref() {
                if let Some(items) = cat.groups.get(&Group::Media) {
                    for &item in items {
                        let Item::Archive(loc, AssetKind::Audio) = item else {
                            continue;
                        };
                        let arc = &cat.archives[loc.0];
                        let entry = &arc.entries[loc.1];
                        let name = state
                            .names
                            .get(entry.name)
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("0x{:016x}.awc", entry.name));
                        let cls = classify_audio(&arc.label, &name);
                        counts[cls as usize] += 1;
                        counts[AudioCategory::All as usize] += 1;

                        if state.audio_category != AudioCategory::All
                            && cls != state.audio_category
                        {
                            continue;
                        }
                        if !q.is_empty()
                            && !name.to_ascii_lowercase().contains(&q)
                            && !arc.label.to_ascii_lowercase().contains(&q)
                        {
                            continue;
                        }
                        filtered.push((name, arc.label.clone(), entry.size, loc));
                    }
                }
            }

            // Category selector pills
            ui.horizontal_wrapped(|ui| {
                for cat in AudioCategory::ALL {
                    let active = state.audio_category == cat;
                    let cnt = counts[cat as usize];
                    let label = format!("{} ({cnt})", tr(cat.label()));
                    if ui.selectable_label(active, label).clicked() {
                        state.audio_category = cat;
                    }
                }
            });

            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.audio_search)
                    .hint_text(tr("Search audio..."))
                    .desired_width(ui.available_width()),
            );
            ui.add_space(4.0);
            ui.small(
                RichText::new(format!("{}", filtered.len())).color(theme::TEXT_MUTED),
            );
            ui.add_space(4.0);

            if filtered.is_empty() {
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
                    .id_salt(("audio_list", state.audio_category as u8))
                    .auto_shrink([false, false])
                    .show_rows(ui, 26.0, filtered.len(), |ui, range| {
                        for i in range {
                            let (name, container, size, loc) = &filtered[i];
                            let selected = state.selected_entry.as_ref().is_some_and(|s| {
                                state.catalog.as_ref().is_some_and(|cat| {
                                    let arc = &cat.archives[loc.0];
                                    s.archive_path == arc.path
                                        && s.archive_label == arc.label
                                        && s.row.index == loc.1
                                })
                            });
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 24.0),
                                egui::Sense::click(),
                            );
                            let bg = if selected {
                                Color32::from_rgba_unmultiplied(52, 211, 153, 30)
                            } else if resp.hovered() {
                                theme::BG_HOVER
                            } else if i % 2 == 1 {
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
                                ui.painter().rect_filled(bar, 1.5, theme::ACCENT_EMERALD);
                            }
                            let meta = theme::format_bytes(*size);
                            let clip = egui::Rect::from_min_max(
                                rect.left_top() + egui::vec2(10.0, 0.0),
                                egui::pos2((rect.right() - 66.0).max(rect.left() + 20.0), rect.bottom()),
                            );
                            ui.painter().with_clip_rect(clip).text(
                                egui::pos2(clip.left(), rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                name,
                                egui::FontId::proportional(12.0),
                                if selected {
                                    theme::TEXT_PRIMARY
                                } else {
                                    Color32::from_rgb(208, 218, 236)
                                },
                            );
                            ui.painter().text(
                                rect.right_center() - egui::vec2(8.0, 0.0),
                                egui::Align2::RIGHT_CENTER,
                                &meta,
                                egui::FontId::monospace(10.5),
                                theme::TEXT_MUTED,
                            );
                            if resp
                                .on_hover_text(format!("{name}\n{container}"))
                                .clicked()
                            {
                                open_loc = Some(*loc);
                            }
                        }
                    });
            }
        });

    if let Some(loc) = open_loc {
        state.stop_audio_clip();
        state.open_catalog_item(Item::Archive(loc, AssetKind::Audio));
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG_DEEP)
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            let is_audio = state
                .selected_entry
                .as_ref()
                .is_some_and(|s| matches!(s.preview, PreviewContent::Audio { .. }));
            if is_audio {
                show_audio_player(ctx, ui, state);
            } else {
                theme::night_card().show(ui, |ui| {
                    ui.label(
                        RichText::new(tr("Select an audio file to play."))
                            .color(theme::TEXT_MUTED),
                    );
                });
            }
        });
}

fn format_mm_ss(secs: f32) -> String {
    let total = secs.max(0.0).round() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn show_audio_player(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    let mut play_samples: Option<(u16, u32, Vec<f32>, f32)> = None;
    let mut toggle_pause = false;
    let mut stop_now = false;
    let mut export_wav: Option<(u32, viceforge_formats::audio::DecodedAudio)> = None;
    let mut new_selected: Option<usize> = None;

    let elapsed = state.audio_elapsed_secs();
    let is_playing = state.audio_playing;
    let has_sink = state.has_active_audio_sink();
    if is_playing {
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    let mut volume = state.audio_volume;

    if let Some(sel) = state.selected_entry.as_ref() {
        if let PreviewContent::Audio { streams, selected } = &sel.preview {
            ui.horizontal(|ui| {
                theme::badge_pill(
                    ui,
                    &format!("{} Opus", streams.len()),
                    theme::ACCENT_EMERALD,
                );
                ui.label(RichText::new(&sel.row.display_name).strong().size(14.0));
                ui.label(RichText::new(&state.audio_status).color(theme::ACCENT_GOLD));
            });
            ui.add_space(8.0);

            if let Some((hash, audio_opt)) = streams.get(*selected) {
                if let Some(audio) = audio_opt {
                    let dur = audio.duration_secs.max(0.01);
                    let progress = if has_sink || elapsed > 0.0 {
                        (elapsed / dur).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let ch_label = if audio.channels >= 2 { "Stereo" } else { "Mono" };

                    theme::night_card().show(ui, |ui| {
                        // Top metadata bar
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "0x{hash:08X}  ·  {}  ·  {} Hz  ·  {}",
                                    ch_label,
                                    audio.sample_rate,
                                    format_mm_ss(audio.duration_secs)
                                ))
                                .strong()
                                .color(theme::ACCENT_CYAN),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button(tr("Export")).clicked() {
                                    export_wav = Some((*hash, audio.clone()));
                                }
                            });
                        });
                        ui.add_space(8.0);

                        // Interactive Waveform with live played fill + gold playhead
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 112.0),
                            egui::Sense::hover(),
                        );
                        let p = ui.painter();
                        p.rect_filled(rect, 8.0, theme::BG_DEEP);
                        p.rect_stroke(
                            rect,
                            8.0,
                            Stroke::new(1.0, theme::BORDER),
                            egui::StrokeKind::Inside,
                        );
                        let mid_y = rect.center().y;
                        let n = audio.waveform.len().max(1);
                        let bar_w = (rect.width() / n as f32).max(1.5);
                        let playhead_x = rect.left() + rect.width() * progress;
                        for (i, &amp) in audio.waveform.iter().enumerate() {
                            let x = rect.left() + i as f32 * bar_w;
                            let h = (amp * rect.height() * 0.44).max(1.5);
                            let col = if x <= playhead_x && progress > 0.0 {
                                theme::ACCENT_EMERALD
                            } else {
                                Color32::from_rgba_unmultiplied(34, 211, 238, 130)
                            };
                            p.line_segment(
                                [Pos2::new(x, mid_y - h), Pos2::new(x, mid_y + h)],
                                Stroke::new((bar_w * 0.68).max(1.0), col),
                            );
                        }
                        if progress > 0.0 {
                            p.line_segment(
                                [
                                    Pos2::new(playhead_x, rect.top() + 4.0),
                                    Pos2::new(playhead_x, rect.bottom() - 4.0),
                                ],
                                Stroke::new(2.0, theme::ACCENT_GOLD),
                            );
                        }

                        ui.add_space(10.0);

                        // Live Play Bar (Progress bar + MM:SS / MM:SS + Play/Pause/Stop + Volume)
                        ui.horizontal(|ui| {
                            let play_btn_label = if is_playing {
                                tr("Pause")
                            } else {
                                tr("Play")
                            };
                            let play_btn = egui::Button::new(
                                RichText::new(play_btn_label)
                                    .strong()
                                    .color(theme::BG_DEEP),
                            )
                            .fill(if is_playing {
                                theme::ACCENT_GOLD
                            } else {
                                theme::ACCENT_EMERALD
                            })
                            .corner_radius(6.0)
                            .min_size(Vec2::new(72.0, 28.0));
                            if ui.add(play_btn).clicked() {
                                if is_playing || has_sink {
                                    toggle_pause = true;
                                } else {
                                    play_samples = Some((
                                        audio.channels,
                                        audio.sample_rate,
                                        audio.samples.clone(),
                                        audio.duration_secs,
                                    ));
                                }
                            }
                            if ui
                                .add(egui::Button::new(tr("Stop")).min_size(Vec2::new(56.0, 28.0)))
                                .clicked()
                            {
                                stop_now = true;
                            }

                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} / {}",
                                    format_mm_ss(elapsed.min(audio.duration_secs)),
                                    format_mm_ss(audio.duration_secs)
                                ))
                                .monospace()
                                .size(12.0)
                                .color(theme::ACCENT_GOLD),
                            );

                            // Progress bar track
                            let bar_avail = (ui.available_width() - 155.0).max(80.0);
                            let (bar_rect, _) = ui.allocate_exact_size(
                                Vec2::new(bar_avail, 10.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(bar_rect, 5.0, theme::BG_DEEP);
                            let fill_w = (bar_rect.width() * progress).max(0.0);
                            if fill_w > 0.5 {
                                let fill_rect = egui::Rect::from_min_size(
                                    bar_rect.min,
                                    Vec2::new(fill_w, bar_rect.height()),
                                );
                                ui.painter().rect_filled(fill_rect, 5.0, theme::ACCENT_CYAN);
                                ui.painter().circle_filled(
                                    Pos2::new(fill_rect.right(), bar_rect.center().y),
                                    5.5,
                                    theme::ACCENT_GOLD,
                                );
                            }

                            ui.add_space(8.0);
                            ui.add(
                                egui::Slider::new(&mut volume, 0.0..=1.0)
                                    .show_value(false)
                                    .text(tr("Volume")),
                            );
                        });
                    });
                } else {
                    theme::night_card().show(ui, |ui| {
                        ui.label(
                            RichText::new(tr("Click stream to decode")).color(theme::TEXT_MUTED),
                        );
                    });
                }
            }

            ui.add_space(8.0);
            ScrollArea::vertical().show(ui, |ui| {
                for (i, (hash, audio_opt)) in streams.iter().enumerate() {
                    let active = *selected == i;
                    let label = match audio_opt {
                        Some(a) => format!(
                            "#{i:02}  0x{hash:08X}   ·   {}  ·  {}",
                            if a.channels >= 2 { "Stereo" } else { "Mono" },
                            format_mm_ss(a.duration_secs)
                        ),
                        None => format!("#{i:02}  0x{hash:08X}   ·   ({})", tr("Click stream to decode")),
                    };
                    if ui.selectable_label(active, label).clicked() {
                        new_selected = Some(i);
                    }
                }
            });
        }
    }

    if (volume - state.audio_volume).abs() > 0.005 {
        state.set_audio_volume(volume);
    }

    if let Some(idx) = new_selected {
        state.stop_audio_clip();
        state.select_audio_stream(idx);
    }

    if stop_now {
        state.stop_audio_clip();
    } else if toggle_pause {
        if is_playing {
            state.pause_audio_clip();
        } else {
            state.resume_audio_clip();
        }
    } else if let Some((ch, sr, samples, dur)) = play_samples {
        state.play_audio_clip(ch, sr, samples, dur);
    }

    if let Some((hash, audio)) = export_wav {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(&format!("awc_0x{hash:08X}.wav"))
            .save_file()
        {
            let wav = viceforge_formats::audio::encode_wav_pcm16(&audio);
            let _ = std::fs::write(&path, wav);
            state.status_line = format!("WAV · {}", path.display());
        }
    }
}

/// Dedicated Videos tab: Bink 2 (`.bk2`) browser & real-time 1.0x wall-clock video + audio player.
pub fn show_videos(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    let mut open_loc: Option<Location> = None;

    egui::SidePanel::left("video_browser")
        .resizable(true)
        .default_width(280.0)
        .width_range(220.0..=380.0)
        .frame(
            egui::Frame::new()
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("Videos"))
                        .size(13.0)
                        .strong()
                        .color(theme::ACCENT_PINK),
                );
                if state.catalog_scan {
                    ui.spinner();
                }
            });
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.video_search)
                    .hint_text(tr("Search videos..."))
                    .desired_width(ui.available_width()),
            );
            ui.add_space(4.0);

            let q = state.video_search.trim().to_ascii_lowercase();
            let mut videos: Vec<(String, String, u64, Location)> = Vec::new();
            if let Some(cat) = state.catalog.as_ref() {
                if let Some(items) = cat.groups.get(&Group::Media) {
                    for &item in items {
                        let Item::Archive(loc, AssetKind::Video) = item else {
                            continue;
                        };
                        let arc = &cat.archives[loc.0];
                        let entry = &arc.entries[loc.1];
                        let name = state
                            .names
                            .get(entry.name)
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("0x{:016x}.bk2", entry.name));
                        if !q.is_empty()
                            && !name.to_ascii_lowercase().contains(&q)
                            && !arc.label.to_ascii_lowercase().contains(&q)
                        {
                            continue;
                        }
                        videos.push((name, arc.label.clone(), entry.size, loc));
                    }
                }
            }

            ui.small(RichText::new(format!("{}", videos.len())).color(theme::TEXT_MUTED));
            ui.add_space(4.0);

            if videos.is_empty() {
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
                    .id_salt("video_list")
                    .auto_shrink([false, false])
                    .show_rows(ui, 26.0, videos.len(), |ui, range| {
                        for i in range {
                            let (name, container, size, loc) = &videos[i];
                            let selected = state.selected_entry.as_ref().is_some_and(|s| {
                                state.catalog.as_ref().is_some_and(|cat| {
                                    let arc = &cat.archives[loc.0];
                                    s.archive_path == arc.path
                                        && s.archive_label == arc.label
                                        && s.row.index == loc.1
                                })
                            });
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 24.0),
                                egui::Sense::click(),
                            );
                            let bg = if selected {
                                Color32::from_rgba_unmultiplied(244, 63, 142, 30)
                            } else if resp.hovered() {
                                theme::BG_HOVER
                            } else if i % 2 == 1 {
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
                            let meta = theme::format_bytes(*size);
                            let clip = egui::Rect::from_min_max(
                                rect.left_top() + egui::vec2(10.0, 0.0),
                                egui::pos2((rect.right() - 66.0).max(rect.left() + 20.0), rect.bottom()),
                            );
                            ui.painter().with_clip_rect(clip).text(
                                egui::pos2(clip.left(), rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                name,
                                egui::FontId::proportional(12.0),
                                if selected {
                                    theme::TEXT_PRIMARY
                                } else {
                                    Color32::from_rgb(208, 218, 236)
                                },
                            );
                            ui.painter().text(
                                rect.right_center() - egui::vec2(8.0, 0.0),
                                egui::Align2::RIGHT_CENTER,
                                &meta,
                                egui::FontId::monospace(10.5),
                                theme::TEXT_MUTED,
                            );
                            if resp
                                .on_hover_text(format!("{name}\n{container}"))
                                .clicked()
                            {
                                open_loc = Some(*loc);
                            }
                        }
                    });
            }
        });

    if let Some(loc) = open_loc {
        state.open_catalog_item(Item::Archive(loc, AssetKind::Video));
    }

    // Advance Bink2 playback at TRUE 1.0x real-time wall-clock speed (catching up skipped frames without YUV->RGBA overhead!)
    if state.video_playing {
        if let Some(player) = state.video_player.as_mut() {
            let fps = player.info.fps.clamp(5.0, 120.0);
            let origin = *state.video_play_origin.get_or_insert_with(Instant::now);
            let elapsed = origin.elapsed().as_secs_f32();
            let target_frame = state.video_start_frame + (elapsed * fps) as usize;
            let total_frames = player.info.num_frames;

            if total_frames > 0 && target_frame >= total_frames {
                state.video_playing = false;
                state.video_play_origin = None;
                state.pause_video_audio();
            } else if target_frame >= player.current_frame() {
                if let Ok((w, h, rgba)) = player.advance_to_rgba(target_frame) {
                    // Update GPU texture IN-PLACE (zero reallocations)
                    let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    if let Some(tex) = state.video_tex.as_mut() {
                        tex.set(img, TextureOptions::LINEAR);
                    } else {
                        state.video_tex =
                            Some(ctx.load_texture("bink2_frame", img, TextureOptions::LINEAR));
                    }
                    if let Some(sel) = state.selected_entry.as_mut() {
                        if let PreviewContent::Video {
                            width,
                            height,
                            rgba: frame_rgba,
                            ..
                        } = &mut sel.preview
                        {
                            *width = w;
                            *height = h;
                            *frame_rgba = rgba;
                        }
                    }
                } else {
                    state.video_playing = false;
                    state.video_play_origin = None;
                    state.pause_video_audio();
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(8));
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG_DEEP)
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            let is_video = state
                .selected_entry
                .as_ref()
                .is_some_and(|s| matches!(s.preview, PreviewContent::Video { .. }));
            if is_video {
                show_video_player(ctx, ui, state);
            } else {
                theme::night_card().show(ui, |ui| {
                    ui.label(
                        RichText::new(tr("Select a video file to play."))
                            .color(theme::TEXT_MUTED),
                    );
                });
            }
        });
}

fn show_video_player(ctx: &egui::Context, ui: &mut egui::Ui, state: &mut AppState) {
    let mut step_once = false;
    let mut reset_vid = false;
    let mut toggle_play = false;

    let video_frame_info = state.selected_entry.as_ref().and_then(|sel| {
        if let PreviewContent::Video {
            info_text,
            width,
            height,
            rgba,
        } = &sel.preview
        {
            Some((info_text.clone(), *width, *height, rgba.clone()))
        } else {
            None
        }
    });

    let Some((info_text, w, h, rgba)) = video_frame_info else {
        return;
    };

    let has_audio = state.video_audio_pcm.is_some();

    ui.horizontal_wrapped(|ui| {
        theme::badge_pill(ui, "Bink 2 (.bk2)", theme::ACCENT_PINK);
        if has_audio {
            theme::badge_pill(ui, tr("Audio Active"), theme::ACCENT_EMERALD);
        } else {
            theme::badge_pill(ui, tr("No Audio"), theme::TEXT_MUTED);
        }
        ui.label(RichText::new(&info_text).color(theme::TEXT_PRIMARY));
        if let Some(p) = &state.video_player {
            ui.label(
                RichText::new(format!(
                    "{}: {}/{}",
                    tr("Frame"),
                    p.current_frame(),
                    p.info.num_frames
                ))
                .color(theme::ACCENT_CYAN),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr("Restart")).clicked() {
                reset_vid = true;
            }
            if ui.button(tr("Next frame")).clicked() {
                step_once = true;
            }
            let play_label = if state.video_playing {
                tr("Pause")
            } else {
                tr("Play")
            };
            if ui.button(play_label).clicked() {
                toggle_play = true;
            }
        });
    });

    ui.add_space(8.0);

    if state.video_tex.is_none() && w > 0 && h > 0 && rgba.len() == w * h * 4 {
        let color = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
        state.video_tex = Some(ctx.load_texture("bink2_frame", color, TextureOptions::LINEAR));
    }

    if let Some(tex) = &state.video_tex {
        let avail = ui.available_size();
        let aspect = w.max(1) as f32 / h.max(1) as f32;
        let disp_w = avail.x.min(avail.y * aspect).max(160.0);
        let disp_h = (disp_w / aspect).max(90.0);
        ui.centered_and_justified(|ui| {
            ui.image((tex.id(), Vec2::new(disp_w, disp_h)));
        });
    }

    if toggle_play {
        state.video_playing = !state.video_playing;
        if state.video_playing {
            let mut need_reset_audio = false;
            if let Some(p) = &mut state.video_player {
                if p.current_frame() >= p.info.num_frames {
                    let _ = p.reset();
                    need_reset_audio = true;
                }
                state.video_start_frame = p.current_frame();
            } else {
                state.video_start_frame = 0;
            }
            if need_reset_audio {
                state.stop_video_audio();
            }
            state.video_play_origin = Some(Instant::now());
            state.play_or_resume_video_audio();
        } else {
            state.video_play_origin = None;
            state.pause_video_audio();
        }
    }

    if step_once {
        state.video_playing = false;
        state.video_play_origin = None;
        state.pause_video_audio();
        if let Some(p) = state.video_player.as_mut() {
            if let Ok((nw, nh, nrgba)) = p.next_frame_rgba() {
                let color = ColorImage::from_rgba_unmultiplied([nw, nh], &nrgba);
                if let Some(tex) = state.video_tex.as_mut() {
                    tex.set(color, TextureOptions::LINEAR);
                } else {
                    state.video_tex =
                        Some(ctx.load_texture("bink2_frame", color, TextureOptions::LINEAR));
                }
                if let Some(sel) = state.selected_entry.as_mut() {
                    if let PreviewContent::Video {
                        width,
                        height,
                        rgba,
                        ..
                    } = &mut sel.preview
                    {
                        *width = nw;
                        *height = nh;
                        *rgba = nrgba;
                    }
                }
            }
        }
    }

    if reset_vid {
        state.video_playing = false;
        state.video_play_origin = None;
        state.video_start_frame = 0;
        state.stop_video_audio();
        if let Some(p) = state.video_player.as_mut() {
            let _ = p.reset();
            if let Ok((nw, nh, nrgba)) = p.next_frame_rgba() {
                let color = ColorImage::from_rgba_unmultiplied([nw, nh], &nrgba);
                if let Some(tex) = state.video_tex.as_mut() {
                    tex.set(color, TextureOptions::LINEAR);
                } else {
                    state.video_tex =
                        Some(ctx.load_texture("bink2_frame", color, TextureOptions::LINEAR));
                }
                if let Some(sel) = state.selected_entry.as_mut() {
                    if let PreviewContent::Video {
                        width,
                        height,
                        rgba,
                        ..
                    } = &mut sel.preview
                    {
                        *width = nw;
                        *height = nh;
                        *rgba = nrgba;
                    }
                }
            }
        }
    }
}
