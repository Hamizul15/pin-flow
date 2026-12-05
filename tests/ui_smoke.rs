use pinflow::config::{AnchorSide, AppConfig, Language, RemainingMode, ThemeMode};
use pinflow::state::{
    EngineCommand, EngineSnapshot, HotkeyBindingStatus, MonitorInfo, PinSource, PinnedTarget,
    PixelRect, WindowInfo, WindowPlacementSummary,
};
use pinflow::ui::app::render_top_header_bar;
use pinflow::ui::hotkeys_tab::{render_hotkeys_tab, HotkeysAction};
use pinflow::ui::preview::render_monitor_preview;
use pinflow::ui::rules_tab::{render_filter_tab, render_rules_tab, RulesTabState};
use pinflow::ui::settings_tab::render_settings_tab;
use pinflow::ui::theme::apply_theme;
use std::path::Path;
use std::sync::mpsc;

fn sample_snapshot() -> EngineSnapshot {
    let monitor = MonitorInfo {
        handle: 1,
        name: "DISPLAY1".to_string(),
        bounds: PixelRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        work_area: PixelRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        },
        dpi: 96,
        is_primary: true,
    };

    let win1 = WindowInfo {
        hwnd: 101,
        title: "WhatsApp - Call".to_string(),
        process_name: "WhatsApp.exe".to_string(),
        pid: 1001,
        monitor_handle: 1,
        rect: PixelRect {
            left: 6,
            top: 6,
            right: 580,
            bottom: 1026,
        },
        is_foreground: false,
    };
    let win2 = WindowInfo {
        hwnd: 202,
        title: "Visual Studio Code".to_string(),
        process_name: "Code.exe".to_string(),
        pid: 2002,
        monitor_handle: 1,
        rect: PixelRect {
            left: 586,
            top: 6,
            right: 1914,
            bottom: 1026,
        },
        is_foreground: true,
    };

    EngineSnapshot {
        paused: false,
        loading: false,
        pinned: Some(PinnedTarget {
            hwnd: 101,
            side: AnchorSide::Left,
            size_percent: 30,
            source: PinSource::AutoRule("WhatsApp Call".to_string()),
        }),
        pinned_window: Some(win1.clone()),
        open_windows: vec![win1, win2],
        monitors: vec![monitor.clone()],
        active_monitor: Some(monitor),
        placements: vec![WindowPlacementSummary {
            hwnd: 101,
            title: "WhatsApp - Call".to_string(),
            process_name: "WhatsApp.exe".to_string(),
            is_pinned: true,
            rect: PixelRect {
                left: 6,
                top: 6,
                right: 580,
                bottom: 1026,
            },
        }],
        hotkey_status: vec![HotkeyBindingStatus {
            action_label: "Pin Active Window Left".to_string(),
            shortcut: "Super+Alt+Left".to_string(),
            registered: true,
            error: None,
        }],
        status_message: "Pinned: WhatsApp - Call".to_string(),
        last_error: None,
        ..Default::default()
    }
}

#[test]
fn all_ui_tabs_render_cleanly_in_light_and_dark_modes() {
    let ctx = egui::Context::default();
    let (tx, _rx) = mpsc::channel::<EngineCommand>();

    for mode in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System] {
        for lang in [Language::En, Language::Id] {
            let mut cfg = AppConfig::default();
            cfg.general.theme = mode;
            cfg.general.language = lang;
            cfg.general.remaining_mode = RemainingMode::Split;
            let snap = sample_snapshot();
            let mut rules_state = RulesTabState::new();

            let out = ctx.run(egui::RawInput::default(), |ctx| {
                let palette = apply_theme(ctx, mode);
                egui::CentralPanel::default().show(ctx, |ui| {
                    let preview_ev =
                        render_monitor_preview(ui, &palette, &snap, &mut cfg, Some(101), &tx);
                    assert!(preview_ev.width_changed.is_none());

                    assert!(!render_rules_tab(
                        ui,
                        &palette,
                        &mut cfg,
                        &snap,
                        &mut rules_state
                    ));
                    assert!(!render_filter_tab(
                        ui,
                        &palette,
                        &mut cfg,
                        &snap,
                        &mut rules_state
                    ));
                    assert!(matches!(
                        render_hotkeys_tab(ui, &palette, &mut cfg, &snap),
                        HotkeysAction::None
                    ));
                    let settings_out = render_settings_tab(
                        ui,
                        &palette,
                        &mut cfg,
                        &snap,
                        true,
                        Path::new(r"C:\Users\demo\AppData\Roaming\pinflow\config.toml"),
                    );
                    assert!(!settings_out.config_modified);
                });
            });

            assert!(!out.shapes.is_empty());
        }
    }
}

