"""Qt 座標與螢幕實體像素（mss）轉換（支援多螢幕混合 DPI）。"""

from __future__ import annotations

import ctypes
import sys

from PyQt6.QtCore import QPoint, QPointF, QRect
from PyQt6.QtGui import QGuiApplication


class _POINT(ctypes.Structure):
    _fields_ = [("x", ctypes.c_long), ("y", ctypes.c_long)]


def _windows_cursor_physical_pos() -> tuple[int, int] | None:
    """在 DPI-aware 的 Windows 行程中讀取真實實體滑鼠座標（與 mss 一致）。"""
    if sys.platform != "win32":
        return None
    try:
        pt = _POINT()
        if ctypes.windll.user32.GetCursorPos(ctypes.byref(pt)):
            return int(pt.x), int(pt.y)
    except Exception:
        pass
    return None


def _screen_physical_bounds(screen) -> tuple[int, int, int, int]:
    """取得 QScreen 對應的實體像素邊界 (left, top, width, height)。"""
    geo = screen.geometry()
    dpr = float(screen.devicePixelRatio() or 1.0)
    phys_w = int(round(geo.width() * dpr))
    phys_h = int(round(geo.height() * dpr))

    # Windows 上 Qt6 的 QScreen.geometry().topLeft() 已反映虛擬桌面實體原點，
    # 若與 mss 實體螢幕清單可精準對應則優先使用 mss 邊界，避免混合 DPI 偏移。
    try:
        from core.capture import ScreenCapture

        with ScreenCapture() as cap:
            mons = cap.monitors()
        for mon in mons:
            if abs(mon["width"] - phys_w) <= 2 and abs(mon["height"] - phys_h) <= 2:
                # 檢查是否與 Qt 幾何位置大致相符
                if (
                    abs(mon["left"] - geo.x()) <= 2
                    and abs(mon["top"] - geo.y()) <= 2
                ) or (
                    abs(mon["left"] - int(round(geo.x() * dpr))) <= 2
                    and abs(mon["top"] - int(round(geo.y() * dpr))) <= 2
                ):
                    return (
                        int(mon["left"]),
                        int(mon["top"]),
                        int(mon["width"]),
                        int(mon["height"]),
                    )
    except Exception:
        pass

    return (
        int(round(geo.x() * dpr)),
        int(round(geo.y() * dpr)),
        phys_w,
        phys_h,
    )


def primary_monitor_physical_bounds() -> tuple[int, int, int, int]:
    """主螢幕實體像素邊界 (left, top, width, height)。"""
    screen = QGuiApplication.primaryScreen()
    if screen is None:
        return 0, 0, 1920, 1080
    return _screen_physical_bounds(screen)


def bounds_at_qt_point(point: QPointF | QPoint) -> tuple[int, int, int, int]:
    """點擊位置所在螢幕的實體像素邊界。"""
    pt = point.toPoint() if isinstance(point, QPointF) else point
    screen = QGuiApplication.screenAt(pt)
    if screen is None:
        return primary_monitor_physical_bounds()
    return _screen_physical_bounds(screen)


def qt_global_to_physical(
    point: QPointF | QPoint,
    *,
    prefer_cursor_api: bool = False,
) -> tuple[int, int]:
    """將 Qt 全域座標轉為 mss 使用的實體像素座標。"""
    if prefer_cursor_api:
        win_pos = _windows_cursor_physical_pos()
        if win_pos is not None:
            return win_pos

    pt = point.toPoint() if isinstance(point, QPointF) else point
    screen = QGuiApplication.screenAt(pt)
    if screen is None:
        screen = QGuiApplication.primaryScreen()
    if screen is None:
        return int(point.x()), int(point.y())

    geo = screen.geometry()
    dpr = float(screen.devicePixelRatio() or 1.0)
    bl, bt, _, _ = _screen_physical_bounds(screen)
    local_x = point.x() - geo.x()
    local_y = point.y() - geo.y()
    phys_x = int(round(bl + local_x * dpr))
    phys_y = int(round(bt + local_y * dpr))
    return phys_x, phys_y


def radius_from_percent(
    percent: float,
    bounds: tuple[int, int, int, int] | None = None,
) -> int:
    """依螢幕高度百分比計算球體半徑（實體像素）。"""
    if bounds is None:
        bounds = primary_monitor_physical_bounds()
    _, _, _, h = bounds
    return max(20, int(h * percent / 100.0))


def orb_rect_from_center(
    cx: int,
    cy: int,
    radius_px: int,
    bounds: tuple[int, int, int, int] | None = None,
) -> tuple[int, int, int, int]:
    """由球心與半徑產生正方形區域，並限制在螢幕範圍內。"""
    if bounds is None:
        bounds = primary_monitor_physical_bounds()
    left, top, width, height = bounds
    right = left + width
    bottom = top + height

    x = cx - radius_px
    y = cy - radius_px
    size = radius_px * 2

    if x < left:
        x = left
    if y < top:
        y = top
    if x + size > right:
        x = max(left, right - size)
    if y + size > bottom:
        y = max(top, bottom - size)

    w = min(size, right - x)
    h = min(size, bottom - y)
    return int(x), int(y), max(10, int(w)), max(10, int(h))


def physical_rect_to_qt(
    rect: tuple[int, int, int, int],
    bounds: tuple[int, int, int, int] | None = None,
) -> QRect:
    """實體像素矩形轉為 Qt 全域邏輯座標（用於預覽框繪製）。"""
    x, y, w, h = rect
    if bounds is None:
        bounds = primary_monitor_physical_bounds()
    bl, bt, _, _ = bounds
    screen = QGuiApplication.primaryScreen()
    for s in QGuiApplication.screens():
        sb = _screen_physical_bounds(s)
        if sb[0] == bl and sb[1] == bt:
            screen = s
            break
    if screen is None:
        return QRect(x, y, w, h)
    geo = screen.geometry()
    dpr = float(screen.devicePixelRatio() or 1.0)
    qx = geo.x() + (x - bl) / dpr
    qy = geo.y() + (y - bt) / dpr
    return QRect(
        int(round(qx)),
        int(round(qy)),
        max(1, int(round(w / dpr))),
        max(1, int(round(h / dpr))),
    )
