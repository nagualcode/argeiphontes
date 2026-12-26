//! Archival Modernist × Classic Argeïphontes Lyre responsive egui interface.
//!
//! Visual tribute to Akira Rabelais's original Mac OS Argeïphontes Lyre 1 & 2 artwork
//! (`PICT 133, 135, 151, 155, 161, 167, 178, 186, 191, 197, 203`):
//! - Three archival palettes: Paper (limestone & celadon), Lamp (warm vellum), Night (slate plate)
//! - Signature Luminous Marigold (`#F7C948`) Floating Function (`ff`) drawable stave canvas
//! - Monumental cropped modernist typography, 1px vertical pinstripe hatching, top numeric
//!   telemetry ribbon, and procedural Da Vinci golden-ratio proportion engravings
//! - Interactive 6-line I Ching King Wen Hexagram Oracle plate
//! - Fully responsive across Wide (DAW), Tall (portrait), and Slim (Split View / compact) layouts

use std::sync::Arc;
use std::sync::atomic::Ordering;

use egui::text::{LayoutJob, TextFormat};
use egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Vec2,
};
use truce::prelude::*;
use truce_egui::EguiEditor;

use crate::dsp::floating_fn::{FF_KNOTS, FfPresetShape};
use crate::dsp::iching::hexagram;
use crate::dsp::{SCOPE_POINTS, UiTelemetry};
use crate::params::ArgeiphontesParamsParamId as P;
use crate::params::*;
use crate::presets::{FACTORY_PRESETS, apply_preset, preset_at};

pub const EDITOR_WIDTH: u32 = 980;
pub const EDITOR_HEIGHT: u32 = 600;
pub const MIN_WIDTH: u32 = 320;
pub const MIN_HEIGHT: u32 = 320;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutMode {
    Wide,
    Tall,
    Slim,
}

impl LayoutMode {
    #[inline]
    pub fn pick(w: f32, h: f32) -> Self {
        if w < 560.0 {
            Self::Slim
        } else if h > w * 1.04 {
            Self::Tall
        } else {
            Self::Wide
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    surface: Color32,
    surface_alt: Color32,
    band: Color32,
    hairline: Color32,
    border: Color32,
    ink: Color32,
    ink_muted: Color32,
    ghost_type: Color32,
    accent: Color32,
    accent_text: Color32,
    marigold: Color32,
    marigold_stave: Color32,
    marigold_ink: Color32,
    alert_red: Color32,
    alert_text: Color32,
    pinstripe: Color32,
}

fn palette_for(theme: i64) -> Palette {
    match theme.clamp(0, 2) {
        1 => Palette {
            bg: Color32::from_rgb(230, 220, 200),
            surface: Color32::from_rgb(239, 231, 215),
            surface_alt: Color32::from_rgb(220, 209, 187),
            band: Color32::from_rgb(212, 200, 177),
            hairline: Color32::from_rgb(186, 172, 146),
            border: Color32::from_rgb(76, 65, 50),
            ink: Color32::from_rgb(38, 32, 24),
            ink_muted: Color32::from_rgb(106, 94, 76),
            ghost_type: Color32::from_rgb(198, 186, 162),
            accent: Color32::from_rgb(92, 82, 64),
            accent_text: Color32::from_rgb(245, 239, 226),
            marigold: Color32::from_rgb(236, 174, 48),
            marigold_stave: Color32::from_rgba_unmultiplied(255, 250, 235, 210),
            marigold_ink: Color32::from_rgb(38, 30, 18),
            alert_red: Color32::from_rgb(184, 59, 46),
            alert_text: Color32::from_rgb(252, 248, 242),
            pinstripe: Color32::from_rgba_unmultiplied(110, 95, 72, 24),
        },
        2 => Palette {
            bg: Color32::from_rgb(22, 24, 23),
            surface: Color32::from_rgb(31, 34, 32),
            surface_alt: Color32::from_rgb(40, 44, 41),
            band: Color32::from_rgb(35, 39, 36),
            hairline: Color32::from_rgb(60, 66, 62),
            border: Color32::from_rgb(120, 126, 118),
            ink: Color32::from_rgb(232, 230, 223),
            ink_muted: Color32::from_rgb(154, 156, 148),
            ghost_type: Color32::from_rgb(47, 52, 48),
            accent: Color32::from_rgb(138, 148, 134),
            accent_text: Color32::from_rgb(20, 22, 21),
            marigold: Color32::from_rgb(232, 184, 62),
            marigold_stave: Color32::from_rgba_unmultiplied(255, 248, 220, 155),
            marigold_ink: Color32::from_rgb(24, 22, 16),
            alert_red: Color32::from_rgb(208, 72, 58),
            alert_text: Color32::from_rgb(252, 248, 242),
            pinstripe: Color32::from_rgba_unmultiplied(210, 215, 205, 16),
        },
        _ => Palette {
            bg: Color32::from_rgb(236, 235, 230),
            surface: Color32::from_rgb(245, 244, 240),
            surface_alt: Color32::from_rgb(224, 225, 219),
            band: Color32::from_rgb(214, 216, 209),
            hairline: Color32::from_rgb(190, 192, 184),
            border: Color32::from_rgb(66, 66, 61),
            ink: Color32::from_rgb(31, 31, 28),
            ink_muted: Color32::from_rgb(100, 99, 92),
            ghost_type: Color32::from_rgb(206, 208, 200),
            accent: Color32::from_rgb(88, 96, 89),
            accent_text: Color32::from_rgb(248, 247, 242),
            marigold: Color32::from_rgb(247, 201, 72),
            marigold_stave: Color32::from_rgba_unmultiplied(255, 255, 255, 225),
            marigold_ink: Color32::from_rgb(31, 31, 28),
            alert_red: Color32::from_rgb(184, 59, 46),
            alert_text: Color32::from_rgb(252, 250, 246),
            pinstripe: Color32::from_rgba_unmultiplied(92, 94, 86, 22),
        },
    }
}

fn draw_fit_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Rect {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_width.max(8.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = painter.layout_job(job);
    let size = galley.size();
    let origin = match align {
        Align2::LEFT_TOP => pos,
        Align2::LEFT_CENTER => Pos2::new(pos.x, pos.y - size.y * 0.5),
        Align2::LEFT_BOTTOM => Pos2::new(pos.x, pos.y - size.y),
        Align2::CENTER_TOP => Pos2::new(pos.x - size.x * 0.5, pos.y),
        Align2::CENTER_CENTER => Pos2::new(pos.x - size.x * 0.5, pos.y - size.y * 0.5),
        Align2::CENTER_BOTTOM => Pos2::new(pos.x - size.x * 0.5, pos.y - size.y),
        Align2::RIGHT_TOP => Pos2::new(pos.x - size.x, pos.y),
        Align2::RIGHT_CENTER => Pos2::new(pos.x - size.x, pos.y - size.y * 0.5),
        Align2::RIGHT_BOTTOM => Pos2::new(pos.x - size.x, pos.y - size.y),
    };
    painter.galley(origin, galley, color);
    Rect::from_min_size(origin, size)
}

fn apply_visuals(ui: &mut egui::Ui, pal: &Palette) {
    let v = ui.visuals_mut();
    v.override_text_color = Some(pal.ink);
    v.panel_fill = pal.bg;
    v.window_fill = pal.surface;
    v.extreme_bg_color = pal.surface_alt;
    v.widgets.noninteractive.bg_fill = pal.surface;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.ink);
    v.widgets.inactive.bg_fill = pal.surface;
    v.widgets.inactive.weak_bg_fill = pal.surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    v.widgets.hovered.bg_fill = pal.surface_alt;
    v.widgets.hovered.weak_bg_fill = pal.surface_alt;
    v.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, pal.ink);
    v.widgets.active.bg_fill = pal.band;
    v.widgets.active.weak_bg_fill = pal.band;
    v.widgets.open.bg_fill = pal.surface;
    v.widgets.open.weak_bg_fill = pal.surface;
    v.popup_shadow = egui::epaint::Shadow::NONE;
}

/// Load a factory preset the way a hand on the knobs would: every control that moves tells
/// the host, so automation, undo and the host's own parameter view stay in step.
fn load_factory_preset(ctx: &PluginContext<ArgeiphontesParams>, index: usize) {
    let stage = ArgeiphontesParams::default();
    let shared = &ctx.params().shared;
    apply_preset(&stage, preset_at(index), Some(&shared.ff));
    // These belong to the room, not to the preset
    let keep: [u32; 3] = [P::Freeze.into(), P::Panic.into(), P::Theme.into()];
    for info in ctx.params().param_infos() {
        let (now, next) = (ctx.params().get_normalized(info.id), stage.get_normalized(info.id));
        if let (Some(now), Some(next)) = (now, next)
            && (now - next).abs() > 1e-9
            && !keep.contains(&info.id)
        {
            ctx.automate(info.id, next);
        }
    }
    shared.preset.store(index, Ordering::Relaxed);
    shared.fresh_start.store(true, Ordering::Release);
}

pub fn create_editor(params: Arc<ArgeiphontesParams>) -> Box<dyn Editor> {
    let telemetry = Arc::clone(&params.shared.0);
    let mut preset_menu_open = false;
    let mut cast_counter: u64 = 1;

    let editor = EguiEditor::new(
        params,
        (EDITOR_WIDTH, EDITOR_HEIGHT),
        move |ui: &mut egui::Ui, ctx: &PluginContext<ArgeiphontesParams>| {
            let selected_preset = telemetry.preset.load(Ordering::Relaxed);
            let theme = ctx.params().theme.value();
            let pal = palette_for(theme);
            apply_visuals(ui, &pal);

            let full = ui.max_rect();
            let painter = ui.painter();
            painter.rect_filled(full, CornerRadius::ZERO, pal.bg);

            let mode = LayoutMode::pick(full.width(), full.height());
            let pad = if mode == LayoutMode::Slim { 6.0 } else { 10.0 };

            // 1. Top Numeric Data Telemetry Strip (AL 2.0.4 PICT 151/186 motif)
            let strip_h = 16.0;
            let strip_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), strip_h));
            draw_numeric_strip(painter, strip_rect, ctx, &telemetry, &pal);

