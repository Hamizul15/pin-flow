use crate::config::AnchorSide;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PixelRect {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub handle: isize,
    pub name: String,
    pub bounds: PixelRect,
    pub work_area: PixelRect,
    pub dpi: u32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub pid: u32,
    pub monitor_handle: isize,
    pub rect: PixelRect,
    pub is_foreground: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinSource {
    Manual,
    AutoRule(String),
}

impl PinSource {
    pub fn label(&self) -> String {
        match self {
            Self::Manual => "Manual Pin".to_string(),
            Self::AutoRule(name) => format!("Auto-Rule: {name}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedTarget {
    pub hwnd: isize,
    pub side: AnchorSide,
    pub size_percent: u8,
    pub source: PinSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPlacementSummary {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub is_pinned: bool,
    pub rect: PixelRect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyBindingStatus {
    pub action_label: String,
    pub shortcut: String,
    pub registered: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EngineSnapshot {
    pub paused: bool,
    pub fullscreen_paused: bool,
    pub loading: bool,
    pub pinned: Option<PinnedTarget>,
    pub pinned_window: Option<WindowInfo>,
    pub open_windows: Vec<WindowInfo>,
    pub monitors: Vec<MonitorInfo>,
    pub active_monitor: Option<MonitorInfo>,
    pub placements: Vec<WindowPlacementSummary>,
    pub hotkey_status: Vec<HotkeyBindingStatus>,
    pub status_message: String,
    pub last_error: Option<String>,
    pub last_error_process: Option<String>,
    pub pins: Vec<PinnedTarget>,
    pub suppressed_windows: usize,
    pub can_restore: bool,
}

impl Default for EngineSnapshot {
    fn default() -> Self {
        Self {
            paused: false,
            fullscreen_paused: false,
            loading: true,
            pinned: None,
            pinned_window: None,
            open_windows: Vec::new(),
            monitors: Vec::new(),
            active_monitor: None,
            placements: Vec::new(),
            hotkey_status: Vec::new(),
            status_message: "Scanning open windows...".to_string(),
            last_error: None,
            last_error_process: None,
            pins: Vec::new(),
            suppressed_windows: 0,
            can_restore: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinEventKind {
    Show(isize),
    HideOrMinimize(isize),
    Destroy(isize),
    Foreground(isize),
    NameChange(isize),
    MoveSizeEnd(isize),
}

#[derive(Debug, Clone)]
pub enum EngineCommand {
    PinWindow {
        hwnd: isize,
        side: AnchorSide,
        size_percent: u8,
        source: PinSource,
    },
    PinForeground {
        side: AnchorSide,
    },
    Unpin,
    UnpinForeground,
    SwapPinnedSide,
    SelectMonitor(String),
    UpdatePinned {
        side: AnchorSide,
        size_percent: u8,
    },
    ResumeRules,
    RestoreLayout,
    DismissError,
    HotkeyStatus(Vec<HotkeyBindingStatus>),
    TogglePause,
    SetPaused(bool),
    Retile,
    RefreshSnapshot,
    ConfigChanged,
    WinEvent(WinEventKind),
    HotkeyTriggered(Box<EngineCommand>),
    ShowSettings,
    Quit,
}
