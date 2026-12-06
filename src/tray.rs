use crate::config::{AppConfig, Language};
use crate::i18n::tr;
use crate::icon::generate_rgba_icon;
use crate::state::{EngineCommand, EngineSnapshot, PinSource};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::sync::mpsc::Sender;
use std::sync::{Arc, OnceLock, RwLock};
use std::thread::{self, JoinHandle};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, PostMessageW,
    RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu, TranslateMessage,
    CW_USEDEFAULT, HICON, HMENU, ICONINFO, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP,
    WM_CLOSE, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

const WM_TRAYICON: u32 = WM_APP + 1;
const WM_SYNC_TRAY: u32 = WM_APP + 2;

const CMD_PAUSE: usize = 1001;
const CMD_RETILE: usize = 1002;
const CMD_SWAP: usize = 1003;
const CMD_UNPIN: usize = 1004;
const CMD_SETTINGS: usize = 1005;
const CMD_EXIT: usize = 1006;
const CMD_RESTORE: usize = 1007;
const CMD_RESUME_RULES: usize = 1008;
const CMD_WINDOW_BASE: usize = 2000;

struct TrayThreadState {
    config: Arc<RwLock<AppConfig>>,
    snapshot: Arc<RwLock<EngineSnapshot>>,
    engine_tx: Sender<EngineCommand>,
    show_settings_cb: Arc<dyn Fn() + Send + Sync>,
    quit_cb: Arc<dyn Fn() + Send + Sync>,
    taskbar_created_msg: u32,
    hicon_active: HICON,
    hicon_paused: HICON,
    icon_added: bool,
    last_paused: bool,
    last_tip: String,
}

pub struct TrayController {
    hwnd_slot: Arc<OnceLock<isize>>,
    join: Option<JoinHandle<()>>,
}

impl TrayController {
    pub fn start(
        hwnd_slot: Arc<OnceLock<isize>>,
        config: Arc<RwLock<AppConfig>>,
        snapshot: Arc<RwLock<EngineSnapshot>>,
        engine_tx: Sender<EngineCommand>,
        show_settings_cb: Arc<dyn Fn() + Send + Sync>,
        quit_cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let hwnd_slot_clone = Arc::clone(&hwnd_slot);

        let join = thread::Builder::new()
            .name("pinflow-tray".to_string())
            .spawn(move || unsafe {
                run_tray_loop(
                    hwnd_slot_clone,
                    config,
                    snapshot,
                    engine_tx,
                    show_settings_cb,
                    quit_cb,
                );
            })
            .expect("failed to spawn tray thread");

        Self {
            hwnd_slot,
            join: Some(join),
        }
    }

    pub fn notify_update(&self) {
        Self::notify_slot(&self.hwnd_slot);
    }

    pub fn hwnd_slot(&self) -> Arc<OnceLock<isize>> {
        Arc::clone(&self.hwnd_slot)
    }