            let content = Rect::from_min_max(
                Pos2::new(full.left() + pad, strip_rect.bottom() + 6.0),
                Pos2::new(full.right() - pad, full.bottom() - pad),
            );

            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);

                // 2. Header Bar
                draw_header(
                    ui,
                    ctx,
                    &telemetry,
                    &pal,
                    mode,
                    selected_preset,
                    &mut preset_menu_open,
                );

                // 3. 16-Engine Selector Ribbon
                draw_processor_ribbon(ui, ctx, &pal, mode);

                // 4. Responsive Main Body
                match mode {
                    LayoutMode::Wide => {
                        let avail = ui.available_size();
                        let compact_h = avail.y < 320.0;
                        let left_w = (avail.x * 0.54).clamp(280.0, 640.0);
                        let right_w = (avail.x - left_w - 8.0).max(240.0);
                        let body_h = avail.y.max(220.0);

                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(left_w, body_h),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    let art_h = if compact_h {
                                        (body_h * 0.44).max(96.0)
                                    } else {
                                        (body_h * 0.54).max(145.0)
                                    };
                                    let ff_h = (body_h - art_h - 6.0).max(96.0);
                                    draw_engraving_stage(ui, ctx, &telemetry, &pal, left_w, art_h);
                                    draw_marigold_ff_stage(ui, &telemetry, &pal, left_w, ff_h);
                                },
                            );

                            ui.allocate_ui_with_layout(
                                Vec2::new(right_w, body_h),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    if compact_h {
                                        egui::ScrollArea::vertical()
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| {
                                                draw_right_panel(
                                                    ui,
                                                    ctx,
                                                    &telemetry,
                                                    &pal,
                                                    right_w - 4.0,
                                                    &mut cast_counter,
                                                    selected_preset,
                                                    true,
                                                );
                                            });
                                    } else {
                                        draw_right_panel(
                                            ui,
                                            ctx,
                                            &telemetry,
                                            &pal,
                                            right_w,
                                            &mut cast_counter,
                                            selected_preset,
                                            false,
                                        );
                                    }
                                },
                            );
                        });
                    }
                    LayoutMode::Tall => {
                        let w = ui.available_width();
                        let avail_h = ui.available_height();
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let art_h = (avail_h * 0.24).clamp(150.0, 240.0);
                                draw_engraving_stage(ui, ctx, &telemetry, &pal, w, art_h);
                                let ff_h = (avail_h * 0.20).clamp(135.0, 200.0);
                                draw_marigold_ff_stage(ui, &telemetry, &pal, w, ff_h);
                                draw_engine_controls_card(ui, ctx, &pal, w, false);
                                draw_universal_strip_card(ui, ctx, &pal, w, false);
                                draw_iching_card(ui, ctx, &telemetry, &pal, w, &mut cast_counter, false);
                                draw_signal_colophon_card(ui, ctx, &pal, w, selected_preset, 72.0);
                            });
                    }
                    LayoutMode::Slim => {
                        let w = ui.available_width();
                        let short = full.height() < 460.0;
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                draw_engraving_stage(
                                    ui,
                                    ctx,
                                    &telemetry,
                                    &pal,
                                    w,
                                    if short { 76.0 } else { 104.0 },
                                );
                                draw_marigold_ff_stage(
                                    ui,
                                    &telemetry,
                                    &pal,
                                    w,
                                    if short { 84.0 } else { 112.0 },
                                );
                                draw_engine_controls_card(ui, ctx, &pal, w, true);
                                draw_universal_strip_card(ui, ctx, &pal, w, true);
                                draw_iching_card(ui, ctx, &telemetry, &pal, w, &mut cast_counter, true);
                            });
                    }
                }
            });

            // 5. Preset Browser Overlay (registered LAST so clicks never pass through!)
            if preset_menu_open {
                draw_preset_overlay(ui, ctx, &pal, full, selected_preset, &mut preset_menu_open);
            }
        },
    )
    .resizable(true)
    .maximizable(true)
    .min_size((MIN_WIDTH, MIN_HEIGHT));

    Box::new(editor)
}

fn draw_numeric_strip(
    painter: &egui::Painter,
    rect: Rect,
    ctx: &PluginContext<ArgeiphontesParams>,
    telemetry: &UiTelemetry,
    pal: &Palette,
) {
    painter.rect_filled(rect, CornerRadius::ZERO, pal.band);
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0_f32, pal.hairline),
    );
    let hex = hexagram(ctx.params().iching_hex.value());
    let proc_idx = ctx.params().processor.value().clamp(0, 15) as usize;
    let ff_p = telemetry.read_ff_phase();
    let out_db = 20.0 * telemetry.read_out_peak().max(1e-5).log10();
    let active_voices = telemetry.active_voices.load(Ordering::Relaxed);
    let drone_on = ctx.params().dyfm_drone.value();
    let vox_tag = if drone_on {
        format!("DRONE+VOX {active_voices}/8")
    } else {
        format!("VOX {active_voices}/8")
    };
    let stream = format!(
        "0.6180339887499 · 13107200 · {} [{}] · {} · FF {:0.2} · HEX #{:02} {} · OUT {:+05.1} dB",
        PROCESSOR_CODES[proc_idx],
        PROCESSOR_ERA_TAGS[proc_idx],
        vox_tag,
        ff_p,
        hex.number,
        hex.pinyin.to_uppercase(),
        out_db.max(-96.0)
    );
    draw_fit_text(
        painter,
        Pos2::new(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        &stream,
        FontId::monospace(9.5),
        pal.ink_muted,
        rect.width() - 16.0,
    );
}

fn draw_header(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    telemetry: &UiTelemetry,
    pal: &Palette,
    mode: LayoutMode,
    selected_preset: usize,
    preset_menu_open: &mut bool,
) {
    let w = ui.available_width();
    let freeze_on = ctx.params().freeze.value();
    // The switch only has two sides; either flip is a panic, and the light is the silence itself
    let panic_side = ctx.params().panic.value();
    let panic_on = telemetry.panicking.load(Ordering::Relaxed);
    let theme_idx = ctx.params().theme.value().clamp(0, 2) as usize;

    if mode == LayoutMode::Wide {
        ui.horizontal(|ui| {
            ui.set_height(30.0);
            let title_w = (w * 0.25).clamp(160.0, 235.0);
            let (t_rect, _) = ui.allocate_exact_size(Vec2::new(title_w, 30.0), Sense::hover());
            let p = ui.painter();
            draw_fit_text(
                p,
                Pos2::new(t_rect.left(), t_rect.top() + 9.0),
                Align2::LEFT_CENTER,
                "ARGEÏPHONTES LYRE",
                FontId::proportional(14.5),
                pal.ink,
                title_w,
            );
            draw_fit_text(
                p,
                Pos2::new(t_rect.left(), t_rect.bottom() - 5.0),
                Align2::LEFT_CENTER,
                "1997–2011 · 16 ENGINES · 8-VOX MIDI",
                FontId::monospace(8.5),
                pal.ink_muted,
                title_w,
            );

            let right_controls_w = 216.0;
            let preset_w = (w - title_w - right_controls_w - 24.0).max(140.0);
            draw_preset_bar(ui, ctx, pal, preset_w, selected_preset, preset_menu_open);

            if arch_button(ui, pal, THEME_NAMES[theme_idx], false, false, 58.0, 26.0) {
                let next = (theme_idx + 1) % 3;
                ctx.begin_edit(P::Theme);
                ctx.set_param(P::Theme, next as f64 / 2.0);
                ctx.end_edit(P::Theme);
            }
            if arch_button(ui, pal, "FREEZE", freeze_on, true, 68.0, 26.0) {
                ctx.begin_edit(P::Freeze);
                ctx.set_param(P::Freeze, if freeze_on { 0.0_f64 } else { 1.0_f64 });
                ctx.end_edit(P::Freeze);
            }
            if arch_button(ui, pal, "PANIC", panic_on, true, 62.0, 26.0) {
                ctx.begin_edit(P::Panic);
                ctx.set_param(P::Panic, if panic_side { 0.0_f64 } else { 1.0_f64 });
                ctx.end_edit(P::Panic);
            }
        });
    } else {
        ui.horizontal(|ui| {
            let btns_w = if mode == LayoutMode::Slim { 154.0 } else { 196.0 };
            let title_w = (w - btns_w - 12.0).max(110.0);
            let (t_rect, _) = ui.allocate_exact_size(Vec2::new(title_w, 26.0), Sense::hover());
            draw_fit_text(
                ui.painter(),
                Pos2::new(t_rect.left(), t_rect.center().y),
                Align2::LEFT_CENTER,
                "ARGEÏPHONTES LYRE",
                FontId::proportional(if mode == LayoutMode::Slim { 12.5 } else { 14.5 }),
                pal.ink,
                title_w,
            );
            let bw = if mode == LayoutMode::Slim { 46.0 } else { 58.0 };
            if arch_button(ui, pal, THEME_NAMES[theme_idx], false, false, bw, 24.0) {
                let next = (theme_idx + 1) % 3;
                ctx.begin_edit(P::Theme);
                ctx.set_param(P::Theme, next as f64 / 2.0);
                ctx.end_edit(P::Theme);
            }
            if arch_button(ui, pal, "FRZ", freeze_on, true, bw, 24.0) {
                ctx.begin_edit(P::Freeze);
                ctx.set_param(P::Freeze, if freeze_on { 0.0_f64 } else { 1.0_f64 });
                ctx.end_edit(P::Freeze);
            }
            if arch_button(ui, pal, "PANIC", panic_on, true, bw + 6.0, 24.0) {
                ctx.begin_edit(P::Panic);
                ctx.set_param(P::Panic, if panic_side { 0.0_f64 } else { 1.0_f64 });
                ctx.end_edit(P::Panic);
            }
        });
        draw_preset_bar(ui, ctx, pal, w, selected_preset, preset_menu_open);
    }
}

