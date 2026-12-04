use pinflow::config::{AnchorSide, AppConfig, RemainingMode, ThemeMode};
use pinflow::state::{
    EngineCommand, EngineSnapshot, HotkeyBindingStatus, MonitorInfo, PinSource, PinnedTarget,
    PixelRect, WindowInfo, WindowPlacementSummary,
};
use pinflow::ui::hotkeys_tab::{render_hotkeys_tab, HotkeysAction};
use pinflow::ui::preview::render_monitor_preview;
use pinflow::ui::rules_tab::{render_filter_tab, render_rules_tab, RulesTabState};
use pinflow::ui::theme::apply_theme;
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

    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        let mut cfg = AppConfig::default();
        cfg.general.theme = mode;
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
            });
        });

        assert!(!out.shapes.is_empty());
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
