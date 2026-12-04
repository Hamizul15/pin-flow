use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, HANDLE,
};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};
use windows::Win32::System::Threading::CreateMutexW;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

pub struct InstanceGuard(HANDLE);

impl InstanceGuard {
    pub fn acquire() -> Result<Option<Self>, String> {
        let handle = unsafe { CreateMutexW(None, false, w!("Local\\PinFlow.Desktop.Instance")) }
            .map_err(|e| format!("Cannot create instance lock ({e})"))?;
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return Ok(None);
        }
        Ok(Some(Self(handle)))
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn starts_with_windows() -> Result<bool, String> {
    let mut bytes = 0;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            w!("PinFlow"),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut bytes),
        )
    };
    if result == ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    result
        .ok()
        .map_err(|e| format!("Cannot read startup setting ({e})"))?;
    Ok(true)
}

pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    if !enabled {
        let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("PinFlow")) };
        if result == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        return result
            .ok()
            .map_err(|e| format!("Cannot remove startup setting ({e})"));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let command: Vec<u16> = format!("\"{}\" --tray", exe.display())
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            w!("PinFlow"),
            REG_SZ.0,
            Some(command.as_ptr().cast()),
            (command.len() * 2) as u32,
        )
    }
    .ok()
    .map_err(|e| format!("Cannot save startup setting ({e})"))
}