fn draw_preset_bar(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    total_w: f32,
    selected_preset: usize,
    preset_menu_open: &mut bool,
) {
    let count = FACTORY_PRESETS.len();
    let cur = Some(selected_preset).filter(|&i| i < count);
    let btn_w = 24.0;
    let mid_w = (total_w - btn_w * 2.0 - 8.0).max(80.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if arch_button(ui, pal, "<", false, false, btn_w, 26.0) {
            load_factory_preset(ctx, cur.map_or(count - 1, |i| (i + count - 1) % count));
        }

        let (rect, resp) = ui.allocate_exact_size(Vec2::new(mid_w, 26.0), Sense::click());
        let p = ui.painter();
        let bg = if resp.hovered() { pal.surface_alt } else { pal.surface };
        p.rect_filled(rect, CornerRadius::same(2), bg);
        p.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0_f32, pal.border), StrokeKind::Inside);
        draw_fit_text(
            p,
            Pos2::new(rect.left() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            &preset_at(selected_preset).name.to_uppercase(),
            FontId::monospace(10.5),
            pal.ink,
            mid_w - 28.0,
        );
        // Crisp 3-vertex vector dropdown triangle (never falls back to missing glyph box)
        let tri_cx = rect.right() - 12.0;
        let tri_cy = rect.center().y;
        p.add(Shape::convex_polygon(
            vec![
                Pos2::new(tri_cx - 4.0, tri_cy - 2.0),
                Pos2::new(tri_cx + 4.0, tri_cy - 2.0),
                Pos2::new(tri_cx, tri_cy + 3.0),
            ],
            pal.ink_muted,
            Stroke::NONE,
        ));
        if resp.clicked() {
            *preset_menu_open = !*preset_menu_open;
        }

        if arch_button(ui, pal, ">", false, false, btn_w, 26.0) {
            load_factory_preset(ctx, cur.map_or(0, |i| (i + 1) % count));
        }
    });
}

fn draw_processor_ribbon(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    mode: LayoutMode,
) {
    let active = ctx.params().processor.value().clamp(0, 15) as usize;
    let w = ui.available_width();

    let draw_row = |ui: &mut egui::Ui, range: std::ops::Range<usize>, row_w: f32| {
        let count = range.len() as f32;
        let gap = if range.len() > 12 { 3.0 } else { 4.0 };
        let cell_w = ((row_w - gap * (count - 1.0)) / count).max(24.0);
        let cell_h = 25.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for idx in range {
                let is_on = idx == active;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());
                let p = ui.painter();
                let bg = if is_on {
                    pal.accent
                } else if resp.hovered() {
                    pal.surface_alt
                } else {
                    pal.surface
                };
                p.rect_filled(rect, CornerRadius::same(2), bg);
                p.rect_stroke(
                    rect,
                    CornerRadius::same(2),
                    Stroke::new(
                        if is_on { 1.4_f32 } else { 1.0_f32 },
                        if is_on { pal.ink } else { pal.hairline },
                    ),
                    StrokeKind::Inside,
                );
                if is_on {
                    p.line_segment(
                        [
                            Pos2::new(rect.left() + 3.0, rect.bottom() - 2.0),
                            Pos2::new(rect.right() - 3.0, rect.bottom() - 2.0),
                        ],
                        Stroke::new(2.2_f32, pal.marigold),
                    );
                }
                draw_fit_text(
                    p,
                    rect.center(),
                    Align2::CENTER_CENTER,
                    PROCESSOR_CODES[idx],
                    FontId::monospace(if cell_w < 46.0 { 9.5 } else { 10.5 }),
                    if is_on { pal.accent_text } else { pal.ink },
                    cell_w - 4.0,
                );
                if resp.clicked() {
                    ctx.begin_edit(P::Processor);
                    ctx.set_param(P::Processor, idx as f64 / (NUM_PROCESSORS - 1) as f64);
                    ctx.end_edit(P::Processor);
                }
            }
        });
    };

    if mode == LayoutMode::Wide && w >= 820.0 {
        draw_row(ui, 0..NUM_PROCESSORS, w);
    } else if w >= 440.0 {
        draw_row(ui, 0..8, w);
        draw_row(ui, 8..NUM_PROCESSORS, w);
    } else {
        draw_row(ui, 0..6, w);
        draw_row(ui, 6..11, w);
        draw_row(ui, 11..NUM_PROCESSORS, w);
    }
}

fn draw_engraving_stage(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    telemetry: &UiTelemetry,
    pal: &Palette,
    width: f32,
    height: f32,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter_at(rect);

    p.rect_filled(rect, CornerRadius::same(2), pal.surface);
    let band_rect = Rect::from_min_max(
        Pos2::new(rect.left() + rect.width() * 0.62, rect.top()),
        rect.right_bottom(),
    );
    p.rect_filled(band_rect, CornerRadius::ZERO, pal.surface_alt);

    let mut x = rect.left() + 4.0;
    while x < rect.right() {
        p.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0_f32, pal.pinstripe),
        );
        x += 4.0;
    }

    let proc_idx = ctx.params().processor.value().clamp(0, 15) as usize;

    let big_pt = (height * 0.78).clamp(48.0, 150.0);
    p.text(
        Pos2::new(rect.right() - 8.0, rect.bottom() + big_pt * 0.12),
        Align2::RIGHT_BOTTOM,
        PROCESSOR_CODES[proc_idx],
        FontId::proportional(big_pt),
        pal.ghost_type,
    );

    let cx = rect.left() + rect.width() * 0.28;
    let cy = rect.center().y - 6.0;
    let r_outer = (height * 0.40).min(width * 0.24).max(20.0);
    let r_phi = r_outer * 0.618_034;
    let r_phi2 = r_phi * 0.618_034;
    let arc_stroke = Stroke::new(0.85_f32, pal.hairline);

    p.circle_stroke(Pos2::new(cx, cy), r_outer, arc_stroke);
    p.circle_stroke(Pos2::new(cx + (r_outer - r_phi), cy), r_phi, arc_stroke);
    p.circle_stroke(
        Pos2::new(cx + (r_outer - r_phi), cy - (r_phi - r_phi2)),
        r_phi2,
        arc_stroke,
    );
    p.line_segment(
        [Pos2::new(rect.left() + 10.0, cy), Pos2::new(rect.right() - 10.0, cy)],
        Stroke::new(0.7_f32, pal.hairline),
    );
    p.line_segment(
        [Pos2::new(cx, rect.top() + 8.0), Pos2::new(cx, rect.bottom() - 24.0)],
        Stroke::new(0.7_f32, pal.hairline),
    );

    let mut spiral_pts = Vec::with_capacity(48);
    for k in 0..48 {
        let t = k as f32 / 47.0;
        let theta = t * core::f32::consts::TAU * 2.0;
        let rad = r_outer * (0.618_034_f32).powf(t * 2.8);
        spiral_pts.push(Pos2::new(cx + rad * theta.cos(), cy + rad * theta.sin()));
    }
    p.add(Shape::line(spiral_pts, Stroke::new(0.9_f32, pal.ink_muted)));

    let scope_top = rect.top() + 10.0;
    let scope_bot = rect.bottom() - 26.0;
    let scope_mid = 0.5 * (scope_top + scope_bot);
    let scope_amp = ((scope_bot - scope_top) * 0.44).max(8.0);
    let mut pts = Vec::with_capacity(SCOPE_POINTS);
    let mut has_signal = false;
    for k in 0..SCOPE_POINTS {
        if telemetry.read_scope(k).abs() > 1e-4 {
            has_signal = true;
            break;
        }
    }
    let ff_phase = telemetry.read_ff_phase();
    for k in 0..SCOPE_POINTS {
        let u = k as f32 / (SCOPE_POINTS - 1) as f32;
        let px = rect.left() + 10.0 + u * (rect.width() - 20.0);
        let sample = if has_signal {
            telemetry.read_scope(k).clamp(-1.0, 1.0)
        } else {
            let ff_v = telemetry.ff.sample(u) - 0.5;
            ff_v * 0.55 * (core::f32::consts::TAU * (u * 3.0 + ff_phase)).sin()
        };
        pts.push(Pos2::new(px, scope_mid - sample * scope_amp));
    }
    p.add(Shape::line(pts, Stroke::new(1.5_f32, pal.ink)));

    let foot = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - 24.0),
        rect.right_bottom(),
    );
    p.rect_filled(foot, CornerRadius::ZERO, pal.surface_alt);
    p.line_segment([foot.left_top(), foot.right_top()], Stroke::new(1.0_f32, pal.hairline));

    let caption = if proc_idx == 10 {
        let op = telemetry
            .active_lq_op
            .load(std::sync::atomic::Ordering::Relaxed)
            .min(20);
        format!("{} · OP {}", PROCESSOR_FULL_NAMES[proc_idx], LQ_OP_NAMES[op + 1])
    } else {
        format!("{} · {}", PROCESSOR_FULL_NAMES[proc_idx], PROCESSOR_ERA_TAGS[proc_idx])
    };
    let meter_w = 78.0_f32.min(rect.width() * 0.28);
    draw_fit_text(
        &p,
        Pos2::new(foot.left() + 8.0, foot.center().y),
        Align2::LEFT_CENTER,
        &caption,
        FontId::monospace(10.5),
        pal.ink,
        (foot.width() - meter_w - 20.0).max(40.0),
    );

    let m_left = foot.right() - meter_w - 8.0;
    let in_pk = telemetry.read_in_peak().clamp(0.0, 1.0);
    let out_pk = telemetry.read_out_peak().clamp(0.0, 1.0);
    let in_bar = Rect::from_min_size(Pos2::new(m_left, foot.top() + 6.0), Vec2::new(meter_w, 4.0));
    let out_bar = Rect::from_min_size(Pos2::new(m_left, foot.top() + 14.0), Vec2::new(meter_w, 4.0));
    p.rect_filled(in_bar, CornerRadius::ZERO, pal.hairline);
    p.rect_filled(
        Rect::from_min_size(in_bar.min, Vec2::new(meter_w * in_pk, 4.0)),
        CornerRadius::ZERO,
        pal.ink_muted,
    );
    p.rect_filled(out_bar, CornerRadius::ZERO, pal.hairline);
    let out_col = if out_pk > 0.96 { pal.alert_red } else { pal.ink };
    p.rect_filled(
        Rect::from_min_size(out_bar.min, Vec2::new(meter_w * out_pk, 4.0)),
        CornerRadius::ZERO,
        out_col,
    );

    p.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.1_f32, pal.border),
        StrokeKind::Inside,
    );
}

