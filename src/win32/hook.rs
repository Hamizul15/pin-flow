use crate::state::{EngineCommand, WinEventKind};
use crate::win32::dwm::isize_from_hwnd;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostThreadMessageW, TranslateMessage, EVENT_OBJECT_DESTROY,
    EVENT_OBJECT_HIDE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, MSG,
    OBJID_WINDOW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_QUIT,
};

static EVENT_TX: OnceLock<Mutex<Option<Sender<EngineCommand>>>> = OnceLock::new();

pub struct WinEventHookHandle {
    thread_id: Arc<OnceLock<u32>>,
    join: Option<JoinHandle<()>>,
}

impl WinEventHookHandle {
    pub fn start(tx: Sender<EngineCommand>) -> Self {
        let cell = EVENT_TX.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = cell.lock() {
            *guard = Some(tx);
        }

        let thread_id = Arc::new(OnceLock::new());
        let tid_clone = Arc::clone(&thread_id);

        let join = thread::Builder::new()
            .name("pinflow-win-hook".to_string())
            .spawn(move || unsafe {
                let tid = GetCurrentThreadId();
                let _ = tid_clone.set(tid);

                let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
                let hooks: [HWINEVENTHOOK; 3] = [
                    SetWinEventHook(
                        EVENT_SYSTEM_FOREGROUND,
                        EVENT_SYSTEM_MINIMIZEEND,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        flags,
                    ),
                    SetWinEventHook(
                        EVENT_SYSTEM_MOVESIZEEND,
                        EVENT_SYSTEM_MOVESIZEEND,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        flags,
                    ),
                    SetWinEventHook(
                        EVENT_OBJECT_SHOW,
                        EVENT_OBJECT_NAMECHANGE,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        flags,
                    ),
                ];

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                for hook in hooks {
                    if !hook.0.is_null() {
                        let _ = UnhookWinEvent(hook);
                    }
                }
            })
            .expect("failed to spawn WinEvent hook thread");

        Self {
            thread_id,
            join: Some(join),
        }
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(&tid) = self.thread_id.get() {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        if let Some(cell) = EVENT_TX.get() {
            if let Ok(mut guard) = cell.lock() {
                *guard = None;
            }
        }
    }
}

impl Drop for WinEventHookHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if hwnd.0.is_null() || id_object != OBJID_WINDOW.0 || id_child != 0 {
        return;
    }

    let raw_hwnd = isize_from_hwnd(hwnd);
    let kind = match event {
        EVENT_OBJECT_SHOW | EVENT_SYSTEM_MINIMIZEEND => WinEventKind::Show(raw_hwnd),
        EVENT_OBJECT_HIDE | EVENT_SYSTEM_MINIMIZESTART => WinEventKind::HideOrMinimize(raw_hwnd),
        EVENT_OBJECT_DESTROY => WinEventKind::Destroy(raw_hwnd),
        EVENT_SYSTEM_FOREGROUND => WinEventKind::Foreground(raw_hwnd),
        EVENT_OBJECT_NAMECHANGE => WinEventKind::NameChange(raw_hwnd),
        EVENT_SYSTEM_MOVESIZEEND => WinEventKind::MoveSizeEnd(raw_hwnd),
        _ => return,
    };

    if let Some(cell) = EVENT_TX.get() {
        if let Ok(guard) = cell.try_lock() {
            if let Some(tx) = guard.as_ref() {
                let _ = tx.send(EngineCommand::WinEvent(kind));
            }
        }
    }
}
