#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use global_hotkey::GlobalHotKeyEvent;
use pinflow::config::{AppConfig, ThemeMode};
use pinflow::engine::LayoutCoordinator;
use pinflow::icon::generate_rgba_icon;
use pinflow::osd::OsdController;
use pinflow::state::{EngineCommand, EngineSnapshot};
use pinflow::tray::TrayController;
use pinflow::ui::app::{PinFlowApp, UiSignal};
use pinflow::ui::theme::resolved_theme_mode;
use pinflow::win32::dwm::init_dpi_awareness;
use pinflow::win32::hook::WinEventHookHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, OnceLock, RwLock};
use std::thread;

fn main() {
    init_dpi_awareness();
    let _instance = match pinflow::lifecycle::InstanceGuard::acquire() {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::*;
                if let Ok(hwnd) =
                    FindWindowW(None, windows::core::w!("PinFlow: Settings & Live Layout"))
                {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            return;
        }
        Err(err) => {
            eprintln!("{err}");
            return;
        }
    };

    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .try_init();

    let args: Vec<String> = std::env::args().collect();
    let config_path = args
        .windows(2)
        .find(|pair| pair[0] == "--config")
        .map(|pair| std::path::PathBuf::from(&pair[1]))
        .unwrap_or_else(AppConfig::default_path);
    let (cfg, initial_config_error) = match AppConfig::load_or_create(&config_path) {
        Ok((c, _created)) => (c, None),
        Err(err) => (AppConfig::default(), Some(err)),
    };

    let config = Arc::new(RwLock::new(cfg));
    let snapshot = Arc::new(RwLock::new(EngineSnapshot::default()));
    let egui_ctx_slot: Arc<OnceLock<egui::Context>> = Arc::new(OnceLock::new());
    let tray_hwnd_slot: Arc<OnceLock<isize>> = Arc::new(OnceLock::new());
    let allow_close = Arc::new(AtomicBool::new(false));

    let (engine_tx, engine_rx) = mpsc::channel::<EngineCommand>();
    let (ui_tx, ui_rx) = mpsc::channel::<UiSignal>();

    let wake_ui =
        |slot: &Arc<OnceLock<egui::Context>>, tx: &mpsc::Sender<UiSignal>, sig: UiSignal| {
            let _ = tx.send(sig);
            if let Some(ctx) = slot.get() {
                ctx.request_repaint();
            }
        };

    {
        let ui_tx = ui_tx.clone();
        let slot = Arc::clone(&egui_ctx_slot);
        thread::Builder::new()
            .name("pinflow-hotkey-bridge".to_string())
            .spawn(move || {
                let rx = GlobalHotKeyEvent::receiver();
                while let Ok(ev) = rx.recv() {
                    if ev.state == global_hotkey::HotKeyState::Pressed {
                        wake_ui(&slot, &ui_tx, UiSignal::HotkeyId(ev.id));
                    }
                }
            })
            .expect("spawn hotkey bridge");
    }

    let engine_thread = {
        let config = Arc::clone(&config);
        let snapshot = Arc::clone(&snapshot);
        let slot = Arc::clone(&egui_ctx_slot);
        let tray_slot = Arc::clone(&tray_hwnd_slot);
        let ui_tx = ui_tx.clone();
        thread::Builder::new()
            .name("pinflow-engine".to_string())
            .spawn(move || {
                let osd = OsdController::start();
                let mut coordinator =
                    LayoutCoordinator::new(Arc::clone(&config), Arc::clone(&snapshot));
                coordinator.refresh_snapshot_only();
                TrayController::notify_slot(&tray_slot);
                if let Some(ctx) = slot.get() {
                    ctx.request_repaint();
                }

                while let Ok(cmd) = engine_rx.recv() {
                    let is_hotkey = matches!(&cmd, EngineCommand::HotkeyTriggered(_));
                    match cmd {
                        EngineCommand::Quit => break,
                        EngineCommand::ShowSettings => {
                            let _ = ui_tx.send(UiSignal::ShowSettings);
                            if let Some(ctx) = slot.get() {
                                ctx.request_repaint();
                            }
                        }
                        other => {
                            if coordinator.handle_command(other) {
                                TrayController::notify_slot(&tray_slot);
                                if is_hotkey {
                                    let (show_osd, dark) = config
                                        .read()
                                        .map(|c| {
                                            (
                                                c.general.show_osd,
                                                resolved_theme_mode(c.general.theme)
                                                    == ThemeMode::Dark,
                                            )
                                        })
                                        .unwrap_or((true, false));
                                    if show_osd {
                                        if let Ok(snap) = snapshot.read() {
                                            let (msg, is_err) = if let Some(err) = &snap.last_error {
                                                (err.clone(), true)
                                            } else {
                                                (snap.status_message.clone(), false)
                                            };
                                            osd.show(msg, is_err, dark);
                                        }
                                    }
                                }
                                let _ = ui_tx.send(UiSignal::SnapshotUpdated);
                                if let Some(ctx) = slot.get() {
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }
                }
                osd.stop();
            })
            .expect("spawn engine thread")
    };

    let hook_handle = WinEventHookHandle::start(engine_tx.clone());

    let (rgba, icon_w, icon_h) = generate_rgba_icon(false);
    let start_in_tray = std::env::args().any(|arg| arg == "--tray");
    let viewport = egui::ViewportBuilder::default()
        .with_visible(!start_in_tray)
        .with_title("PinFlow: Settings & Live Layout")
        .with_inner_size([940.0, 680.0])
        .with_min_inner_size([680.0, 520.0])
        .with_icon(Arc::new(egui::IconData {
            rgba,
            width: icon_w,
            height: icon_h,
        }));

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let allow_close_ui = Arc::clone(&allow_close);
    let ui_tx_ui = ui_tx.clone();
    let shutdown_tx = engine_tx.clone();
    let run_res = eframe::run_native(
        "PinFlow",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(PinFlowApp::new(
                cc,
                egui_ctx_slot,
                tray_hwnd_slot,
                config_path,
                config,
                snapshot,
                engine_tx,
                ui_tx_ui,
                ui_rx,
                initial_config_error,
                allow_close_ui,
            )))
        }),
    );

    allow_close.store(true, Ordering::SeqCst);
    hook_handle.stop();
    let _ = shutdown_tx.send(EngineCommand::Quit);
    let _ = engine_thread.join();

    if let Err(err) = run_res {
        tracing::error!("eframe exited with error: {err}");
    }
}