fn draw_marigold_ff_stage(
    ui: &mut egui::Ui,
    telemetry: &UiTelemetry,
    pal: &Palette,
    width: f32,
    height: f32,
) {
    let two_rows = width < 380.0;
    let toolbar_h = if two_rows { 48.0 } else { 24.0 };
    let canvas_h = (height - toolbar_h - 4.0).max(58.0);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, canvas_h), Sense::click_and_drag());
    let p = ui.painter_at(rect);

    p.rect_filled(rect, CornerRadius::same(2), pal.marigold);

    for s in 1..=5 {
        let y = rect.top() + rect.height() * (s as f32 / 6.0);
        p.line_segment(
            [Pos2::new(rect.left() + 2.0, y), Pos2::new(rect.right() - 2.0, y)],
            Stroke::new(1.0_f32, pal.marigold_stave),
        );
    }
    for &frac in &[0.25_f32, 0.382, 0.5, 0.618, 0.75] {
        let x = rect.left() + rect.width() * frac;
        p.line_segment(
            [Pos2::new(x, rect.top() + 3.0), Pos2::new(x, rect.bottom() - 3.0)],
            Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 110)),
        );
    }

    draw_fit_text(
        &p,
        Pos2::new(rect.left() + 8.0, rect.top() + 4.0),
        Align2::LEFT_TOP,
        "ff · FLOATING FUNCTION (DRAG TO DRAW)",
        FontId::monospace(9.5),
        Color32::from_rgba_unmultiplied(
            pal.marigold_ink.r(),
            pal.marigold_ink.g(),
            pal.marigold_ink.b(),
            175,
        ),
        rect.width() - 16.0,
    );

    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let nx = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let ny = 1.0 - ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        let center = (nx * (FF_KNOTS - 1) as f32).round() as usize;
        for offset in -1isize..=1 {
            let idx = (center as isize + offset).clamp(0, (FF_KNOTS - 1) as isize) as usize;
            let weight = if offset == 0 { 1.0 } else { 0.45 };
            let cur = telemetry.ff.get_knot(idx);
            telemetry.ff.set_knot(idx, cur + (ny - cur) * weight);
        }
    }

    let mut pts = Vec::with_capacity(FF_KNOTS);
    for i in 0..FF_KNOTS {
        let u = i as f32 / (FF_KNOTS - 1) as f32;
        let v = telemetry.ff.get_knot(i);
        pts.push(Pos2::new(
            rect.left() + 4.0 + u * (rect.width() - 8.0),
            rect.bottom() - 4.0 - v * (rect.height() - 8.0),
        ));
    }
    p.add(Shape::line(pts, Stroke::new(2.1_f32, pal.marigold_ink)));

    let ph = telemetry.read_ff_phase().clamp(0.0, 1.0);
    let ph_x = rect.left() + 4.0 + ph * (rect.width() - 8.0);
    let ph_y = rect.bottom() - 4.0 - telemetry.ff.sample(ph) * (rect.height() - 8.0);
    p.line_segment(
        [Pos2::new(ph_x, rect.top() + 2.0), Pos2::new(ph_x, rect.bottom() - 2.0)],
        Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(31, 31, 28, 120)),
    );
    p.circle_filled(Pos2::new(ph_x, ph_y), 3.2, pal.marigold_ink);

    p.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.1_f32, pal.border),
        StrokeKind::Inside,
    );

    let tools: &[(&str, u8)] = &[
        ("SINE", 0),
        ("PHI", 1),
        ("RAMP", 2),
        ("SAW", 3),
        ("PEAK", 4),
        ("CHAOS", 5),
        ("SM", 6),
        ("INV", 7),
        ("REV", 8),
    ];
    let run_tool = |code: u8| match code {
        0 => telemetry.ff.load_preset(FfPresetShape::SineArch),
        1 => telemetry.ff.load_preset(FfPresetShape::GoldenSpiral),
        2 => telemetry.ff.load_preset(FfPresetShape::RampDown),
        3 => telemetry.ff.load_preset(FfPresetShape::Sawtooth),
        4 => telemetry.ff.load_preset(FfPresetShape::DualPeak),
        5 => telemetry.ff.load_preset(FfPresetShape::ChaosWalk),
        6 => telemetry.ff.smooth(),
        7 => telemetry.ff.invert(),
        _ => telemetry.ff.reverse(),
    };
    if two_rows {
        for row in [&tools[..5], &tools[5..]] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let bw = ((width - 3.0 * (row.len() as f32 - 1.0)) / row.len() as f32).max(28.0);
                for &(lbl, code) in row {
                    if arch_button(ui, pal, lbl, false, false, bw, 20.0) {
                        run_tool(code);
                    }
                }
            });
        }
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let bw = ((width - 3.0 * (tools.len() as f32 - 1.0)) / tools.len() as f32).max(26.0);
            for &(lbl, code) in tools {
                if arch_button(ui, pal, lbl, false, false, bw, 20.0) {
                    run_tool(code);
                }
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_right_panel(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    telemetry: &UiTelemetry,
    pal: &Palette,
    width: f32,
    cast_counter: &mut u64,
    selected_preset: usize,
    compact: bool,
) {
    draw_engine_controls_card(ui, ctx, pal, width, compact);
    draw_universal_strip_card(ui, ctx, pal, width, compact);
    draw_iching_card(ui, ctx, telemetry, pal, width, cast_counter, compact);
    if !compact {
        let rem_h = ui.available_height();
        if rem_h >= 50.0 {
            draw_signal_colophon_card(ui, ctx, pal, width, selected_preset, rem_h);
        }
    }
}

/// Archival Signal Path & White-Box Colophon Plate balancing the lower-right column cleanly.
fn draw_signal_colophon_card(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    width: f32,
    selected_preset: usize,
    height: f32,
) {
    let proc_idx = ctx.params().processor.value().clamp(0, 15) as usize;
    let tgt_idx = ctx.params().target_source.value().clamp(0, 5) as usize;
    let synth_feed = ctx.params().synth_feed.value();
    let dyfm_drone = ctx.params().dyfm_drone.value();
    let dyfm_mode = ctx.params().dyfm_mode.value();
    let preset = preset_at(selected_preset);

    let dump_sig = match proc_idx {
        0 => "8-VOX POLY · 400-PT Q15 · 13,107,200 · AL 5 EXP FM + JUST INTON",
        1 => "GOLDEN RATIO CASCADE · PHI = 0.6180339887499 · 5 FLAVORS",
        2 => "AL 1/2 POLANSKY (0.8888089) + AL 3/5 GENETIC LOCK/KEY CROSSOVER",
        3 => "AL2 FIBONACCI OVERDUB (2% FADE) · AL1 BAR-NAPKIN >>1",
        4 => "AL 1.004 EXCLUSIVE · SPIN (0..1000] WAVEFOLDER INTERLEAVE",
        5 => "50/50 RANDOM-GRID SLICER · CHUNK RING OVERLAP (>>12 / >>4)",
        6 => "PROBABILISTIC CHUNK PEAK NORMALIZER · 10% EDGE RAMPS",
        7 => "ZERO-PAD FFT CONVOLUTION · 9 WINDOWS · FNORM 0.005 FLOOR",
        8 => "101-STEP AMPLITUDE SPLICER · WITHIN / ABOVE / BELOW / OUT",
        9 => "AMPLITUDE METER dB GATE · GAIN_TDC |X|^(1/R) - 1.0 FOLD",
        10 => "21-OPERATOR GRANULAR SEA-DANCE · ADAPTIVE FADES · MIDI OP",
        11 => "AL 3/5 CHAMBERLIN SVF · 1X–5X OVERSAMPLED · FF CENTER & Q",
        12 => "AL 5 JUST-INTONATION 6-PARTIAL CLOUD · 4-WAY INTERP · MULE DELAY",
        13 => "AL 5 L'OEIL SANS YEUX · 7-TAP PRIME SVF-IN-LOOP DIFF MATRIX",
        14 => "AL 5 CAELIQUE · 8-VOX ORBITING SVF CHORUS · CHANNEL DISJUNCTION",
        _ => "AL 5 DISTORQUERE · 6 WAVE-CYCLE MODES · FOLDBACK · 16-SWEET · SVF",
    };

    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height.max(54.0)), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(2), pal.surface);
    p.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0_f32, pal.border), StrokeKind::Inside);

    let flow_h = 22.0;
    let flow_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), flow_h));
    p.rect_filled(flow_rect, CornerRadius::ZERO, pal.surface_alt);
    p.line_segment([flow_rect.left_bottom(), flow_rect.right_bottom()], Stroke::new(0.8_f32, pal.hairline));

    let path_str = if proc_idx == 0 && dyfm_mode == 2 {
        format!(
            "SIGNAL: MIDI/DRONE  ->  DyFM 8-VOX [{}]  ->  MIX  ->  OUT",
            PROCESSOR_ERA_TAGS[proc_idx]
        )
    } else if proc_idx > 0 && (synth_feed || dyfm_drone) {
        format!(
            "SIGNAL: IN + DyFM(8-VOX)  ->  {} [{}]  ->  MIX  ->  OUT",
            PROCESSOR_CODES[proc_idx],
            PROCESSOR_ERA_TAGS[proc_idx]
        )
    } else {
        format!(
            "SIGNAL: IN  ->  {}  ->  {} [{}]  ->  MIX  ->  OUT",
            TARGET_SOURCE_NAMES[tgt_idx].to_uppercase(),
            PROCESSOR_CODES[proc_idx],
            PROCESSOR_ERA_TAGS[proc_idx]
        )
    };
    draw_fit_text(
        &p,
        Pos2::new(flow_rect.left() + 8.0, flow_rect.center().y),
        Align2::LEFT_CENTER,
        &path_str,
        FontId::monospace(9.5),
        pal.ink,
        flow_rect.width() - 16.0,
    );

    let y1 = flow_rect.bottom() + 14.0;
    draw_fit_text(
        &p,
        Pos2::new(rect.left() + 8.0, y1),
        Align2::LEFT_CENTER,
        dump_sig,
        FontId::monospace(9.5),
        pal.ink_muted,
        rect.width() - 16.0,
    );

    if rect.height() >= 66.0 {
        let y2 = y1 + 17.0;
        draw_fit_text(
            &p,
            Pos2::new(rect.left() + 8.0, y2),
            Align2::LEFT_CENTER,
            &format!("\"{}\" — {}", preset.name, preset.comment),
            FontId::proportional(10.5),
            pal.ink,
            rect.width() - 16.0,
        );
    }

    if rect.height() >= 96.0 {
        draw_fit_text(
            &p,
            Pos2::new(rect.left() + 8.0, rect.bottom() - 10.0),
            Align2::LEFT_CENTER,
            "AFTER AKIRA RABELAIS · WHITE-BOX AL 1–5 ARCHAEOLOGY · ZERO-ALLOC RT",
            FontId::monospace(9.0),
            pal.ink_muted,
            rect.width() - 16.0,
        );
    }
}

