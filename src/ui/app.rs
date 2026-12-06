use crate::config::{AnchorSide, AppConfig, Language, ManageMode, ThemeMode};
use crate::hotkey::{command_for_hotkey_action, HotkeyController};
use crate::i18n::{manage_mode_label, remaining_mode_label, side_label, tr};
use crate::state::{EngineCommand, EngineSnapshot, PinSource};
use crate::tray::TrayController;
use crate::ui::hotkeys_tab::{render_hotkeys_tab, HotkeysAction};
use crate::ui::preview::render_monitor_preview;
use crate::ui::rules_tab::{render_filter_tab, render_rules_tab, RulesTabState};
use crate::ui::settings_tab::{render_guide, render_settings_tab, toggle_switch};
use crate::ui::theme::{apply_theme, install_windows_fonts, ThemePalette};
use crate::win32::dwm::hwnd_from_isize;
use egui::{Rounding, Stroke, Vec2, ViewportCommand};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic, PostMessageW,
    SetForegroundWindow, ShowWindow, ShowWindowAsync, SW_RESTORE, SW_SHOW, WM_CLOSE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Layout,
    Rules,
    Hotkeys,
    Filter,
    General,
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
    window_search: String,
    app_icons: crate::ui::app_icons::AppIcons,
    startup_enabled: bool,
    last_saved_enabled: bool,
    help_open: bool,
}

