//! 隨 POE2 啟動：單一實例、背景待命、Windows 登入自動執行。

use std::path::PathBuf;

pub const WATCH_ARG: &str = "--watch-poe2";
const RUN_VALUE_NAME: &str = "POE2AutoFlask";
const MUTEX_NAME: &str = "Local\\POE2_AutoFlask_SingleInstance";

pub fn watch_mode_requested() -> bool {
    std::env::args().any(|arg| arg == WATCH_ARG)
}

pub fn current_exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

pub fn autostart_command(exe: &PathBuf) -> String {
    format!("\"{}\" {WATCH_ARG}", exe.display())
}

/// 嘗試取得單一實例鎖。若已有實例在跑，回傳 false。
pub fn acquire_single_instance() -> bool {
    #[cfg(windows)]
    {
        win_autostart::acquire_single_instance()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// 把已在執行的主視窗叫回前景。
pub fn activate_existing_instance() {
    #[cfg(windows)]
    {
        win_autostart::activate_existing_instance();
    }
}

/// 依設定寫入或移除 HKCU Run 啟動項。
pub fn sync_windows_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_autostart::sync_windows_autostart(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchOverlayAction {
    None,
    Show,
    Hide,
}

/// 背景待命時的浮層顯示決策。
/// `user_hold` 表示使用者在遊戲未開時主動叫出浮層，此時不要強制收回。
pub fn watch_overlay_action(
    game_running: bool,
    _game_was_running: bool,
    overlay_visible: bool,
    user_hold: bool,
) -> WatchOverlayAction {
    if game_running && !overlay_visible {
        WatchOverlayAction::Show
    } else if !game_running && overlay_visible && !user_hold {
        // 遊戲未開就該藏起來：包含啟動時隱藏失敗、以及遊戲剛結束。
        WatchOverlayAction::Hide
    } else {
        WatchOverlayAction::None
    }
}

/// 偵測 POE2 行程或可見遊戲視窗是否存在。
pub fn is_poe2_running() -> bool {
    if crate::core::window_focus::find_game_client_rect().is_some() {
        return true;
    }
    #[cfg(windows)]
    {
        win_autostart::is_poe2_process_running()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
mod win_autostart {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::sync::OnceLock;

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_SHOW,
    };

    use crate::core::window_focus::matches_game_window;

    static INSTANCE_MUTEX: OnceLock<isize> = OnceLock::new();

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn acquire_single_instance() -> bool {
        unsafe {
            let name = to_wide(MUTEX_NAME);
            let handle = CreateMutexW(ptr::null(), 1, name.as_ptr());
            if handle.is_null() {
                return true;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return false;
            }
            let _ = INSTANCE_MUTEX.set(handle as isize);
            true
        }
    }

    pub fn activate_existing_instance() {
        unsafe {
            let title = to_wide("POE2 Auto Flask");
            let hwnd = FindWindowW(ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
        }
    }

    fn open_run_key(access: u32) -> Result<HKEY, String> {
        unsafe {
            let mut key: HKEY = ptr::null_mut();
            let sub = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
            let status = RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, access, &mut key);
            if status != 0 {
                return Err(format!("無法開啟啟動項登錄 ({status})"));
            }
            Ok(key)
        }
    }

    pub fn sync_windows_autostart(enabled: bool) -> Result<(), String> {
        unsafe {
            let key = open_run_key(KEY_SET_VALUE)?;
            let name = to_wide(RUN_VALUE_NAME);
            let result = if enabled {
                let exe = current_exe_path().ok_or_else(|| "找不到程式路徑".to_string())?;
                let cmd = autostart_command(&exe);
                let wide = to_wide(&cmd);
                let bytes = (wide.len() * 2) as u32;
                let status = RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    bytes,
                );
                if status != 0 {
                    Err(format!("無法寫入啟動項 ({status})"))
                } else {
                    Ok(())
                }
            } else {
                let status = RegDeleteValueW(key, name.as_ptr());
                if status != 0 && status != 2 {
                    Err(format!("無法移除啟動項 ({status})"))
                } else {
                    Ok(())
                }
            };
            RegCloseKey(key);
            result
        }
    }

    pub fn is_poe2_process_running() -> bool {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == (-1isize as HANDLE) {
                return false;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut found = false;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    if matches_game_window("", &name) {
                        found = true;
                        break;
                    }
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
            found
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_command_quotes_exe_and_adds_watch_flag() {
        let cmd = autostart_command(&PathBuf::from(r"C:\Tools\POE2 AutoFlask\POE2_AutoFlask.exe"));
        assert_eq!(
            cmd,
            r#""C:\Tools\POE2 AutoFlask\POE2_AutoFlask.exe" --watch-poe2"#
        );
    }

    #[test]
    fn watch_mode_hides_overlay_until_game_starts() {
        assert_eq!(
            watch_overlay_action(false, false, true, false),
            WatchOverlayAction::Hide
        );
        assert_eq!(
            watch_overlay_action(false, false, false, false),
            WatchOverlayAction::None
        );
        assert_eq!(
            watch_overlay_action(true, false, false, false),
            WatchOverlayAction::Show
        );
        assert_eq!(
            watch_overlay_action(false, true, true, false),
            WatchOverlayAction::Hide
        );
        assert_eq!(
            watch_overlay_action(false, false, true, true),
            WatchOverlayAction::None
        );
    }
}
