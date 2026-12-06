use crate::config::{AnchorSide, AppConfig, RemainingMode};
use crate::i18n::{pin_source_label, remaining_mode_label, side_label, tr};
use crate::layout::engine::compute_layout;
use crate::state::{EngineCommand, EngineSnapshot, PixelRect};
use crate::ui::theme::ThemePalette;
use egui::{Align2, CursorIcon, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use std::sync::mpsc::Sender;

pub struct PreviewInteraction {
    pub width_changed: Option<u8>,
    pub side_toggled: bool,
    pub unpin_requested: bool,
    pub mode_changed: Option<RemainingMode>,
}

/// Renders the live monitor schematic with an interactive split-handle so users
/// can drag the anchor boundary or inspect exact pixel allocations.
pub fn render_monitor_preview(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    snapshot: &EngineSnapshot,
    cfg: &mut AppConfig,
    selected_window_hwnd: Option<isize>,
    _tx: &Sender<EngineCommand>,
) -> PreviewInteraction {
    let mut interaction = PreviewInteraction {
        width_changed: None,
        side_toggled: false,
        unpin_requested: false,
        mode_changed: None,
    };

    let lang = cfg.general.language;
    let t = tr(lang);

    let Some(monitor) = snapshot.active_monitor.as_ref() else {
        egui::Frame::none()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(6.0))
            .inner_margin(20.0)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(t.preview_detecting_displays)
                            .color(palette.ink_secondary),
                    );
                });
            });
        return interaction;
    };

    let (active_side, active_pct, active_pin_hwnd, pin_label, is_live_pin) =
        if let Some(pin) = &snapshot.pinned {
            let label = snapshot
                .pinned_window
                .as_ref()
                .map(|w| w.title.clone())
                .unwrap_or_else(|| t.preview_pinned_window.to_string());
            (pin.side, pin.size_percent, Some(pin.hwnd), label, true)
        } else if let Some(sel) = selected_window_hwnd.and_then(|id| {
            snapshot
                .open_windows
                .iter()
                .find(|w| w.hwnd == id)
                .map(|w| (w.hwnd, w.title.clone()))
        }) {
            (
                cfg.general.anchor_side,
                cfg.general.anchor_size_percent,
                Some(sel.0),
                sel.1,
                false,
            )
        } else {
            (
                cfg.general.anchor_side,
                cfg.general.anchor_size_percent,
                None,
                t.preview_no_anchor.to_string(),
                false,
            )
        };

    let can_resize = active_pin_hwnd.is_some() && !snapshot.paused;

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(t.preview_title).size(17.0).strong());
                    ui.label(
                        egui::RichText::new(format!(
                            "{}   ·   {} × {}   ·   {}%",
                            monitor.name.trim_start_matches(r"\\.\"),
                            monitor.bounds.width(),
                            monitor.bounds.height(),
                            (monitor.dpi * 100) / 96
                        ))
                        .small()
                        .color(palette.ink_secondary),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let split_active = cfg.general.remaining_mode == RemainingMode::Split;
                    let focus_active = cfg.general.remaining_mode == RemainingMode::Focus;

                    egui::Frame::none()
                        .fill(palette.canvas)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(3.0)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            if mode_pill_btn(
                                ui,
                                palette,
                                remaining_mode_label(lang, RemainingMode::Split),
                                split_active,
                            )
                            .on_hover_text(t.preview_split_tip)
                            .clicked()
                                && !split_active
                            {
                                interaction.mode_changed = Some(RemainingMode::Split);
                            }
                            if mode_pill_btn(
                                ui,
                                palette,
                                remaining_mode_label(lang, RemainingMode::Focus),
                                focus_active,
                            )
                            .on_hover_text(t.preview_focus_tip)
                            .clicked()
                                && !focus_active
                            {
                                interaction.mode_changed = Some(RemainingMode::Focus);
                            }
                        });
                    ui.label(
                        egui::RichText::new(t.preview_layout_label)
                            .small()
                            .color(palette.ink_secondary),
                    );
                });
            });

            ui.label(
                egui::RichText::new(match cfg.general.remaining_mode {
                    RemainingMode::Focus => t.preview_focus_desc,
                    RemainingMode::Split => t.preview_split_desc,
                })
                .small()
                .color(palette.ink_secondary),
            );
            ui.add_space(10.0);

            let aspect =
                (monitor.bounds.width().max(1) as f32) / (monitor.bounds.height().max(1) as f32);
            let avail_w = ui.available_width().max(260.0);
            let ideal_h = (avail_w / aspect).clamp(170.0, 310.0);
            let canvas_w = (ideal_h * aspect).min(avail_w);
            let canvas_h = canvas_w / aspect;

            let (alloc_rect, _) =
                ui.allocate_exact_size(Vec2::new(avail_w, canvas_h), Sense::hover());
            let screen_rect = Rect::from_center_size(
                alloc_rect.center(),
                Vec2::new(canvas_w, canvas_h),
            );

            let painter = ui.painter_at(screen_rect);

            painter.rect(
                screen_rect,
                Rounding::same(10.0),
                palette.surface_recessed,
                Stroke::new(1.5_f32, palette.border_strong),
            );

            let taskbar_h = 24.0;
            let work_draw = Rect::from_min_max(
                screen_rect.min + Vec2::splat(8.0),
                Pos2::new(screen_rect.max.x - 8.0, screen_rect.max.y - taskbar_h - 6.0),
            );
            let taskbar_draw = Rect::from_min_max(
                Pos2::new(screen_rect.min.x + 1.5, screen_rect.max.y - taskbar_h),
                Pos2::new(screen_rect.max.x - 1.5, screen_rect.max.y - 1.5),
            );

            painter.rect_filled(
                taskbar_draw,
                Rounding {
                    nw: 0.0,
                    ne: 0.0,
                    sw: 9.0,
                    se: 9.0,
                },
                palette.surface_recessed,
            );
            painter.line_segment(
                [taskbar_draw.left_top(), taskbar_draw.right_top()],
                Stroke::new(1.0_f32, palette.border),
            );
            painter.text(
                Pos2::new(taskbar_draw.left() + 10.0, taskbar_draw.center().y),
                Align2::LEFT_CENTER,
                t.preview_taskbar,
                FontId::proportional(10.5),
                palette.ink_secondary,
            );
            painter.text(
                Pos2::new(taskbar_draw.right() - 10.0, taskbar_draw.center().y),
                Align2::RIGHT_CENTER,
                format!("gap: {} px", cfg.general.gap_px),
                FontId::monospace(10.0),
                palette.ink_secondary,
            );

            let remaining_hwnds: Vec<isize> = snapshot
                .open_windows
                .iter()
                .filter(|w| Some(w.hwnd) != active_pin_hwnd && w.monitor_handle == monitor.handle)
                .filter(|w| cfg.allows_remaining_window(&w.process_name))
                .map(|w| w.hwnd)
                .collect();

            let fg_rem = snapshot
                .open_windows
                .iter()
                .find(|w| w.is_foreground && remaining_hwnds.contains(&w.hwnd))
                .map(|w| w.hwnd);

            let anchor_arg = active_pin_hwnd.map(|h| (h, active_side, active_pct));
            let preview_layout = compute_layout(
                monitor.work_area,
                cfg.general.gap_px,
                anchor_arg,
                cfg.general.remaining_mode,
                &remaining_hwnds,
                fg_rem,
            );

            let map_rect = |r: PixelRect| -> Rect {
                let wa = monitor.work_area;
                let w_total = wa.width().max(1) as f32;
                let h_total = wa.height().max(1) as f32;
                let x0 =
                    work_draw.left() + ((r.left - wa.left) as f32 / w_total) * work_draw.width();
                let y0 = work_draw.top() + ((r.top - wa.top) as f32 / h_total) * work_draw.height();
                let x1 =
                    work_draw.left() + ((r.right - wa.left) as f32 / w_total) * work_draw.width();
                let y1 =
                    work_draw.top() + ((r.bottom - wa.top) as f32 / h_total) * work_draw.height();
                Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
            };

            if let Some(a_px) = preview_layout.anchor_rect {
                let a_draw = map_rect(a_px);
                let fill = palette.surface;
                let stroke_style = if is_live_pin {
                    Stroke::new(2.0_f32, palette.accent_anchor)
                } else {
                    Stroke::new(1.5_f32, palette.accent_anchor)
                };

                painter.rect(a_draw, Rounding::same(6.0), fill, stroke_style);
                let header_bar = Rect::from_min_max(
                    a_draw.min,
                    Pos2::new(a_draw.max.x, (a_draw.min.y + 24.0).min(a_draw.max.y)),
                );
                painter.rect_filled(
                    header_bar,
                    Rounding {
                        nw: 6.0,
                        ne: 6.0,
                        sw: 0.0,
                        se: 0.0,
                    },
                    palette.accent_anchor,
                );
                painter.text(
                    Pos2::new(header_bar.left() + 9.0, header_bar.center().y),
                    Align2::LEFT_CENTER,
                    format!(
                        "{} {}%",
                        if is_live_pin {
                            t.preview_pinned_badge
                        } else {
                            t.preview_preview_badge
                        },
                        active_pct
                    ),
                    FontId::proportional(11.0),
                    palette.ink_button_on_accent,
                );
                painter.text(
                    Pos2::new(header_bar.right() - 9.0, header_bar.center().y),
                    Align2::RIGHT_CENTER,
                    side_label(lang, active_side),
                    FontId::proportional(11.0),
                    palette.ink_button_on_accent,
                );

                let text_rect = Rect::from_min_max(
                    a_draw.min + Vec2::new(9.0, 32.0),
                    a_draw.max - Vec2::new(9.0, 28.0),
                );
                let galley = painter.layout(
                    pin_label.clone(),
                    FontId::proportional(12.0),
                    palette.ink_primary,
                    text_rect.width().max(1.0),
                );
                painter.with_clip_rect(text_rect).galley(
                    text_rect.min,
                    galley,
                    palette.ink_primary,
                );
                ui.interact(a_draw, ui.id().with("anchor_title"), Sense::hover())
                    .on_hover_text(&pin_label);
                painter.text(
                    Pos2::new(a_draw.left() + 8.0, a_draw.bottom() - 10.0),
                    Align2::LEFT_BOTTOM,
                    format!("{}x{} px", a_px.width(), a_px.height()),
                    FontId::monospace(10.5),
                    palette.ink_secondary,
                );

                // Interactive split-handle along the inner edge of the anchor pane.
                match active_side {
                    AnchorSide::Left | AnchorSide::Right => {
                        let divider_x = match active_side {
                            AnchorSide::Left => a_draw.right() + 2.0,
                            AnchorSide::Right => a_draw.left() - 2.0,
                            _ => a_draw.right() + 2.0,
                        };
                        let handle_rect = Rect::from_center_size(
                            Pos2::new(divider_x, work_draw.center().y),
                            Vec2::new(10.0, work_draw.height()),
                        );
                        let handle_resp = ui.interact(
                            handle_rect,
                            ui.id().with("anchor_split_handle"),
                            Sense::drag(),
                        );
                        if can_resize && (handle_resp.hovered() || handle_resp.dragged()) {
                            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                            painter.line_segment(
                                [
                                    Pos2::new(divider_x, work_draw.top() + 4.0),
                                    Pos2::new(divider_x, work_draw.bottom() - 4.0),
                                ],
                                Stroke::new(2.5_f32, palette.accent_anchor),
                            );
                        }
                        if can_resize && handle_resp.dragged() {
                            if let Some(pointer) = ui.ctx().pointer_latest_pos() {
                                let rel = ((pointer.x - work_draw.left())
                                    / work_draw.width().max(1.0))
                                .clamp(0.0, 1.0);
                                let raw_pct = match active_side {
                                    AnchorSide::Left => (rel * 100.0).round() as u8,
                                    AnchorSide::Right => ((1.0 - rel) * 100.0).round() as u8,
                                    _ => active_pct,
                                };
                                let clamped = raw_pct.clamp(15, 70);
                                if clamped != active_pct {
                                    interaction.width_changed = Some(clamped);
                                }
                            }
                        }
                    }
                    AnchorSide::Top | AnchorSide::Bottom => {
                        let divider_y = match active_side {
                            AnchorSide::Top => a_draw.bottom() + 2.0,
                            AnchorSide::Bottom => a_draw.top() - 2.0,
                            _ => a_draw.bottom() + 2.0,
                        };
                        let handle_rect = Rect::from_center_size(
                            Pos2::new(work_draw.center().x, divider_y),
                            Vec2::new(work_draw.width(), 10.0),
                        );
                        let handle_resp = ui.interact(
                            handle_rect,
                            ui.id().with("anchor_split_handle"),
                            Sense::drag(),
                        );
                        if can_resize && (handle_resp.hovered() || handle_resp.dragged()) {
                            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                            painter.line_segment(
                                [
                                    Pos2::new(work_draw.left() + 4.0, divider_y),
                                    Pos2::new(work_draw.right() - 4.0, divider_y),
                                ],
                                Stroke::new(2.5_f32, palette.accent_anchor),
                            );
                        }
                        if can_resize && handle_resp.dragged() {
                            if let Some(pointer) = ui.ctx().pointer_latest_pos() {
                                let rel = ((pointer.y - work_draw.top())
                                    / work_draw.height().max(1.0))
                                .clamp(0.0, 1.0);
                                let raw_pct = match active_side {
                                    AnchorSide::Top => (rel * 100.0).round() as u8,
                                    AnchorSide::Bottom => ((1.0 - rel) * 100.0).round() as u8,
                                    _ => active_pct,
                                };
                                let clamped = raw_pct.clamp(15, 70);
                                if clamped != active_pct {
                                    interaction.width_changed = Some(clamped);
                                }
                            }
                        }
                    }
                }
            }

            let rem_targets: Vec<_> = if active_pin_hwnd.is_some() || cfg.general.tile_without_pin {
                preview_layout
                    .placements
                    .iter()
                    .filter(|p| !p.is_pinned)
                    .collect()
            } else {
                Vec::new()
            };

            if rem_targets.is_empty() {
                let r_draw = map_rect(preview_layout.remaining_rect);
                painter.rect(
                    r_draw,
                    Rounding::same(6.0),
                    palette.surface,
                    Stroke::new(1.0_f32, palette.border),
                );
                let empty_label = if active_pin_hwnd.is_none() && !cfg.general.tile_without_pin {
                    t.preview_empty_need_pin
                } else {
                    t.preview_empty_no_remaining
                };
                painter.text(
                    r_draw.center(),
                    Align2::CENTER_CENTER,
                    empty_label,
                    FontId::proportional(11.5),
                    palette.ink_secondary,
                );
            } else {
                for target in rem_targets {
                    let r_draw = map_rect(target.rect);
                    let win_title = snapshot
                        .open_windows
                        .iter()
                        .find(|w| w.hwnd == target.hwnd)
                        .map(|w| w.title.clone())
                        .unwrap_or_else(|| t.preview_managed_window.to_string());

                    painter.rect(
                        r_draw,
                        Rounding::same(6.0),
                        palette.surface,
                        Stroke::new(1.0_f32, palette.border_strong),
                    );
                    let text_rect = r_draw.shrink(9.0);
                    let galley = painter.layout(
                        win_title.clone(),
                        FontId::proportional(12.0),
                        palette.ink_primary,
                        text_rect.width().max(1.0),
                    );
                    painter.with_clip_rect(text_rect).galley(
                        text_rect.min,
                        galley,
                        palette.ink_primary,
                    );
                    ui.interact(r_draw, ui.id().with(target.hwnd), Sense::hover())
                        .on_hover_text(win_title);
                    painter.text(
                        Pos2::new(r_draw.left() + 8.0, r_draw.bottom() - 8.0),
                        Align2::LEFT_BOTTOM,
                        format!("{}x{} px", target.rect.width(), target.rect.height()),
                        FontId::monospace(10.0),
                        palette.ink_secondary,
                    );
                }
            }

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(pin) = &snapshot.pinned {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}   ·   {} {}%",
                            pin_source_label(lang, &pin.source),
                            side_label(lang, pin.side),
                            pin.size_percent
                        ))
                        .color(palette.accent_anchor)
                        .strong(),
                    );
                    if can_resize {
                        ui.label(
                            egui::RichText::new(format!("·  {}", t.preview_drag_divider))
                                .small()
                                .color(palette.ink_secondary),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(t.btn_unpin).clicked() {
                            interaction.unpin_requested = true;
                        }
                        if ui.button(t.btn_switch_side).clicked() {
                            interaction.side_toggled = true;
                        }
                    });
                } else {
                    ui.label(
                        egui::RichText::new(t.preview_choose_window_above)
                            .color(palette.ink_secondary),
                    );
                }
            });
        });

    interaction
}

fn mode_pill_btn(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    label: &str,
    active: bool,
) -> egui::Response {
    let fill = if active {
        palette.accent_anchor
    } else {
        egui::Color32::TRANSPARENT
    };
    let text_color = if active {
        palette.ink_button_on_accent
    } else {
        palette.ink_secondary
    };
    let btn = egui::Button::new(egui::RichText::new(label).color(text_color).small().strong())
        .fill(fill)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(4.0));
    ui.add(btn)
}