impl PinFlowApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        egui_ctx_slot: Arc<OnceLock<egui::Context>>,
        tray_hwnd_slot: Arc<OnceLock<isize>>,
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

        let own_hwnd = find_own_window_hwnd();
        let own_hwnd_slot = Arc::new(OnceLock::new());
        if let Some(hwnd) = own_hwnd {
            let _ = own_hwnd_slot.set(hwnd);
        }

        let tray = {
            let show_tx = ui_tx.clone();
            let show_slot = Arc::clone(&egui_ctx_slot);
            let show_hwnd = Arc::clone(&own_hwnd_slot);
            let show_cb = Arc::new(move || {
                let _ = show_tx.send(UiSignal::ShowSettings);
                if let Some(raw) = show_hwnd.get().copied().or_else(find_own_window_hwnd) {
                    let _ = show_hwnd.set(raw);
                    let hwnd = hwnd_from_isize(raw);
                    unsafe {
                        let _ = ShowWindowAsync(hwnd, SW_SHOW);
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
                        }
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
                if let Some(ctx) = show_slot.get() {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    ctx.request_repaint();
                }
            });

            let quit_tx = ui_tx;
            let quit_engine_tx = engine_tx.clone();
            let quit_slot = Arc::clone(&egui_ctx_slot);
            let quit_allow = Arc::clone(&allow_close);
            let quit_hwnd = Arc::clone(&own_hwnd_slot);
            let quit_cb = Arc::new(move || {
                quit_allow.store(true, Ordering::SeqCst);
                let _ = quit_engine_tx.send(EngineCommand::Quit);
                let _ = quit_tx.send(UiSignal::Quit);
                if let Some(raw) = quit_hwnd.get().copied().or_else(find_own_window_hwnd) {
                    let _ = quit_hwnd.set(raw);
                    let hwnd = hwnd_from_isize(raw);
                    unsafe {
                        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
                if let Some(ctx) = quit_slot.get() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    ctx.request_repaint();
                }
            });

            Some(TrayController::start(
                tray_hwnd_slot,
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

        let _ = engine_tx.send(EngineCommand::HotkeyStatus(hotkey_statuses));

        let (help_open, enabled) = config
            .read()
            .map(|c| (!c.onboarding_complete, c.general.enabled))
            .unwrap_or((false, true));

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
            window_search: String::new(),
            app_icons: Default::default(),
            startup_enabled: crate::lifecycle::starts_with_windows().unwrap_or(false),
            last_saved_enabled: enabled,
            help_open,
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
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                UiSignal::HotkeyId(id) => {
                    if ctx
                        .data_mut(|d| d.get_temp::<usize>(egui::Id::new("shortcut_recording")))
                        .is_none()
                    {
                        if let Some(hk) = &self.hotkeys {
                            if let Some(action) = hk.action_for_id(id) {
                                let _ = self.engine_tx.send(EngineCommand::HotkeyTriggered(
                                    Box::new(command_for_hotkey_action(action)),
                                ));
                            }
                        }
                    }
                }
                UiSignal::SnapshotUpdated => {}
            }
        }

        if let Ok(cfg) = self.config.read() {
            if cfg.general.enabled != self.last_saved_enabled && !self.pending_config_save {
                self.pending_config_save = true;
                self.last_save_at = Instant::now();
            }
        }
        if self.own_hwnd.is_none() {
            self.own_hwnd = find_own_window_hwnd();
        }

        if let Ok(snap) = self.snapshot.read() {
            let lang = self
                .config
                .read()
                .map(|c| c.general.language)
                .unwrap_or(Language::En);
            let sig = format!(
                "{}|{}|{:?}|{}",
                lang.code(),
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
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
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
                self.last_saved_enabled = self
                    .config
                    .read()
                    .map(|c| c.general.enabled)
                    .unwrap_or(true);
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

        if self.allow_close.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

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
            self.save_config_now(false);
        }

        let mut cfg = match self.config.read() {
            Ok(c) => c.clone(),
            Err(_) => return,
        };
        let snapshot = match self.snapshot.read() {
            Ok(s) => s.clone(),
            Err(_) => return,
        };

        let original_general = cfg.general.clone();
        let display_name = snapshot.active_monitor.as_ref().map(|m| m.name.clone());
        let original_display = cfg.display_settings(display_name.as_deref().unwrap_or(""));
        let displayed_side = snapshot
            .pinned
            .as_ref()
            .map(|p| p.side)
            .unwrap_or(original_display.anchor_side);
        let displayed_width = snapshot
            .pinned
            .as_ref()
            .map(|p| p.size_percent)
            .unwrap_or(original_display.anchor_size_percent);
        cfg.general.anchor_side = displayed_side;
        cfg.general.anchor_size_percent = displayed_width;
        cfg.general.gap_px = original_display.gap_px;
        cfg.general.remaining_mode = original_display.remaining_mode;

        self.app_icons.retain(
            &snapshot
                .open_windows
                .iter()
                .map(|w| w.pid)
                .collect::<Vec<_>>(),
        );
        let palette = apply_theme(ctx, cfg.general.theme);
        let lang = cfg.general.language;
        let t = tr(lang);
        let mut config_modified = false;

        let side_resp = egui::SidePanel::left("pinflow_nav_rail")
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
                        t.nav_layout,
                    );
                    nav_rail_item(
                        ui,
                        &palette,
                        &mut self.active_tab,
                        ActiveTab::Rules,
                        &t.nav_rules(lang, cfg.rules.len()),
                    );
                    nav_rail_item(
                        ui,
                        &palette,
                        &mut self.active_tab,
                        ActiveTab::Hotkeys,
                        t.nav_shortcuts,
                    );
                    nav_rail_item(
                        ui,
                        &palette,
                        &mut self.active_tab,
                        ActiveTab::Filter,
                        t.nav_filter,
                    );

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        nav_rail_item(
                            ui,
                            &palette,
                            &mut self.active_tab,
                            ActiveTab::General,
                            t.nav_settings,
                        );
                        ui.add_space(4.0);
                        ui.separator();
                    });
                });
            });
        // Crisp 1px vertical hairline separating navigation rail from main content.
        let sr = side_resp.response.rect;
        ctx.layer_painter(side_resp.response.layer_id).line_segment(
            [
                egui::pos2(sr.right() - 0.5, sr.top()),
                egui::pos2(sr.right() - 0.5, sr.bottom()),
            ],
            Stroke::new(1.0_f32, palette.border),
        );

        let topbar_resp = egui::TopBottomPanel::top("pinflow_topbar")
            .frame(
                egui::Frame::none()
                    .fill(palette.surface)
                    .inner_margin(egui::Margin::symmetric(20.0, 9.0)),
            )
            .show(ctx, |ui| {
                let top_out = render_top_header_bar(ui, &palette, &cfg, &snapshot);
                if top_out.toggle_pause {
                    let _ = self.engine_tx.send(EngineCommand::TogglePause);
                }
                if top_out.retile {
                    let _ = self.engine_tx.send(EngineCommand::Retile);
                }
            });
        let tr_rect = topbar_resp.response.rect;
        ctx.layer_painter(topbar_resp.response.layer_id).line_segment(
            [
                egui::pos2(tr_rect.left(), tr_rect.bottom() - 0.5),
                egui::pos2(tr_rect.right(), tr_rect.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, palette.border),
        );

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
                    .inner_margin(egui::Margin::symmetric(0.0, 12.0)),
            )
            .show(ctx, |ui| {
                if let Some(err) = self.config_error.clone().or_else(|| snapshot.last_error.clone())
                {
                    egui::Frame::none()
                        .fill(palette.canvas)
                        .inner_margin(egui::Margin::symmetric(20.0, 0.0))
                        .show(ui, |ui| {
                    egui::Frame::none()
                        .fill(palette.error_soft)
                        .stroke(Stroke::new(1.0_f32, palette.error))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("{} {err}", t.action_needed_prefix))
                                        .color(palette.error)
                                        .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if self.config_error.is_some()
                                            && ui.small_button(t.btn_restore_default_config).clicked()
                                        {
                                            let defaults = AppConfig::default();
                                            if let Ok(mut guard) = self.config.write() {
                                                *guard = defaults;
                                            }
                                            self.save_config_now(true);
                                        }
                                        if self.config_error.is_none() {
                                            if let Some(proc_name) =
                                                snapshot.last_error_process.as_ref()
                                            {
                                                let btn_label = match (lang, cfg.general.manage_mode) {
                                                    (Language::En, ManageMode::AllExceptIgnored) => {
                                                        format!("Ignore {proc_name}")
                                                    }
                                                    (Language::En, ManageMode::OnlyWhitelisted) => {
                                                        format!("Remove {proc_name}")
                                                    }
                                                    (Language::Id, ManageMode::AllExceptIgnored) => {
                                                        format!("Abaikan {proc_name}")
                                                    }
                                                    (Language::Id, ManageMode::OnlyWhitelisted) => {
                                                        format!("Hapus {proc_name}")
                                                    }
                                                };
                                                if ui.small_button(btn_label).clicked() {
                                                    match cfg.general.manage_mode {
                                                        ManageMode::AllExceptIgnored => {
                                                            if !cfg.is_ignored(proc_name) {
                                                                cfg.ignore
                                                                    .processes
                                                                    .push(proc_name.clone());
                                                            }
                                                        }
                                                        ManageMode::OnlyWhitelisted => {
                                                            cfg.whitelist.processes.retain(|p| {
                                                                !p.eq_ignore_ascii_case(proc_name)
                                                            });
                                                        }
                                                    }
                                                    config_modified = true;
                                                    let _ = self
                                                        .engine_tx
                                                        .send(EngineCommand::DismissError);
                                                }
                                            }
                                        }
                                        if ui.small_button(t.btn_dismiss).clicked() {
                                            self.config_error = None;
                                            let _ = self.engine_tx.send(EngineCommand::DismissError);
                                        }
                                    },
                                );
                            });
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
                        .fill(palette.canvas)
                        .inner_margin(egui::Margin::symmetric(20.0, 0.0))
                        .show(ui, |ui| {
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
                                        if ui.small_button(t.btn_close).clicked() {
                                            self.feedback_banner = None;
                                        }
                                    },
                                );
                            });
                        });
                        });
                    ui.add_space(10.0);
                }

                egui::ScrollArea::vertical()
                    .id_salt(format!("{:?}", self.active_tab))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                    let avail_w = ui.available_width();
                    let content_w = (avail_w - 40.0).clamp(200.0, 920.0);
                    let side_pad = ((avail_w - content_w) * 0.5).max(20.0);
                    ui.horizontal_top(|ui| {
                        ui.add_space(side_pad);
                        ui.allocate_ui_with_layout(
                            Vec2::new(content_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_min_width(content_w);
                                ui.set_max_width(content_w);
                                match self.active_tab {
                    ActiveTab::Layout => {
                        ui.horizontal_wrapped(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(t.layout_title)
                                        .size(28.0)
                                        .strong()
                                        .color(palette.ink_primary),
                                );
                                ui.label(
                                    egui::RichText::new(t.layout_subtitle)
                                        .color(palette.ink_secondary),
                                );
                            });
                            if !snapshot.loading {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let selected = snapshot
                                            .active_monitor
                                            .as_ref()
                                            .map(|m| m.name.as_str())
                                            .unwrap_or(t.label_detecting);
                                        let selected_short = selected.trim_start_matches(r"\\.\");
                                        egui::ComboBox::from_id_salt("display_picker")
                                            .selected_text(selected_short)
                                            .show_ui(ui, |ui| {
                                                for monitor in &snapshot.monitors {
                                                    let mon_short =
                                                        monitor.name.trim_start_matches(r"\\.\");
                                                    if ui
                                                        .selectable_label(
                                                            monitor.name == selected,
                                                            format!(
                                                                "{} · {} × {}",
                                                                mon_short,
                                                                monitor.bounds.width(),
                                                                monitor.bounds.height()
                                                            ),
                                                        )
                                                        .clicked()
                                                    {
                                                        cfg.preferred_display =
                                                            Some(monitor.name.clone());
                                                        config_modified = true;
                                                        self.selected_window_hwnd = None;
                                                        let _ = self.engine_tx.send(
                                                            EngineCommand::SelectMonitor(
                                                                monitor.name.clone(),
                                                            ),
                                                        );
                                                    }
                                                }
                                            });
                                        ui.label(
                                            egui::RichText::new(t.label_display)
                                                .small()
                                                .color(palette.ink_secondary),
                                        );
                                    },
                                );
                            }
                        });
                        ui.add_space(12.0);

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
                                        ui.label(t.scanning_windows);
                                    });
                                });
                        } else {
                            if snapshot.suppressed_windows > 0 {
                                egui::Frame::none()
                                    .fill(palette.accent_anchor_soft)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        palette.accent_anchor.gamma_multiply(0.4),
                                    ))
                                    .rounding(Rounding::same(6.0))
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(t.suspended_rules_banner(
                                                lang,
                                                snapshot.suppressed_windows,
                                            ));
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui.button(t.btn_reenable_rules).clicked() {
                                                        let _ = self
                                                            .engine_tx
                                                            .send(EngineCommand::ResumeRules);
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(10.0);
                            }
                            self.render_window_picker(ui, &palette, &mut cfg, &snapshot);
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
                            HotkeysAction::TextEdited => {
                                if let Ok(mut guard) = self.config.write() {
                                    guard.hotkeys = cfg.hotkeys.clone();
                                }
                                self.pending_config_save = true;
                                self.last_save_at = Instant::now();
                            }
                            HotkeysAction::SuspendRecording => {
                                if let Some(hk) = &mut self.hotkeys { hk.suspend(); }
                            }
                            HotkeysAction::ApplyHotkeys | HotkeysAction::ResetDefaults | HotkeysAction::FinishRecording => {
                                self.apply_hotkeys(&cfg);
                                config_modified = true;
                            }
                        }
                    }
                    ActiveTab::General => {
                        let outcome = render_settings_tab(
                            ui,
                            &palette,
                            &mut cfg,
                            &snapshot,
                            self.startup_enabled,
                            &self.config_path,
                        );
                        if outcome.config_modified {
                            config_modified = true;
                        }
                        if let Some(next_startup) = outcome.startup_toggled {
                            match crate::lifecycle::set_start_with_windows(next_startup) {
                                Ok(()) => self.startup_enabled = next_startup,
                                Err(err) => self.feedback_banner = Some((err, true)),
                            }
                        }
                        if outcome.restore_layout {
                            let _ = self.engine_tx.send(EngineCommand::RestoreLayout);
                        }
                        if outcome.open_config_folder {
                            if let Some(dir) = self.config_path.parent() {
                                let _ = std::process::Command::new("explorer.exe")
                                    .arg(dir)
                                    .spawn();
                            }
                        }
                        if outcome.reload_settings {
                            match AppConfig::load_or_create(&self.config_path) {
                                Ok((reloaded, _)) => {
                                    let reloaded_lang = reloaded.general.language;
                                    self.apply_hotkeys(&reloaded);
                                    let _ = self.engine_tx.send(EngineCommand::SelectMonitor(
                                        reloaded.preferred_display.clone().unwrap_or_default(),
                                    ));
                                    if let Ok(mut guard) = self.config.write() {
                                        *guard = reloaded;
                                    }
                                    self.config_error = None;
                                    self.feedback_banner = Some((
                                        tr(reloaded_lang).msg_config_reloaded.to_string(),
                                        false,
                                    ));
                                    let _ = self.engine_tx.send(EngineCommand::ConfigChanged);
                                }
                                Err(err) => {
                                    self.config_error = Some(err);
                                }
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
                            }
                        });
                    });
                });
            });

        if self.help_open {
            let mut close_guide = false;
            egui::Window::new(t.welcome_title)
                .collapsible(false)
                .resizable(false)
                .default_width(430.0)
                .show(ctx, |ui| {
                    render_guide(ui, &palette, lang);
                    ui.add_space(12.0);
                    if ui.button(t.btn_get_started).clicked() {
                        close_guide = true;
                    }
                });
            if close_guide {
                self.help_open = false;
                cfg.onboarding_complete = true;
                config_modified = true;
            }
        }
        if self.active_tab != ActiveTab::Hotkeys
            && ctx
                .data_mut(|d| d.remove_temp::<usize>(egui::Id::new("shortcut_recording")))
                .is_some()
        {
            self.apply_hotkeys(&cfg);
        }

        let updated_display = crate::config::DisplayConfig {
            anchor_side: cfg.general.anchor_side,
            anchor_size_percent: cfg.general.anchor_size_percent,
            gap_px: cfg.general.gap_px,
            remaining_mode: cfg.general.remaining_mode,
        };
        let layout_edited = cfg.general.anchor_side != displayed_side
            || cfg.general.anchor_size_percent != displayed_width
            || cfg.general.gap_px != original_display.gap_px
            || cfg.general.remaining_mode != original_display.remaining_mode;
        if layout_edited {
            if let Some(name) = display_name {
                cfg.displays.insert(name, updated_display.clone());
                if snapshot.pinned.is_some()
                    && (displayed_side != updated_display.anchor_side
                        || displayed_width != updated_display.anchor_size_percent)
                {
                    let _ = self.engine_tx.send(EngineCommand::UpdatePinned {
                        side: updated_display.anchor_side,
                        size_percent: updated_display.anchor_size_percent,
                    });
                }
            }
            config_modified = true;
        }
        cfg.general.anchor_side = original_general.anchor_side;
        cfg.general.anchor_size_percent = original_general.anchor_size_percent;
        cfg.general.gap_px = original_general.gap_px;
        cfg.general.remaining_mode = original_general.remaining_mode;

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
    ) {
        let lang = cfg.general.language;
        let t = tr(lang);
        let monitor = snapshot.active_monitor.as_ref().map(|m| m.handle);
        let windows: Vec<_> = snapshot
            .open_windows
            .iter()
            .filter(|w| Some(w.monitor_handle) == monitor)
            .collect();

        egui::Frame::none()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(t.card_pin_window).size(17.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(t.btn_refresh_list).clicked() {
                            let _ = self.engine_tx.send(EngineCommand::RefreshSnapshot);
                        }
                    });
                });

                ui.add_space(8.0);
                if windows.is_empty() {
                    egui::Frame::none()
                        .fill(palette.surface_recessed)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(t.empty_eligible_windows)
                                    .color(palette.ink_secondary),
                            );
                        });
                } else {
                    if self
                        .selected_window_hwnd
                        .map(|id| !windows.iter().any(|w| w.hwnd == id))
                        .unwrap_or(true)
                    {
                        self.selected_window_hwnd = windows.first().map(|w| w.hwnd);
                    }

                    let selected_label = self
                        .selected_window_hwnd
                        .and_then(|id| windows.iter().find(|w| w.hwnd == id))
                        .map(|w| format!("{} ({})", w.title, w.process_name))
                        .unwrap_or_else(|| t.choose_window.to_string());

                    ui.horizontal(|ui| {
                        if let Some(win) = self.selected_window_hwnd.and_then(|id| windows.iter().find(|w| w.hwnd == id)) {
                            if let Some(icon) = self.app_icons.get(ui.ctx(),win.pid) { ui.image((icon.id(),egui::vec2(20.0,20.0))); }
                        }
                        egui::ComboBox::from_id_salt("quick_pin_window_picker")
                            .width((ui.available_width() - 32.0).max(140.0))
                            .truncate()
                            .selected_text(selected_label)
                            .show_ui(ui, |ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.window_search).hint_text(t.search_windows_hint));
                                let search = self.window_search.to_lowercase();
                                for win in windows.iter().filter(|w| format!("{} {}",w.title,w.process_name).to_lowercase().contains(&search)) {
                                    let label = format!("{} ({})", win.title, win.process_name);
                                    ui.horizontal(|ui| {
                                        if let Some(icon) = self.app_icons.get(ui.ctx(),win.pid) {
                                            ui.image((icon.id(),egui::vec2(20.0,20.0)));
                                        }
                                        if ui.selectable_value(&mut self.selected_window_hwnd,Some(win.hwnd),label).clicked() { ui.close_menu(); }
                                    });
                                }
                            });

                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let pin_btn = egui::Button::new(
                            egui::RichText::new(t.btn_pin_window)
                                .color(palette.ink_button_on_accent)
                                .strong(),
                        )
                        .fill(palette.accent_anchor)
                        .rounding(Rounding::same(5.0));

                        if ui.add_enabled(!snapshot.paused, pin_btn).on_disabled_hover_text(t.resume_to_pin_tip).clicked() {
                            if let Some(hwnd) = self.selected_window_hwnd {
                                let _ = self.engine_tx.send(EngineCommand::PinWindow {
                                    hwnd,
                                    side: cfg.general.anchor_side,
                                    size_percent: cfg.general.anchor_size_percent,
                                    source: PinSource::Manual,
                                });

                            }
                        }

                        if ui.button(t.btn_create_rule).clicked() {
                            if let Some(win) = self.selected_window_hwnd.and_then(|id| {
                                windows.iter().find(|w| w.hwnd == id)
                            }) {
                                self.rules_state.selected_running_proc = snapshot.open_windows.iter().position(|w| w.hwnd == win.hwnd).unwrap_or(0);
                                self.rules_state.new_name = win.process_name.trim_end_matches(".exe").to_string();
                                self.rules_state.new_process = win.process_name.clone();
                                self.rules_state.new_title = String::new();
                                self.rules_state.source_title_hint = Some(win.title.clone());
                                self.rules_state.new_side = cfg.general.anchor_side;
                                self.rules_state.new_size_percent = cfg.general.anchor_size_percent;
                                self.rules_state.editing_index = None;
                                self.rules_state.confirm_delete_index = None;
                                self.rules_state.new_enabled = true;
                                self.active_tab = ActiveTab::Rules;

                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if snapshot.pinned.is_some() {
                                let unpin_btn = egui::Button::new(
                                    egui::RichText::new(t.btn_unpin)
                                        .color(palette.accent_anchor)
                                        .strong(),
                                )
                                .fill(palette.accent_anchor_soft)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    palette.accent_anchor.gamma_multiply(0.35),
                                ))
                                .rounding(Rounding::same(5.0));
                                if ui.add(unpin_btn).clicked() {
                                    let _ = self.engine_tx.send(EngineCommand::Unpin);
                                }
                            }
                            if ui
                                .add_enabled(
                                    snapshot.can_restore,
                                    egui::Button::new(t.btn_restore_previous),
                                )
                                .clicked()
                            {
                                let _ = self.engine_tx.send(EngineCommand::RestoreLayout);
                            }
                        });
                    });
                }

            });
    }

    fn render_layout_settings_rows(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        cfg: &mut AppConfig,
        snapshot: &EngineSnapshot,
    ) -> bool {
        let mut modified = false;
        let lang = cfg.general.language;
        let t = tr(lang);

        egui::Frame::none()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(t.card_pinned_side_size)
                                .strong()
                                .color(palette.ink_primary),
                        );
                        ui.label(
                            egui::RichText::new(t.desc_pinned_side_size)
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
                            .radio_value(
                                &mut cfg.general.anchor_side,
                                AnchorSide::Bottom,
                                side_label(lang, AnchorSide::Bottom),
                            )
                            .changed()
                        {
                            modified = true;
                        }
                        if ui
                            .radio_value(
                                &mut cfg.general.anchor_side,
                                AnchorSide::Top,
                                side_label(lang, AnchorSide::Top),
                            )
                            .changed()
                        {
                            modified = true;
                        }
                        if ui
                            .radio_value(
                                &mut cfg.general.anchor_side,
                                AnchorSide::Right,
                                side_label(lang, AnchorSide::Right),
                            )
                            .changed()
                        {
                            modified = true;
                        }
                        if ui
                            .radio_value(
                                &mut cfg.general.anchor_side,
                                AnchorSide::Left,
                                side_label(lang, AnchorSide::Left),
                            )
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
                            egui::RichText::new(t.card_window_spacing)
                                .strong()
                                .color(palette.ink_primary),
                        );
                        ui.label(
                            egui::RichText::new(t.desc_window_spacing)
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
                        egui::RichText::new(if snapshot.paused {
                            t.card_planned_arrangement
                        } else {
                            t.card_arranged_windows
                        })
                        .strong()
                        .color(palette.ink_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let summary = match lang {
                            Language::En => format!(
                                "Mode: {} | Filter: {}",
                                remaining_mode_label(lang, cfg.general.remaining_mode),
                                manage_mode_label(lang, cfg.general.manage_mode)
                            ),
                            Language::Id => format!(
                                "Mode: {} | Filter: {}",
                                remaining_mode_label(lang, cfg.general.remaining_mode),
                                manage_mode_label(lang, cfg.general.manage_mode)
                            ),
                        };
                        ui.label(
                            egui::RichText::new(summary)
                                .small()
                                .color(palette.ink_secondary),
                        );
                    });
                });
                ui.add_space(6.0);

                if snapshot.placements.is_empty() {
                    let empty_msg = if snapshot.pinned.is_none() && !cfg.general.tile_without_pin {
                        t.empty_slots_need_pin
                    } else {
                        t.empty_slots_none
                    };
                    ui.label(egui::RichText::new(empty_msg).color(palette.ink_secondary));
                } else {
                    for item in &snapshot.placements {
                        ui.horizontal(|ui| {
                            let role = if item.is_pinned {
                                t.role_pin
                            } else {
                                t.role_tile
                            };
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
        ActiveTab::Rules => "\u{e8fd}",
        ActiveTab::Hotkeys => "\u{e765}",
        ActiveTab::Filter => "\u{e71c}",
        ActiveTab::General => "\u{e713}",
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
        if pid == search.pid {
            let mut buf = [0u16; 128];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if title == "PinFlow: Settings & Live Layout" {
                    search.found = Some(hwnd.0 as isize);
                    return BOOL(0);
                }
            }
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

impl PinFlowApp {
    fn apply_hotkeys(&mut self, cfg: &AppConfig) {
        let t = tr(cfg.general.language);
        let Some(hk) = &mut self.hotkeys else {
            self.feedback_banner = Some((t.hotkeys_unavailable.into(), true));
            return;
        };
        let statuses = hk.apply_config(&cfg.hotkeys);
        let failures = statuses.iter().filter(|s| s.error.is_some()).count();
        let _ = self.engine_tx.send(EngineCommand::HotkeyStatus(statuses));
        self.feedback_banner = Some(if failures == 0 {
            (t.hotkeys_all_registered.into(), false)
        } else {
            (
                t.shortcut_failures_banner(cfg.general.language, failures),
                true,
            )
        });
    }
}

impl Drop for PinFlowApp {
    fn drop(&mut self) {
        if let Ok(cfg) = self.config.read() {
            if let Err(err) = cfg.save(&self.config_path) {
                tracing::error!("Cannot save settings on exit: {err}");
            }
        }
    }
}

#[derive(Default)]
pub struct TopBarOutcome {
    pub toggle_pause: bool,
    pub retile: bool,
}

pub fn render_top_header_bar(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    cfg: &AppConfig,
    snapshot: &EngineSnapshot,
) -> TopBarOutcome {
    let mut out = TopBarOutcome::default();
    let t = tr(cfg.general.language);

    let (status_text, status_color) = if snapshot.paused {
        (t.status_paused, palette.status_paused)
    } else if snapshot.fullscreen_paused {
        (t.status_paused_fullscreen, palette.status_paused)
    } else {
        (t.status_active, palette.status_active)
    };

    ui.horizontal(|ui| {
        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(dot_rect.center(), 4.0, status_color);
        ui.label(
            egui::RichText::new(status_text)
                .size(13.5)
                .strong()
                .color(palette.ink_primary),
        );
        ui.add_space(6.0);
        let mut auto_on = !snapshot.paused;
        let toggle_tip = if snapshot.paused {
            t.btn_resume
        } else {
            t.btn_pause
        };
        if toggle_switch(ui, palette, &mut auto_on)
            .on_hover_text(toggle_tip)
            .changed()
        {
            out.toggle_pause = true;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
            let arrange_btn = egui::Button::new(
                egui::RichText::new(format!("\u{e8a9}  {}", t.btn_arrange_now))
                    .size(13.0)
                    .strong()
                    .color(palette.accent_anchor),
            )
            .fill(palette.accent_anchor_soft)
            .stroke(Stroke::new(
                1.0_f32,
                palette.accent_anchor.gamma_multiply(0.35),
            ))
            .rounding(Rounding::same(6.0));
            if ui.add(arrange_btn).clicked() {
                out.retile = true;
            }
        });
    });

    out
}
