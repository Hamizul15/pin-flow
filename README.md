# PinFlow

PinFlow pins one application on each display and arranges other eligible windows around it.

## Getting started

1. Open PinFlow and choose a display.
2. Select a window, then click **Pin window**.
3. Choose **Focus** to give the active app the remaining space, or **Split** to arrange all eligible apps.
4. Adjust the pinned width and window spacing for that display.

**Unpin** suspends automatic rules for that window until it closes. Use **Re-enable auto rules** to allow it again.
**Restore previous layout** restores the positions and maximized states saved before PinFlow first moved each window during the current session. It pauses auto-layout. Closed windows are skipped. Failed restores can be retried.

## Automatic rules

Use **Create rule** from the selected window or open **Auto rules**. Match a process name and an optional title fragment. Edit a rule to change its name, match conditions, enabled state, side, and width.

Rules are evaluated from top to bottom independently on each connected display. The first match wins. Manual pins and manual size or side adjustments take precedence until unpinned or closed.

## Shortcuts and the tray

Open **Shortcuts** and click **Record**, then press a combination with Ctrl, Alt, or Win. Escape cancels. Registration errors appear beside the shortcut.

Closing the settings window keeps PinFlow in the system tray. Use **More options > Exit PinFlow** to quit.
Enable **Start PinFlow with Windows** in **Settings & help** to launch in the tray after sign-in.

## Installation

Run **PinFlow-Setup.exe** for a per-user installation, a Start menu shortcut, and an entry in Windows Installed apps. An administrator account is not required.
The portable ZIP includes **pinflow.exe** and this guide.

Settings are saved in **%APPDATA%\pinflow\config.toml**. Existing settings remain compatible. Per-display settings are stored by Windows display name. Saved window positions belong to the current running session.
For a separate configuration, run **pinflow.exe --config "C:\path\config.toml"**.

## Development

Run **cargo test --locked --offline** for deterministic engine, layout, configuration, and UI rendering tests.
Run **powershell -NoProfile -ExecutionPolicy Bypass -File packaging\build.ps1** to build the release binary, portable ZIP, and Windows setup using the Windows IExpress packager.
