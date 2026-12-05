use crate::config::{AppConfig, Language};
use crate::i18n::tr;
use crate::layout::engine::compute_layout;
use crate::state::{
    EngineCommand, EngineSnapshot, HotkeyBindingStatus, MonitorInfo, PinSource, PinnedTarget,
    PixelRect, WinEventKind, WindowInfo, WindowPlacementSummary,
};
use crate::win32::dwm::{apply_window_rect, enumerate_monitors, hwnd_from_isize};
use crate::win32::window::{enumerate_open_windows, get_foreground_hwnd};
use std::collections::HashMap;
use std::mem::size_of;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowThreadProcessId, IsWindow, SetWindowPlacement, WINDOWPLACEMENT,
};

#[derive(Clone)]
pub struct SavedWindow {
    pub hwnd: isize,
    pub pid: u32,
    pub placement: WINDOWPLACEMENT,
}

/// The OS boundary lets engine transitions be tested without moving the user's desktop.
pub trait DesktopBackend {
    fn windows(&self) -> Vec<WindowInfo>;
    fn monitors(&self) -> Vec<MonitorInfo>;
    fn foreground(&self) -> Option<isize>;
    fn is_fullscreen_active(&self, monitors: &[MonitorInfo]) -> bool;
    fn process_id(&self, hwnd: isize) -> Option<u32>;
    fn capture(&self, window: &WindowInfo) -> Result<SavedWindow, String>;
    fn apply(&mut self, hwnd: isize, rect: PixelRect) -> Result<(), String>;
    fn restore(&mut self, saved: &SavedWindow) -> Result<(), String>;
}

pub struct WindowsDesktop;
impl DesktopBackend for WindowsDesktop {
    fn windows(&self) -> Vec<WindowInfo> {
        enumerate_open_windows()
    }
    fn monitors(&self) -> Vec<MonitorInfo> {
        enumerate_monitors()
    }
    fn foreground(&self) -> Option<isize> {
        get_foreground_hwnd()
    }
    fn is_fullscreen_active(&self, monitors: &[MonitorInfo]) -> bool {
        crate::win32::window::is_foreground_fullscreen(monitors)
    }
    fn process_id(&self, raw: isize) -> Option<u32> {
        let hwnd = hwnd_from_isize(raw);
        unsafe {
            if !IsWindow(hwnd).as_bool() {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            (pid != 0).then_some(pid)
        }
    }
    fn capture(&self, window: &WindowInfo) -> Result<SavedWindow, String> {
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        unsafe { GetWindowPlacement(hwnd_from_isize(window.hwnd), &mut placement) }
            .map_err(|e| format!("Cannot save position for {} ({e})", window.title))?;
        Ok(SavedWindow {
            hwnd: window.hwnd,
            pid: window.pid,
            placement,
        })
    }
    fn apply(&mut self, hwnd: isize, rect: PixelRect) -> Result<(), String> {
        apply_window_rect(hwnd, rect)?;
        let actual = crate::win32::dwm::get_extended_frame_bounds(hwnd_from_isize(hwnd))
            .ok_or_else(|| "Cannot verify the window position.".to_string())?;
        if !rects_close(actual, rect) {
            return Err("The application did not accept the requested size or position. Try a wider pinned area.".into());
        }
        Ok(())
    }
    fn restore(&mut self, saved: &SavedWindow) -> Result<(), String> {
        unsafe { SetWindowPlacement(hwnd_from_isize(saved.hwnd), &saved.placement) }
            .map_err(|e| format!("Cannot restore window {} ({e})", saved.hwnd))
    }
}

pub struct LayoutCoordinator<B: DesktopBackend = WindowsDesktop> {
    pub config: Arc<RwLock<AppConfig>>,
    pub snapshot: Arc<RwLock<EngineSnapshot>>,
    desktop: B,
    paused: bool,
    pins: HashMap<String, PinnedTarget>,
    pin_pids: HashMap<isize, u32>,
    parked_pins: Vec<(String, PinnedTarget, u32)>,
    // Keep identities through minimize/hide. A closed or recycled HWND must not inherit suppression.
    suppressed: HashMap<isize, (u32, String)>,
    originals: HashMap<isize, SavedWindow>,
    last_remaining_fg: Option<isize>,
    last_retile_at: Instant,
    window_order: Vec<(isize, u32)>,
    hotkey_status: Vec<HotkeyBindingStatus>,
    selected_monitor: Option<String>,
    last_error: Option<String>,
    last_error_process: Option<String>,
}

impl LayoutCoordinator<WindowsDesktop> {
    pub fn new(config: Arc<RwLock<AppConfig>>, snapshot: Arc<RwLock<EngineSnapshot>>) -> Self {
        Self::with_backend(config, snapshot, WindowsDesktop)
    }
}

impl<B: DesktopBackend> LayoutCoordinator<B> {
    pub fn with_backend(
        config: Arc<RwLock<AppConfig>>,
        snapshot: Arc<RwLock<EngineSnapshot>>,
        desktop: B,
    ) -> Self {
        let cfg = config.read().ok();
        let paused = !cfg.as_ref().map(|c| c.general.enabled).unwrap_or(true);
        let selected_monitor = cfg.as_ref().and_then(|c| c.preferred_display.clone());
        drop(cfg);
        Self {
            config,
            snapshot,
            desktop,
            paused,
            pins: HashMap::new(),
            pin_pids: HashMap::new(),
            parked_pins: Vec::new(),
            suppressed: HashMap::new(),
            originals: HashMap::new(),
            last_remaining_fg: None,
            last_retile_at: Instant::now() - Duration::from_secs(10),
            window_order: Vec::new(),
            hotkey_status: Vec::new(),
            selected_monitor,
            last_error: None,
            last_error_process: None,
        }
    }

