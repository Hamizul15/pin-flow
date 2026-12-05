use crate::config::{AppConfig, Language, ThemeMode};
use crate::i18n::{theme_label, tr};
use crate::state::EngineSnapshot;
use crate::ui::theme::ThemePalette;
use egui::{Align2, CursorIcon, FontId, Rounding, Sense, Stroke, Vec2};
use std::path::Path;

#[derive(Default)]
pub struct SettingsTabOutcome {
    pub config_modified: bool,
    pub startup_toggled: Option<bool>,
    pub restore_layout: bool,
    pub open_config_folder: bool,
    pub reload_settings: bool,
    pub exit_app: bool,
}

pub fn render_settings_tab(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    cfg: &mut AppConfig,
    snapshot: &EngineSnapshot,
    startup_enabled: bool,
    config_path: &Path,
) -> SettingsTabOutcome {
    let mut outcome = SettingsTabOutcome::default();
    let lang = cfg.general.language;
    let t = tr(lang);

    ui.label(
        egui::RichText::new(t.settings_title)
            .size(28.0)
            .strong()
            .color(palette.ink_primary),
    );
    ui.label(egui::RichText::new(t.settings_subtitle).color(palette.ink_secondary));
    ui.add_space(12.0);

    collapsible_guide_card(ui, palette, t.settings_using_pinflow, lang);

    ui.add_space(12.0);

    settings_card(ui, palette, t.settings_sec_appearance, |ui| {
        settings_row(
            ui,
            palette,
            t.settings_language,
            t.settings_language_desc,
            false,
            165.0,
            |ui| {
                egui::ComboBox::from_id_salt("settings_language_picker")
                    .width(160.0)
                    .selected_text(lang.label())
                    .show_ui(ui, |ui| {
                        for option in [Language::En, Language::Id] {
                            if ui
                                .selectable_value(
                                    &mut cfg.general.language,
                                    option,
                                    option.label(),
                                )
                                .changed()
                            {
                                outcome.config_modified = true;
                            }
                        }
                    });
            },
        );

        row_divider(ui);

        settings_row(
            ui,
            palette,
            t.settings_theme,
            t.settings_theme_desc,
            false,
            165.0,
            |ui| {
                egui::ComboBox::from_id_salt("settings_theme_picker")
                    .width(160.0)
                    .selected_text(theme_label(lang, cfg.general.theme))
                    .show_ui(ui, |ui| {
                        for mode in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System] {
                            if ui
                                .selectable_value(
                                    &mut cfg.general.theme,
                                    mode,
                                    theme_label(lang, mode),
                                )
                                .changed()
                            {
                                outcome.config_modified = true;
                            }
                        }
                    });
            },
        );
    });

    ui.add_space(12.0);

    settings_card(ui, palette, t.settings_sec_behavior, |ui| {
        let mut startup = startup_enabled;
        settings_row(
            ui,
            palette,
            t.settings_startup,
            t.settings_startup_desc,
            false,
            90.0,
            |ui| {
                if toggle_switch_with_label(ui, palette, &mut startup, t.settings_on, t.settings_off)
                {
                    outcome.startup_toggled = Some(startup);
                }
            },
        );

        row_divider(ui);

        settings_row(
            ui,
            palette,
            t.settings_pause_fullscreen,
            t.settings_pause_fullscreen_desc,
            false,
            90.0,
            |ui| {
                if toggle_switch_with_label(
                    ui,
                    palette,
                    &mut cfg.general.pause_on_fullscreen,
                    t.settings_on,
                    t.settings_off,
                ) {
                    outcome.config_modified = true;
                }
            },
        );

        row_divider(ui);

        settings_row(
            ui,
            palette,
            t.settings_tile_without_pin,
            t.settings_tile_without_pin_desc,
            false,
            90.0,
            |ui| {
                if toggle_switch_with_label(
                    ui,
                    palette,
                    &mut cfg.general.tile_without_pin,
                    t.settings_on,
                    t.settings_off,
                ) {
                    outcome.config_modified = true;
                }
            },
        );

        row_divider(ui);

        settings_row(
            ui,
            palette,
            t.settings_show_osd,
            t.settings_show_osd_desc,
            false,
            90.0,
            |ui| {
                if toggle_switch_with_label(
                    ui,
                    palette,
                    &mut cfg.general.show_osd,
                    t.settings_on,
                    t.settings_off,
                ) {
                    outcome.config_modified = true;
                }
            },
        );
    });

    ui.add_space(12.0);

    settings_card(ui, palette, t.settings_sec_config, |ui| {
        settings_row(
            ui,
            palette,
            t.btn_restore_previous,
            t.settings_restore_desc,
            false,
            190.0,
            |ui| {
                if ui
                    .add_enabled(
                        snapshot.can_restore,
                        egui::Button::new(t.btn_restore_previous),
                    )
                    .clicked()
                {
                    outcome.restore_layout = true;
                }
            },
        );

        row_divider(ui);

        let path_text = config_path.display().to_string();
        settings_row(
            ui,
            palette,
            t.settings_config_file,
            &path_text,
            true,
            190.0,
            |ui| {
                if ui.button(t.btn_open_config_folder).clicked() {
                    outcome.open_config_folder = true;
                }
            },
        );

        row_divider(ui);

        settings_row(
            ui,
            palette,
            t.settings_app_actions,
            t.settings_app_actions_desc,
            false,
            260.0,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    let exit_btn = egui::Button::new(
                        egui::RichText::new(t.menu_exit_pinflow).color(palette.error),
                    );
                    if ui.add(exit_btn).clicked() {
                        outcome.exit_app = true;
                    }
                    if ui.button(t.menu_reload_settings).clicked() {
                        outcome.reload_settings = true;
                    }
                });
            },
        );
    });

    outcome
}