struct Row3 {
    cols: usize,
    cell_w: f32,
    inner_w: f32,
}

impl Row3 {
    fn show(&self, ui: &mut egui::Ui, mut f: impl FnMut(&mut egui::Ui, f32, usize)) {
        if self.cols >= 3 {
            grid_row(ui, 3, self.cell_w, f);
        } else {
            let cw2 = ((self.inner_w - 6.0) * 0.5).max(80.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                f(ui, cw2, 0);
                f(ui, cw2, 1);
            });
            f(ui, self.inner_w, 2);
        }
    }
}

fn draw_engine_controls_card(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    width: f32,
    compact: bool,
) {
    let proc_idx = ctx.params().processor.value().clamp(0, 15) as usize;
    card_frame(ui, pal, width, &format!("{} PARAMETERS", PROCESSOR_CODES[proc_idx]), |ui, inner_w| {
        let cols = if compact && inner_w < 340.0 { 2 } else { 3 };
        let cell_w = ((inner_w - 6.0 * (cols as f32 - 1.0)) / cols as f32).max(82.0);
        let r3 = Row3 { cols, cell_w, inner_w };
        match proc_idx {
            0 => {
                if inner_w >= 380.0 {
                    let cw4 = ((inner_w - 18.0) / 4.0).max(74.0);
                    grid_row(ui, 4, cw4, |ui, cw, slot| match slot {
                        0 => engraved_stepper(ui, ctx, pal, P::DyfmMode, "MODE", &DYFM_MODE_NAMES, cw),
                        1 => engraved_stepper(ui, ctx, pal, P::DyfmWave, "TABLE 400", &DYFM_WAVE_NAMES, cw),
                        2 => engraved_stepper(ui, ctx, pal, P::DyfmTuning, "TUNING", &DYFM_TUNING_NAMES, cw),
                        3 => engraved_toggle(ui, ctx, pal, P::DyfmExp, "AL5 EXP FM", cw),
                        _ => {}
                    });
                    let cw5 = ((inner_w - 24.0) / 5.0).max(66.0);
                    grid_row(ui, 5, cw5, |ui, cw, slot| match slot {
                        0 => engraved_knob(ui, ctx, pal, P::DyfmCarrierOct, "CARRIER OCT", cw),
                        1 => engraved_knob(ui, ctx, pal, P::DyfmModRatio, "MOD RATIO", cw),
                        2 => engraved_knob(ui, ctx, pal, P::DyfmIndex, "FM INDEX", cw),
                        3 => engraved_knob(ui, ctx, pal, P::DyfmAttackMs, "ATTACK", cw),
                        4 => engraved_knob(ui, ctx, pal, P::DyfmReleaseMs, "RELEASE", cw),
                        _ => {}
                    });
                } else {
                    let cw2 = ((inner_w - 6.0) * 0.5).max(80.0);
                    grid_row(ui, 2, cw2, |ui, cw, slot| match slot {
                        0 => engraved_stepper(ui, ctx, pal, P::DyfmMode, "MODE", &DYFM_MODE_NAMES, cw),
                        1 => engraved_stepper(ui, ctx, pal, P::DyfmWave, "TABLE 400", &DYFM_WAVE_NAMES, cw),
                        _ => {}
                    });
                    grid_row(ui, 2, cw2, |ui, cw, slot| match slot {
                        0 => engraved_stepper(ui, ctx, pal, P::DyfmTuning, "TUNING", &DYFM_TUNING_NAMES, cw),
                        1 => engraved_toggle(ui, ctx, pal, P::DyfmExp, "AL5 EXP FM", cw),
                        _ => {}
                    });
                    r3.show(ui, |ui, cw, slot| match slot {
                        0 => engraved_knob(ui, ctx, pal, P::DyfmCarrierOct, "CARRIER OCT", cw),
                        1 => engraved_knob(ui, ctx, pal, P::DyfmModRatio, "MOD RATIO", cw),
                        2 => engraved_knob(ui, ctx, pal, P::DyfmIndex, "FM INDEX", cw),
                        _ => {}
                    });
                    grid_row(ui, 2, cw2, |ui, cw, slot| match slot {
                        0 => engraved_knob(ui, ctx, pal, P::DyfmAttackMs, "ATTACK", cw),
                        1 => engraved_knob(ui, ctx, pal, P::DyfmReleaseMs, "RELEASE", cw),
                        _ => {}
                    });
                }
            }
            1 => {
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::TdeFlavor, "FLEWOUERE", &TDE_FLAVOR_NAMES, cw),
                    1 => engraved_knob(ui, ctx, pal, P::TdeChunkMs, "FIB CHUNK", cw),
                    2 => engraved_knob(ui, ctx, pal, P::TdeMinMs, "MIN SCALE", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::TdeDepth, "EROSION DEPTH", cw),
                    1 => engraved_knob(ui, ctx, pal, P::TdeFloorDb, "NOISE FLOOR", cw),
                    _ => {}
                });
            }
            2 => {
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::TdmEra, "ERA", &TDM_ERA_NAMES, cw),
                    1 => engraved_stepper(ui, ctx, pal, P::TdmType, "MUTATION", &TDM_TYPE_NAMES, cw),
                    2 => engraved_knob(ui, ctx, pal, P::TdmOmega, "OMEGA / AMB", cw),
                    _ => {}
                });
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::TdmDeltaEmph, "DELTA / LOCI", cw),
                    1 => engraved_knob(ui, ctx, pal, P::TdmLeak, "LEAK POLE", cw),
                    2 => engraved_knob(ui, ctx, pal, P::TdmFfMod, "FF -> OMEGA", cw),
                    _ => {}
                });
            }
            3 => {
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::MdEra, "ERA", &MD_ERA_NAMES, cw),
                    1 => engraved_knob(ui, ctx, pal, P::MdGenerations, "FIB GENS", cw),
                    2 => engraved_knob(ui, ctx, pal, P::MdSpanMs, "MEMORY SPAN", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::MdDbStep, "GEN ATTEN", cw),
                    1 => engraved_knob(ui, ctx, pal, P::MdChaos, "SCATTER", cw),
                    _ => {}
                });
            }
            4 => {
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::VkMode, "VK PROC", &VK_MODE_NAMES, cw),
                    1 => engraved_knob(ui, ctx, pal, P::VkSpinOffset, "SPIN OFFSET", cw),
                    2 => engraved_knob(ui, ctx, pal, P::VkSpinRatio, "SPIN RATIO", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::VkProbA, "FEEDBACK A", cw),
                    1 => engraved_knob(ui, ctx, pal, P::VkProbB, "FEEDBACK B", cw),
                    _ => {}
                });
            }
            5 => {
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::ErChunkMs, "CHUNK LEN", cw),
                    1 => engraved_knob(ui, ctx, pal, P::ErOverlapPct, "OVERLAP", cw),
                    2 => engraved_knob(ui, ctx, pal, P::ErFadePct, "EDGE FADE", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_toggle(ui, ctx, pal, P::ErRingOverlap, "RING OVERLAP", cw),
                    1 => engraved_toggle(ui, ctx, pal, P::ErRandomRead, "50/50 RANDOM", cw),
                    _ => {}
                });
            }
            6 => {
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::DrChunkMs, "CHUNK LEN", cw),
                    1 => engraved_knob(ui, ctx, pal, P::DrProb, "TRIGGER PROB", cw),
                    2 => engraved_knob(ui, ctx, pal, P::DrTargetPct, "TARGET PEAK", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_toggle(ui, ctx, pal, P::DrSmooth, "SMOOTH 10%", cw),
                    1 => engraved_knob(ui, ctx, pal, P::DrFloorDb, "GATE FLOOR", cw),
                    _ => {}
                });
            }
            7 => {
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::CccFftSize, "FFT CHUNK", &CCC_FFT_NAMES, cw),
                    1 => engraved_knob(ui, ctx, pal, P::CccDiff, "DIFFERENTIAL", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::CccNormFloor, "FNORM FLOOR", cw),
                    1 => engraved_knob(ui, ctx, pal, P::CccIrTilt, "IR TILT", cw),
                    _ => {}
                });
            }
            8 => {
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::RpyMode, "CONDITION", &RPY_MODE_NAMES, cw),
                    1 => engraved_knob(ui, ctx, pal, P::RpyThresh, "THRESHOLD", cw),
                    2 => engraved_knob(ui, ctx, pal, P::RpyTol, "TOLERANCE", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::RpyMinRunMs, "MIN RUN", cw),
                    1 => engraved_toggle(ui, ctx, pal, P::RpySmoothSplice, "SOFT SPLICE", cw),
                    _ => {}
                });
            }
            9 => {
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::TdcChunkMs, "METER CHUNK", cw),
                    1 => engraved_knob(ui, ctx, pal, P::TdcThreshDb, "THRESHOLD", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::TdcRatio, "RATIO", cw),
                    1 => engraved_toggle(ui, ctx, pal, P::TdcClassicInvert, "AL2 INVERT", cw),
                    _ => {}
                });
            }
            10 => {
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::LqOpMode, "OPERATOR", &LQ_OP_NAMES, cw),
                    1 => engraved_knob(ui, ctx, pal, P::LqGrainMs, "GRAIN LEN", cw),
                    2 => engraved_knob(ui, ctx, pal, P::LqDensity, "DANCE PROB", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::LqPremix, "PRE-MIX", cw),
                    1 => engraved_knob(ui, ctx, pal, P::LqStutterProb, "GLITCH STUT", cw),
                    _ => {}
                });
            }
            11 => {
                // DSV — Symple Dynamic State Veryabyll (AL 3 & 5)
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::DsvMode, "SVF TYPE", &SVF_MODE_NAMES, cw),
                    1 => engraved_stepper(ui, ctx, pal, P::DsvRate, "OVERSAMP", &DSV_RATE_NAMES, cw),
                    2 => engraved_knob(ui, ctx, pal, P::DsvCenterHz, "CENTER HZ", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::DsvQPct, "Q DAMPING", cw),
                    1 => engraved_knob(ui, ctx, pal, P::DsvFfMod, "FF SWEEP", cw),
                    _ => {}
                });
            }
            12 => {
                // ADD — Addycyon (AL 5)
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::AddWave, "WAVE", &ADD_WAVE_NAMES, cw),
                    1 => engraved_stepper(ui, ctx, pal, P::AddInterp, "INTERP", &ADD_INTERP_NAMES, cw),
                    2 => engraved_stepper(ui, ctx, pal, P::AddDeriv, "DERIV JI", &ADD_DERIV_NAMES, cw),
                    _ => {}
                });
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::AddFreqHz, "BASE FREQ", cw),
                    1 => engraved_knob(ui, ctx, pal, P::AddStride, "HOLD STRIDE", cw),
                    2 => engraved_knob(ui, ctx, pal, P::AddAsideFb, "MULE FDBK", cw),
                    _ => {}
                });
            }
            13 => {
                // ODR — Odranoel / L'oeil sans yeux (AL 5)
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::OdrTopo, "MATRIX", &ODR_TOPO_NAMES, cw),
                    1 => engraved_stepper(ui, ctx, pal, P::OdrFtype, "LOOP SVF", &SVF_MODE_NAMES, cw),
                    2 => engraved_knob(ui, ctx, pal, P::OdrLengthMs, "PRIME LEN", cw),
                    _ => {}
                });
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::OdrReduction, "REDUCTION", cw),
                    1 => engraved_knob(ui, ctx, pal, P::OdrFcHz, "SVF CUTOFF", cw),
                    2 => engraved_knob(ui, ctx, pal, P::OdrSeparation, "SEPARATION", cw),
                    _ => {}
                });
            }
            14 => {
                // CAE — Caelique Meatus (AL 5)
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::CaeBand, "ORBIT BAND", &CAE_BAND_NAMES, cw),
                    1 => engraved_toggle(ui, ctx, pal, P::CaeStereoDisjoin, "DISJUNCTION", cw),
                    2 => engraved_knob(ui, ctx, pal, P::CaeDensity, "VOICES", cw),
                    _ => {}
                });
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::CaeWhirlHz, "WHIRL HZ", cw),
                    1 => engraved_knob(ui, ctx, pal, P::CaeKhzMax, "MAX KHZ", cw),
                    2 => engraved_knob(ui, ctx, pal, P::CaeFundGain, "FUNDAMENTAL", cw),
                    _ => {}
                });
            }
            _ => {
                // DST — Distorquere (AL 5)
                r3.show(ui, |ui, cw, slot| match slot {
                    0 => engraved_stepper(ui, ctx, pal, P::DstMode, "DISTORQUERE", &DST_MODE_NAMES, cw),
                    1 => engraved_toggle(ui, ctx, pal, P::DstOpaque, "OPAQUE PEAK", cw),
                    2 => engraved_knob(ui, ctx, pal, P::DstPlateau, "PLATEAU / Q", cw),
                    _ => {}
                });
                grid_row(ui, 2, (inner_w - 6.0) * 0.5, |ui, cw, slot| match slot {
                    0 => engraved_knob(ui, ctx, pal, P::DstCrest, "CREST FOLD", cw),
                    1 => engraved_knob(ui, ctx, pal, P::DstTrough, "TROUGH FOLD", cw),
                    _ => {}
                });
            }
        }
    });
}

