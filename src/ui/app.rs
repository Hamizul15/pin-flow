use crate::config::{AnchorSide, AppConfig, AutoRule, ThemeMode};
use crate::hotkey::{command_for_hotkey_action, HotkeyController};
use crate::state::{EngineCommand, EngineSnapshot, PinSource};
use crate::tray::TrayController;
use crate::ui::hotkeys_tab::{render_hotkeys_tab, HotkeysAction};
use crate::ui::preview::render_monitor_preview;
use crate::ui::rules_tab::{render_filter_tab, render_rules_tab, RulesTabState};
use crate::ui::theme::{apply_theme, install_windows_fonts, ThemePalette};
use crate::win32::dwm::hwnd_from_isize;
use egui::{Rounding, Stroke, Vec2, ViewportCommand};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, ShowWindow,
    SW_RESTORE, SW_SHOW,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Layout,
    Rules,
    Hotkeys,
    Filter,
}

#[derive(Debug, Clone)]
pub enum UiSignal {
    ShowSettings,
    Quit,
    HotkeyId(u32),
    SnapshotUpdated,
}

pub struct PinFlowApp {
    config_path: PathBuf,
    config: Arc<RwLock<AppConfig>>,
    snapshot: Arc<RwLock<EngineSnapshot>>,
    engine_tx: Sender<EngineCommand>,
    ui_rx: Receiver<UiSignal>,
    tray: Option<TrayController>,
    hotkeys: Option<HotkeyController>,
    active_tab: ActiveTab,
    selected_window_hwnd: Option<isize>,
    rules_state: RulesTabState,
    feedback_banner: Option<(String, bool)>,
    config_error: Option<String>,
    allow_close: Arc<AtomicBool>,
    own_hwnd: Option<isize>,
    last_tray_signature: String,
    last_save_at: Instant,
    pending_config_save: bool,
}

