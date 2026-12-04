use crate::config::{AppConfig, HotkeysConfig};
use crate::hotkey::parse_hotkey;
use crate::state::EngineSnapshot;
use crate::ui::theme::ThemePalette;
use egui::{Rounding, Stroke};

pub enum HotkeysAction {
    None,
    ApplyHotkeys,
    ResetDefaults,
    SuspendRecording,
    FinishRecording,
}

pub fn render_hotkeys_tab(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    cfg: &mut AppConfig,
    snapshot: &EngineSnapshot,
) -> HotkeysAction {
    let mut action = HotkeysAction::None;
    let record_id = egui::Id::new("shortcut_recording");
    let mut recording = ui.ctx().data_mut(|d| d.get_temp::<usize>(record_id));
    if let Some(idx) = recording {
        let key = ui.input(|i| {
            i.events.iter().find_map(|event| {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = event
                {
                    Some((*key, *modifiers))
                } else {
                    None
                }
            })
        });
        if let Some((key, modifiers)) = key {
            if key == egui::Key::Escape {
                recording = None;
                action = HotkeysAction::FinishRecording;
            } else {
                let mut parts = Vec::new();
                // egui does not expose the Windows modifier, so query it while recording.
                let win_down = unsafe {
                    windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x5B) < 0
                        || windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x5C) < 0
                };
                if win_down {
                    parts.push("Super".to_string());
                }
                if modifiers.ctrl {
                    parts.push("Ctrl".to_string());
                }
                if modifiers.alt {
                    parts.push("Alt".to_string());
                }
                if modifiers.shift {
                    parts.push("Shift".to_string());
                }
                if win_down || modifiers.ctrl || modifiers.alt {
                    parts.push(key.name().to_string());
                    let shortcut = parts.join("+");
                    if parse_hotkey(&shortcut).is_ok() {
                        let fields = [
                            &mut cfg.hotkeys.pin_left,
                            &mut cfg.hotkeys.pin_right,
                            &mut cfg.hotkeys.unpin,
                            &mut cfg.hotkeys.toggle_pause,
                            &mut cfg.hotkeys.retile,
                        ];
                        *fields.into_iter().nth(idx).unwrap() = shortcut;
                        recording = None;
                        action = HotkeysAction::FinishRecording;
                    }
                }
            }
        }
    }
    ui.ctx().data_mut(|d| {
        d.remove::<usize>(record_id);
        if let Some(idx) = recording {
            d.insert_temp(record_id, idx);
        }
    });

    ui.label(
        egui::RichText::new("Shortcuts")
            .size(28.0)
            .strong()
            .color(palette.ink_primary),
    );
    ui.label(
        egui::RichText::new(
            "Record a shortcut using Ctrl, Alt, or Win with a key. Press Escape to cancel. Super means the Windows key.",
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
            ui.set_width(ui.available_width());
            let rows: [(&str, &mut String, usize); 5] = [
                ("Pin Active Window Left", &mut cfg.hotkeys.pin_left, 0),
                ("Pin Active Window Right", &mut cfg.hotkeys.pin_right, 1),
                ("Unpin Active Anchor", &mut cfg.hotkeys.unpin, 2),
                (
                    "Pause / Resume Auto-Layout",
                    &mut cfg.hotkeys.toggle_pause,
                    3,
                ),
                ("Re-tile All Windows", &mut cfg.hotkeys.retile, 4),
            ];

            for (label, field, idx) in rows {
                ui.label(
                    egui::RichText::new(label)
                        .strong()
                        .color(palette.ink_primary),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled(
                        recording.is_none(),
                        egui::TextEdit::singleline(field)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(170.0),
                    );
                    if ui
                        .add_enabled(recording.is_none(), egui::Button::new("Record"))
                        .clicked()
                    {
                        ui.ctx().data_mut(|d| d.insert_temp(record_id, idx));
                        action = HotkeysAction::SuspendRecording;
                    }
                    if recording == Some(idx) {
                        ui.label("Press a shortcut…");
                    }
                });

                let parse_check = parse_hotkey(field.trim());
                let status = snapshot.hotkey_status.get(idx);
                match (parse_check, status) {
                    (Err(err), _) => {
                        ui.label(egui::RichText::new(err).small().color(palette.error));
                    }
                    (Ok(_), Some(st)) if st.registered && st.shortcut == field.trim() => {
                        ui.label(
                            egui::RichText::new("Registered")
                                .small()
                                .strong()
                                .color(palette.status_active),
                        );
                    }
                    (Ok(_), Some(st)) if !st.registered && st.shortcut == field.trim() => {
                        let msg = st.error.as_deref().unwrap_or("Failed to register");
                        ui.label(egui::RichText::new(msg).small().color(palette.error));
                    }
                    (Ok(_), _) => {
                        ui.label(
                            egui::RichText::new("Pending Apply")
                                .small()
                                .color(palette.ink_secondary),
                        );
                    }
                }
                ui.add_space(8.0);
                ui.separator();
            }

            ui.add_space(14.0);
            ui.add_enabled_ui(recording.is_none(), |ui| {
                ui.horizontal(|ui| {
                    let apply_btn = egui::Button::new(
                        egui::RichText::new("Apply Shortcuts").color(palette.ink_button_on_accent),
                    )
                    .fill(palette.accent_anchor)
                    .rounding(Rounding::same(5.0));
                    if ui.add(apply_btn).clicked() {
                        action = HotkeysAction::ApplyHotkeys;
                    }

                    if ui.button("Reset to Defaults").clicked() {
                        cfg.hotkeys = HotkeysConfig::default();
                        action = HotkeysAction::ResetDefaults;
                    }
                });
            });
        });

    action
}
