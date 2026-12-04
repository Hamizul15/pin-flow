use crate::config::AppConfig;
use crate::layout::engine::compute_layout;
use crate::state::{
    EngineCommand, EngineSnapshot, HotkeyBindingStatus, MonitorInfo, PinSource, PinnedTarget,
    PixelRect, WinEventKind, WindowInfo, WindowPlacementSummary,
};
use crate::win32::dwm::{apply_window_rect, enumerate_monitors};
use crate::win32::window::{enumerate_open_windows, get_foreground_hwnd, is_valid_live_window};
use std::collections::HashSet;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

pub struct LayoutCoordinator {
    pub config: Arc<RwLock<AppConfig>>,
    pub snapshot: Arc<RwLock<EngineSnapshot>>,
    paused: bool,
    pinned: Option<PinnedTarget>,
    last_remaining_fg: Option<isize>,
    last_retile_at: Instant,
    hotkey_status: Vec<HotkeyBindingStatus>,
}

impl LayoutCoordinator {
    pub fn new(config: Arc<RwLock<AppConfig>>, snapshot: Arc<RwLock<EngineSnapshot>>) -> Self {
        let initial_paused = !config.read().map(|c| c.general.enabled).unwrap_or(true);
        Self {
            config,
            snapshot,
            paused: initial_paused,
            pinned: None,
            last_remaining_fg: None,
            last_retile_at: Instant::now() - Duration::from_secs(10),
            hotkey_status: Vec::new(),
        }
    }

