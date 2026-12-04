# PinFlow — Project Setup & Architecture Blueprint (Rust Desktop App)

> **Target Platform:** Windows 10 / Windows 11 (x64)  
> **Language:** Rust (Edition 2021+)  
> **Purpose:** Lightweight, event-driven Windows desktop utility that pins/fixes a chosen application (e.g., WhatsApp Call) to the left or right side of the screen at a configured size, and automatically arranges all other open windows into the remaining screen space.

---

## 1. Core Concept & User Flow

1. **Always-On Background Utility:** Runs in the Windows System Tray with a lightweight native Desktop GUI (`egui` / `eframe`) for configuration, live status, and rule management.
2. **Two Ways to Pin/Fix an App:**
   - **Instant Pin (Hotkey / Tray Picker):** User focuses any window and presses a global hotkey (e.g., `Win + Alt + Left` / `Win + Alt + Right`) to pin that specific `HWND` immediately, or picks an open window from the System Tray / GUI.
   - **Auto-Rule (`config.toml` / GUI Rules):** Automatic matching by `process_name` + optional `title_contains` (e.g., `WhatsApp` + `"Call"`). When the matching window appears, it is automatically pinned; when closed/minimized, the remaining windows expand back to 100%.
3. **Remaining Space Modes:**
   - **Focus (Monocle) Mode:** The active non-pinned window fills 100% of the remaining work area.
   - **Split (Stack) Mode:** All visible non-pinned windows divide the remaining work area evenly (vertical stack or grid).

---

## 2. Tech Stack & Recommended Crates (`Cargo.toml`)

```toml
[package]
name = "pinflow"
version = "0.1.0"
edition = "2021"

[dependencies]
# Official Microsoft Win32 API bindings
windows = { version = "0.58", features = [
    "Win32_Foundation",
    "Win32_Graphics_Dwm",
    "Win32_Graphics_Gdi",
    "Win32_System_Threading",
    "Win32_UI_HiDpi",
    "Win32_UI_Input_KeyboardAndMouse",
    "Win32_UI_WindowsAndMessaging",
] }

# Pure-Rust native Desktop GUI (no WebView2 bloat)
eframe = "0.29"
egui = "0.29"

# System Tray & Global Hotkeys
tray-icon = "0.19"
global-hotkey = "0.6"

# Config & Logging
serde = { version = "1.0", features = ["derive"] }
toml = "0.8"
directories = "5.0"
tracing = "0.1"
tracing-subscriber = "0.3"
```

---

## 3. Project Directory Structure

```text
pinflow/
├── Cargo.toml
├── build.rs                  # Embed Windows manifest (Per-Monitor DPI Awareness v2)
├── assets/
│   └── icon.ico              # System tray & app icon
└── src/
    ├── main.rs               # Entry point, channels, tray + GUI event loop
    ├── config.rs             # config.toml schema, load/save, default rules
    ├── state.rs              # Shared AppState (paused, pinned HWND, active mode)
    ├── win32/
    │   ├── mod.rs
    │   ├── hook.rs           # SetWinEventHook listener thread (show, destroy, foreground, min)
    │   ├── window.rs         # EnumWindows, process name, title, UWP child inspection
    │   └── dwm.rs            # DWMWA_EXTENDED_FRAME_BOUNDS & DPI-aware SetWindowPos
    ├── layout/
    │   ├── mod.rs
    │   └── engine.rs         # WorkArea calculation, Anchor rect, Focus/Split tiling math
    ├── hotkey.rs             # Global hotkey registration & handler
    ├── tray.rs               # System tray menu (Pause, Pick Window, Open Settings, Exit)
    └── ui/
        ├── mod.rs
        ├── app.rs            # eframe::App main settings window
        ├── preview.rs        # Interactive monitor layout preview widget
        └── rules_tab.rs      # Auto-rules CRUD & Ignore-list editor
```

---

## 4. System Architecture

```mermaid
flowchart LR
    A["Win32 SetWinEventHook<br/>(Background Thread)"] -->|Window Events| B["Layout Engine"]
    C["Global Hotkeys<br/>(Win+Alt+Arrows)"] -->|Pin / Unpin / Toggle| B
    D["Desktop GUI & Tray<br/>(eframe / tray-icon)"] -->|Config & Manual Pick| B
    E["config.toml<br/>(Auto-Rules & Ignore)"] --> B
    B -->|Compute Rects| F["DWM-Compensated<br/>SetWindowPos"]
    F --> G["Windows Desktop"]
```

---

## 5. Critical Windows Implementation Details

> **Important for AI Agent implementing this:** Do not skip these 5 Win32 edge cases, or window positioning on Windows 10/11 will look broken.

1. **Per-Monitor DPI Awareness v2:**
   - Call `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` at startup (or via `build.rs` manifest) so coordinates are in physical pixels across mixed-DPI monitors.
2. **DWM Invisible Border Compensation:**
   - Windows 10/11 windows have ~7px invisible resize borders on left/right/bottom.
   - Measure the difference between `GetWindowRect` and `DwmGetWindowAttribute(..., DWMWA_EXTENDED_FRAME_BOUNDS, ...)` and pad the target rect passed to `SetWindowPos` so windows sit flush with zero gaps.