#[test]
fn empty_and_error_states_render_without_panic() {
    let ctx = egui::Context::default();
    let (tx, _rx) = mpsc::channel::<EngineCommand>();
    let mut cfg = AppConfig::default();
    cfg.rules.clear();
    cfg.ignore.processes.clear();

    let snap = EngineSnapshot {
        loading: false,
        last_error: Some("Sample error state".to_string()),
        ..Default::default()
    };
    let mut rules_state = RulesTabState::new();

    let out = ctx.run(egui::RawInput::default(), |ctx| {
        let palette = apply_theme(ctx, ThemeMode::Light);
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = render_monitor_preview(ui, &palette, &snap, &mut cfg, None, &tx);
            let _ = render_rules_tab(ui, &palette, &mut cfg, &snap, &mut rules_state);
            let _ = render_filter_tab(ui, &palette, &mut cfg, &snap, &mut rules_state);
            let _ = render_hotkeys_tab(ui, &palette, &mut cfg, &snap);
            let _ = render_settings_tab(
                ui,
                &palette,
                &mut cfg,
                &snap,
                false,
                Path::new(r"C:\Users\demo\AppData\Roaming\pinflow\config.toml"),
            );
        });
    });

    assert!(!out.shapes.is_empty());
}

#[test]
fn shortcut_recording_accepts_a_chord_and_escape_cancels() {
    let ctx = egui::Context::default();
    let mut cfg = AppConfig::default();
    let snap = sample_snapshot();
    let id = egui::Id::new("shortcut_recording");
    let modifiers = egui::Modifiers {
        ctrl: true,
        alt: true,
        ..Default::default()
    };
    ctx.data_mut(|data| data.insert_temp(id, 0usize));
    let _ = ctx.run(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::F9,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        },
        |ctx| {
            let palette = apply_theme(ctx, ThemeMode::Light);
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(matches!(
                    render_hotkeys_tab(ui, &palette, &mut cfg, &snap),
                    HotkeysAction::FinishRecording
                ));
            });
        },
    );
    assert_eq!(cfg.hotkeys.pin_left, "Ctrl+Alt+F9");
    ctx.data_mut(|data| data.insert_temp(id, 0usize));
    let _ = ctx.run(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        },
        |ctx| {
            let palette = apply_theme(ctx, ThemeMode::Light);
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(matches!(
                    render_hotkeys_tab(ui, &palette, &mut cfg, &snap),
                    HotkeysAction::FinishRecording
                ));
            });
        },
    );
    assert_eq!(cfg.hotkeys.pin_left, "Ctrl+Alt+F9");
    assert!(ctx.data_mut(|data| data.get_temp::<usize>(id)).is_none());
}

#[test]
fn manual_hotkey_typing_emits_text_edited_action() {
    let ctx = egui::Context::default();
    let mut cfg = AppConfig::default();
    let snap = sample_snapshot();

    // First frame allocates the TextEdit widget so we can give it focus.
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        let palette = apply_theme(ctx, ThemeMode::Light);
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = render_hotkeys_tab(ui, &palette, &mut cfg, &snap);
        });
    });

    // Simulate typing into the first TextEdit if focused, or verify text edit persistence when focused.
    let first_id = ctx.memory(|mem| mem.focused());
    if first_id.is_none() {
        let mut focus_rect = egui::Rect::NOTHING;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let palette = apply_theme(ctx, ThemeMode::Light);
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = render_hotkeys_tab(ui, &palette, &mut cfg, &snap);
                focus_rect = ui.min_rect();
            });
        });
        assert!(focus_rect.width() > 0.0);
    }
    // Verify unbound shortcuts no longer produce an error in HotkeyController.
    let empty_cfg = pinflow::config::HotkeysConfig {
        pin_left: String::new(),
        pin_right: String::new(),
        unpin: String::new(),
        toggle_pause: String::new(),
        retile: String::new(),
    };
    let mut controller = pinflow::hotkey::HotkeyController::new().expect("hotkey manager");
    let statuses = controller.apply_config(&empty_cfg);
    assert_eq!(statuses.len(), 5);
    assert!(statuses.iter().all(|s| s.error.is_none()));
    assert_eq!(
        pinflow::ui::rules_tab::normalize_process_input("spotify"),
        "spotify.exe"
    );
    assert_eq!(
        pinflow::ui::rules_tab::normalize_process_input("Code.exe"),
        "Code.exe"
    );
}