    pub fn handle_command(&mut self, cmd: EngineCommand) -> bool {
        match cmd {
            EngineCommand::PinWindow {
                hwnd,
                side,
                size_percent,
                source,
            } => self.pin(hwnd, side, size_percent, source),
            EngineCommand::PinForeground { side } => {
                let t = tr(self.language());
                let Some(hwnd) = self.desktop.foreground() else {
                    return self.error(t.err_no_active_window);
                };
                let Some(win) = self.desktop.windows().into_iter().find(|w| w.hwnd == hwnd) else {
                    return self.error(t.err_active_cannot_pin);
                };
                let name = self
                    .desktop
                    .monitors()
                    .into_iter()
                    .find(|m| m.handle == win.monitor_handle)
                    .map(|m| m.name)
                    .unwrap_or_default();
                let pct = self
                    .config
                    .read()
                    .map(|c| c.display_settings(&name).anchor_size_percent)
                    .unwrap_or(30);
                self.pin(hwnd, side, pct, PinSource::Manual)
            }
            EngineCommand::Unpin => self.unpin_selected(),
            EngineCommand::UnpinForeground => {
                if let Some(foreground) = self.desktop.foreground() {
                    let windows = self.desktop.windows();
                    if let Some(window) = windows.iter().find(|window| window.hwnd == foreground) {
                        self.selected_monitor = self
                            .desktop
                            .monitors()
                            .iter()
                            .find(|monitor| monitor.handle == window.monitor_handle)
                            .map(|monitor| monitor.name.clone());
                        self.evaluate(false, None);
                    }
                }
                self.unpin_selected()
            }
            EngineCommand::SwapPinnedSide => {
                if let Some(name) = self.current_monitor() {
                    if let Some(pin) = self.pins.get_mut(&name) {
                        pin.side = pin.side.toggled();
                        pin.source = PinSource::Manual;
                    }
                }
                let msg = tr(self.language()).msg_side_updated.into();
                self.evaluate(true, Some(msg))
            }
            EngineCommand::UpdatePinned { side, size_percent } => {
                if let Some(name) = self.current_monitor() {
                    if let Some(pin) = self.pins.get_mut(&name) {
                        pin.side = side;
                        pin.size_percent = size_percent.clamp(15, 70);
                        // An explicit adjustment overrides the rule until the next unpin or close.
                        pin.source = PinSource::Manual;
                    }
                }
                let msg = tr(self.language()).msg_size_side_updated.into();
                self.evaluate(true, Some(msg))
            }
            EngineCommand::ResumeRules => {
                if let Some(name) = self.current_monitor() {
                    self.suppressed.retain(|_, (_, monitor)| *monitor != name);
                }
                let msg = tr(self.language()).msg_rules_reenabled.into();
                self.evaluate(true, Some(msg))
            }
            EngineCommand::RestoreLayout => self.restore_layout(),
            EngineCommand::DismissError => {
                self.last_error = None;
                self.last_error_process = None;
                self.evaluate(false, None)
            }
            EngineCommand::SelectMonitor(name) => {
                self.selected_monitor = Some(name);
                self.evaluate(false, None)
            }
            EngineCommand::HotkeyStatus(statuses) => {
                self.hotkey_status = statuses;
                self.evaluate(false, None)
            }
            EngineCommand::TogglePause => self.set_paused(!self.paused),
            EngineCommand::SetPaused(p) => self.set_paused(p),
            EngineCommand::Retile => {
                let msg = tr(self.language()).msg_windows_arranged.into();
                self.evaluate(true, Some(msg))
            }
            EngineCommand::RefreshSnapshot => self.evaluate(false, None),
            EngineCommand::ConfigChanged => {
                self.paused = !self
                    .config
                    .read()
                    .map(|c| c.general.enabled)
                    .unwrap_or(true);
                self.evaluate(true, None)
            }
            EngineCommand::WinEvent(kind) => self.handle_event(kind),
            EngineCommand::HotkeyTriggered(inner) => self.handle_command(*inner),
            EngineCommand::ShowSettings | EngineCommand::Quit => false,
        }
    }

    fn language(&self) -> Language {
        self.config
            .read()
            .map(|c| c.general.language)
            .unwrap_or(Language::En)
    }

    fn unpin_selected(&mut self) -> bool {
        let Some(name) = self.current_monitor() else {
            return false;
        };
        if let Some(pin) = self.pins.remove(&name) {
            if let Some(pid) = self.desktop.process_id(pin.hwnd) {
                self.suppressed.insert(pin.hwnd, (pid, name));
            }
        }
        let msg = tr(self.language()).msg_unpinned.into();
        self.evaluate(true, Some(msg))
    }

    fn pin(
        &mut self,
        hwnd: isize,
        side: crate::config::AnchorSide,
        size_percent: u8,
        source: PinSource,
    ) -> bool {
        let t = tr(self.language());
        if self.paused {
            return self.error(t.err_resume_before_pin);
        }
        let Some(win) = self.desktop.windows().into_iter().find(|w| w.hwnd == hwnd) else {
            return self.error(t.err_window_closed);
        };
        let Some(mon) = self
            .desktop
            .monitors()
            .into_iter()
            .find(|m| m.handle == win.monitor_handle)
        else {
            return self.error(t.err_display_disconnected);
        };
        self.suppressed.remove(&hwnd);
        self.parked_pins
            .retain(|(m, p, _)| m != &mon.name && p.hwnd != hwnd);
        self.pins.retain(|_, pin| pin.hwnd != hwnd);
        self.pin_pids.insert(hwnd, win.pid);
        self.pins.insert(
            mon.name.clone(),
            PinnedTarget {
                hwnd,
                side,
                size_percent: size_percent.clamp(15, 70),
                source,
            },
        );
        self.selected_monitor = Some(mon.name);
        let msg = t.msg_window_pinned.into();
        self.evaluate(true, Some(msg))
    }