    pub fn set_hotkey_status(&mut self, statuses: Vec<HotkeyBindingStatus>) {
        self.hotkey_status = statuses;
        self.refresh_snapshot_only();
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn pinned_hwnd(&self) -> Option<isize> {
        self.pinned.as_ref().map(|p| p.hwnd)
    }

    pub fn handle_command(&mut self, cmd: EngineCommand) -> bool {
        match cmd {
            EngineCommand::PinWindow {
                hwnd,
                side,
                size_percent,
                source,
            } => {
                if !is_valid_live_window(hwnd) {
                    self.publish_error("Selected window is no longer visible or open.");
                    return false;
                }
                self.pinned = Some(PinnedTarget {
                    hwnd,
                    side,
                    size_percent: size_percent.clamp(15, 70),
                    source,
                });
                self.retile_now("Pinned selected window.")
            }
            EngineCommand::PinForeground { side } => {
                let Some(fg) = get_foreground_hwnd() else {
                    self.publish_error("No active foreground window to pin.");
                    return false;
                };
                let open = enumerate_open_windows();
                if !open.iter().any(|w| w.hwnd == fg) {
                    self.publish_error("Active window is not eligible for pinning.");
                    return false;
                }
                let pct = self
                    .config
                    .read()
                    .map(|c| c.general.anchor_size_percent)
                    .unwrap_or(30);
                self.pinned = Some(PinnedTarget {
                    hwnd: fg,
                    side,
                    size_percent: pct,
                    source: PinSource::Manual,
                });
                self.retile_now("Pinned foreground window.")
            }
            EngineCommand::Unpin => {
                if self.pinned.take().is_some() {
                    self.retile_now("Unpinned anchor; restored full work area.")
                } else {
                    self.refresh_snapshot_only();
                    false
                }
            }
            EngineCommand::SwapPinnedSide => {
                if let Some(pin) = self.pinned.as_mut() {
                    pin.side = pin.side.toggled();
                    let label = pin.side.label();
                    self.retile_now(&format!("Moved pinned anchor to {label}."))
                } else {
                    false
                }
            }
            EngineCommand::TogglePause => {
                self.paused = !self.paused;
                self.sync_enabled_flag();
                if self.paused {
                    self.refresh_snapshot_with_message("Auto-layout paused.")
                } else {
                    self.retile_now("Auto-layout resumed.")
                }
            }
            EngineCommand::SetPaused(p) => {
                self.paused = p;
                self.sync_enabled_flag();
                if self.paused {
                    self.refresh_snapshot_with_message("Auto-layout paused.")
                } else {
                    self.retile_now("Auto-layout resumed.")
                }
            }
            EngineCommand::Retile => self.retile_now("Re-tiled workspace."),
            EngineCommand::RefreshSnapshot => {
                self.refresh_snapshot_only();
                false
            }
            EngineCommand::ConfigChanged => {
                let enabled = self.config.read().map(|c| c.general.enabled).unwrap_or(true);
                self.paused = !enabled;
                if let Some(pin) = &mut self.pinned {
                    if matches!(pin.source, PinSource::Manual) {
                        if let Ok(cfg) = self.config.read() {
                            pin.side = cfg.general.anchor_side;
                            pin.size_percent = cfg.general.anchor_size_percent;
                        }
                    }
                }
                if self.paused {
                    self.refresh_snapshot_with_message("Configuration saved (auto-layout paused).")
                } else {
                    self.retile_now("Configuration applied.")
                }
            }
            EngineCommand::WinEvent(kind) => self.handle_win_event(kind),
            EngineCommand::ShowSettings | EngineCommand::Quit => false,
        }
    }

    fn sync_enabled_flag(&self) {
        if let Ok(mut cfg) = self.config.write() {
            cfg.general.enabled = !self.paused;
        }
    }

    fn handle_win_event(&mut self, kind: WinEventKind) -> bool {
        if let WinEventKind::Foreground(hwnd) = kind {
            if self.pinned.as_ref().map(|p| p.hwnd) != Some(hwnd) {
                self.last_remaining_fg = Some(hwnd);
            }
        }

        if self.paused {
            self.refresh_snapshot_only();
            return false;
        }

        let needs_retile = match kind {
            WinEventKind::Destroy(hwnd) | WinEventKind::HideOrMinimize(hwnd) => {
                if self.pinned.as_ref().map(|p| p.hwnd) == Some(hwnd) {
                    self.pinned = None;
                }
                true
            }
            WinEventKind::Show(_)
            | WinEventKind::Foreground(_)
            | WinEventKind::NameChange(_)
            | WinEventKind::MoveSizeEnd(_) => {
                self.last_retile_at.elapsed() >= Duration::from_millis(80)
            }
        };

        if needs_retile {
            self.retile_now("Synced desktop layout.")
        } else {
            self.refresh_snapshot_only();
            false
        }
    }

    pub fn refresh_snapshot_only(&mut self) {
        let _ = self.evaluate_and_apply(false, None);
    }

    fn retile_now(&mut self, msg: &str) -> bool {
        self.last_retile_at = Instant::now();
        self.evaluate_and_apply(true, Some(msg.to_string()))
    }

    fn publish_error(&self, err: &str) {
        if let Ok(mut snap) = self.snapshot.write() {
            snap.last_error = Some(err.to_string());
            snap.loading = false;
        }
    }

    fn refresh_snapshot_with_message(&mut self, msg: &str) -> bool {
        self.evaluate_and_apply(false, Some(msg.to_string()))
    }

    fn evaluate_and_apply(&mut self, apply_positions: bool, status_override: Option<String>) -> bool {
        let cfg = match self.config.read() {
            Ok(c) => c.clone(),
            Err(_) => return false,
        };

        let monitors = enumerate_monitors();
        let open_windows = enumerate_open_windows();

        if let Some(pin) = &self.pinned {
            if !open_windows.iter().any(|w| w.hwnd == pin.hwnd) {
                self.pinned = None;
            } else if let PinSource::AutoRule(rule_name) = &pin.source {
                if let Some(win) = open_windows.iter().find(|w| w.hwnd == pin.hwnd) {
                    let still_matches = cfg
                        .rules
                        .iter()
                        .any(|r| r.name == *rule_name && r.matches(&win.process_name, &win.title));
                    if !still_matches {
                        self.pinned = None;
                    }
                }
            }
        }

        if !self.paused && self.pinned.is_none() {
            'outer: for rule in &cfg.rules {
                for win in &open_windows {
                    if rule.matches(&win.process_name, &win.title) {
                        self.pinned = Some(PinnedTarget {
                            hwnd: win.hwnd,
                            side: rule.side,
                            size_percent: rule.size_percent,
                            source: PinSource::AutoRule(rule.name.clone()),
                        });
                        break 'outer;
                    }
                }
            }
        }

        let pinned_window = self
            .pinned
            .as_ref()
            .and_then(|p| open_windows.iter().find(|w| w.hwnd == p.hwnd).cloned());

        let active_monitor = pick_target_monitor(&monitors, pinned_window.as_ref(), &open_windows);
        let mut placements_summary = Vec::new();
        let mut apply_error: Option<String> = None;

        if let Some(mon) = &active_monitor {
            let pinned_hwnd = self.pinned.as_ref().map(|p| p.hwnd);
            let mut remaining_hwnds = Vec::new();
            let mut seen = HashSet::new();

            for win in &open_windows {
                if Some(win.hwnd) == pinned_hwnd {
                    continue;
                }
                if win.monitor_handle != mon.handle {
                    continue;
                }
                if cfg.allows_remaining_window(&win.process_name) && seen.insert(win.hwnd) {
                    remaining_hwnds.push(win.hwnd);
                }
            }

            let fg_candidate = open_windows
                .iter()
                .find(|w| w.is_foreground && Some(w.hwnd) != pinned_hwnd && remaining_hwnds.contains(&w.hwnd))
                .map(|w| w.hwnd)
                .or_else(|| self.last_remaining_fg.filter(|fg| remaining_hwnds.contains(fg)));

            let anchor_arg = self
                .pinned
                .as_ref()
                .map(|p| (p.hwnd, p.side, p.size_percent));

            let computed = compute_layout(
                mon.work_area,
                cfg.general.gap_px,
                anchor_arg,
                cfg.general.remaining_mode,
                &remaining_hwnds,
                fg_candidate,
            );

            for target in &computed.placements {
                if let Some(win) = open_windows.iter().find(|w| w.hwnd == target.hwnd) {
                    placements_summary.push(WindowPlacementSummary {
                        hwnd: win.hwnd,
                        title: win.title.clone(),
                        process_name: win.process_name.clone(),
                        is_pinned: target.is_pinned,
                        rect: target.rect,
                    });

                    if apply_positions && !self.paused && !rects_close(win.rect, target.rect) {
                        if let Err(err) = apply_window_rect(target.hwnd, target.rect) {
                            apply_error = Some(err);
                        }
                    }
                }
            }
        }

        let status_message = status_override.unwrap_or_else(|| {
            if self.paused {
                "Auto-layout paused".to_string()
            } else if let Some(win) = &pinned_window {
                format!("Pinned: {} ({})", win.title, win.process_name)
            } else {
                format!("Monitoring {} open windows", open_windows.len())
            }
        });

        if let Ok(mut snap) = self.snapshot.write() {
            snap.paused = self.paused;
            snap.loading = false;
            snap.pinned = self.pinned.clone();
            snap.pinned_window = pinned_window;
            snap.open_windows = open_windows;
            snap.monitors = monitors;
            snap.active_monitor = active_monitor;
            snap.placements = placements_summary;
            snap.hotkey_status = self.hotkey_status.clone();
            snap.status_message = status_message;
            snap.last_error = apply_error;
        }

        true
    }
}

fn pick_target_monitor(
    monitors: &[MonitorInfo],
    pinned_window: Option<&WindowInfo>,
    open_windows: &[WindowInfo],
) -> Option<MonitorInfo> {
    if let Some(pin_win) = pinned_window {
        if let Some(mon) = monitors.iter().find(|m| m.handle == pin_win.monitor_handle) {
            return Some(mon.clone());
        }
    }
    if let Some(fg_win) = open_windows.iter().find(|w| w.is_foreground) {
        if let Some(mon) = monitors.iter().find(|m| m.handle == fg_win.monitor_handle) {
            return Some(mon.clone());
        }
    }
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .cloned()
}

fn rects_close(a: PixelRect, b: PixelRect) -> bool {
    (a.left - b.left).abs() <= 2
        && (a.top - b.top).abs() <= 2
        && (a.right - b.right).abs() <= 2
        && (a.bottom - b.bottom).abs() <= 2
}