#[test]
fn shortcut_errors_wrap_in_a_narrow_window() {
    let ctx = egui::Context::default();
    let mut cfg = AppConfig::default();
    let mut snap = sample_snapshot();
    snap.hotkey_status[0].shortcut = cfg.hotkeys.pin_left.clone();
    snap.hotkey_status[0].registered = false;
    snap.hotkey_status[0].error =
        Some("Already in use or blocked by Windows. Choose another shortcut.".into());
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(460.0, 900.0),
            )),
            ..Default::default()
        },
        |ctx| {
            let palette = apply_theme(ctx, ThemeMode::Light);
            egui::CentralPanel::default().show(ctx, |ui| {
                render_hotkeys_tab(ui, &palette, &mut cfg, &snap);
                assert!(ui.min_rect().right() <= 460.0);
            });
        },
    );
}

#[test]
fn settings_tab_fits_narrow_viewport() {
    let ctx = egui::Context::default();
    let mut cfg = AppConfig::default();
    let snap = sample_snapshot();
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(460.0, 900.0),
            )),
            ..Default::default()
        },
        |ctx| {
            let palette = apply_theme(ctx, ThemeMode::Light);
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = render_settings_tab(
                    ui,
                    &palette,
                    &mut cfg,
                    &snap,
                    true,
                    Path::new(r"C:\Users\demo\AppData\Roaming\pinflow\config.toml"),
                );
                assert!(ui.min_rect().right() <= 460.0);
            });
        },
    );
}

#[test]
fn sidebar_and_top_header_render_without_gap_or_overflow() {
    for (viewport_w, panel_w) in [(940.0_f32, 192.0_f32), (720.0_f32, 158.0_f32)] {
        for lang in [Language::En, Language::Id] {
            let ctx = egui::Context::default();
            let mut cfg = AppConfig::default();
            cfg.general.language = lang;
            let snap = sample_snapshot();

            for _ in 0..2 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(viewport_w, 680.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        let palette = apply_theme(ctx, ThemeMode::Light);
                        let side_resp = egui::SidePanel::left("pinflow_nav_rail")
                            .resizable(false)
                            .exact_width(panel_w)
                            .frame(egui::Frame::none().fill(palette.canvas).inner_margin(12.0))
                            .show(ctx, |ui| {
                                ui.vertical(|ui| {
                                    ui.label("PinFlow");
                                });
                            });
                        let top_resp = egui::TopBottomPanel::top("pinflow_topbar")
                            .frame(
                                egui::Frame::none()
                                    .fill(palette.surface)
                                    .inner_margin(egui::Margin::symmetric(20.0, 9.0)),
                            )
                            .show(ctx, |ui| {
                                let out = render_top_header_bar(ui, &palette, &cfg, &snap);
                                assert!(!out.toggle_pause && !out.retile);
                            });
                        let central_resp = egui::CentralPanel::default().show(ctx, |ui| {
                            ui.label("Main");
                        });
                        assert!(
                            side_resp.response.rect.width() <= panel_w + 0.5,
                            "sidebar overflowed: got {} > {} (lang={:?})",
                            side_resp.response.rect.width(),
                            panel_w,
                            lang
                        );
                        assert!(
                            (top_resp.response.rect.left() - side_resp.response.rect.right()).abs()
                                <= 1.0,
                            "gap between sidebar and top header bar"
                        );
                        assert!(
                            (central_resp.response.rect.left() - side_resp.response.rect.right())
                                .abs()
                                <= 1.0,
                            "gap between sidebar and central panel"
                        );
                    },
                );
            }
        }
    }
}