    fn current_monitor(&self) -> Option<String> {
        self.snapshot
            .read()
            .ok()?
            .active_monitor
            .as_ref()
            .map(|m| m.name.clone())
    }

    fn set_paused(&mut self, paused: bool) -> bool {
        self.paused = paused;
        if let Ok(mut cfg) = self.config.write() {
            cfg.general.enabled = !paused;
        }
        let t = tr(self.language());
        self.evaluate(
            !paused,
            Some(
                if paused { t.msg_paused } else { t.msg_resumed }.into(),
            ),
        )
    }

    fn handle_event(&mut self, kind: WinEventKind) -> bool {
        if let WinEventKind::Foreground(hwnd) = kind {
            self.last_remaining_fg = Some(hwnd);
        }
        if let WinEventKind::MoveSizeEnd(hwnd) = kind {
            if !self.paused {
                self.sync_pinned_from_desktop_drag(hwnd);
            }
        }
        let apply = !self.paused
            && match kind {
                WinEventKind::Destroy(_)
                | WinEventKind::HideOrMinimize(_)
                | WinEventKind::MoveSizeEnd(_) => true,
                _ => self.last_retile_at.elapsed() >= Duration::from_millis(80),
            };
        self.evaluate(apply, None)
    }

    fn sync_pinned_from_desktop_drag(&mut self, hwnd: isize) {
        let Ok(cfg) = self.config.read() else {
            return;
        };
        let monitors = self.desktop.monitors();
        if cfg.general.pause_on_fullscreen && self.desktop.is_fullscreen_active(&monitors) {
            return;
        }
        let windows = self.desktop.windows();
        let Some(win) = windows.iter().find(|w| w.hwnd == hwnd) else {
            return;
        };
        let Some(mon) = monitors.iter().find(|m| m.handle == win.monitor_handle) else {
            return;
        };
        let Some((current_mon, mut pin)) = self
            .pins
            .iter()
            .find(|(_, p)| p.hwnd == hwnd)
            .map(|(name, p)| (name.clone(), p.clone()))
        else {
            return;
        };

        let gap = cfg.display_settings(&mon.name).gap_px.max(0);
        let (new_pct, new_side) = if pin.side.is_vertical() {
            let inner_h = (mon.work_area.height() - 2 * gap).max(200);
            let available_h = (inner_h - gap).max(200);
            let raw_pct =
                ((win.rect.height() as f32 * 100.0) / available_h as f32).round() as i32;
            let pct = raw_pct.clamp(15, 70) as u8;
            let dist_top = (win.rect.top - (mon.work_area.top + gap)).abs();
            let dist_bottom = (win.rect.bottom - (mon.work_area.bottom - gap)).abs();
            let side = if dist_bottom + 24 < dist_top {
                crate::config::AnchorSide::Bottom
            } else if dist_top + 24 < dist_bottom {
                crate::config::AnchorSide::Top
            } else {
                pin.side
            };
            (pct, side)
        } else {
            let inner_w = (mon.work_area.width() - 2 * gap).max(200);
            let available_w = (inner_w - gap).max(200);
            let raw_pct = ((win.rect.width() as f32 * 100.0) / available_w as f32).round() as i32;
            let pct = raw_pct.clamp(15, 70) as u8;
            let dist_left = (win.rect.left - (mon.work_area.left + gap)).abs();
            let dist_right = (win.rect.right - (mon.work_area.right - gap)).abs();
            let side = if dist_right + 24 < dist_left {
                crate::config::AnchorSide::Right
            } else if dist_left + 24 < dist_right {
                crate::config::AnchorSide::Left
            } else {
                pin.side
            };
            (pct, side)
        };

        if new_pct != pin.size_percent || new_side != pin.side || current_mon != mon.name {
            pin.size_percent = new_pct;
            pin.side = new_side;
            pin.source = PinSource::Manual;
            if current_mon != mon.name {
                self.pins.remove(&current_mon);
            }
            self.pins.insert(mon.name.clone(), pin);
        }
    }

    pub fn refresh_snapshot_only(&mut self) {
        self.evaluate(false, None);
    }

    fn error(&mut self, message: &str) -> bool {
        self.last_error = Some(message.into());
        self.last_error_process = None;
        if let Ok(mut snap) = self.snapshot.write() {
            snap.last_error = Some(message.into());
            snap.last_error_process = None;
            snap.loading = false;
        }
        true
    }

    fn restore_layout(&mut self) -> bool {
        self.paused = true;
        if let Ok(mut cfg) = self.config.write() {
            cfg.general.enabled = false;
        }
        self.pins.clear();
        self.parked_pins.clear();
        self.pin_pids.clear();
        let saved: Vec<_> = self.originals.values().cloned().collect();
        let mut errors = Vec::new();
        for item in saved {
            if self.desktop.process_id(item.hwnd) != Some(item.pid) {
                self.originals.remove(&item.hwnd);
                continue;
            }
            match self.desktop.restore(&item) {
                Ok(()) => {
                    self.originals.remove(&item.hwnd);
                }
                Err(err) => errors.push(err),
            }
        }
        let t = tr(self.language());
        self.evaluate(false, Some(t.msg_restored.into()));
        if !errors.is_empty() {
            let prefix = match self.language() {
                Language::En => "Some windows could not be restored. Retry Restore.",
                Language::Id => "Sebagian jendela tidak dapat dipulihkan. Coba Pulihkan lagi.",
            };
            return self.error(&format!("{prefix} {}", errors.join(" • ")));
        }
        true
    }