fn collapsible_guide_card(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    heading: &str,
    lang: Language,
) {
    let guide_id = egui::Id::new("pinflow_guide_expanded");
    let mut expanded = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(guide_id).unwrap_or(false));

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let header_w = ui.available_width();
            let (header_rect, header_resp) =
                ui.allocate_exact_size(Vec2::new(header_w, 22.0), Sense::click());
            if header_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if header_resp.clicked() {
                expanded = !expanded;
            }
            ui.painter().text(
                egui::pos2(header_rect.left(), header_rect.center().y),
                Align2::LEFT_CENTER,
                heading,
                FontId::proportional(15.5),
                palette.ink_primary,
            );
            let chevron = if expanded { "\u{e70e}" } else { "\u{e70d}" };
            ui.painter().text(
                egui::pos2(header_rect.right() - 2.0, header_rect.center().y),
                Align2::RIGHT_CENTER,
                chevron,
                FontId::proportional(12.0),
                palette.ink_secondary,
            );

            if expanded {
                ui.add_space(10.0);
                render_guide(ui, palette, lang);
            }
        });

    ui.ctx().data_mut(|d| d.insert_temp(guide_id, expanded));
}

fn settings_card(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    heading: &str,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(heading)
                    .size(15.5)
                    .strong()
                    .color(palette.ink_primary),
            );
            ui.add_space(10.0);
            body(ui);
        });
}

fn row_divider(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
}

fn settings_row(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    description: &str,
    description_monospace: bool,
    control_width: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    let total_w = ui.available_width();
    if total_w < control_width + 180.0 {
        ui.vertical(|ui| {
            ui.set_max_width(total_w);
            render_row_labels(ui, palette, title, description, description_monospace);
            ui.add_space(6.0);
            control(ui);
        });
    } else {
        ui.horizontal(|ui| {
            let left_w = (total_w - control_width - 16.0).max(160.0);
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, 0.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_max_width(left_w);
                    render_row_labels(ui, palette, title, description, description_monospace);
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                control(ui);
            });
        });
    }
}

fn render_row_labels(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    description: &str,
    description_monospace: bool,
) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(title)
                .strong()
                .color(palette.ink_primary),
        )
        .wrap(),
    );
    let mut desc_text = egui::RichText::new(description)
        .small()
        .color(palette.ink_secondary);
    if description_monospace {
        desc_text = desc_text.monospace();
    }
    ui.add(egui::Label::new(desc_text).wrap());
}

fn toggle_switch_with_label(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    on: &mut bool,
    on_label: &str,
    off_label: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        if toggle_switch(ui, palette, on).changed() {
            changed = true;
        }
        let state_text = if *on { on_label } else { off_label };
        let state_color = if *on {
            palette.ink_primary
        } else {
            palette.ink_secondary
        };
        ui.label(egui::RichText::new(state_text).small().color(state_color));
    });
    changed
}

pub fn toggle_switch(ui: &mut egui::Ui, palette: &ThemePalette, on: &mut bool) -> egui::Response {
    let desired_size = Vec2::new(40.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired_size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, "")
    });

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool(resp.id, *on);
        let radius = 0.5 * rect.height();
        let track_fill = if *on {
            palette.accent_anchor
        } else {
            palette.surface_recessed
        };
        let track_stroke = if *on {
            Stroke::NONE
        } else {
            Stroke::new(1.2_f32, palette.border_strong)
        };
        ui.painter()
            .rect(rect, Rounding::same(radius), track_fill, track_stroke);

        let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let center = egui::pos2(circle_x, rect.center().y);
        let thumb_color = if *on {
            palette.ink_button_on_accent
        } else {
            palette.ink_secondary
        };
        ui.painter().circle_filled(center, 6.5, thumb_color);
    }

    resp
}

pub fn render_guide(ui: &mut egui::Ui, palette: &ThemePalette, lang: Language) {
    let t = tr(lang);
    let items = [
        t.guide_1, t.guide_2, t.guide_3, t.guide_4, t.guide_5, t.guide_6,
    ];
    for (idx, line) in items.iter().enumerate() {
        ui.horizontal_top(|ui| {
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
            ui.painter().rect_filled(
                badge_rect,
                Rounding::same(5.0),
                palette.accent_anchor_soft,
            );
            ui.painter().text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                format!("{}", idx + 1),
                FontId::proportional(11.5),
                palette.accent_anchor,
            );
            ui.add(
                egui::Label::new(egui::RichText::new(*line).color(palette.ink_primary)).wrap(),
            );
        });
        if idx + 1 < items.len() {
            ui.add_space(6.0);
        }
    }
}
