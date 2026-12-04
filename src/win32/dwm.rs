use crate::state::{MonitorInfo, PixelRect};
use std::ffi::c_void;
use std::mem::size_of;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsZoomed, SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE,
};

pub fn hwnd_from_isize(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

pub fn isize_from_hwnd(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

pub fn init_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn is_window_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let res = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as u32,
        )
    };
    res.is_ok() && cloaked != 0
}

pub fn get_window_rect_raw(hwnd: HWND) -> Option<PixelRect> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(PixelRect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    })
}

pub fn get_extended_frame_bounds(hwnd: HWND) -> Option<PixelRect> {
    let mut rect = RECT::default();
    let res = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
    };
    if res.is_ok() {
        Some(PixelRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        })
    } else {
        get_window_rect_raw(hwnd)
    }
}

fn measure_dwm_padding(hwnd: HWND) -> (i32, i32, i32, i32) {
    match (get_window_rect_raw(hwnd), get_extended_frame_bounds(hwnd)) {
        (Some(raw), Some(ext)) => (
            ext.left - raw.left,
            ext.top - raw.top,
            raw.right - ext.right,
            raw.bottom - ext.bottom,
        ),
        _ => (0, 0, 0, 0),
    }
}

/// Compensate for Windows 10/11 invisible DWM resize borders (~7px) so tiled edges sit flush.
pub fn apply_window_rect(hwnd: isize, target: PixelRect) -> Result<(), String> {
    let hwnd = hwnd_from_isize(hwnd);
    let was_zoomed = unsafe { IsZoomed(hwnd).as_bool() };
    if was_zoomed {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }

    let first_pad = measure_dwm_padding(hwnd);
    set_window_pos_padded(hwnd, target, first_pad)?;

    // Maximized windows may report stale DWM frame bounds immediately after SW_RESTORE;
    // re-measure after the synchronous resize and correct once if padding changed.
    if was_zoomed {
        let second_pad = measure_dwm_padding(hwnd);
        if second_pad != first_pad {
            set_window_pos_padded(hwnd, target, second_pad)?;
        }
    }

    Ok(())
}

fn set_window_pos_padded(
    hwnd: HWND,
    target: PixelRect,
    pad: (i32, i32, i32, i32),
) -> Result<(), String> {
    let (pad_left, pad_top, pad_right, pad_bottom) = pad;
    let adjusted_left = target.left - pad_left;
    let adjusted_top = target.top - pad_top;
    let adjusted_width = (target.width() + pad_left + pad_right).max(120);
    let adjusted_height = (target.height() + pad_top + pad_bottom).max(120);

    unsafe {
        SetWindowPos(
            hwnd,
            None,
            adjusted_left,
            adjusted_top,
            adjusted_width,
            adjusted_height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| format!("SetWindowPos failed for HWND {}: {e}", hwnd.0 as isize))
}

pub fn monitor_for_window(hwnd: HWND) -> isize {
    unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize }
}

pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    let mut monitors: Vec<MonitorInfo> = Vec::new();
    let ptr = &mut monitors as *mut Vec<MonitorInfo> as isize;
    unsafe {
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(enum_monitor_cb), LPARAM(ptr));
    }
    monitors
}

unsafe extern "system" fn enum_monitor_cb(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _lprect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

    if GetMonitorInfoW(hmonitor, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
        let mut dpi_x: u32 = 96;
        let mut dpi_y: u32 = 96;
        let _ = GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);

        let name_end = mi
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(mi.szDevice.len());
        let device_name = String::from_utf16_lossy(&mi.szDevice[..name_end]);
        let is_primary = (mi.monitorInfo.dwFlags & 1) != 0;

        let bounds = PixelRect {
            left: mi.monitorInfo.rcMonitor.left,
            top: mi.monitorInfo.rcMonitor.top,
            right: mi.monitorInfo.rcMonitor.right,
            bottom: mi.monitorInfo.rcMonitor.bottom,
        };
        let work_area = PixelRect {
            left: mi.monitorInfo.rcWork.left,
            top: mi.monitorInfo.rcWork.top,
            right: mi.monitorInfo.rcWork.right,
            bottom: mi.monitorInfo.rcWork.bottom,
        };

        list.push(MonitorInfo {
            handle: hmonitor.0 as isize,
            name: if device_name.is_empty() {
                format!("Display {}", list.len() + 1)
            } else {
                device_name
            },
            bounds,
            work_area,
            dpi: dpi_x,
            is_primary,
        });
    }

    BOOL(1)
}