fn draw_universal_strip_card(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    width: f32,
    compact: bool,
) {
    card_frame(ui, pal, width, "ROUTING · WINDOWS · OUTPUT", |ui, inner_w| {
        let cols_top = if compact && inner_w < 330.0 { 2 } else { 3 };
        let cw3 = ((inner_w - 6.0 * (cols_top as f32 - 1.0)) / cols_top as f32).max(76.0);
        grid_row(ui, cols_top, cw3, |ui, cw, slot| match slot {
            0 => engraved_stepper(ui, ctx, pal, P::TargetSource, "TARGET", &TARGET_SOURCE_NAMES, cw),
            1 => engraved_stepper(ui, ctx, pal, P::Window, "WINDOW (9)", &WINDOW_NAMES, cw),
            2 => engraved_stepper(ui, ctx, pal, P::FfMode, "FF MODE", &FF_MODE_NAMES, cw),
            _ => {}
        });
        if cols_top == 2 {
            engraved_stepper(ui, ctx, pal, P::FfMode, "FF MODE", &FF_MODE_NAMES, inner_w);
        }

        let cols_bot = if compact && inner_w < 330.0 { 2 } else { 4 };
        let cw4 = ((inner_w - 6.0 * (cols_bot as f32 - 1.0)) / cols_bot as f32).max(62.0);
        if cols_bot == 4 {
            grid_row(ui, 4, cw4, |ui, cw, slot| match slot {
                0 => engraved_knob(ui, ctx, pal, P::TargetDelayMs, "TGT DELAY", cw),
                1 => engraved_knob(ui, ctx, pal, P::FfRateHz, "FF RATE", cw),
                2 => engraved_knob(ui, ctx, pal, P::Mix, "MIX", cw),
                3 => engraved_knob(ui, ctx, pal, P::OutputGain, "OUTPUT", cw),
                _ => {}
            });
        } else {
            grid_row(ui, 2, cw4, |ui, cw, slot| match slot {
                0 => engraved_knob(ui, ctx, pal, P::TargetDelayMs, "TGT DELAY", cw),
                1 => engraved_knob(ui, ctx, pal, P::FfRateHz, "FF RATE", cw),
                _ => {}
            });
            grid_row(ui, 2, cw4, |ui, cw, slot| match slot {
                0 => engraved_knob(ui, ctx, pal, P::Mix, "MIX", cw),
                1 => engraved_knob(ui, ctx, pal, P::OutputGain, "OUTPUT", cw),
                _ => {}
            });
        }

        ui.add_space(3.0);
        let synth_feed = ctx.params().synth_feed.value();
        let dyfm_drone = ctx.params().dyfm_drone.value();
        let half_w = ((inner_w - 6.0) * 0.5).max(80.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let feed_label = if synth_feed { "SYNTH -> FX : ON" } else { "SYNTH -> FX : OFF" };
            if arch_button(ui, pal, feed_label, synth_feed, false, half_w, 24.0) {
                ctx.begin_edit(P::SynthFeed);
                ctx.set_param(P::SynthFeed, if synth_feed { 0.0_f64 } else { 1.0_f64 });
                ctx.end_edit(P::SynthFeed);
            }
            let drone_label = if dyfm_drone { "DyFM DRONE : LIVE" } else { "DyFM DRONE : OFF" };
            if arch_button(ui, pal, drone_label, dyfm_drone, true, half_w, 24.0) {
                ctx.begin_edit(P::DyfmDrone);
                ctx.set_param(P::DyfmDrone, if dyfm_drone { 0.0_f64 } else { 1.0_f64 });
                ctx.end_edit(P::DyfmDrone);
            }
        });
    });
}