    fn evaluate(&mut self, apply: bool, message: Option<String>) -> bool {
        let cfg = match self.config.read() {
            Ok(c) => c.clone(),
            Err(_) => return false,
        };
        let monitors = self.desktop.monitors();
        let mut windows = self.desktop.windows();
        self.window_order
            .retain(|(hwnd, pid)| self.desktop.process_id(*hwnd) == Some(*pid));
        for w in &windows {
            if !self.window_order.iter().any(|(hwnd, _)| *hwnd == w.hwnd) {
                self.window_order.push((w.hwnd, w.pid));
            }
        }
        windows.sort_by_key(|w| {
            self.window_order
                .iter()
                .position(|(hwnd, _)| *hwnd == w.hwnd)
                .unwrap_or(usize::MAX)
        });
        let fullscreen_paused = !self.paused
            && cfg.general.pause_on_fullscreen
            && self.desktop.is_fullscreen_active(&monitors);
        let effective_paused = self.paused || fullscreen_paused;
        self.suppressed
            .retain(|hwnd, (pid, _)| self.desktop.process_id(*hwnd) == Some(*pid));
        for (hwnd, (_, name)) in &mut self.suppressed {
            if let Some(window) = windows.iter().find(|window| window.hwnd == *hwnd) {
                if let Some(monitor) = monitors
                    .iter()
                    .find(|monitor| monitor.handle == window.monitor_handle)
                {
                    *name = monitor.name.clone();
                }
            }
        }
        self.originals
            .retain(|hwnd, saved| self.desktop.process_id(*hwnd) == Some(saved.pid));
        self.pin_pids
            .retain(|hwnd, pid| self.desktop.process_id(*hwnd) == Some(*pid));
        self.parked_pins
            .retain(|(_, pin, pid)| self.desktop.process_id(pin.hwnd) == Some(*pid));

        // Manual pins follow their window when it moves between monitors, and survive
        // minimize / Virtual Desktop cloaking while their process/HWND stays alive.
        let old_pins = std::mem::take(&mut self.pins);
        let previous_auto: HashMap<_, _> = old_pins
            .iter()
            .filter(|(_, pin)| matches!(pin.source, PinSource::AutoRule(_)))
            .map(|(name, pin)| (name.clone(), pin.hwnd))
            .collect();
        for (old_mon, pin) in old_pins {
            if matches!(pin.source, PinSource::Manual) || effective_paused {
                if let Some(win) = windows.iter().find(|w| w.hwnd == pin.hwnd) {
                    self.pin_pids.insert(win.hwnd, win.pid);
                    if let Some(mon) = monitors.iter().find(|m| m.handle == win.monitor_handle) {
                        self.pins.entry(mon.name.clone()).or_insert(pin);
                    }
                } else if let Some(&pid) = self.pin_pids.get(&pin.hwnd) {
                    if self.desktop.process_id(pin.hwnd) == Some(pid)
                        && !self.parked_pins.iter().any(|(_, p, _)| p.hwnd == pin.hwnd)
                    {
                        self.parked_pins.push((old_mon, pin, pid));
                    }
                }
            }
        }
        let parked = std::mem::take(&mut self.parked_pins);
        for (parked_mon, pin, pid) in parked {
            if let Some(win) = windows
                .iter()
                .find(|w| w.hwnd == pin.hwnd && w.pid == pid)
            {
                if let Some(mon) = monitors.iter().find(|m| m.handle == win.monitor_handle) {
                    if !self.pins.contains_key(&mon.name) {
                        self.pins.insert(mon.name.clone(), pin);
                        continue;
                    }
                }
            }
            if self.desktop.process_id(pin.hwnd) == Some(pid) {
                self.parked_pins.push((parked_mon, pin, pid));
            }
        }
        if !effective_paused {
            for mon in &monitors {
                if self.pins.contains_key(&mon.name) {
                    continue;
                }
                if let Some((rule, win)) = first_rule_match(
                    &cfg,
                    &windows,
                    mon.handle,
                    &self.suppressed,
                    previous_auto.get(&mon.name).copied(),
                ) {
                    self.pin_pids.insert(win.hwnd, win.pid);
                    self.pins.insert(
                        mon.name.clone(),
                        PinnedTarget {
                            hwnd: win.hwnd,
                            side: rule.side,
                            size_percent: rule.size_percent,
                            source: PinSource::AutoRule(rule.name.clone()),
                        },
                    );
                }
            }
        }

        let active_monitor = self
            .selected_monitor
            .as_ref()
            .and_then(|name| monitors.iter().find(|m| &m.name == name))
            .or_else(|| {
                windows
                    .iter()
                    .find(|w| w.is_foreground)
                    .and_then(|w| monitors.iter().find(|m| m.handle == w.monitor_handle))
            })
            .or_else(|| monitors.iter().find(|m| m.is_primary))
            .or_else(|| monitors.first())
            .cloned();
        let mut placements = Vec::new();
        let mut errors = Vec::new();
        let mut error_process: Option<String> = None;
        if apply && !effective_paused {
            self.last_retile_at = Instant::now();
        }
        for mon in &monitors {
            let settings = cfg.display_settings(&mon.name);
            let pin = self.pins.get(&mon.name);
            if pin.is_none() && !cfg.general.tile_without_pin {
                continue;
            }
            let remaining: Vec<_> = windows
                .iter()
                .filter(|w| w.monitor_handle == mon.handle)
                .filter(|w| {
                    Some(w.hwnd) != pin.map(|p| p.hwnd)
                        && cfg.allows_remaining_window(&w.process_name)
                })
                .map(|w| w.hwnd)
                .collect();
            let fg = windows
                .iter()
                .find(|w| w.is_foreground && remaining.contains(&w.hwnd))
                .map(|w| w.hwnd)
                .or(self.last_remaining_fg.filter(|h| remaining.contains(h)));
            let layout = compute_layout(
                mon.work_area,
                settings.gap_px,
                pin.map(|p| (p.hwnd, p.side, p.size_percent)),
                settings.remaining_mode,
                &remaining,
                fg,
            );
            for target in layout.placements {
                let Some(win) = windows.iter().find(|w| w.hwnd == target.hwnd) else {
                    continue;
                };
                if apply && !effective_paused && !rects_close(win.rect, target.rect) {
                    if !self.originals.contains_key(&win.hwnd) {
                        match self.desktop.capture(win) {
                            Ok(saved) => {
                                self.originals.insert(win.hwnd, saved);
                            }
                            Err(err) => {
                                errors.push(err);
                                continue;
                            }
                        }
                    }
                    if let Err(err) = self.desktop.apply(target.hwnd, target.rect) {
                        errors.push(format!("{} — {err}", win.title));
                        if error_process.is_none() {
                            error_process = Some(win.process_name.clone());
                        }
                        continue;
                    }
                }
                // Only report the selected monitor in its preview and placement list.
                if active_monitor.as_ref().map(|m| m.handle) == Some(mon.handle) {
                    placements.push(WindowPlacementSummary {
                        hwnd: win.hwnd,
                        title: win.title.clone(),
                        process_name: win.process_name.clone(),
                        is_pinned: target.is_pinned,
                        rect: target.rect,
                    });
                }
            }
        }
        let pinned = active_monitor
            .as_ref()
            .and_then(|m| self.pins.get(&m.name))
            .cloned();
        let pinned_window = pinned
            .as_ref()
            .and_then(|p| windows.iter().find(|w| w.hwnd == p.hwnd))
            .cloned();
        if apply && !effective_paused {
            self.last_error = None;
            self.last_error_process = None;
        }
        if !errors.is_empty() {
            self.last_error = Some(errors.join(" • "));
            self.last_error_process = error_process;
        }
        let lang = cfg.general.language;
        let t = tr(lang);
        let status = if self.last_error.is_some() {
            t.msg_some_arrange_failed.into()
        } else if fullscreen_paused {
            t.msg_paused_fullscreen.into()
        } else {
            message.unwrap_or_else(|| {
                if self.paused {
                    t.msg_paused.into()
                } else if let Some(win) = &pinned_window {
                    t.pinned_status(lang, &win.title)
                } else {
                    t.monitoring_status(lang, windows.len(), monitors.len())
                }
            })
        };
        if let Ok(mut snap) = self.snapshot.write() {
            snap.paused = self.paused;
            snap.fullscreen_paused = fullscreen_paused;
            snap.loading = false;
            snap.pinned = pinned;
            snap.pinned_window = pinned_window;
            snap.pins = self.pins.values().cloned().collect();
            snap.suppressed_windows = active_monitor
                .as_ref()
                .map(|m| {
                    self.suppressed
                        .values()
                        .filter(|(_, name)| name == &m.name)
                        .count()
                })
                .unwrap_or(0);
            snap.can_restore = !self.originals.is_empty();
            snap.active_monitor = active_monitor;
            snap.monitors = monitors;
            snap.open_windows = windows;
            snap.placements = placements;
            snap.hotkey_status = self.hotkey_status.clone();
            snap.status_message = status;
            snap.last_error = self.last_error.clone();
            snap.last_error_process = self.last_error_process.clone();
        }
        true
    }
}

fn first_rule_match<'a>(
    cfg: &'a AppConfig,
    windows: &'a [WindowInfo],
    monitor: isize,
    suppressed: &HashMap<isize, (u32, String)>,
    preferred_window: Option<isize>,
) -> Option<(&'a crate::config::AutoRule, &'a WindowInfo)> {
    cfg.rules.iter().find_map(|rule| {
        let eligible = |window: &&WindowInfo| {
            window.monitor_handle == monitor
                && !suppressed.contains_key(&window.hwnd)
                && rule.matches(&window.process_name, &window.title)
        };
        let preferred = windows
            .iter()
            .filter(eligible)
            .find(|window| Some(window.hwnd) == preferred_window);
        preferred
            .or_else(|| windows.iter().find(eligible))
            .map(|window| (rule, window))
    })
}

