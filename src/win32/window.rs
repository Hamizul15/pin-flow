use crate::state::{MonitorInfo, PixelRect, WindowInfo};
use crate::win32::dwm::{
    get_extended_frame_bounds, get_window_rect_raw, hwnd_from_isize, is_window_cloaked,
    isize_from_hwnd, monitor_for_window,
};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, GWL_EXSTYLE, GWL_STYLE, GW_OWNER, WS_CAPTION, WS_CHILD,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_THICKFRAME,
};

const SYSTEM_SHELL_PROCESSES: &[&str] = &[
    "SearchHost.exe",
    "ShellExperienceHost.exe",
    "StartMenuExperienceHost.exe",
    "LockApp.exe",
    "TextInputHost.exe",
    "SystemSettings.exe",
];

pub fn get_foreground_hwnd() -> Option<isize> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        None
    } else {
        Some(isize_from_hwnd(hwnd))
    }
}

pub fn is_valid_live_window(raw_hwnd: isize) -> bool {
    let hwnd = hwnd_from_isize(raw_hwnd);
    unsafe {
        IsWindow(hwnd).as_bool()
            && IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
            && !is_window_cloaked(hwnd)
    }
}

pub fn enumerate_open_windows() -> Vec<WindowInfo> {
    let fg = get_foreground_hwnd();
    let own_pid = std::process::id();
    let mut ctx = EnumContext {
        own_pid,
        foreground: fg,
        windows: Vec::new(),
    };

    unsafe {
        let _ = EnumWindows(Some(enum_window_cb), LPARAM(&mut ctx as *mut EnumContext as isize));
    }

    ctx.windows
}

pub fn inspect_window(raw_hwnd: isize) -> Option<WindowInfo> {
    let hwnd = hwnd_from_isize(raw_hwnd);
    let fg = get_foreground_hwnd();
    build_window_info(hwnd, std::process::id(), fg)
}

struct EnumContext {
    own_pid: u32,
    foreground: Option<isize>,
    windows: Vec<WindowInfo>,
}

unsafe extern "system" fn enum_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumContext);
    if let Some(info) = build_window_info(hwnd, ctx.own_pid, ctx.foreground) {
        ctx.windows.push(info);
    }
    BOOL(1)
}

fn build_window_info(hwnd: HWND, own_pid: u32, foreground: Option<isize>) -> Option<WindowInfo> {
    unsafe {
        if !IsWindow(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool()
        {
            return None;
        }
    }

    if is_window_cloaked(hwnd) {
        return None;
    }

    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    if (style & WS_CHILD.0) != 0 || (style & WS_THICKFRAME.0) == 0 {
        return None;
    }

    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 || (ex_style & WS_EX_NOACTIVATE.0) != 0 {
        return None;
    }

    if let Ok(owner) = unsafe { GetWindow(hwnd, GW_OWNER) } {
        if !owner.0.is_null() && unsafe { IsWindow(owner).as_bool() } {
            return None;
        }
    }

    let title = read_window_title(hwnd);
    if title.trim().is_empty() {
        return None;
    }

    let class_name = read_class_name(hwnd);
    if class_name == "Progman"
        || class_name == "WorkerW"
        || class_name == "Shell_TrayWnd"
        || class_name == "Windows.UI.Core.CoreWindow"
        || class_name == "#32770"
    {
        return None;
    }

    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == own_pid {
        return None;
    }

    let mut process_name = read_process_basename(pid).unwrap_or_else(|| "unknown.exe".to_string());

    // UWP / Microsoft Store apps are hosted inside ApplicationFrameHost.exe; resolve the real child PID.
    if process_name.eq_ignore_ascii_case("ApplicationFrameHost.exe") {
        if let Some((real_pid, real_name)) = resolve_uwp_child_process(hwnd, pid) {
            pid = real_pid;
            process_name = real_name;
        }
    }

    if SYSTEM_SHELL_PROCESSES
        .iter()
        .any(|s| s.eq_ignore_ascii_case(&process_name))
    {
        return None;
    }

    let rect = get_extended_frame_bounds(hwnd)?;
    if rect.width() < 80 || rect.height() < 60 {
        return None;
    }

    let raw_hwnd = isize_from_hwnd(hwnd);
    let monitor_handle = monitor_for_window(hwnd);

    Some(WindowInfo {
        hwnd: raw_hwnd,
        title,
        process_name,
        pid,
        monitor_handle,
        rect,
        is_foreground: foreground == Some(raw_hwnd),
    })
}

fn read_window_title(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if copied <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..copied as usize])
}