fn draw_iching_card(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    telemetry: &UiTelemetry,
    pal: &Palette,
    width: f32,
    cast_counter: &mut u64,
    compact: bool,
) {
    let hex_num = ctx.params().iching_hex.value().clamp(1, 64);
    let h = hexagram(hex_num);

    card_frame(ui, pal, width, "I CHING ORACLE · STOCHASTIC SEED", |ui, inner_w| {
        ui.horizontal(|ui| {
            let glyph_w = 34.0;
            let glyph_h = 34.0;
            let (g_rect, g_resp) = ui.allocate_exact_size(Vec2::new(glyph_w, glyph_h), Sense::click());
            let p = ui.painter();
            p.rect_filled(g_rect, CornerRadius::same(2), pal.surface_alt);
            p.rect_stroke(g_rect, CornerRadius::same(2), Stroke::new(1.0_f32, pal.hairline), StrokeKind::Inside);

            for line_idx in 0..6 {
                let bit = (h.lines >> (5 - line_idx)) & 1;
                let y = g_rect.top() + 5.0 + line_idx as f32 * 4.8;
                let x0 = g_rect.left() + 5.0;
                let x1 = g_rect.right() - 5.0;
                if bit == 1 {
                    p.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(2.2_f32, pal.ink));
                } else {
                    let mid = 0.5 * (x0 + x1);
                    p.line_segment([Pos2::new(x0, y), Pos2::new(mid - 2.4, y)], Stroke::new(2.2_f32, pal.ink));
                    p.line_segment([Pos2::new(mid + 2.4, y), Pos2::new(x1, y)], Stroke::new(2.2_f32, pal.ink));
                }
            }

            let btn_area = if compact { 66.0 } else { 112.0 };
            let txt_w = (inner_w - glyph_w - btn_area - 14.0).max(60.0);
            let (t_rect, _) = ui.allocate_exact_size(Vec2::new(txt_w, glyph_h), Sense::hover());
            draw_fit_text(
                ui.painter(),
                Pos2::new(t_rect.left() + 2.0, t_rect.top() + 9.0),
                Align2::LEFT_CENTER,
                &format!("#{:02} · {}", h.number, h.pinyin.to_uppercase()),
                FontId::monospace(11.0),
                pal.ink,
                txt_w - 4.0,
            );
            draw_fit_text(
                ui.painter(),
                Pos2::new(t_rect.left() + 2.0, t_rect.bottom() - 8.0),
                Align2::LEFT_CENTER,
                h.name,
                FontId::proportional(10.5),
                pal.ink_muted,
                txt_w - 4.0,
            );

            let mut do_cast = g_resp.clicked();
            if !compact && arch_button(ui, pal, "<", false, false, 22.0, 26.0) {
                let prev = if hex_num <= 1 { 64 } else { hex_num - 1 };
                ctx.begin_edit(P::IchingHex);
                ctx.set_param(P::IchingHex, (prev - 1) as f64 / 63.0);
                ctx.end_edit(P::IchingHex);
            }
            if !compact && arch_button(ui, pal, ">", false, false, 22.0, 26.0) {
                let next = if hex_num >= 64 { 1 } else { hex_num + 1 };
                ctx.begin_edit(P::IchingHex);
                ctx.set_param(P::IchingHex, (next - 1) as f64 / 63.0);
                ctx.end_edit(P::IchingHex);
            }
            if arch_button(ui, pal, "CAST", false, false, if compact { 58.0 } else { 56.0 }, 26.0) {
                do_cast = true;
            }

            if do_cast {
                *cast_counter = cast_counter
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(0x1442_6950_4088_8963 ^ (hex_num as u64));
                let next_hex = ((*cast_counter >> 32) % 64) as i64 + 1;
                ctx.begin_edit(P::IchingHex);
                ctx.set_param(P::IchingHex, (next_hex - 1) as f64 / 63.0);
                ctx.end_edit(P::IchingHex);
                let shape = match next_hex % 6 {
                    0 => FfPresetShape::GoldenSpiral,
                    1 => FfPresetShape::SineArch,
                    2 => FfPresetShape::DualPeak,
                    3 => FfPresetShape::RampDown,
                    4 => FfPresetShape::Sawtooth,
                    _ => FfPresetShape::ChaosWalk,
                };
                telemetry.ff.load_preset(shape);
            }
        });
    });
}

fn draw_preset_overlay(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    full: Rect,
    selected_preset: usize,
    open: &mut bool,
) {
    let scrim_resp = ui.interact(full, ui.id().with("preset_scrim"), Sense::click_and_drag());
    ui.painter().rect_filled(
        full,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(15, 16, 15, 155),
    );
    if scrim_resp.clicked() {
        *open = false;
    }

    let card_w = (full.width() - 32.0).clamp(260.0, 560.0);
    let card_h = (full.height() - 48.0).clamp(220.0, 440.0);
    let card_rect = Rect::from_center_size(full.center(), Vec2::new(card_w, card_h));

    let _ = ui.interact(card_rect, ui.id().with("preset_card_bg"), Sense::click_and_drag());
    let p = ui.painter();
    p.rect_filled(card_rect, CornerRadius::same(3), pal.surface);
    p.rect_stroke(card_rect, CornerRadius::same(3), Stroke::new(1.5_f32, pal.ink), StrokeKind::Inside);

    let inner = card_rect.shrink(12.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal(|ui| {
            let tw = (inner.width() - 64.0).max(100.0);
            let (tr, _) = ui.allocate_exact_size(Vec2::new(tw, 24.0), Sense::hover());
            draw_fit_text(
                ui.painter(),
                Pos2::new(tr.left(), tr.center().y),
                Align2::LEFT_CENTER,
                "AUTHENTIC AL 2.0.4 ANAGRAM PRESETS",
                FontId::monospace(11.5),
                pal.ink,
                tw,
            );
            if arch_button(ui, pal, "CLOSE", false, false, 56.0, 22.0) {
                *open = false;
            }
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_w = ui.available_width();
                for (idx, preset) in FACTORY_PRESETS.iter().enumerate() {
                    let is_sel = idx == selected_preset;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(row_w, 34.0), Sense::click());
                    let p = ui.painter();
                    let bg = if is_sel {
                        pal.accent
                    } else if resp.hovered() {
                        pal.surface_alt
                    } else {
                        pal.bg
                    };
                    p.rect_filled(r, CornerRadius::same(2), bg);
                    p.rect_stroke(r, CornerRadius::same(2), Stroke::new(0.8_f32, pal.hairline), StrokeKind::Inside);
                    let badge = PROCESSOR_CODES[preset.processor.clamp(0, 15) as usize];
                    draw_fit_text(
                        p,
                        Pos2::new(r.left() + 8.0, r.top() + 10.0),
                        Align2::LEFT_CENTER,
                        &format!("[{badge}] {}", preset.name.to_uppercase()),
                        FontId::monospace(10.5),
                        if is_sel { pal.accent_text } else { pal.ink },
                        row_w - 16.0,
                    );
                    draw_fit_text(
                        p,
                        Pos2::new(r.left() + 8.0, r.bottom() - 8.0),
                        Align2::LEFT_CENTER,
                        preset.comment,
                        FontId::proportional(10.0),
                        if is_sel { pal.marigold } else { pal.ink_muted },
                        row_w - 16.0,
                    );
                    if resp.clicked() {
                        load_factory_preset(ctx, idx);
                        *open = false;
                    }
                }
            });
    });
}

fn card_frame(
    ui: &mut egui::Ui,
    pal: &Palette,
    width: f32,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui, f32),
) {
    let inner_w = (width - 14.0).max(80.0);
    egui::Frame::NONE
        .fill(pal.surface)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::symmetric(7, 6))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            let (hdr, _) = ui.allocate_exact_size(Vec2::new(inner_w, 13.0), Sense::hover());
            draw_fit_text(
                ui.painter(),
                Pos2::new(hdr.left(), hdr.center().y),
                Align2::LEFT_CENTER,
                title,
                FontId::monospace(9.5),
                pal.ink_muted,
                inner_w,
            );
            ui.painter().line_segment(
                [hdr.left_bottom(), hdr.right_bottom()],
                Stroke::new(0.8_f32, pal.hairline),
            );
            ui.add_space(3.0);
            add_contents(ui, inner_w);
        });
}

fn grid_row(ui: &mut egui::Ui, cols: usize, cell_w: f32, mut slot_fn: impl FnMut(&mut egui::Ui, f32, usize)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for c in 0..cols {
            slot_fn(ui, cell_w, c);
        }
    });
}

fn arch_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    active: bool,
    is_alert: bool,
    width: f32,
    height: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let p = ui.painter();
    let (bg, fg, stroke_col) = if active && is_alert {
        (pal.alert_red, pal.alert_text, pal.ink)
    } else if active {
        (pal.accent, pal.accent_text, pal.ink)
    } else if resp.hovered() {
        (pal.surface_alt, pal.ink, pal.ink)
    } else {
        (pal.surface, pal.ink, pal.border)
    };
    p.rect_filled(rect, CornerRadius::same(2), bg);
    p.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0_f32, stroke_col), StrokeKind::Inside);
    draw_fit_text(
        p,
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(10.0),
        fg,
        width - 6.0,
    );
    resp.clicked()
}

