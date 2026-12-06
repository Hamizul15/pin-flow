use crate::config::{AnchorSide, AppConfig, AutoRule, ManageMode};
use crate::i18n::{side_label, tr};
use crate::state::EngineSnapshot;
use crate::ui::theme::ThemePalette;
use egui::{Rounding, Stroke};

#[derive(Default)]
pub struct RulesTabState {
    pub editing_index: Option<usize>,
    pub confirm_delete_index: Option<usize>,
    pub new_enabled: bool,
    pub new_name: String,
    pub new_process: String,
    pub new_title: String,
    pub source_title_hint: Option<String>,
    pub new_side: AnchorSide,
    pub new_size_percent: u8,
    pub form_error: Option<String>,
    pub new_filter_process: String,
    pub selected_running_proc: usize,
}

impl RulesTabState {
    pub fn new() -> Self {
        Self {
            editing_index: None,
            confirm_delete_index: None,
            new_enabled: true,
            new_name: String::new(),
            new_process: String::new(),
            new_title: String::new(),
            source_title_hint: None,
            new_side: AnchorSide::Left,
            new_size_percent: 30,
            form_error: None,
            new_filter_process: String::new(),
            selected_running_proc: 0,
        }
    }
}

/// Renders Auto-Rules management in Windows 11 Settings card rows.
pub fn render_rules_tab(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    cfg: &mut AppConfig,
    snapshot: &EngineSnapshot,
    state: &mut RulesTabState,
) -> bool {
    let mut changed = false;
    if state
        .editing_index
        .is_some_and(|idx| idx >= cfg.rules.len())
    {
        state.editing_index = None;
    }
    if state
        .confirm_delete_index
        .is_some_and(|idx| idx >= cfg.rules.len())
    {
        state.confirm_delete_index = None;
    }

    let lang = cfg.general.language;
    let t = tr(lang);

    ui.label(
        egui::RichText::new(t.rules_title)
            .size(28.0)
            .strong()
            .color(palette.ink_primary),
    );
    ui.label(egui::RichText::new(t.rules_subtitle).color(palette.ink_secondary));
    ui.add_space(10.0);

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(t.rules_configured)
                    .strong()
                    .color(palette.ink_primary),
            );
            ui.add_space(8.0);

            if cfg.rules.is_empty() {
                egui::Frame::none()
                    .fill(palette.surface_recessed)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(14.0)
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(t.rules_empty).color(palette.ink_secondary),
                        );
                    });
            } else {
                ui.label(
                    egui::RichText::new(t.rules_priority_note)
                        .small()
                        .color(palette.ink_secondary),
                );
                let mut remove_idx = None;
                let mut move_rule = None;
                let mut toggle_rule = None;
                for (idx, rule) in cfg.rules.iter().enumerate() {
                    ui.push_id(idx, |ui| {
                        egui::Frame::none()
                            .fill(palette.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .rounding(6.0)
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    let mut enabled = rule.enabled;
                                    if ui
                                        .checkbox(&mut enabled, "")
                                        .on_hover_text(t.rules_toggle_tooltip)
                                        .changed()
                                    {
                                        toggle_rule = Some((idx, enabled));
                                    }
                                    ui.vertical(|ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                egui::RichText::new(&rule.name)
                                                    .strong()
                                                    .color(palette.ink_primary),
                                            );
                                            egui::Frame::none()
                                                .fill(palette.accent_anchor_soft)
                                                .rounding(Rounding::same(4.0))
                                                .inner_margin(egui::Margin::symmetric(7.0, 2.0))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{} · {}%",
                                                            side_label(lang, rule.side),
                                                            rule.size_percent
                                                        ))
                                                        .small()
                                                        .strong()
                                                        .color(palette.accent_anchor),
                                                    );
                                                });
                                        });
                                        let title_desc = match rule.title_contains.as_deref() {
                                            Some(sub) => format!("Title contains \"{sub}\""),
                                            None => t.rules_any_title.to_string(),
                                        };
                                        let status_word = if rule.enabled {
                                            t.rules_enabled
                                        } else {
                                            t.rules_disabled
                                        };
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{}  ·  {}  ·  {}",
                                                rule.process, title_desc, status_word
                                            ))
                                            .small()
                                            .color(if rule.enabled {
                                                palette.ink_secondary
                                            } else {
                                                palette.status_paused
                                            }),
                                        );
                                        let matches = snapshot
                                            .open_windows
                                            .iter()
                                            .filter(|window| {
                                                rule.matches(&window.process_name, &window.title)
                                            })
                                            .count();
                                        if matches > 0 {
                                            ui.label(
                                                egui::RichText::new(t.rule_matches_note(
                                                    lang,
                                                    matches,
                                                    &rule.process,
                                                    rule.title_contains.as_deref(),
                                                ))
                                                .small()
                                                .color(palette.accent_anchor),
                                            );
                                        }
                                    });

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if state.confirm_delete_index == Some(idx) {
                                                if ui.button(t.btn_cancel).clicked() {
                                                    state.confirm_delete_index = None;
                                                }
                                                let confirm_btn = egui::Button::new(
                                                    egui::RichText::new(t.btn_confirm_delete)
                                                        .color(palette.ink_button_on_accent),
                                                )
                                                .fill(palette.error);
                                                if ui.add(confirm_btn).clicked() {
                                                    remove_idx = Some(idx);
                                                    state.confirm_delete_index = None;
                                                }
                                            } else if ui.button(t.btn_delete).clicked() {
                                                state.confirm_delete_index = Some(idx);
                                            }
                                            if ui.button(t.btn_edit).clicked() {
                                                state.editing_index = Some(idx);
                                                state.confirm_delete_index = None;
                                                state.new_enabled = rule.enabled;
                                                state.new_name = rule.name.clone();
                                                state.new_process = rule.process.clone();
                                                state.new_title =
                                                    rule.title_contains.clone().unwrap_or_default();
                                                state.source_title_hint = None;
                                                state.new_side = rule.side;
                                                state.new_size_percent = rule.size_percent;
                                                state.form_error = None;
                                            }
                                            if ui
                                                .add_enabled(
                                                    idx + 1 < cfg.rules.len(),
                                                    egui::Button::new(t.btn_move_down),
                                                )
                                                .clicked()
                                            {
                                                move_rule = Some((idx, idx + 1));
                                            }
                                            if ui
                                                .add_enabled(
                                                    idx > 0,
                                                    egui::Button::new(t.btn_move_up),
                                                )
                                                .clicked()
                                            {
                                                move_rule = Some((idx, idx - 1));
                                            }
                                        },
                                    );
                                });
                            });
                    });
                    ui.add_space(8.0);
                }
                if let Some((idx, enabled)) = toggle_rule {
                    cfg.rules[idx].enabled = enabled;
                    changed = true;
                }
                if let Some(idx) = remove_idx {
                    cfg.rules.remove(idx);
                    state.editing_index = None;
                    changed = true;
                }
                if let Some((a,b)) = move_rule {
                    cfg.rules.swap(a,b);
                    state.editing_index = None;
                    state.confirm_delete_index = None;
                    changed = true;
                }
            }
        });

    ui.add_space(12.0);

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(if state.editing_index.is_some() {
                        t.rules_edit_title
                    } else {
                        t.rules_create_title
                    })
                    .strong()
                    .color(palette.ink_primary),
                );
                if !snapshot.open_windows.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if state.selected_running_proc >= snapshot.open_windows.len() {
                            state.selected_running_proc = 0;
                        }
                        let current_win = &snapshot.open_windows[state.selected_running_proc];
                        egui::ComboBox::from_id_salt("rule_prefill_window")
                            .selected_text(&current_win.process_name)
                            .show_ui(ui, |ui| {
                                for (i, w) in snapshot.open_windows.iter().enumerate() {
                                    let label = format!("{} ({})", w.process_name, w.title);
                                    if ui
                                        .selectable_value(
                                            &mut state.selected_running_proc,
                                            i,
                                            label,
                                        )
                                        .clicked()
                                    {
                                        state.new_process = w.process_name.clone();
                                        state.source_title_hint = Some(w.title.clone());
                                        if state.new_name.trim().is_empty() {
                                            state.new_name =
                                                w.process_name.trim_end_matches(".exe").to_string();
                                        }
                                    }
                                }
                            });
                        ui.label(
                            egui::RichText::new(t.rules_fill_from_open)
                                .small()
                                .color(palette.ink_secondary),
                        );
                    });
                }
            });
            ui.add_space(10.0);

            if ui.available_width() >= 480.0 {
                ui.columns(2, |cols| {
                    cols[0].label(
                        egui::RichText::new(t.rules_field_name)
                            .small()
                            .color(palette.ink_secondary),
                    );
                    cols[0].add(
                        egui::TextEdit::singleline(&mut state.new_name)
                            .desired_width(f32::INFINITY)
                            .hint_text(t.rules_hint_name),
                    );
                    cols[0].add_space(10.0);
                    cols[0].label(
                        egui::RichText::new(t.rules_field_title)
                            .small()
                            .color(palette.ink_secondary),
                    );
                    cols[0].add(
                        egui::TextEdit::singleline(&mut state.new_title)
                            .desired_width(f32::INFINITY)
                            .hint_text(t.rules_hint_title),
                    );
                    if let Some(hint) = &state.source_title_hint {
                        cols[0].label(
                            egui::RichText::new(hint)
                                .small()
                                .color(palette.ink_secondary),
                        );
                    }

                    cols[1].label(
                        egui::RichText::new(t.rules_field_process)
                            .small()
                            .color(palette.ink_secondary),
                    );
                    cols[1].add(
                        egui::TextEdit::singleline(&mut state.new_process)
                            .desired_width(f32::INFINITY)
                            .hint_text(t.rules_hint_process),
                    );
                    cols[1].add_space(10.0);
                    cols[1].label(
                        egui::RichText::new(t.rules_field_side_size)
                            .small()
                            .color(palette.ink_secondary),
                    );
                    cols[1].horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("rule_side_picker")
                            .width(92.0)
                            .selected_text(side_label(lang, state.new_side))
                            .show_ui(ui, |ui| {
                                for side in [
                                    AnchorSide::Left,
                                    AnchorSide::Right,
                                    AnchorSide::Top,
                                    AnchorSide::Bottom,
                                ] {
                                    ui.selectable_value(
                                        &mut state.new_side,
                                        side,
                                        side_label(lang, side),
                                    );
                                }
                            });
                        let mut pct = state.new_size_percent.clamp(15, 70) as i32;
                        if ui
                            .add(egui::Slider::new(&mut pct, 15..=70).suffix("%"))
                            .changed()
                        {
                            state.new_size_percent = pct as u8;
                        }
                    });
                });
            } else {
                ui.label(
                    egui::RichText::new(t.rules_field_name)
                        .small()
                        .color(palette.ink_secondary),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_name)
                        .desired_width(f32::INFINITY)
                        .hint_text(t.rules_hint_name),
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(t.rules_field_process)
                        .small()
                        .color(palette.ink_secondary),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_process)
                        .desired_width(f32::INFINITY)
                        .hint_text(t.rules_hint_process),
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(t.rules_field_title)
                        .small()
                        .color(palette.ink_secondary),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_title)
                        .desired_width(f32::INFINITY)
                        .hint_text(t.rules_hint_title),
                );
                if let Some(hint) = &state.source_title_hint {
                    ui.label(
                        egui::RichText::new(hint)
                            .small()
                            .color(palette.ink_secondary),
                    );
                }
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(t.rules_field_side_size)
                        .small()
                        .color(palette.ink_secondary),
                );
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("rule_side_picker_narrow")
                        .width(92.0)
                        .selected_text(side_label(lang, state.new_side))
                        .show_ui(ui, |ui| {
                            for side in [
                                AnchorSide::Left,
                                AnchorSide::Right,
                                AnchorSide::Top,
                                AnchorSide::Bottom,
                            ] {
                                ui.selectable_value(
                                    &mut state.new_side,
                                    side,
                                    side_label(lang, side),
                                );
                            }
                        });
                    let mut pct = state.new_size_percent.clamp(15, 70) as i32;
                    if ui
                        .add(egui::Slider::new(&mut pct, 15..=70).suffix("%"))
                        .changed()
                    {
                        state.new_size_percent = pct as u8;
                    }
                });
            }

            if let Some(err) = &state.form_error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(err).small().color(palette.error));
            }

            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut state.new_enabled, t.rules_checkbox_enabled);
                if state.editing_index.is_some() && ui.button(t.btn_cancel_editing).clicked() {
                    *state = RulesTabState::new();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let add_btn = egui::Button::new(
                        egui::RichText::new(if state.editing_index.is_some() {
                            t.btn_save_changes
                        } else {
                            t.btn_add_rule
                        })
                        .color(palette.ink_button_on_accent)
                        .strong(),
                    )
                    .fill(palette.accent_anchor)
                    .rounding(Rounding::same(5.0));
                    if ui.add(add_btn).clicked() {
                        let proc_trimmed = state.new_process.trim();
                        if proc_trimmed.is_empty() {
                            state.form_error = Some(t.rules_err_process_required.to_string());
                        } else {
                            let name = if state.new_name.trim().is_empty() {
                                proc_trimmed.trim_end_matches(".exe").to_string()
                            } else {
                                state.new_name.trim().to_string()
                            };
                            let title_contains = if state.new_title.trim().is_empty() {
                                None
                            } else {
                                Some(state.new_title.trim().to_string())
                            };
                            let rule = AutoRule {
                                name,
                                process: proc_trimmed.to_string(),
                                title_contains,
                                side: state.new_side,
                                size_percent: state.new_size_percent.clamp(15, 70),
                                enabled: state.new_enabled,
                            };
                            if let Some(idx) = state.editing_index.take() {
                                cfg.rules[idx] = rule;
                            } else {
                                cfg.rules.push(rule);
                            }
                            state.new_name.clear();
                            state.new_process.clear();
                            state.new_title.clear();
                            state.source_title_hint = None;
                            state.form_error = None;
                            changed = true;
                        }
                    }
                });
            });
        });

    changed
}

