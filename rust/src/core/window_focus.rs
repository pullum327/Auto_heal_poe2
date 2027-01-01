//! 前景視窗偵測與 POE2 遊戲視窗 ClientRect 追蹤（支援視窗拖曳與解析度自動跟隨）。

use std::path::PathBuf;

use crate::config::ScreenRect;

const DEFAULT_GAME_PROCESSES: &[&str] = &[
    "pathofexile.exe",
    "pathofexile_x64.exe",
    "pathofexilesteam.exe",
    "pathofexile_x64steam.exe",
    "pathofexile2.exe",
    "pathofexile2_x64.exe",
    "pathofexile2steam.exe",
    "pathofexile2_x64steam.exe",
];

const EXACT_GAME_TITLES: &[&str] = &["path of exile", "path of exile 2"];

const KNOWN_NON_GAME_PROCESSES: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "discord.exe",
    "notepad.exe",
    "notepad++.exe",
    "code.exe",
    "explorer.exe",
    "windowsterminal.exe",
    "powershell.exe",
    "cmd.exe",
    "obs64.exe",
    "poe2_autoflask.exe",
];

/// 純函式比對視窗標題與行程名稱，方便單元測試。
pub fn matches_game_window(title: &str, process_name: &str) -> bool {
    let proc_lower = process_name.trim().to_ascii_lowercase();
    if !proc_lower.is_empty() {
        if DEFAULT_GAME_PROCESSES.iter().any(|&p| p == proc_lower) {
            return true;
        }
        if KNOWN_NON_GAME_PROCESSES.iter().any(|&p| p == proc_lower) {
            return false;
        }
    }
    let title_lower = title.trim().to_ascii_lowercase();
    if !title_lower.is_empty() && EXACT_GAME_TITLES.iter().any(|&t| t == title_lower) {
        return true;
    }
    false
}

#[cfg(windows)]
mod win_focus {
    use super::*;
    use std::mem;
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    };

    unsafe fn hwnd_process_exe_path(hwnd: HWND) -> Option<PathBuf> {
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut exe_buf = vec![0u16; 1024];
        let mut size = exe_buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, exe_buf.as_mut_ptr(), &mut size) != 0;
        CloseHandle(handle);
        if !ok || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&exe_buf[..size as usize]);
        Some(PathBuf::from(full))
    }

    unsafe fn hwnd_matches_game(hwnd: HWND) -> bool {
        if hwnd.is_null() {
            return false;
        }
        let len = GetWindowTextLengthW(hwnd);
        let title = if len > 0 {
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            String::from_utf16_lossy(&buf[..copied.max(0) as usize])
        } else {
            String::new()
        };

        let proc_name = hwnd_process_exe_path(hwnd)
            .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()))
            .unwrap_or_default();
        matches_game_window(&title, &proc_name)
    }

    unsafe fn hwnd_client_rect(hwnd: HWND) -> Option<ScreenRect> {
        if hwnd.is_null() || IsIconic(hwnd) != 0 {
            return None;
        }
        let mut rc: RECT = mem::zeroed();
        if GetClientRect(hwnd, &mut rc) == 0 {
            return None;
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w < 320 || h < 240 {
            return None;
        }
        let mut pt = POINT {
            x: rc.left,
            y: rc.top,
        };
        if ClientToScreen(hwnd, &mut pt) == 0 {
            return None;
        }
        Some([pt.x, pt.y, w, h])
    }

    /// 若目前前景視窗是 POE2，回傳其 ClientRect；否則回傳 None。
    pub fn foreground_game_client_rect() -> Option<ScreenRect> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd_matches_game(hwnd) {
                hwnd_client_rect(hwnd)
            } else {
                None
            }
        }
    }

    /// 搜尋桌面上任何可見且未最小化的 POE2 視窗 ClientRect（即使當下焦點在我們的浮層上也能找到）。
    pub fn find_game_client_rect() -> Option<ScreenRect> {
        if let Some(rc) = foreground_game_client_rect() {
            return Some(rc);
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return 1;
            }
            if hwnd_matches_game(hwnd) {
                if let Some(rc) = hwnd_client_rect(hwnd) {
                    let out = &mut *(lparam as *mut Option<ScreenRect>);
                    *out = Some(rc);
                    return 0; // 找到後停止列舉
                }
            }
            1
        }

        let mut found: Option<ScreenRect> = None;
        unsafe {
            EnumWindows(Some(enum_cb), (&mut found as *mut Option<ScreenRect>) as LPARAM);
        }
        found
    }

    pub fn is_game_window_active() -> bool {
        unsafe { hwnd_matches_game(GetForegroundWindow()) }
    }

    /// 取得執行中 POE2 主程式的完整路徑（用於自動定位同目錄下的 `logs\Client.txt`）。
    pub fn find_game_exe_path() -> Option<PathBuf> {
        unsafe {
            let fg = GetForegroundWindow();
            if hwnd_matches_game(fg) {
                if let Some(p) = hwnd_process_exe_path(fg) {
                    return Some(p);
                }
            }

            unsafe extern "system" fn enum_exe_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
                if hwnd_matches_game(hwnd) {
                    if let Some(p) = hwnd_process_exe_path(hwnd) {
                        let out = &mut *(lparam as *mut Option<PathBuf>);
                        *out = Some(p);
                        return 0;
                    }
                }
                1
            }

            let mut found: Option<PathBuf> = None;
            EnumWindows(
                Some(enum_exe_cb),
                (&mut found as *mut Option<PathBuf>) as LPARAM,
            );
            found
        }
    }
}

#[cfg(windows)]
pub use win_focus::{
    find_game_client_rect, find_game_exe_path, foreground_game_client_rect, is_game_window_active,
};

#[cfg(not(windows))]
pub fn is_game_window_active() -> bool {
    true
}

#[cfg(not(windows))]
pub fn foreground_game_client_rect() -> Option<ScreenRect> {
    None
}

#[cfg(not(windows))]
pub fn find_game_client_rect() -> Option<ScreenRect> {
    None
}

#[cfg(not(windows))]
pub fn find_game_exe_path() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matches_game_window() {
        assert!(matches_game_window("", "PathOfExileSteam.exe"));
        assert!(matches_game_window("Path of Exile 2", "unknown.exe"));
        assert!(!matches_game_window("Google Chrome", "chrome.exe"));
        assert!(!matches_game_window("Discord", "Discord.exe"));
    }

    #[test]
    fn test_matches_game_window_rejects_browsers_and_apps_with_poe_title() {
        assert!(!matches_game_window(
            "Path of Exile 2 Trade - Google Chrome",
            "chrome.exe"
        ));
        assert!(!matches_game_window(
            "Path of Exile 2 Wiki - Microsoft Edge",
            "msedge.exe"
        ));
        assert!(!matches_game_window(
            "Path of Exile 2 Build - Mozilla Firefox",
            "firefox.exe"
        ));
        assert!(!matches_game_window("Path of Exile 2 - Discord", "Discord.exe"));
        assert!(!matches_game_window("Path of Exile 2 notes.txt - Notepad", "notepad.exe"));
        assert!(!matches_game_window("Path of Exile 2", "chrome.exe"));
        assert!(matches_game_window("Path of Exile 2", "unknown.exe"));
    }
}