fn format_knob_value(ctx: &PluginContext<ArgeiphontesParams>, id: P) -> String {
    let ps = ctx.params();
    match id {
        P::Mix => format!("{:.0}%", ps.mix.value()),
        P::FfRateHz => format!("{:.2} Hz", ps.ff_rate_hz.value()),
        P::DyfmCarrierOct => format!("{:.2} oct", ps.dyfm_carrier_oct.value()),
        P::DyfmModRatio => format!("{:.2}x", ps.dyfm_mod_ratio.value()),
        P::DyfmIndex => format!("{:.1}", ps.dyfm_index.value()),
        P::DyfmAttackMs => {
            let ms = ps.dyfm_attack_ms.value();
            if ms >= 1000.0 {
                format!("{:.2} s", ms * 0.001)
            } else {
                format!("{:.0} ms", ms)
            }
        }
        P::DyfmReleaseMs => {
            let ms = ps.dyfm_release_ms.value();
            if ms >= 1000.0 {
                format!("{:.2} s", ms * 0.001)
            } else {
                format!("{:.0} ms", ms)
            }
        }
        P::TdeDepth => format!("{:.0}%", ps.tde_depth.value()),
        P::TdmOmega => format!("{:.0}%", ps.tdm_omega.value()),
        P::TdmDeltaEmph => format!("{:+.0}%", ps.tdm_delta_emph.value()),
        P::TdmLeak => format!("{:.3}", ps.tdm_leak.value()),
        P::TdmFfMod => format!("{:.0}%", ps.tdm_ff_mod.value()),
        P::MdChaos => format!("{:.0}%", ps.md_chaos.value()),
        P::VkProbA => format!("{:.0}%", ps.vk_prob_a.value()),
        P::VkProbB => format!("{:.0}%", ps.vk_prob_b.value()),
        P::VkSpinOffset => format!("{:.0}", ps.vk_spin_offset.value()),
        P::VkSpinRatio => format!("{:.2}x", ps.vk_spin_ratio.value()),
        P::ErOverlapPct => format!("{:.0}%", ps.er_overlap_pct.value()),
        P::ErFadePct => format!("{:.0}%", ps.er_fade_pct.value()),
        P::DrProb => format!("{:.0}%", ps.dr_prob.value()),
        P::DrTargetPct => format!("{:.0}%", ps.dr_target_pct.value()),
        P::CccDiff => format!("{:.0}", ps.ccc_diff.value()),
        P::CccNormFloor => format!("{:.3}", ps.ccc_norm_floor.value()),
        P::CccIrTilt => format!("{:+.0}%", ps.ccc_ir_tilt.value()),
        P::RpyThresh => format!("{:.2}", ps.rpy_thresh.value()),
        P::RpyTol => format!("{:.2}", ps.rpy_tol.value()),
        P::TdcRatio => format!("{:.2}:1", ps.tdc_ratio.value()),
        P::LqPremix => format!("{:.0}%", ps.lq_premix.value()),
        P::LqStutterProb => format!("{:.0}%", ps.lq_stutter_prob.value()),
        P::LqDensity => format!("{:.0}%", ps.lq_density.value()),
        P::DsvCenterHz => {
            let hz = ps.dsv_center_hz.value();
            if hz >= 1000.0 { format!("{:.2} kHz", hz * 0.001) } else { format!("{:.0} Hz", hz) }
        }
        P::DsvQPct => format!("{:.0}%", ps.dsv_q_pct.value()),
        P::DsvFfMod => format!("{:.0}%", ps.dsv_ff_mod.value()),
        P::AddFreqHz => {
            let hz = ps.add_freq_hz.value();
            if hz >= 1000.0 { format!("{:.2} kHz", hz * 0.001) } else { format!("{:.0} Hz", hz) }
        }
        P::AddStride => format!("{} smp", ps.add_stride.value()),
        P::AddAsideFb => format!("{:.0}%", ps.add_aside_fb.value()),
        P::OdrReduction => format!("{:.0}%", ps.odr_reduction.value()),
        P::OdrFcHz => {
            let hz = ps.odr_fc_hz.value();
            if hz >= 1000.0 { format!("{:.2} kHz", hz * 0.001) } else { format!("{:.0} Hz", hz) }
        }
        P::OdrSeparation => format!("{:.0}%", ps.odr_separation.value()),
        P::CaeDensity => format!("{} vox", ps.cae_density.value()),
        P::CaeWhirlHz => format!("{:.2} Hz", ps.cae_whirl_hz.value()),
        P::CaeKhzMax => format!("{:.1} kHz", ps.cae_khz_max.value()),
        P::CaeFundGain => format!("{:.0}%", ps.cae_fund_gain.value()),
        P::DstCrest => format!("{:.2}", ps.dst_crest.value()),
        P::DstTrough => format!("{:.2}", ps.dst_trough.value()),
        P::DstPlateau => format!("{:.0}%", ps.dst_plateau.value()),
        _ => ctx.format_param(id),
    }
}

fn engraved_knob(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    id: P,
    label: &str,
    width: f32,
) {
    let height = 62.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let p = ui.painter();

    let norm = ctx.get_param(id).clamp(0.0, 1.0);
    let val_str = format_knob_value(ctx, id);

    draw_fit_text(
        p,
        Pos2::new(rect.center().x, rect.top() + 6.0),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(9.5),
        pal.ink_muted,
        width - 2.0,
    );

    let center = Pos2::new(rect.center().x, rect.top() + 31.0);
    let r = 16.0_f32;
    let start_ang = core::f32::consts::PI * 0.75;
    let sweep = core::f32::consts::PI * 1.5;
    let cur_ang = start_ang + sweep * norm;

    draw_arc(p, center, r, start_ang, start_ang + sweep, 28, Stroke::new(2.2_f32, pal.hairline));
    if norm > 0.005 {
        draw_arc(p, center, r, start_ang, cur_ang, 28, Stroke::new(2.6_f32, pal.accent));
    }
    let disc_bg = if resp.hovered() || resp.dragged() {
        pal.surface_alt
    } else {
        pal.bg
    };
    p.circle_filled(center, r - 3.6, disc_bg);
    p.circle_stroke(center, r - 3.6, Stroke::new(1.0_f32, pal.border));

    let tip = Pos2::new(center.x + (r - 5.5) * cur_ang.cos(), center.y + (r - 5.5) * cur_ang.sin());
    p.line_segment([center, tip], Stroke::new(1.8_f32, pal.ink));
    p.circle_filled(center, 2.0, pal.marigold);

    draw_fit_text(
        p,
        Pos2::new(rect.center().x, rect.bottom() - 7.0),
        Align2::CENTER_CENTER,
        &val_str,
        FontId::monospace(10.0),
        pal.ink,
        width - 2.0,
    );

    if resp.drag_started() {
        ctx.begin_edit(id);
    }
    if resp.dragged() {
        let delta = (-resp.drag_delta().y + resp.drag_delta().x * 0.35) * 0.0045;
        let next = (norm as f64 + delta as f64).clamp(0.0, 1.0);
        ctx.set_param(id, next);
    }
    if resp.drag_stopped() {
        ctx.end_edit(id);
    }
    if resp.double_clicked() {
        let raw_id: u32 = id.into();
        if let Some(info) = ctx.params().param_infos().into_iter().find(|i| i.id == raw_id) {
            ctx.begin_edit(id);
            ctx.set_param(id, info.range.normalize(info.default_plain));
            ctx.end_edit(id);
        }
    }
}

fn draw_arc(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_ang: f32,
    end_ang: f32,
    segments: usize,
    stroke: Stroke,
) {
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let a = start_ang + (end_ang - start_ang) * t;
        pts.push(Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin()));
    }
    p.add(Shape::line(pts, stroke));
}

fn engraved_stepper(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    id: P,
    label: &str,
    options: &[&str],
    width: f32,
) {
    let count = options.len().max(1);
    let norm = ctx.get_param(id).clamp(0.0, 1.0) as f64;
    let cur = if count > 1 {
        ((norm * (count - 1) as f64).round() as usize).min(count - 1)
    } else {
        0
    };

    let height = 42.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let p = ui.painter();
    let bg = if resp.hovered() { pal.surface_alt } else { pal.bg };
    p.rect_filled(rect, CornerRadius::same(2), bg);
    p.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0_f32, pal.border), StrokeKind::Inside);

    draw_fit_text(
        p,
        Pos2::new(rect.left() + 6.0, rect.top() + 9.0),
        Align2::LEFT_CENTER,
        label,
        FontId::monospace(9.0),
        pal.ink_muted,
        width - 12.0,
    );
    draw_fit_text(
        p,
        Pos2::new(rect.left() + 6.0, rect.bottom() - 12.0),
        Align2::LEFT_CENTER,
        options[cur],
        FontId::proportional(11.0),
        pal.ink,
        width - 14.0,
    );

    if resp.clicked() {
        let next = (cur + 1) % count;
        let next_norm = if count > 1 { next as f64 / (count - 1) as f64 } else { 0.0 };
        ctx.begin_edit(id);
        ctx.set_param(id, next_norm);
        ctx.end_edit(id);
    } else if resp.dragged() {
        let dy = resp.drag_delta().y;
        if dy.abs() > 7.0 {
            let delta: isize = if dy < 0.0 { 1 } else { -1 };
            let next = ((cur as isize + delta).clamp(0, (count - 1) as isize)) as usize;
            let next_norm = if count > 1 { next as f64 / (count - 1) as f64 } else { 0.0 };
            ctx.begin_edit(id);
            ctx.set_param(id, next_norm);
            ctx.end_edit(id);
        }
    }
}

fn engraved_toggle(
    ui: &mut egui::Ui,
    ctx: &PluginContext<ArgeiphontesParams>,
    pal: &Palette,
    id: P,
    label: &str,
    width: f32,
) {
    let on = ctx.get_param(id) >= 0.5;
    let height = 42.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let p = ui.painter();

    let bg = if on {
        pal.accent
    } else if resp.hovered() {
        pal.surface_alt
    } else {
        pal.bg
    };
    p.rect_filled(rect, CornerRadius::same(2), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(
            if on { 1.3_f32 } else { 1.0_f32 },
            if on { pal.ink } else { pal.border },
        ),
        StrokeKind::Inside,
    );

    let dot = Rect::from_min_size(Pos2::new(rect.left() + 7.0, rect.center().y - 3.5), Vec2::splat(7.0));
    p.rect_filled(dot, CornerRadius::ZERO, if on { pal.marigold } else { pal.hairline });

    draw_fit_text(
        p,
        Pos2::new(dot.right() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::monospace(10.0),
        if on { pal.accent_text } else { pal.ink },
        (width - 24.0).max(16.0),
    );

    if resp.clicked() {
        ctx.begin_edit(id);
        ctx.set_param(id, if on { 0.0_f64 } else { 1.0_f64 });
        ctx.end_edit(id);
    }
}
