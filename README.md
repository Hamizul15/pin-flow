<p align="center">
  <img src="assets/pinflow-icon.png" alt="PinFlow logo" width="84" />
</p>

<h1 align="center">PinFlow</h1>

<p align="center">
  Event-driven Windows utility to pin an anchor window per display (Left, Right, Top, or Bottom) and tile remaining windows around it.
</p>

<p align="center">
  <a href="https://github.com/Hamizul15/pin-flow/releases/latest"><img src="https://img.shields.io/github/v/release/Hamizul15/pin-flow?label=Download" alt="Latest Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6" alt="Windows 10/11" />
</p>

<p align="center">
  <img src="assets/preview-layout.png" alt="PinFlow Window Layout" width="820" />
</p>

## Download

Download the latest **`PinFlow-Setup.exe`** from [GitHub Releases](https://github.com/Hamizul15/pin-flow/releases/latest).

> [!NOTE]
> Because `PinFlow-Setup.exe` is not yet code-signed, Windows Defender SmartScreen may show *"Windows protected your PC"* on first launch. Click **More info** → **Run anyway** if you trust the build, or build from source below.

## Screenshots

### Desktop Tiling & On-Screen Feedback
![PinFlow Desktop Tiling](assets/preview-desktop.png)

### Auto Rules (Dark Theme)
![PinFlow Auto Rules](assets/preview-rules.png)

## Getting started

1. Open PinFlow and choose a display.
2. Select an open window, then click **Pin window**.
3. Choose **Focus** to give the active app the remaining space, or **Split** to arrange all eligible apps in a stable side-by-side or stacked layout.
4. Adjust the pinned side, size (`15%–70%`), and window spacing for that display in the app or by dragging the pinned window edge directly on the desktop.

PinFlow leaves displays untouched when nothing is pinned unless **Arrange windows even when nothing is pinned** is enabled in **Settings**. Manual pins are preserved across minimize and Virtual Desktop switches while the window remains open, and auto-tiling pauses automatically when a fullscreen app is active.

**Unpin** suspends automatic rules for that window until it closes. Use **Re-enable auto rules** to allow it again.
**Restore previous layout** restores the positions and maximized states saved before PinFlow first moved each window during the current session. It pauses auto-layout. Closed windows are skipped. Failed restores can be retried.

## Automatic rules

Use **Create rule** from the selected window or open **Auto Rules**. Match a process name and an optional title fragment. Each rule supports quick enable/disable toggling, priority reordering, editing (side, size, match conditions), and inline delete confirmation.

Rules are evaluated from top to bottom independently on each connected display. The first match wins. Manual pins and manual size or side adjustments take precedence until unpinned or closed.

## Shortcuts, OSD, and the tray

Open **Shortcuts** and click **Record** (or type directly in the field) to bind a shortcut with Ctrl, Alt, or Win (`Super`), or click **Clear** to unbind. Escape cancels recording. Registration errors appear beside the shortcut, and global shortcuts show a brief non-intrusive on-screen toast (**Settings** > *Show on-screen feedback*).

Default shortcuts:
- `Super+Alt+Left` / `Super+Alt+Right` — Pin active window left / right
- `Super+Alt+U` — Unpin active anchor
- `Super+Alt+P` — Pause / Resume auto-layout
- `Super+Alt+T` — Re-tile all windows

Click or double-click the system tray icon to open PinFlow. Closing the window keeps PinFlow in the system tray; right-click the tray icon and choose **Exit PinFlow** to quit.

## Settings & localization

Open **Settings** from the bottom of the navigation rail to access:
- **Using PinFlow** — Collapsible quick-start guide
- **Language** — Switch instantly between **English** and **Bahasa Indonesia**
- **Theme** — Choose **Light**, **Dark**, or **Follow Windows**
- **Startup & behavior** — *Start PinFlow with Windows*, fullscreen auto-pause, arrange-without-pin, and shortcut OSD toggles
- **Configuration & actions** — Restore previous layout, open the config folder, or reload `config.toml`

## Installation

Run **PinFlow-Setup.exe** for a per-user installation, a Start menu shortcut, and an entry in Windows Installed apps. An administrator account is not required.

Settings are saved in `%APPDATA%\pinflow\config.toml`. Existing settings remain compatible. Per-display settings are stored by Windows display name. Saved window positions belong to the current running session.
For a separate configuration, run `pinflow.exe --config "C:\path\config.toml"`.

## Development

Run `cargo test --locked --offline` (with MSVC `vcvars64.bat` initialized) for deterministic engine, layout, configuration, and UI rendering tests.
Run `powershell -NoProfile -ExecutionPolicy Bypass -File packaging\build.ps1` to build the release binary and **PinFlow-Setup.exe** using the Windows IExpress packager.