fn rects_close(a: PixelRect, b: PixelRect) -> bool {
    (a.left - b.left).abs() <= 2
        && (a.top - b.top).abs() <= 2
        && (a.right - b.right).abs() <= 2
        && (a.bottom - b.bottom).abs() <= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AnchorSide, AutoRule, DisplayConfig, RemainingMode};
    use windows::Win32::Foundation::RECT;

    #[derive(Default)]
    struct FakeDesktop {
        windows: Vec<WindowInfo>,
        monitors: Vec<MonitorInfo>,
        hidden: HashMap<isize, u32>,
        moved: Vec<(isize, PixelRect)>,
        restored: Vec<SavedWindow>,
        fullscreen_active: bool,
        fail_apply: bool,
        fail_restore: bool,
    }
    impl DesktopBackend for FakeDesktop {
        fn windows(&self) -> Vec<WindowInfo> {
            self.windows.clone()
        }
        fn monitors(&self) -> Vec<MonitorInfo> {
            self.monitors.clone()
        }
        fn foreground(&self) -> Option<isize> {
            self.windows
                .iter()
                .find(|w| w.is_foreground)
                .map(|w| w.hwnd)
        }
        fn is_fullscreen_active(&self, _monitors: &[MonitorInfo]) -> bool {
            self.fullscreen_active
        }
        fn process_id(&self, hwnd: isize) -> Option<u32> {
            self.windows
                .iter()
                .find(|w| w.hwnd == hwnd)
                .map(|w| w.pid)
                .or_else(|| self.hidden.get(&hwnd).copied())
        }
        fn capture(&self, w: &WindowInfo) -> Result<SavedWindow, String> {
            Ok(SavedWindow {
                hwnd: w.hwnd,
                pid: w.pid,
                placement: WINDOWPLACEMENT {
                    showCmd: 3,
                    rcNormalPosition: RECT {
                        left: w.rect.left,
                        top: w.rect.top,
                        right: w.rect.right,
                        bottom: w.rect.bottom,
                    },
                    ..Default::default()
                },
            })
        }
        fn apply(&mut self, hwnd: isize, rect: PixelRect) -> Result<(), String> {
            if self.fail_apply {
                return Err("Simulated access denied".into());
            }
            self.moved.push((hwnd, rect));
            self.windows
                .iter_mut()
                .find(|w| w.hwnd == hwnd)
                .unwrap()
                .rect = rect;
            Ok(())
        }
        fn restore(&mut self, s: &SavedWindow) -> Result<(), String> {
            if self.fail_restore {
                return Err("Simulated restore failure".into());
            }
            self.restored.push(s.clone());
            Ok(())
        }
    }
    fn rect(left: i32) -> PixelRect {
        PixelRect {
            left,
            top: 0,
            right: left + 1920,
            bottom: 1080,
        }
    }
    fn window(hwnd: isize, monitor: isize) -> WindowInfo {
        WindowInfo {
            hwnd,
            pid: hwnd as u32,
            process_name: "example.exe".into(),
            title: "Example call".into(),
            monitor_handle: monitor,
            rect: PixelRect {
                left: 100,
                top: 100,
                right: 900,
                bottom: 700,
            },
            is_foreground: hwnd == 101,
        }
    }
    fn rule(name: &str, side: AnchorSide) -> AutoRule {
        AutoRule {
            name: name.into(),
            process: "example.exe".into(),
            title_contains: Some("call".into()),
            side,
            size_percent: 30,
            enabled: true,
        }
    }
    fn engine() -> LayoutCoordinator<FakeDesktop> {
        let config = AppConfig {
            rules: vec![
                rule("First", AnchorSide::Left),
                rule("Second", AnchorSide::Right),
            ],
            ..Default::default()
        };
        let desktop = FakeDesktop {
            windows: vec![
                window(101, 1),
                window(102, 1),
                window(201, 2),
                window(202, 2),
            ],
            monitors: vec![
                MonitorInfo {
                    handle: 1,
                    name: "Display A".into(),
                    bounds: rect(0),
                    work_area: rect(0),
                    dpi: 96,
                    is_primary: true,
                },
                MonitorInfo {
                    handle: 2,
                    name: "Display B".into(),
                    bounds: rect(1920),
                    work_area: rect(1920),
                    dpi: 144,
                    is_primary: false,
                },
            ],
            ..Default::default()
        };
        let mut engine = LayoutCoordinator::with_backend(
            Arc::new(RwLock::new(config)),
            Arc::new(RwLock::new(EngineSnapshot::default())),
            desktop,
        );
        engine.refresh_snapshot_only();
        engine
    }

    #[test]
    fn unpin_suppression_survives_refresh_minimize_and_clears_on_close() {
        let mut e = engine();
        e.handle_command(EngineCommand::Unpin);
        assert!(!e.pins.values().any(|p| p.hwnd == 101));
        e.handle_command(EngineCommand::RefreshSnapshot);
        assert!(!e.pins.values().any(|p| p.hwnd == 101));
        let idx = e
            .desktop
            .windows
            .iter()
            .position(|w| w.hwnd == 101)
            .unwrap();
        let w = e.desktop.windows.remove(idx);
        e.desktop.hidden.insert(w.hwnd, w.pid);
        e.handle_command(EngineCommand::WinEvent(WinEventKind::HideOrMinimize(101)));
        assert!(e.suppressed.contains_key(&101));
        e.desktop.hidden.remove(&101);
        e.desktop.windows.push(w);
        e.handle_command(EngineCommand::RefreshSnapshot);
        assert!(!e.pins.values().any(|p| p.hwnd == 101));
        e.desktop.windows.retain(|w| w.hwnd != 101);
        e.handle_command(EngineCommand::WinEvent(WinEventKind::Destroy(101)));
        assert!(!e.suppressed.contains_key(&101));
    }
    #[test]
    fn resume_rules_and_recycled_window_identity() {
        let mut engine = engine();
        engine.handle_command(EngineCommand::Unpin);
        assert!(engine.suppressed.contains_key(&101));
        engine.handle_command(EngineCommand::ResumeRules);
        assert!(engine.suppressed.is_empty());
        // Keep the replacement pin stable when rules are re-enabled.
        assert_eq!(engine.pins["Display A"].hwnd,102);
        engine.handle_command(EngineCommand::Unpin);
        let suppressed_hwnd = 102;
        engine.desktop.windows.iter_mut().find(|window| window.hwnd == suppressed_hwnd).unwrap().pid = 999;
        engine.handle_command(EngineCommand::RefreshSnapshot);
        assert!(!engine.suppressed.contains_key(&suppressed_hwnd));
    }

    #[test]
    fn rule_edits_priority_and_manual_override_are_applied() {
        let mut e = engine();
        assert_eq!(e.pins["Display A"].side, AnchorSide::Left);
        e.config.write().unwrap().rules.swap(0, 1);
        e.handle_command(EngineCommand::ConfigChanged);
        assert_eq!(e.pins["Display A"].side, AnchorSide::Right);
        e.config.write().unwrap().rules[0].size_percent = 45;
        e.handle_command(EngineCommand::ConfigChanged);
        assert_eq!(e.pins["Display A"].size_percent, 45);
        e.handle_command(EngineCommand::SwapPinnedSide);
        assert_eq!(e.pins["Display A"].side, AnchorSide::Left);
        e.handle_command(EngineCommand::RefreshSnapshot);
        assert_eq!(e.pins["Display A"].side, AnchorSide::Left);
        e.config.write().unwrap().rules.clear();
        e.handle_command(EngineCommand::ConfigChanged);
        assert!(matches!(e.pins["Display A"].source, PinSource::Manual));
    }
    #[test]
    fn each_display_has_independent_pin_and_settings() {
        let mut e = engine();
        e.config.write().unwrap().displays.insert(
            "Display B".into(),
            DisplayConfig {
                gap_px: 12,
                remaining_mode: RemainingMode::Split,
                ..Default::default()
            },
        );
        e.handle_command(EngineCommand::PinWindow {
            hwnd: 201,
            side: AnchorSide::Right,
            size_percent: 40,
            source: PinSource::Manual,
        });
        assert_eq!(e.pins.len(), 2);
        assert_eq!(e.pins["Display B"].size_percent, 40);
        assert_eq!(e.pins["Display A"].side, AnchorSide::Left);
        let snap = e.snapshot.read().unwrap();
        assert_eq!(snap.active_monitor.as_ref().unwrap().name, "Display B");
        assert!(snap.placements.iter().all(|p| p.rect.left >= 1920));
        assert_eq!(snap.pins.len(), 2);
    }
    #[test]
    fn restore_keeps_originals_across_retiles_and_pauses_automation() {
        let mut e = engine();
        let original = e.desktop.windows[0].rect;
        e.handle_command(EngineCommand::Retile);
        e.handle_command(EngineCommand::Retile);
        assert!(e.snapshot.read().unwrap().can_restore);
        e.handle_command(EngineCommand::RestoreLayout);
        assert!(e.paused);
        assert!(!e.config.read().unwrap().general.enabled);
        assert!(!e.snapshot.read().unwrap().can_restore);
        let saved = e.desktop.restored.iter().find(|w| w.hwnd == 101).unwrap();
        assert_eq!(saved.placement.rcNormalPosition.left, original.left);
        assert_eq!(saved.placement.rcNormalPosition.right, original.right);
        assert_eq!(saved.placement.showCmd, 3);
        let count = e.desktop.moved.len();
        e.handle_command(EngineCommand::WinEvent(WinEventKind::Foreground(102)));
        assert_eq!(e.desktop.moved.len(), count);
    }
    #[test]
    fn failed_restore_remains_retryable_and_closed_windows_are_skipped() {
        let mut e = engine();
        e.handle_command(EngineCommand::Retile);
        e.desktop.fail_restore = true;
        e.handle_command(EngineCommand::RestoreLayout);
        assert!(e
            .snapshot
            .read()
            .unwrap()
            .last_error
            .as_ref()
            .unwrap()
            .contains("Retry"));
        assert!(!e.originals.is_empty());
        e.handle_command(EngineCommand::RefreshSnapshot);
        assert!(e
            .snapshot
            .read()
            .unwrap()
            .last_error
            .as_ref()
            .unwrap()
            .contains("Retry"));
        e.desktop.fail_restore = false;
        e.desktop.windows.retain(|w| w.hwnd != 101);
        e.handle_command(EngineCommand::RestoreLayout);
        assert!(e.originals.is_empty());
        assert!(!e.desktop.restored.iter().any(|w| w.hwnd == 101));
    }
    #[test]
    fn registration_status_survives_engine_snapshots_and_apply_failure_is_visible() {
        let mut e = engine();
        let status = HotkeyBindingStatus {
            action_label: "Pin".into(),
            shortcut: "Alt+P".into(),
            registered: true,
            error: None,
        };
        e.handle_command(EngineCommand::HotkeyStatus(vec![status.clone()]));
        e.handle_command(EngineCommand::RefreshSnapshot);
        assert_eq!(e.snapshot.read().unwrap().hotkey_status, vec![status]);
        e.desktop.fail_apply = true;
        e.handle_command(EngineCommand::Retile);
        let snap = e.snapshot.read().unwrap();
        assert!(snap.last_error.as_ref().unwrap().contains("access denied"));
        assert_eq!(snap.last_error_process.as_deref(), Some("example.exe"));
        assert!(!snap.status_message.contains("Windows arranged."));
    }
    #[test]
    fn auto_pin_stays_stable_when_window_order_changes() {
        let mut engine = engine();
        let original = engine.pins["Display A"].hwnd;
        engine.desktop.windows.swap(0, 1);
        engine.handle_command(EngineCommand::RefreshSnapshot);
        assert_eq!(engine.pins["Display A"].hwnd, original);
    }

    #[test]
    fn unpin_hotkey_uses_the_foreground_display() {
        let mut engine = engine();
        engine.handle_command(EngineCommand::SelectMonitor("Display A".into()));
        for window in &mut engine.desktop.windows {
            window.is_foreground = window.hwnd == 201;
        }
        engine.handle_command(EngineCommand::UnpinForeground);
        assert!(engine.suppressed.contains_key(&201));
        assert_eq!(engine.pins["Display A"].hwnd, 101);
    }

    #[test]
    fn closed_or_paused_pin_requests_report_failure() {
        let mut e = engine();
        e.handle_command(EngineCommand::PinWindow {
            hwnd: 999,
            side: AnchorSide::Left,
            size_percent: 30,
            source: PinSource::Manual,
        });
        assert!(e
            .snapshot
            .read()
            .unwrap()
            .last_error
            .as_ref()
            .unwrap()
            .contains("no longer"));
        e.handle_command(EngineCommand::SetPaused(true));
        e.handle_command(EngineCommand::PinWindow {
            hwnd: 101,
            side: AnchorSide::Left,
            size_percent: 30,
            source: PinSource::Manual,
        });
        assert!(e
            .snapshot
            .read()
            .unwrap()
            .last_error
            .as_ref()
            .unwrap()
            .contains("Resume"));
    }

    #[test]
    fn skips_tiling_when_no_window_is_pinned_unless_enabled() {
        let mut e = engine();
        e.config.write().unwrap().rules.clear();
        e.pins.clear();
        e.handle_command(EngineCommand::Retile);
        assert!(e.desktop.moved.is_empty());
        assert!(e.snapshot.read().unwrap().placements.is_empty());

        e.config.write().unwrap().general.tile_without_pin = true;
        e.handle_command(EngineCommand::Retile);
        assert!(!e.desktop.moved.is_empty());
        assert!(!e.snapshot.read().unwrap().placements.is_empty());
    }

    #[test]
    fn pauses_tiling_during_fullscreen_and_resumes_afterward() {
        let mut e = engine();
        e.desktop.fullscreen_active = true;
        e.handle_command(EngineCommand::Retile);
        assert!(e.desktop.moved.is_empty());
        let snap = e.snapshot.read().unwrap();
        assert!(snap.fullscreen_paused);
        assert!(!snap.paused);
        assert!(snap.status_message.contains("fullscreen"));
        drop(snap);

        e.desktop.fullscreen_active = false;
        e.handle_command(EngineCommand::WinEvent(WinEventKind::Foreground(102)));
        assert!(!e.desktop.moved.is_empty());
        assert!(!e.snapshot.read().unwrap().fullscreen_paused);
    }

    #[test]
    fn split_order_stays_stable_across_z_order_changes() {
        let mut e = engine();
        e.config.write().unwrap().displays.insert(
            "Display A".into(),
            DisplayConfig {
                remaining_mode: RemainingMode::Split,
                ..Default::default()
            },
        );
        let mut w3 = window(103, 1);
        w3.is_foreground = false;
        e.desktop.windows.push(w3);
        e.handle_command(EngineCommand::Retile);

        let rect_102 = e.desktop.windows.iter().find(|w| w.hwnd == 102).unwrap().rect;
        let rect_103 = e.desktop.windows.iter().find(|w| w.hwnd == 103).unwrap().rect;
        assert_ne!(rect_102, rect_103);

        // Simulate Windows Z-order change when user clicks window 103.
        let pos_102 = e.desktop.windows.iter().position(|w| w.hwnd == 102).unwrap();
        let pos_103 = e.desktop.windows.iter().position(|w| w.hwnd == 103).unwrap();
        e.desktop.windows.swap(pos_102, pos_103);
        for w in &mut e.desktop.windows {
            w.is_foreground = w.hwnd == 103;
        }
        e.last_retile_at = Instant::now() - Duration::from_secs(1);
        e.handle_command(EngineCommand::WinEvent(WinEventKind::Foreground(103)));

        assert_eq!(
            e.desktop.windows.iter().find(|w| w.hwnd == 102).unwrap().rect,
            rect_102
        );
        assert_eq!(
            e.desktop.windows.iter().find(|w| w.hwnd == 103).unwrap().rect,
            rect_103
        );
    }

    #[test]
    fn manual_pin_survives_minimize_and_restores_when_shown_again() {
        let mut e = engine();
        e.config.write().unwrap().rules.clear();
        e.handle_command(EngineCommand::PinWindow {
            hwnd: 101,
            side: AnchorSide::Left,
            size_percent: 35,
            source: PinSource::Manual,
        });
        assert_eq!(e.pins["Display A"].hwnd, 101);

        let idx = e
            .desktop
            .windows
            .iter()
            .position(|w| w.hwnd == 101)
            .unwrap();
        let w = e.desktop.windows.remove(idx);
        e.desktop.hidden.insert(w.hwnd, w.pid);
        e.handle_command(EngineCommand::WinEvent(WinEventKind::HideOrMinimize(101)));
        assert!(!e.pins.contains_key("Display A"));
        assert_eq!(e.parked_pins.len(), 1);

        e.desktop.hidden.remove(&101);
        e.desktop.windows.push(w);
        e.handle_command(EngineCommand::WinEvent(WinEventKind::Show(101)));
        assert_eq!(e.pins["Display A"].hwnd, 101);
        assert_eq!(e.pins["Display A"].size_percent, 35);
        assert!(matches!(e.pins["Display A"].source, PinSource::Manual));
    }

    #[test]
    fn desktop_drag_of_pinned_window_updates_size_and_side() {
        let mut e = engine();
        e.handle_command(EngineCommand::PinWindow {
            hwnd: 101,
            side: AnchorSide::Left,
            size_percent: 30,
            source: PinSource::Manual,
        });

        // User drags the right edge of pinned window 101 to ~50% width (960px).
        e.desktop
            .windows
            .iter_mut()
            .find(|w| w.hwnd == 101)
            .unwrap()
            .rect = PixelRect {
            left: 0,
            top: 0,
            right: 960,
            bottom: 1080,
        };
        e.handle_command(EngineCommand::WinEvent(WinEventKind::MoveSizeEnd(101)));
        assert_eq!(e.pins["Display A"].size_percent, 50);
        assert_eq!(e.pins["Display A"].side, AnchorSide::Left);

        // User drags pinned window 101 to the right edge at ~40% width (768px).
        e.desktop
            .windows
            .iter_mut()
            .find(|w| w.hwnd == 101)
            .unwrap()
            .rect = PixelRect {
            left: 1152,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        e.handle_command(EngineCommand::WinEvent(WinEventKind::MoveSizeEnd(101)));
        assert_eq!(e.pins["Display A"].size_percent, 40);
        assert_eq!(e.pins["Display A"].side, AnchorSide::Right);
    }
}