fn read_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

fn read_process_basename(pid: u32) -> Option<String> {
    read_process_path(pid)?.file_name()?.to_str().map(str::to_string)
}

pub fn read_process_path(pid: u32) -> Option<std::path::PathBuf> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        if ok.is_err() || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Some(std::path::PathBuf::from(full))
    }
}

struct UwpChildSearch {
    host_pid: u32,
    found: Option<(u32, String)>,
}

fn resolve_uwp_child_process(host_hwnd: HWND, host_pid: u32) -> Option<(u32, String)> {
    let mut search = UwpChildSearch {
        host_pid,
        found: None,
    };
    unsafe {
        let _ = EnumChildWindows(
            host_hwnd,
            Some(uwp_child_cb),
            LPARAM(&mut search as *mut UwpChildSearch as isize),
        );
    }
    search.found
}

unsafe extern "system" fn uwp_child_cb(child: HWND, lparam: LPARAM) -> BOOL {
    let search = &mut *(lparam.0 as *mut UwpChildSearch);
    let mut child_pid: u32 = 0;
    GetWindowThreadProcessId(child, Some(&mut child_pid));
    if child_pid != 0 && child_pid != search.host_pid {
        if let Some(name) = read_process_basename(child_pid) {
            if !name.eq_ignore_ascii_case("ApplicationFrameHost.exe") {
                search.found = Some((child_pid, name));
                return BOOL(0);
            }
        }
    }
    BOOL(1)
}

pub fn is_foreground_fullscreen(monitors: &[MonitorInfo]) -> bool {
    let Some(raw_fg) = get_foreground_hwnd() else {
        return false;
    };
    let hwnd = hwnd_from_isize(raw_fg);
    unsafe {
        if !IsWindow(hwnd).as_bool()
            || !IsWindowVisible(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
            || is_window_cloaked(hwnd)
        {
            return false;
        }
    }

    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return false;
    }

    let class_name = read_class_name(hwnd);
    if class_name == "Progman"
        || class_name == "WorkerW"
        || class_name == "Shell_TrayWnd"
        || class_name == "Windows.UI.Core.CoreWindow"
    {
        return false;
    }

    let monitor_handle = monitor_for_window(hwnd);
    let Some(monitor) = monitors.iter().find(|m| m.handle == monitor_handle) else {
        return false;
    };
    let Some(rect) = get_window_rect_raw(hwnd) else {
        return false;
    };
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    let is_zoomed = unsafe { IsZoomed(hwnd).as_bool() };
    let has_caption = (style & WS_CAPTION.0) == WS_CAPTION.0;
    rect_covers_fullscreen(rect, monitor, is_zoomed, has_caption)
}

pub fn rect_covers_fullscreen(
    rect: PixelRect,
    monitor: &MonitorInfo,
    is_zoomed: bool,
    has_caption: bool,
) -> bool {
    let bounds = monitor.bounds;
    let covers_bounds = rect.left <= bounds.left
        && rect.top <= bounds.top
        && rect.right >= bounds.right
        && rect.bottom >= bounds.bottom;
    if !covers_bounds {
        return false;
    }
    // Maximized normal windows sit in work_area (or keep a titlebar if taskbar auto-hides);
    // fullscreen apps cover the full monitor bounds without maximized caption chrome.
    !is_zoomed || !has_caption
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_monitor() -> MonitorInfo {
        MonitorInfo {
            handle: 1,
            name: "DISPLAY1".into(),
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
        }
    }

    #[test]
    fn fullscreen_detection_distinguishes_maximized_and_fullscreen() {
        let mon = sample_monitor();
        let maximized_rect = mon.work_area;
        assert!(!rect_covers_fullscreen(maximized_rect, &mon, true, true));

        let fullscreen_rect = mon.bounds;
        assert!(rect_covers_fullscreen(fullscreen_rect, &mon, false, true));
        assert!(rect_covers_fullscreen(fullscreen_rect, &mon, true, false));
        // Auto-hide taskbar maximized window still has WS_CAPTION and IsZoomed.
        assert!(!rect_covers_fullscreen(fullscreen_rect, &mon, true, true));
    }
}