    pub fn notify_slot(hwnd_slot: &OnceLock<isize>) {
        if let Some(&raw) = hwnd_slot.get() {
            if raw != 0 {
                unsafe {
                    let _ =
                        PostMessageW(HWND(raw as *mut c_void), WM_SYNC_TRAY, WPARAM(0), LPARAM(0));
                }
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

impl Drop for TrayController {
    fn drop(&mut self) {
        self.shutdown();
    }
}

unsafe fn run_tray_loop(
    hwnd_slot: Arc<OnceLock<isize>>,
    config: Arc<RwLock<AppConfig>>,
    snapshot: Arc<RwLock<EngineSnapshot>>,
    engine_tx: Sender<EngineCommand>,
    show_settings_cb: Arc<dyn Fn() + Send + Sync>,
    quit_cb: Arc<dyn Fn() + Send + Sync>,
) {
    let hinstance = GetModuleHandleW(None).unwrap_or_default();
    let class_name = w!("PinFlowTrayWindowClass");

    let wc = WNDCLASSW {
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: class_name,
        ..zeroed()
    };
    RegisterClassW(&wc);

    let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarCreated"));
    let hicon_active = create_hicon(false);
    let hicon_paused = create_hicon(true);

    let state = Box::new(TrayThreadState {
        config,
        snapshot,
        engine_tx,
        show_settings_cb,
        quit_cb,
        taskbar_created_msg,
        hicon_active,
        hicon_paused,
        icon_added: false,
        last_paused: false,
        last_tip: String::new(),
    });
    let state_ptr = Box::into_raw(state);

    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class_name,
        w!("PinFlowTray"),
        WS_OVERLAPPED,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        0,
        0,
        None,
        None,
        hinstance,
        Some(state_ptr as *const c_void),
    )
    .unwrap_or_default();

    let _ = hwnd_slot.set(hwnd.0 as isize);

    if hwnd.0.is_null() {
        tracing::warn!("Tray window creation failed");
        drop(Box::from_raw(state_ptr));
        if !hicon_active.0.is_null() {
            let _ = DestroyIcon(hicon_active);
        }
        if !hicon_paused.0.is_null() {
            let _ = DestroyIcon(hicon_paused);
        }
        return;
    }

    let state_ref = &mut *state_ptr;
    if !add_or_update_tray_icon(hwnd, state_ref, true) {
        tracing::warn!(
            "System tray icon registration deferred (error {:?})",
            std::io::Error::last_os_error()
        );
    }

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    remove_tray_icon(hwnd);
    if !hicon_active.0.is_null() {
        let _ = DestroyIcon(hicon_active);
    }
    if !hicon_paused.0.is_null() {
        let _ = DestroyIcon(hicon_paused);
    }
    drop(Box::from_raw(state_ptr));
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, PostQuitMessage, SetWindowLongPtrW, CREATESTRUCTW, GWLP_USERDATA,
        WM_NCCREATE,
    };

    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayThreadState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    if msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 {
        state.icon_added = false;
        let _ = add_or_update_tray_icon(hwnd, state, true);
        return LRESULT(0);
    }

    match msg {
        WM_SYNC_TRAY => {
            let _ = add_or_update_tray_icon(hwnd, state, false);
            LRESULT(0)
        }
        WM_TRAYICON => {
            let event_code = (lparam.0 as u32) & 0xFFFF;
            if event_code == WM_LBUTTONUP || event_code == WM_LBUTTONDBLCLK {
                (state.show_settings_cb)();
            } else if event_code == WM_RBUTTONUP {
                show_context_menu(hwnd, state);
            }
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

unsafe fn show_context_menu(hwnd: HWND, state: &TrayThreadState) {
    let snap = match state.snapshot.read() {
        Ok(s) => s.clone(),
        Err(_) => return,
    };
    let (default_side, default_size, lang) = state
        .config
        .read()
        .map(|c| {
            (
                c.general.anchor_side,
                c.general.anchor_size_percent,
                c.general.language,
            )
        })
        .unwrap_or((crate::config::AnchorSide::Left, 30, Language::En));
    let t = tr(lang);

    let Ok(menu) = CreatePopupMenu() else {
        return;
    };

    let status_text = format_status_label(&snap, lang);
    append_str(menu, MF_STRING | MF_GRAYED, 0, &status_text);
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

    let pause_text = if snap.paused {
        t.tray_resume
    } else {
        t.tray_pause
    };
    append_str(menu, MF_STRING, CMD_PAUSE, pause_text);
    append_str(menu, MF_STRING, CMD_RETILE, t.tray_arrange);
    if snap.can_restore {
        append_str(menu, MF_STRING, CMD_RESTORE, t.tray_restore);
    }
    if snap.suppressed_windows > 0 {
        append_str(menu, MF_STRING, CMD_RESUME_RULES, t.tray_reenable_rules);
    }

    if snap.pinned.is_some() {
        append_str(menu, MF_STRING, CMD_SWAP, t.tray_swap_side);
        append_str(menu, MF_STRING, CMD_UNPIN, t.tray_unpin);
    }

    let mut window_map: HashMap<usize, isize> = HashMap::new();
    if let Ok(sub) = CreatePopupMenu() {
        if snap.open_windows.is_empty() {
            append_str(sub, MF_STRING | MF_GRAYED, 0, t.tray_no_windows);
        } else {
            let pinned_hwnds: Vec<_> = snap.pins.iter().map(|p| p.hwnd).collect();
            for (i, win) in snap.open_windows.iter().take(15).enumerate() {
                let cmd_id = CMD_WINDOW_BASE + i;
                window_map.insert(cmd_id, win.hwnd);
                let flags = if pinned_hwnds.contains(&win.hwnd) {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
                let label = format!("{} ({})", truncate_label(&win.title, 34), win.process_name);
                append_str(sub, flags, cmd_id, &label);
            }
        }
        let sub_title = to_wide(t.tray_pin_open_window);
        let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(sub_title.as_ptr()));
    }

    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    append_str(menu, MF_STRING, CMD_SETTINGS, t.tray_open_settings);
    append_str(menu, MF_STRING, CMD_EXIT, t.tray_exit);

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);

    let chosen = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    );
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);

    let cmd_id = chosen.0 as usize;
    if cmd_id == 0 {
        return;
    }

    match cmd_id {
        CMD_RESTORE => {
            let _ = state.engine_tx.send(EngineCommand::RestoreLayout);
        }
        CMD_RESUME_RULES => {
            let _ = state.engine_tx.send(EngineCommand::ResumeRules);
        }
        CMD_PAUSE => {
            let _ = state.engine_tx.send(EngineCommand::TogglePause);
        }
        CMD_RETILE => {
            let _ = state.engine_tx.send(EngineCommand::Retile);
        }
        CMD_SWAP => {
            let _ = state.engine_tx.send(EngineCommand::SwapPinnedSide);
        }
        CMD_UNPIN => {
            let _ = state.engine_tx.send(EngineCommand::Unpin);
        }
        CMD_SETTINGS => {
            (state.show_settings_cb)();
        }
        CMD_EXIT => {
            remove_tray_icon(hwnd);
            (state.quit_cb)();
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        id => {
            if let Some(&target_hwnd) = window_map.get(&id) {
                let monitor = snap
                    .open_windows
                    .iter()
                    .find(|w| w.hwnd == target_hwnd)
                    .and_then(|w| snap.monitors.iter().find(|m| m.handle == w.monitor_handle));
                if snap.pins.iter().any(|p| p.hwnd == target_hwnd) {
                    if let Some(mon) = monitor {
                        let _ = state
                            .engine_tx
                            .send(EngineCommand::SelectMonitor(mon.name.clone()));
                    }
                    let _ = state.engine_tx.send(EngineCommand::Unpin);
                } else {
                    let settings = state
                        .config
                        .read()
                        .ok()
                        .and_then(|cfg| monitor.map(|m| cfg.display_settings(&m.name)));
                    let _ = state.engine_tx.send(EngineCommand::PinWindow {
                        hwnd: target_hwnd,
                        side: settings
                            .as_ref()
                            .map(|s| s.anchor_side)
                            .unwrap_or(default_side),
                        size_percent: settings
                            .as_ref()
                            .map(|s| s.anchor_size_percent)
                            .unwrap_or(default_size),
                        source: PinSource::Manual,
                    });
                }
            }
        }
    }
}

unsafe fn add_or_update_tray_icon(
    hwnd: HWND,
    state: &mut TrayThreadState,
    force_add: bool,
) -> bool {
    let snap = match state.snapshot.read() {
        Ok(s) => s.clone(),
        Err(_) => return false,
    };
    let lang = state
        .config
        .read()
        .map(|c| c.general.language)
        .unwrap_or(Language::En);
    let tip = format_status_label(&snap, lang);
    let must_add = force_add || !state.icon_added;
    if !must_add && snap.paused == state.last_paused && tip == state.last_tip {
        return true;
    }

    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: if snap.paused {
            state.hicon_paused
        } else {
            state.hicon_active
        },
        ..zeroed()
    };

    let wide_tip = to_wide(&tip);
    let copy_len = wide_tip.len().min(nid.szTip.len().saturating_sub(1));
    nid.szTip[..copy_len].copy_from_slice(&wide_tip[..copy_len]);

    let msg = if must_add { NIM_ADD } else { NIM_MODIFY };
    let ok = Shell_NotifyIconW(msg, &nid).as_bool();
    if ok {
        state.icon_added = true;
        state.last_paused = snap.paused;
        state.last_tip = tip;
    }
    ok
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..zeroed()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn create_hicon(paused: bool) -> HICON {
    let (rgba, w, h) = generate_rgba_icon(paused);
    let mut bgra = vec![0u8; rgba.len()];
    for (src, dst) in rgba.as_chunks::<4>().0.iter().zip(bgra.as_chunks_mut::<4>().0.iter_mut()) {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = src[3];
    }

    let color_bmp: HBITMAP = CreateBitmap(
        w as i32,
        h as i32,
        1,
        32,
        Some(bgra.as_ptr() as *const c_void),
    );
    let mask_bmp: HBITMAP = CreateBitmap(w as i32, h as i32, 1, 1, None);
    let info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let icon = CreateIconIndirect(&info).unwrap_or_default();
    if !color_bmp.0.is_null() {
        let _ = DeleteObject(color_bmp);
    }
    if !mask_bmp.0.is_null() {
        let _ = DeleteObject(mask_bmp);
    }
    icon
}

unsafe fn append_str(
    menu: HMENU,
    flags: windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS,
    id: usize,
    text: &str,
) {
    let wide = to_wide(text);
    let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn format_status_label(snapshot: &EngineSnapshot, lang: Language) -> String {
    let t = tr(lang);
    if snapshot.paused {
        t.tray_paused.to_string()
    } else if snapshot.fullscreen_paused {
        t.tray_paused_fullscreen.to_string()
    } else if let Some(win) = &snapshot.pinned_window {
        let side = snapshot
            .pinned
            .as_ref()
            .map(|p| p.side)
            .unwrap_or(crate::config::AnchorSide::Left);
        let pct = snapshot
            .pinned
            .as_ref()
            .map(|p| p.size_percent)
            .unwrap_or(30);
        t.tray_active_pinned(lang, side, pct, &truncate_label(&win.process_name, 18))
    } else {
        t.tray_active_none.to_string()
    }
}

fn truncate_label(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}