3. **Window Eligibility Filtering:**
   - Only manage windows where `IsWindowVisible(hwnd)` is true, `!IsIconic(hwnd)`, not `WS_EX_TOOLWINDOW`, has non-empty title, and is not in the Ignore List (e.g., `Taskmgr.exe`, `SearchHost.exe`, `ShellExperienceHost.exe`, fullscreen games).
4. **UWP / Microsoft Store Apps (like WhatsApp Desktop):**
   - Modern Store apps run inside `ApplicationFrameHost.exe`. When reading process info, inspect child windows (`EnumChildWindows`) to resolve the real underlying executable/title if needed.
5. **Restore Before Moving:**
   - If a window is maximized (`IsZoomed(hwnd)`), call `ShowWindow(hwnd, SW_RESTORE)` before calling `SetWindowPos`, otherwise Windows ignores the resize.

---

## 6. Config Schema (`config.toml`)

```toml
[general]
enabled = true
gap_px = 6
remaining_mode = "focus"               # "focus" | "split"
manage_mode = "all_except_ignored"     # "all_except_ignored" | "only_whitelisted"

[hotkeys]
pin_left = "Super+Alt+Left"
pin_right = "Super+Alt+Right"
unpin = "Super+Alt+Down"
toggle_pause = "Super+Alt+P"
retile = "Super+Alt+R"

[[rules]]
name = "WhatsApp Call"
process = "WhatsApp.exe"
title_contains = "Call"
side = "left"            # "left" | "right"
size_percent = 30        # 15..70
enabled = true

[ignore]
# Used when manage_mode = "all_except_ignored"
processes = [
    "Taskmgr.exe",
    "SnippingTool.exe",
    "CalculatorApp.exe",
    "ApplicationFrameHost.exe"
]

[whitelist]
# Used when manage_mode = "only_whitelisted" (only these apps are auto-tiled in remaining space)
processes = [
    "Code.exe",
    "chrome.exe",
    "msedge.exe",
    "explorer.exe"
]
```

---

## 7. Desktop GUI Wireframe

The Desktop GUI (`eframe` window) opens when clicking **"Settings"** from the System Tray (or double-clicking the tray icon). Closing the window hides it to the tray instead of exiting.

```text
+-----------------------------------------------------------------------+
|  PinFlow  [● Active]                       [Pause] [Re-tile] [ X ] |
+-----------------------------------------------------------------------+
|  [ Layout & Live ]  [ Auto-Rules ]  [ Hotkeys ]  [ App Filter ]       |
+-----------------------------------------------------------------------+
|                                                                       |
|  LIVE MONITOR PREVIEW (Monitor 1: 1920x1080)                          |
|  +-----------------------+-----------------------------------------+  |
|  |                       |                                         |  |
|  |   PINNED (30% Left)   |          REMAINING SPACE (70%)          |  |
|  |   WhatsApp Call       |          Mode: [Focus v] / Split        |  |
|  |   [Swap Side] [Unpin] |          Active: VS Code                |  |
|  |                       |                                         |  |
|  +-----------------------+-----------------------------------------+  |
|                                                                       |
|  QUICK PIN OPEN WINDOW                                                |
|  Select window: [ WhatsApp - Call (WhatsApp.exe)        v ]           |
|  Side: (o) Left  ( ) Right    Width: [====o---------] 30%   Gap: 6px  |
|  [ Pin Selected Window ]      [ Save as Auto-Rule ]                   |
|                                                                       |
+-----------------------------------------------------------------------+
|  Config: %APPDATA%\pinflow\config.toml            v0.1.0           |
+-----------------------------------------------------------------------+
```

---

## 8. Implementation Milestones (For AI Agent)

- **Milestone 1 — Win32 Core & CLI Prototype:**
  - Implement `win32/window.rs` (`EnumWindows`, process name, title, eligibility filter) and `win32/dwm.rs` (DPI + DWM frame compensation + `SetWindowPos`).
  - Implement `layout/engine.rs` with `Focus` and `Split` modes for remaining space.
  - Verify by pinning a test window and tiling remaining windows via a one-shot run.
- **Milestone 2 — Real-Time Event Hook & Global Hotkeys:**
  - Implement `win32/hook.rs` (`SetWinEventHook` on a dedicated thread with a Win32 message loop) sending events over `std::sync::mpsc`.
  - Implement `hotkey.rs` (`Win+Alt+Left/Right/Down/P/R`).
- **Milestone 3 — Config, Auto-Rules & App Filtering:**
  - Implement `config.rs` (`serde` + `toml`) with auto-matching rules (`process` + `title_contains`) plus `manage_mode` (`all_except_ignored` vs `only_whitelisted`) for remaining-space tiling.
- **Milestone 4 — System Tray & Desktop GUI (`eframe`):**
  - Implement `tray.rs` (Pause/Resume, Open Window Picker submenu, Settings, Exit).
  - Implement `ui/app.rs`, `ui/preview.rs`, and `ui/rules_tab.rs` with hide-to-tray behavior.
