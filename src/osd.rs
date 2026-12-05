use crate::win32::dwm::enumerate_monitors;
use std::ffi::c_void;
use std::mem::zeroed;
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, DrawTextW,
    EndPaint, FillRect, FrameRect, SelectObject, SetBkMode, SetTextColor, SetWindowRgn,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
    DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_SEMIBOLD, HBRUSH, HFONT,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    KillTimer, PostMessageW, PostQuitMessage, RegisterClassW, SetLayeredWindowAttributes, SetTimer,
    SetWindowPos, ShowWindow, TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT, GWLP_USERDATA,
    HWND_TOPMOST, LWA_ALPHA, MSG, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_APP, WM_CLOSE,
    WM_DESTROY, WM_NCCREATE, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const WM_SHOW_OSD: u32 = WM_APP + 10;
const OSD_TIMER_ID: usize = 1;
const OSD_DURATION_MS: u32 = 1800;

struct OsdPayload {
    text: String,
    is_error: bool,
    dark: bool,
}

struct OsdWindowState {
    text: String,
    is_error: bool,
    dark: bool,
    font: HFONT,
}

pub struct OsdController {
    hwnd_slot: Arc<OnceLock<isize>>,
    join: Option<JoinHandle<()>>,
}

impl OsdController {
    pub fn start() -> Self {
        let hwnd_slot = Arc::new(OnceLock::new());
        let slot_clone = Arc::clone(&hwnd_slot);
        let join = thread::Builder::new()
            .name("pinflow-osd".to_string())
            .spawn(move || unsafe {
                run_osd_loop(slot_clone);
            })
            .expect("failed to spawn OSD thread");

        Self {
            hwnd_slot,
            join: Some(join),
        }
    }

    pub fn show(&self, text: impl Into<String>, is_error: bool, dark: bool) {
        let Some(&raw) = self.hwnd_slot.get() else {
            return;
        };
        if raw == 0 {
            return;
        }
        let payload = Box::into_raw(Box::new(OsdPayload {
            text: text.into(),
            is_error,
            dark,
        }));
        unsafe {
            if PostMessageW(
                HWND(raw as *mut c_void),
                WM_SHOW_OSD,
                WPARAM(0),
                LPARAM(payload as isize),
            )
            .is_err()
            {
                drop(Box::from_raw(payload));
            }
        }
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(&raw) = self.hwnd_slot.get() {
            if raw != 0 {
                unsafe {
                    let _ = PostMessageW(HWND(raw as *mut c_void), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for OsdController {
    fn drop(&mut self) {
        self.shutdown();
    }
}

unsafe fn run_osd_loop(hwnd_slot: Arc<OnceLock<isize>>) {
    let hinstance = GetModuleHandleW(None).unwrap_or_default();
    let class_name = w!("PinFlowOsdWindowClass");

    let wc = WNDCLASSW {
        lpfnWndProc: Some(osd_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: class_name,
        ..zeroed()
    };
    RegisterClassW(&wc);

    let font = CreateFontW(
        -15,
        0,
        0,
        0,
        FW_SEMIBOLD.0 as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        OUT_DEFAULT_PRECIS.0 as u32,
        CLIP_DEFAULT_PRECIS.0 as u32,
        CLEARTYPE_QUALITY.0 as u32,
        DEFAULT_PITCH.0 as u32,
        w!("Segoe UI"),
    );

    let state = Box::new(OsdWindowState {
        text: String::new(),
        is_error: false,
        dark: false,
        font,
    });
    let state_ptr = Box::into_raw(state);

    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT,
        class_name,
        w!("PinFlowOSD"),
        WS_POPUP,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        380,
        46,
        None,
        None,
        hinstance,
        Some(state_ptr as *const c_void),
    )
    .unwrap_or_default();

    let _ = hwnd_slot.set(hwnd.0 as isize);

    if hwnd.0.is_null() {
        if !font.0.is_null() {
            let _ = DeleteObject(font);
        }
        drop(Box::from_raw(state_ptr));
        return;
    }

    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 238, LWA_ALPHA);

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    if !font.0.is_null() {
        let _ = DeleteObject(font);
    }
    drop(Box::from_raw(state_ptr));
}

unsafe extern "system" fn osd_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW};

    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OsdWindowState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_SHOW_OSD => {
            if lparam.0 != 0 {
                let payload = Box::from_raw(lparam.0 as *mut OsdPayload);
                state.text = payload.text;
                state.is_error = payload.is_error;
                state.dark = payload.dark;
            }
            let char_count = state.text.chars().count() as i32;
            let width = (char_count * 8 + 72).clamp(260, 560);
            let height = 44;

            let monitors = enumerate_monitors();
            let area = monitors
                .iter()
                .find(|m| m.is_primary)
                .or_else(|| monitors.first())
                .map(|m| m.work_area);
            let (x, y) = if let Some(wa) = area {
                (
                    wa.left + (wa.width() - width) / 2,
                    (wa.bottom - height - 28).max(wa.top + 16),
                )
            } else {
                (100, 100)
            };

            let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, 14, 14);
            if !rgn.0.is_null() {
                let _ = SetWindowRgn(hwnd, rgn, true);
            }

            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, true);
            let _ = KillTimer(hwnd, OSD_TIMER_ID);
            let _ = SetTimer(hwnd, OSD_TIMER_ID, OSD_DURATION_MS, None);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == OSD_TIMER_ID {
                let _ = KillTimer(hwnd, OSD_TIMER_ID);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.0.is_null() {
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);

                let (bg, border, text_color, accent) = if state.is_error {
                    (rgb(68, 39, 38), rgb(220, 76, 62), rgb(255, 224, 227), rgb(255, 118, 128))
                } else if state.dark {
                    (rgb(38, 40, 44), rgb(72, 76, 84), rgb(243, 243, 243), rgb(96, 205, 255))
                } else {
                    (rgb(252, 253, 255), rgb(206, 212, 222), rgb(27, 27, 27), rgb(0, 103, 192))
                };

                let bg_brush: HBRUSH = CreateSolidBrush(bg);
                let border_brush: HBRUSH = CreateSolidBrush(border);
                let accent_brush: HBRUSH = CreateSolidBrush(accent);

                FillRect(hdc, &rect, bg_brush);
                FrameRect(hdc, &rect, border_brush);

                let bar_rect = RECT {
                    left: rect.left + 10,
                    top: rect.top + 11,
                    right: rect.left + 15,
                    bottom: rect.bottom - 11,
                };
                FillRect(hdc, &bar_rect, accent_brush);

                let _ = SetBkMode(hdc, TRANSPARENT);
                let _ = SetTextColor(hdc, text_color);
                let old_font = if !state.font.0.is_null() {
                    Some(SelectObject(hdc, state.font))
                } else {
                    None
                };

                let mut text_rect = RECT {
                    left: rect.left + 24,
                    top: rect.top + 4,
                    right: rect.right - 16,
                    bottom: rect.bottom - 4,
                };
                let mut wide: Vec<u16> = state.text.encode_utf16().chain(Some(0)).collect();
                let wide_len = wide.len().saturating_sub(1);
                DrawTextW(
                    hdc,
                    &mut wide[..wide_len],
                    &mut text_rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );

                if let Some(old) = old_font {
                    SelectObject(hdc, old);
                }
                let _ = DeleteObject(bg_brush);
                let _ = DeleteObject(border_brush);
                let _ = DeleteObject(accent_brush);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}