impl PinFlowApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        egui_ctx_slot: Arc<OnceLock<egui::Context>>,
        config_path: PathBuf,
        config: Arc<RwLock<AppConfig>>,
        snapshot: Arc<RwLock<EngineSnapshot>>,
        engine_tx: Sender<EngineCommand>,
        ui_tx: Sender<UiSignal>,
        ui_rx: Receiver<UiSignal>,
        initial_config_error: Option<String>,
        allow_close: Arc<AtomicBool>,
    ) -> Self {
        let _ = egui_ctx_slot.set(cc.egui_ctx.clone());

        let theme = config
            .read()
            .map(|c| c.general.theme)
            .unwrap_or(ThemeMode::Light);
        install_windows_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, theme);

        let tray = {
            let show_tx = ui_tx.clone();
            let show_slot = Arc::clone(&egui_ctx_slot);
            let show_cb = Arc::new(move || {
                let _ = show_tx.send(UiSignal::ShowSettings);
                if let Some(ctx) = show_slot.get() {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.request_repaint();
                }
            });

            let quit_tx = ui_tx;
            let quit_slot = Arc::clone(&egui_ctx_slot);
            let quit_allow = Arc::clone(&allow_close);
            let quit_cb = Arc::new(move || {
                quit_allow.store(true, Ordering::SeqCst);
                let _ = quit_tx.send(UiSignal::Quit);
                if let Some(ctx) = quit_slot.get() {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    ctx.request_repaint();
                }
            });

            Some(TrayController::start(
                Arc::clone(&config),
                Arc::clone(&snapshot),
                engine_tx.clone(),
                show_cb,
                quit_cb,
            ))
        };

        let mut hotkeys = match HotkeyController::new() {
            Ok(h) => Some(h),
            Err(err) => {
                tracing::warn!("{err}");
                None
            }
        };

        let hotkey_statuses = if let (Some(hk), Ok(cfg)) = (hotkeys.as_mut(), config.read()) {
            hk.apply_config(&cfg.hotkeys)
        } else {
            Vec::new()
        };

        if let Ok(mut snap) = snapshot.write() {
            snap.hotkey_status = hotkey_statuses;
        }

        let own_hwnd = find_own_window_hwnd();

        Self {
            config_path,
            config,
            snapshot,
            engine_tx,
            ui_rx,
            tray,
            hotkeys,
            active_tab: ActiveTab::Layout,
            selected_window_hwnd: None,
            rules_state: RulesTabState::new(),
            feedback_banner: None,
            config_error: initial_config_error,
            allow_close,
            own_hwnd,
            last_tray_signature: String::new(),
            last_save_at: Instant::now(),
            pending_config_save: false,
        }
    }

    fn process_signals(&mut self, ctx: &egui::Context) {
        while let Ok(sig) = self.ui_rx.try_recv() {
            match sig {
                UiSignal::ShowSettings => {
                    self.reveal_window(ctx);
                }
                UiSignal::Quit => {
                    self.allow_close.store(true, Ordering::SeqCst);
                    let _ = self.engine_tx.send(EngineCommand::Quit);
                    if let Some(tray) = self.tray.take() {
                        tray.stop();
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                UiSignal::HotkeyId(id) => {
                    if let Some(hk) = &self.hotkeys {
                        if let Some(action) = hk.action_for_id(id) {
                            let _ = self.engine_tx.send(command_for_hotkey_action(action));
                        }
                    }
                }
                UiSignal::SnapshotUpdated => {}
            }
        }

        if self.own_hwnd.is_none() {
            self.own_hwnd = find_own_window_hwnd();
        }

        if let Ok(snap) = self.snapshot.read() {
            let sig = format!(
                "{}|{:?}|{}",
                snap.paused,
                snap.pinned
                    .as_ref()
                    .map(|p| (p.hwnd, p.side, p.size_percent)),
                snap.open_windows
                    .iter()
                    .take(15)
                    .map(|w| format!("{}:{}", w.hwnd, w.title))
                    .collect::<Vec<_>>()
                    .join(";")
            );
            if sig != self.last_tray_signature {
                self.last_tray_signature = sig;
                if let Some(tray) = &self.tray {
                    tray.notify_update();
                }
            }
        }
    }

    fn reveal_window(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        if let Some(raw) = self.own_hwnd {
            let hwnd = hwnd_from_isize(raw);
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        ctx.request_repaint();
    }

    fn save_config_now(&mut self, apply_to_engine: bool) {
        let save_res = if let Ok(cfg) = self.config.read() {
            cfg.save(&self.config_path)
        } else {
            Err("Failed to lock configuration.".to_string())
        };

        match save_res {
            Ok(()) => {
                self.config_error = None;
                self.pending_config_save = false;
                self.last_save_at = Instant::now();
                if apply_to_engine {
                    let _ = self.engine_tx.send(EngineCommand::ConfigChanged);
                }
            }
            Err(err) => {
                self.config_error = Some(err);
            }
        }
    }
}

impl eframe::App for PinFlowApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_signals(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close.load(Ordering::SeqCst)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.feedback_banner = None;
            self.rules_state.form_error = None;
        }

        if self.pending_config_save && self.last_save_at.elapsed() >= Duration::from_millis(250) {
            self.save_config_now(true);
        }

        let mut cfg = match self.config.read() {
            Ok(c) => c.clone(),
            Err(_) => return,
        };
        let snapshot = match self.snapshot.read() {
            Ok(s) => s.clone(),
            Err(_) => return,
        };

        let palette = apply_theme(ctx, cfg.general.theme);
        let mut config_modified = false;

        egui::SidePanel::left("pinflow_nav_rail")
            .resizable(false)
            .exact_width(if ctx.screen_rect().width() < 800.0 {
                158.0
            } else {
                192.0
            })
            .frame(egui::Frame::none().fill(palette.canvas).inner_margin(12.0))
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        paint_brand_mark(ui, &palette);
                        ui.label(egui::RichText::new("PinFlow").size(19.0).strong());
                    });
                    ui.add_space(22.0);
                    nav_rail_item(
                        ui,
                        &palette,
                        &mut self.active_tab,
                        ActiveTab::Layout,
                        "Window layout",
                    );
                    nav_rail_item(
                        ui,
                        &palette,
                        &mut self.active_tab,
                        ActiveTab::Rules,
                        &format!("Auto rules ({})", cfg.rules.len()),
                    );
                    nav_rail_item(
                        ui,
                        &palette,
                        &mut self.active_tab,
                        ActiveTab::Hotkeys,
                        "Shortcuts",
                    );
                    nav_rail_item(
                        ui,
                        &palette,
                        &mut self.active_tab,
                        ActiveTab::Filter,
                        "Window filter",
                    );

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        ui.menu_button("More options", |ui| {
                            if ui.button("Hide to tray").clicked() {
                                ui.close_menu();
                                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                            }
                            if ui
                                .add_sized(
                                    [ui.available_width(), 28.0],
                                    egui::Button::new("Exit PinFlow"),
                                )
                                .clicked()
                            {
                                self.allow_close.store(true, Ordering::SeqCst);
                                let _ = self.engine_tx.send(EngineCommand::Quit);
                                if let Some(tray) = self.tray.take() {
                                    tray.stop();
                                }
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }

                            if ui
                                .add_sized(
                                    [ui.available_width(), 28.0],
                                    egui::Button::new("Reload settings"),
                                )
                                .clicked()
                            {
                                ui.close_menu();
                                match AppConfig::load_or_create(&self.config_path) {
                                    Ok((reloaded, _)) => {
                                        if let Ok(mut guard) = self.config.write() {
                                            *guard = reloaded;
                                        }
                                        self.config_error = None;
                                        self.feedback_banner = Some((
                                            "Configuration reloaded from disk.".to_string(),
                                            false,
                                        ));
                                        let _ = self.engine_tx.send(EngineCommand::ConfigChanged);
                                    }
                                    Err(err) => {
                                        self.config_error = Some(err);
                                    }
                                }
                            }
                        });
                        let theme_label = match cfg.general.theme {
                            ThemeMode::Light => "Use dark theme",
                            ThemeMode::Dark => "Use light theme",
                        };
                        if ui
                            .add_sized([ui.available_width(), 28.0], egui::Button::new(theme_label))
                            .clicked()
                        {
                            cfg.general.theme = cfg.general.theme.toggled();
                            config_modified = true;
                        }

                        ui.add_space(4.0);
                        if ui
                            .add_sized(
                                [ui.available_width(), 30.0],
                                egui::Button::new("Arrange now"),
                            )
                            .clicked()
                        {
                            let _ = self.engine_tx.send(EngineCommand::Retile);
                        }
                        let pause_label = if snapshot.paused {
                            "Resume auto-layout"
                        } else {
                            "Pause auto-layout"
                        };
                        if ui
                            .add_sized([ui.available_width(), 30.0], egui::Button::new(pause_label))
                            .clicked()
                        {
                            let _ = self.engine_tx.send(EngineCommand::TogglePause);
                        }
                        let (status_text, status_color) = if snapshot.paused {
                            ("Auto-layout paused", palette.status_paused)
                        } else {
                            ("Auto-layout on", palette.status_active)
                        };
                        egui::Frame::none()
                            .fill(palette.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (dot_rect, _) = ui.allocate_exact_size(
                                        Vec2::splat(8.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(
                                        dot_rect.center(),
                                        4.0,
                                        status_color,
                                    );
                                    ui.label(
                                        egui::RichText::new(status_text)
                                            .small()
                                            .strong()
                                            .color(palette.ink_primary),
                                    );
                                });
                            });
                        ui.separator();
                    });
                });
            });

        egui::TopBottomPanel::bottom("pinflow_footer")
            .frame(
                egui::Frame::none()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .inner_margin(egui::Margin::symmetric(16.0, 7.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(&snapshot.status_message)
                            .small()
                            .color(palette.ink_secondary),
                    )
                    .on_hover_text(self.config_path.display().to_string());
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette.canvas)
                    .inner_margin(egui::Margin::symmetric(20.0, 16.0)),
            )
            .show(ctx, |ui| {
                if let Some(err) = self.config_error.clone().or_else(|| snapshot.last_error.clone())
                {
                    egui::Frame::none()
                        .fill(palette.error_soft)
                        .stroke(Stroke::new(1.0_f32, palette.error))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("Action needed: {err}"))
                                        .color(palette.error)
                                        .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if self.config_error.is_some()
                                            && ui.small_button("Restore Default Config").clicked()
                                        {
                                            let defaults = AppConfig::default();
                                            if let Ok(mut guard) = self.config.write() {
                                                *guard = defaults;
                                            }
                                            self.save_config_now(true);
                                        }
                                        if ui.small_button("Dismiss").clicked() {
                                            self.config_error = None;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(10.0);
                }

                if let Some((msg, is_err)) = self.feedback_banner.clone() {
                    let banner_fill = if is_err {
                        palette.error_soft
                    } else {
                        palette.surface
                    };
                    let banner_stroke = if is_err {
                        palette.error
                    } else {
                        palette.status_active
                    };
                    egui::Frame::none()
                        .fill(banner_fill)
                        .stroke(Stroke::new(1.0_f32, banner_stroke))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&msg).color(palette.ink_primary));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Close").clicked() {
                                            self.feedback_banner = None;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(10.0);
                }

                egui::ScrollArea::vertical().show(ui, |ui| match self.active_tab {
                    ActiveTab::Layout => {
                        ui.label(
                            egui::RichText::new("Window layout")
                                .size(28.0)
                                .strong()
                                .color(palette.ink_primary),
                        );
                        ui.label(
                            egui::RichText::new(
                                "Pin a window to one side of your screen. PinFlow arranges the rest.",
                            )
                            .color(palette.ink_secondary),
                        );
                        ui.add_space(10.0);

                        if snapshot.loading {
                            egui::Frame::none()
                                .fill(palette.surface)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(24.0)
                                .show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        ui.spinner();
                                        ui.add_space(6.0);
                                        ui.label("Scanning open windows and monitor work areas...");
                                    });
                                });
                        } else {
                            config_modified |= self.render_window_picker(ui, &palette, &mut cfg, &snapshot);
                            ui.add_space(12.0);
                            let preview_ev = render_monitor_preview(
                                ui,
                                &palette,
                                &snapshot,
                                &mut cfg,
                                self.selected_window_hwnd,
                                &self.engine_tx,
                            );
                            if let Some(new_w) = preview_ev.width_changed {
                                cfg.general.anchor_size_percent = new_w;
                                config_modified = true;
                            }
                            if let Some(mode) = preview_ev.mode_changed {
                                cfg.general.remaining_mode = mode;
                                config_modified = true;
                            }
                            if preview_ev.side_toggled {
                                let _ = self.engine_tx.send(EngineCommand::SwapPinnedSide);
                            }
                            if preview_ev.unpin_requested {
                                let _ = self.engine_tx.send(EngineCommand::Unpin);
                            }

                            ui.add_space(12.0);
                            if self.render_layout_settings_rows(ui, &palette, &mut cfg, &snapshot) {
                                config_modified = true;
                            }
                        }
                    }
                    ActiveTab::Rules => {
                        if render_rules_tab(
                            ui,
                            &palette,
                            &mut cfg,
                            &snapshot,
                            &mut self.rules_state,
                        ) {
                            config_modified = true;
                        }
                    }
                    ActiveTab::Hotkeys => {
                        match render_hotkeys_tab(ui, &palette, &mut cfg, &snapshot) {
                            HotkeysAction::None => {}
                            HotkeysAction::ApplyHotkeys | HotkeysAction::ResetDefaults => {
                                if let Some(hk) = &mut self.hotkeys {
                                    let statuses = hk.apply_config(&cfg.hotkeys);
                                    if let Ok(mut snap) = self.snapshot.write() {
                                        snap.hotkey_status = statuses;
                                    }
                                    self.feedback_banner = Some((
                                        "Global shortcuts updated and registered.".to_string(),
                                        false,
                                    ));
                                }
                                config_modified = true;
                            }
                        }
                    }
                    ActiveTab::Filter => {
                        if render_filter_tab(
                            ui,
                            &palette,
                            &mut cfg,
                            &snapshot,
                            &mut self.rules_state,
                        ) {
                            config_modified = true;
                        }
                    }
                });
            });

        if config_modified {
            if let Ok(mut guard) = self.config.write() {
                *guard = cfg;
            }
            self.pending_config_save = true;
            self.last_save_at = Instant::now();
            let _ = self.engine_tx.send(EngineCommand::ConfigChanged);
        }

        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

