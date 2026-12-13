//! 多螢幕實體像素邊界、滑鼠實體座標與球體矩形計算。

use crate::config::ScreenRect;

/// 虛擬桌面實體像素邊界 (left, top, width, height)。
#[cfg(windows)]
pub fn virtual_screen_bounds() -> ScreenRect {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };
    unsafe {
        [
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN).max(640),
            GetSystemMetrics(SM_CYVIRTUALSCREEN).max(480),
        ]
    }
}

#[cfg(not(windows))]
pub fn virtual_screen_bounds() -> ScreenRect {
    [0, 0, 1920, 1080]
}

/// 取得目前 Windows 滑鼠實體像素座標（支援多螢幕混合 DPI）。
#[allow(dead_code)]
#[cfg(windows)]
pub fn cursor_physical_pos() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
pub fn cursor_physical_pos() -> Option<(i32, i32)> {
    None
}

/// 取得指定實體像素點所在螢幕的邊界 (left, top, width, height)。
#[cfg(windows)]
pub fn monitor_bounds_at(x: i32, y: i32) -> ScreenRect {
    use std::mem;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        if !hmon.is_null() {
            let mut info: MONITORINFO = mem::zeroed();
            info.cbSize = mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut info) != 0 {
                let r = info.rcMonitor;
                return [r.left, r.top, (r.right - r.left).max(1), (r.bottom - r.top).max(1)];
            }
        }
    }
    virtual_screen_bounds()
}

#[cfg(not(windows))]
pub fn monitor_bounds_at(_x: i32, _y: i32) -> ScreenRect {
    [0, 0, 1920, 1080]
}

/// 依螢幕高度百分比計算球體半徑（實體像素）。
pub fn radius_from_percent(percent: f64, bounds: ScreenRect) -> i32 {
    let h = bounds[3].max(1) as f64;
    ((h * percent / 100.0) as i32).max(20)
}

/// 由球心與半徑產生正方形區域，並限制在所在螢幕邊界內。
pub fn orb_rect_from_center(cx: i32, cy: i32, radius_px: i32, bounds: ScreenRect) -> ScreenRect {
    let [left, top, width, height] = bounds;
    let right = left + width;
    let bottom = top + height;

    let size = radius_px * 2;
    let mut x = cx - radius_px;
    let mut y = cy - radius_px;

    if x < left {
        x = left;
    }
    if y < top {
        y = top;
    }
    if x + size > right {
        x = left.max(right - size);
    }
    if y + size > bottom {
        y = top.max(bottom - size);
    }

    let w = size.min(right - x).max(10);
    let h = size.min(bottom - y).max(10);
    [x, y, w, h]
}

/// 確保浮層位置落在虛擬桌面可見範圍內。
pub fn clamp_overlay_pos(x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    let [vl, vt, vw, vh] = virtual_screen_bounds();
    let max_x = (vl + vw - width).max(vl);
    let max_y = (vt + vh - height).max(vt);
    (x.clamp(vl, max_x), y.clamp(vt, max_y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_orb_rect_clamps_within_monitor() {
        let bounds = [0, 0, 1920, 1080];
        let r = orb_rect_from_center(20, 1060, 80, bounds);
        assert_eq!(r, [0, 920, 160, 160]);
    }

    #[test]
    fn test_radius_from_percent() {
        assert_eq!(radius_from_percent(7.5, [0, 0, 1920, 1080]), 81);
        assert_eq!(radius_from_percent(0.1, [0, 0, 1920, 1080]), 20);
    }
}