/// Renders the Window Filter (Ignore List / Whitelist) page and returns `true` if modified.
pub fn render_filter_tab(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    cfg: &mut AppConfig,
    snapshot: &EngineSnapshot,
    state: &mut RulesTabState,
) -> bool {
    let mut changed = false;
    let t = tr(cfg.general.language);

    ui.label(
        egui::RichText::new(t.filter_title)
            .size(28.0)
            .strong()
            .color(palette.ink_primary),
    );
    ui.label(egui::RichText::new(t.filter_subtitle).color(palette.ink_secondary));
    ui.add_space(10.0);

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(t.filter_mode_title)
                    .strong()
                    .color(palette.ink_primary),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .radio_value(
                        &mut cfg.general.manage_mode,
                        ManageMode::AllExceptIgnored,
                        t.filter_mode_ignored,
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .radio_value(
                        &mut cfg.general.manage_mode,
                        ManageMode::OnlyWhitelisted,
                        t.filter_mode_whitelist,
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        });

    ui.add_space(12.0);

    let is_whitelist = cfg.general.manage_mode == ManageMode::OnlyWhitelisted;
    let active_list = if is_whitelist {
        &mut cfg.whitelist.processes
    } else {
        &mut cfg.ignore.processes
    };
    let list_title = if is_whitelist {
        t.filter_list_whitelist
    } else {
        t.filter_list_ignored
    };

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(list_title)
                    .strong()
                    .color(palette.ink_primary),
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let input_resp = ui.add(
                    egui::TextEdit::singleline(&mut state.new_filter_process)
                        .desired_width(220.0)
                        .hint_text(t.filter_hint_process),
                );
                let enter_submitted =
                    input_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button(t.btn_add_process).clicked() || enter_submitted {
                    let proc_name = normalize_process_input(&state.new_filter_process);
                    if !proc_name.is_empty()
                        && !active_list
                            .iter()
                            .any(|p| p.eq_ignore_ascii_case(&proc_name))
                    {
                        active_list.push(proc_name);
                        state.new_filter_process.clear();
                        changed = true;
                    }
                }
            });

            if !snapshot.open_windows.is_empty() {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(t.filter_quick_add)
                            .small()
                            .color(palette.ink_secondary),
                    );
                    let mut shown = Vec::new();
                    for win in &snapshot.open_windows {
                        if !shown
                            .iter()
                            .any(|s: &String| s.eq_ignore_ascii_case(&win.process_name))
                            && !active_list
                                .iter()
                                .any(|p| p.eq_ignore_ascii_case(&win.process_name))
                        {
                            shown.push(win.process_name.clone());
                            if ui.small_button(format!("+ {}", win.process_name)).clicked() {
                                active_list.push(win.process_name.clone());
                                changed = true;
                            }
                            if shown.len() >= 6 {
                                break;
                            }
                        }
                    }
                });
            }

            ui.add_space(10.0);
            if active_list.is_empty() {
                ui.label(egui::RichText::new(t.filter_empty).color(palette.ink_secondary));
            } else {
                let mut remove_idx = None;
                for (idx, proc_name) in active_list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(proc_name).monospace());
                        if ui.small_button(t.btn_remove).clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some(idx) = remove_idx {
                    active_list.remove(idx);
                    changed = true;
                }
            }
        });

    changed
}

pub fn normalize_process_input(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        String::new()
    } else if !trimmed.contains('.') {
        format!("{trimmed}.exe")
    } else {
        trimmed.to_string()
    }
}