impl PinFlowApp {
    fn render_window_picker(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        cfg: &mut AppConfig,
        snapshot: &EngineSnapshot,
    ) -> bool {
        let mut modified = false;

        egui::Frame::none()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Pin a window").size(17.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Refresh list").clicked() {
                            let _ = self.engine_tx.send(EngineCommand::RefreshSnapshot);
                        }
                    });
                });

                ui.add_space(8.0);
                if snapshot.open_windows.is_empty() {
                    egui::Frame::none()
                        .fill(palette.surface_recessed)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(
                                    "No eligible windows are currently open. Open an application window and click Refresh.",
                                )
                                .color(palette.ink_secondary),
                            );
                        });
                } else {
                    if self
                        .selected_window_hwnd
                        .map(|id| !snapshot.open_windows.iter().any(|w| w.hwnd == id))
                        .unwrap_or(true)
                    {
                        self.selected_window_hwnd = snapshot.open_windows.first().map(|w| w.hwnd);
                    }

                    let selected_label = self
                        .selected_window_hwnd
                        .and_then(|id| snapshot.open_windows.iter().find(|w| w.hwnd == id))
                        .map(|w| format!("{} ({})", w.title, w.process_name))
                        .unwrap_or_else(|| "Choose window".to_string());

                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("quick_pin_window_picker")
                            .width((ui.available_width() - 222.0).max(140.0))
                            .truncate()
                            .selected_text(selected_label)
                            .show_ui(ui, |ui| {
                                for win in &snapshot.open_windows {
                                    let label = format!("{} ({})", win.title, win.process_name);
                                    ui.selectable_value(
                                        &mut self.selected_window_hwnd,
                                        Some(win.hwnd),
                                        label,
                                    );
                                }
                            });

                        let pin_btn = egui::Button::new(
                            egui::RichText::new("Pin window")
                                .color(palette.ink_button_on_accent),
                        )
                        .fill(palette.accent_anchor)
                        .rounding(Rounding::same(5.0));

                        if ui.add(pin_btn).clicked() {
                            if let Some(hwnd) = self.selected_window_hwnd {
                                let _ = self.engine_tx.send(EngineCommand::PinWindow {
                                    hwnd,
                                    side: cfg.general.anchor_side,
                                    size_percent: cfg.general.anchor_size_percent,
                                    source: PinSource::Manual,
                                });
                                self.feedback_banner = Some((
                                    "Pinned selected window to monitor anchor.".to_string(),
                                    false,
                                ));
                            }
                        }

                        if ui.button("Create rule").clicked() {
                            if let Some(win) = self.selected_window_hwnd.and_then(|id| {
                                snapshot.open_windows.iter().find(|w| w.hwnd == id)
                            }) {
                                cfg.rules.push(AutoRule {
                                    name: win.process_name.trim_end_matches(".exe").to_string(),
                                    process: win.process_name.clone(),
                                    title_contains: None,
                                    side: cfg.general.anchor_side,
                                    size_percent: cfg.general.anchor_size_percent,
                                    enabled: true,
                                });
                                modified = true;
                                self.feedback_banner = Some((
                                    format!("Added Auto-Rule for {}.", win.process_name),
                                    false,
                                ));
                            }
                        }
                    });
                }

            });
        modified
    }

    fn render_layout_settings_rows(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        cfg: &mut AppConfig,
        snapshot: &EngineSnapshot,
    ) -> bool {
        let mut modified = false;

        egui::Frame::none()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Pinned side and width")
                                .strong()
                                .color(palette.ink_primary),
                        );
                        ui.label(
                            egui::RichText::new("Choose how much space to reserve.")
                                .small()
                                .color(palette.ink_secondary),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut pct = cfg.general.anchor_size_percent as i32;
                        if ui
                            .add(egui::Slider::new(&mut pct, 15..=70).suffix("%"))
                            .changed()
                        {
                            cfg.general.anchor_size_percent = pct as u8;
                            modified = true;
                        }
                        if ui
                            .radio_value(&mut cfg.general.anchor_side, AnchorSide::Right, "Right")
                            .changed()
                        {
                            modified = true;
                        }
                        if ui
                            .radio_value(&mut cfg.general.anchor_side, AnchorSide::Left, "Left")
                            .changed()
                        {
                            modified = true;
                        }
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Window spacing")
                                .strong()
                                .color(palette.ink_primary),
                        );
                        ui.label(
                            egui::RichText::new("Leave a gap between arranged windows.")
                                .small()
                                .color(palette.ink_secondary),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut gap = cfg.general.gap_px;
                        if ui
                            .add(egui::Slider::new(&mut gap, 0..=32).suffix(" px"))
                            .changed()
                        {
                            cfg.general.gap_px = gap;
                            modified = true;
                        }
                    });
                });
            });

        ui.add_space(12.0);

        egui::Frame::none()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Arranged windows")
                            .strong()
                            .color(palette.ink_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "Mode: {} | Filter: {}",
                                cfg.general.remaining_mode.label(),
                                cfg.general.manage_mode.label()
                            ))
                            .small()
                            .color(palette.ink_secondary),
                        );
                    });
                });
                ui.add_space(6.0);

                if snapshot.placements.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "No windows are currently assigned to layout slots on this monitor.",
                        )
                        .color(palette.ink_secondary),
                    );
                } else {
                    for item in &snapshot.placements {
                        ui.horizontal(|ui| {
                            let role = if item.is_pinned { "PIN" } else { "TILE" };
                            let role_color = if item.is_pinned {
                                palette.accent_anchor
                            } else {
                                palette.ink_secondary
                            };
                            ui.label(
                                egui::RichText::new(role)
                                    .monospace()
                                    .small()
                                    .strong()
                                    .color(role_color),
                            );
                            ui.label(
                                egui::RichText::new(&item.process_name)
                                    .strong()
                                    .color(palette.ink_primary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}x{} at ({}, {})",
                                            item.rect.width(),
                                            item.rect.height(),
                                            item.rect.left,
                                            item.rect.top
                                        ))
                                        .monospace()
                                        .small()
                                        .color(palette.ink_secondary),
                                    );
                                },
                            );
                        });
                    }
                }
            });

        modified
    }
}

