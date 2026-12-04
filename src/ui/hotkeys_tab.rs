use crate::config::{AppConfig, HotkeysConfig};
use crate::hotkey::parse_hotkey;
use crate::state::EngineSnapshot;
use crate::ui::theme::ThemePalette;
use egui::{Rounding, Stroke};

pub enum HotkeysAction {
    None,
    ApplyHotkeys,
    ResetDefaults,
}

pub fn render_hotkeys_tab(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    cfg: &mut AppConfig,
    snapshot: &EngineSnapshot,
) -> HotkeysAction {
    let mut action = HotkeysAction::None;

    ui.label(
        egui::RichText::new("Shortcuts")
            .size(28.0)
            .strong()
            .color(palette.ink_primary),
    );
    ui.label(
        egui::RichText::new(
            "Global hotkeys work from any focused application. Combine Super, Alt, Ctrl, or Shift with a key.",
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
            egui::Grid::new("hotkeys_grid")
                .num_columns(3)
                .spacing([16.0, 12.0])
                .striped(false)
                .show(ui, |ui| {
                    let rows: [(&str, &mut String, usize); 5] = [
                        ("Pin Active Window Left", &mut cfg.hotkeys.pin_left, 0),
                        ("Pin Active Window Right", &mut cfg.hotkeys.pin_right, 1),
                        ("Unpin Active Anchor", &mut cfg.hotkeys.unpin, 2),
                        ("Pause / Resume Auto-Layout", &mut cfg.hotkeys.toggle_pause, 3),
                        ("Re-tile All Windows", &mut cfg.hotkeys.retile, 4),
                    ];

                    for (label, field, idx) in rows {
                        ui.label(egui::RichText::new(label).color(palette.ink_primary));
                        ui.add(
                            egui::TextEdit::singleline(field)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(190.0),
                        );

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
                                let msg = st
                                    .error
                                    .as_deref()
                                    .unwrap_or("Failed to register");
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
                        ui.end_row();
                    }
                });

            ui.add_space(14.0);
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

    action
}
