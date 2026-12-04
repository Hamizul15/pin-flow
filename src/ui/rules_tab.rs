use crate::config::{AnchorSide, AppConfig, AutoRule, ManageMode};
use crate::state::EngineSnapshot;
use crate::ui::theme::ThemePalette;
use egui::{Rounding, Stroke};

#[derive(Default)]
pub struct RulesTabState {
    pub new_name: String,
    pub new_process: String,
    pub new_title: String,
    pub new_side: AnchorSide,
    pub new_size_percent: u8,
    pub form_error: Option<String>,
    pub new_filter_process: String,
    pub selected_running_proc: usize,
}

impl RulesTabState {
    pub fn new() -> Self {
        Self {
            new_name: String::new(),
            new_process: String::new(),
            new_title: String::new(),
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

    ui.label(
        egui::RichText::new("Auto rules")
            .size(28.0)
            .strong()
            .color(palette.ink_primary),
    );
    ui.label(
        egui::RichText::new(
            "Automatically pin matching windows when they open or change title.",
        )
        .color(palette.ink_secondary),
    );
    ui.add_space(10.0);

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("Configured Rules")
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
                            egui::RichText::new(
                                "No auto-rules configured yet. Create a rule below or save one from Quick Pin.",
                            )
                            .color(palette.ink_secondary),
                        );
                    });
            } else {
                let mut remove_idx: Option<usize> = None;
                for (idx, rule) in cfg.rules.iter_mut().enumerate() {
                    let live_matches = snapshot
                        .open_windows
                        .iter()
                        .any(|w| rule.matches(&w.process_name, &w.title));

                    egui::Frame::none()
                        .fill(palette.surface_recessed)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if live_matches && rule.enabled {
                                palette.accent_anchor
                            } else {
                                palette.border
                            },
                        ))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui.checkbox(&mut rule.enabled, "").changed() {
                                    changed = true;
                                }
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(if rule.name.is_empty() {
                                                &rule.process
                                            } else {
                                                &rule.name
                                            })
                                            .strong()
                                            .color(palette.ink_primary),
                                        );
                                        if live_matches && rule.enabled {
                                            ui.label(
                                                egui::RichText::new("Matched Live")
                                                    .small()
                                                    .strong()
                                                    .color(palette.status_active),
                                            );
                                        }
                                    });
                                    let title_part = rule
                                        .title_contains
                                        .as_deref()
                                        .filter(|s| !s.is_empty())
                                        .map(|s| format!("title contains \"{s}\""))
                                        .unwrap_or_else(|| "any title".to_string());
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} | {}",
                                            rule.process, title_part
                                        ))
                                        .monospace()
                                        .small()
                                        .color(palette.ink_secondary),
                                    );
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Delete").clicked() {
                                            remove_idx = Some(idx);
                                        }
                                        let mut pct = rule.size_percent as i32;
                                        if ui
                                            .add(egui::Slider::new(&mut pct, 15..=70).suffix("%"))
                                            .changed()
                                        {
                                            rule.size_percent = pct as u8;
                                            changed = true;
                                        }
                                        if ui
                                            .selectable_label(rule.side == AnchorSide::Right, "Right")
                                            .clicked()
                                        {
                                            rule.side = AnchorSide::Right;
                                            changed = true;
                                        }
                                        if ui
                                            .selectable_label(rule.side == AnchorSide::Left, "Left")
                                            .clicked()
                                        {
                                            rule.side = AnchorSide::Left;
                                            changed = true;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }

                if let Some(idx) = remove_idx {
                    cfg.rules.remove(idx);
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
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Create Auto-Rule")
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
                                        if state.new_name.trim().is_empty() {
                                            state.new_name = w
                                                .process_name
                                                .trim_end_matches(".exe")
                                                .to_string();
                                        }
                                    }
                                }
                            });
                        ui.label(
                            egui::RichText::new("Fill from open window:")
                                .small()
                                .color(palette.ink_secondary),
                        );
                    });
                }
            });
            ui.add_space(10.0);

            egui::Grid::new("new_rule_form")
                .num_columns(2)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Rule Name");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_name)
                            .desired_width(240.0)
                            .hint_text("e.g. WhatsApp Call"),
                    );
                    ui.end_row();

                    ui.label("Process (.exe)");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_process)
                            .desired_width(240.0)
                            .hint_text("e.g. WhatsApp.exe"),
                    );
                    ui.end_row();

                    ui.label("Title Contains");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_title)
                            .desired_width(240.0)
                            .hint_text("Optional substring, e.g. Call"),
                    );
                    ui.end_row();

                    ui.label("Anchor Side & Width");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut state.new_side, AnchorSide::Left, "Left");
                        ui.radio_value(&mut state.new_side, AnchorSide::Right, "Right");
                        ui.add_space(10.0);
                        let mut pct = state.new_size_percent.clamp(15, 70) as i32;
                        if ui
                            .add(egui::Slider::new(&mut pct, 15..=70).suffix("%"))
                            .changed()
                        {
                            state.new_size_percent = pct as u8;
                        }
                    });
                    ui.end_row();
                });

            if let Some(err) = &state.form_error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(err).small().color(palette.error));
            }

            ui.add_space(10.0);
            let add_btn = egui::Button::new(
                egui::RichText::new("Add Auto-Rule").color(palette.ink_button_on_accent),
            )
            .fill(palette.accent_anchor)
            .rounding(Rounding::same(5.0));
            if ui.add(add_btn).clicked() {
                let proc_trimmed = state.new_process.trim();
                if proc_trimmed.is_empty() {
                    state.form_error = Some(
                        "Process executable name is required (for example WhatsApp.exe)."
                            .to_string(),
                    );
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
                    cfg.rules.push(AutoRule {
                        name,
                        process: proc_trimmed.to_string(),
                        title_contains,
                        side: state.new_side,
                        size_percent: state.new_size_percent.clamp(15, 70),
                        enabled: true,
                    });
                    state.new_name.clear();
                    state.new_process.clear();
                    state.new_title.clear();
                    state.form_error = None;
                    changed = true;
                }
            }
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

    ui.label(
        egui::RichText::new("Window filter")
            .size(28.0)
            .strong()
            .color(palette.ink_primary),
    );
    ui.label(
        egui::RichText::new(
            "Choose which applications are automatically tiled in the remaining workspace.",
        )
        .color(palette.ink_secondary),
    );
    ui.add_space(10.0);

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("Remaining-Space Management Mode")
                    .strong()
                    .color(palette.ink_primary),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .radio_value(
                        &mut cfg.general.manage_mode,
                        ManageMode::AllExceptIgnored,
                        "Tile all open windows except Ignored list",
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .radio_value(
                        &mut cfg.general.manage_mode,
                        ManageMode::OnlyWhitelisted,
                        "Tile only Whitelisted apps",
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
        "Whitelisted Processes (Auto-Tiled in Remaining Space)"
    } else {
        "Ignored Processes (Excluded from Remaining-Space Tiling)"
    };

    egui::Frame::none()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(list_title)
                    .strong()
                    .color(palette.ink_primary),
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_filter_process)
                        .desired_width(220.0)
                        .hint_text("Process executable, e.g. Taskmgr.exe"),
                );
                if ui.button("Add Process").clicked() {
                    let proc_name = state.new_filter_process.trim();
                    if !proc_name.is_empty()
                        && !active_list
                            .iter()
                            .any(|p| p.eq_ignore_ascii_case(proc_name))
                    {
                        active_list.push(proc_name.to_string());
                        state.new_filter_process.clear();
                        changed = true;
                    }
                }
            });

            if !snapshot.open_windows.is_empty() {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("Quick add running:")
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
                ui.label(
                    egui::RichText::new("This list is currently empty. Add a process name above.")
                        .color(palette.ink_secondary),
                );
            } else {
                let mut remove_idx = None;
                for (idx, proc_name) in active_list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(proc_name).monospace());
                        if ui.small_button("Remove").clicked() {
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