fn nav_rail_item(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    current: &mut ActiveTab,
    target: ActiveTab,
    label: &str,
) {
    let selected = *current == target;
    let row_w = ui.available_width();
    let row_h = 38.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), egui::Sense::click());

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *current = target;
    }

    let bg = if selected {
        palette.accent_anchor_soft
    } else if resp.hovered() {
        palette.surface
    } else {
        egui::Color32::TRANSPARENT
    };

    if bg != egui::Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, Rounding::same(6.0), bg);
    }

    if selected {
        let indicator = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 3.0, rect.top() + 8.0),
            Vec2::new(3.0, row_h - 16.0),
        );
        ui.painter()
            .rect_filled(indicator, Rounding::same(2.0), palette.accent_anchor);
    }

    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            5.0,
            Stroke::new(1.5_f32, palette.accent_anchor),
        );
    }
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    let icon = match target {
        ActiveTab::Layout => "\u{e7f4}",
        ActiveTab::Rules => "\u{e713}",
        ActiveTab::Hotkeys => "\u{e765}",
        ActiveTab::Filter => "\u{e71c}",
    };
    ui.painter().text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        icon,
        egui::FontId::proportional(15.0),
        if selected {
            palette.accent_anchor
        } else {
            palette.ink_secondary
        },
    );
    let text_color = if selected {
        palette.ink_primary
    } else {
        palette.ink_secondary
    };
    let font = if selected {
        egui::FontId::proportional(13.5)
    } else {
        egui::FontId::proportional(13.0)
    };
    ui.painter().text(
        egui::pos2(rect.left() + 38.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        text_color,
    );
    ui.add_space(2.0);
}

fn paint_brand_mark(ui: &mut egui::Ui, palette: &ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        Rounding::same(5.0),
        palette.accent_anchor,
        Stroke::NONE,
    );
    let inner = rect.shrink(4.0);
    let split_x = inner.left() + inner.width() * 0.36;
    let anchor_rect = egui::Rect::from_min_max(inner.min, egui::pos2(split_x - 1.0, inner.max.y));
    let work_rect = egui::Rect::from_min_max(egui::pos2(split_x + 1.0, inner.min.y), inner.max);
    painter.rect_filled(
        anchor_rect,
        Rounding::same(2.0),
        palette.ink_button_on_accent,
    );
    painter.rect_filled(
        work_rect,
        Rounding::same(2.0),
        palette.ink_button_on_accent.gamma_multiply(0.65),
    );
}

fn find_own_window_hwnd() -> Option<isize> {
    struct Search {
        pid: u32,
        found: Option<isize>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam.0 as *mut Search);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == search.pid && IsWindowVisible(hwnd).as_bool() {
            search.found = Some(hwnd.0 as isize);
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut search = Search {
        pid: std::process::id(),
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut search as *mut Search as isize));
    }
    search.found
}
