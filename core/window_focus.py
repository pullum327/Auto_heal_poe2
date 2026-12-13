"""前景視窗偵測（避免 Alt+Tab 離開 POE2 時誤按藥水）。"""

from __future__ import annotations

import ctypes
from pathlib import Path
import sys
from typing import Iterable

DEFAULT_GAME_PROCESSES: tuple[str, ...] = (
    "pathofexile.exe",
    "pathofexile_x64.exe",
    "pathofexilesteam.exe",
    "pathofexile_x64steam.exe",
    "pathofexile2.exe",
    "pathofexile2steam.exe",
)

DEFAULT_GAME_TITLE_KEYWORDS: tuple[str, ...] = (
    "path of exile",
)

_PROCESS_QUERY_LIMITED_INFORMATION = 0x1000


def get_foreground_window_info() -> tuple[str, str]:
    """回傳目前前景視窗的 (視窗標題, 執行檔名)；非 Windows 或失敗時回傳空字串。"""
    if sys.platform != "win32":
        return "", ""

    try:
        user32 = ctypes.windll.user32
        kernel32 = ctypes.windll.kernel32

        hwnd = user32.GetForegroundWindow()
        if not hwnd:
            return "", ""

        length = user32.GetWindowTextLengthW(hwnd)
        title = ""
        if length > 0:
            buf = ctypes.create_unicode_buffer(length + 1)
            user32.GetWindowTextW(hwnd, buf, length + 1)
            title = buf.value

        pid = ctypes.c_ulong(0)
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        proc_name = ""
        if pid.value:
            handle = kernel32.OpenProcess(
                _PROCESS_QUERY_LIMITED_INFORMATION, False, pid.value
            )
            if handle:
                try:
                    size = ctypes.c_ulong(1024)
                    exe_buf = ctypes.create_unicode_buffer(size.value)
                    if kernel32.QueryFullProcessImageNameW(
                        handle, 0, exe_buf, ctypes.byref(size)
                    ):
                        proc_name = Path(exe_buf.value).name
                finally:
                    kernel32.CloseHandle(handle)
        return title, proc_name
    except Exception:
        return "", ""


def matches_game_window(
    title: str,
    process_name: str,
    process_names: Iterable[str] = DEFAULT_GAME_PROCESSES,
    title_keywords: Iterable[str] = DEFAULT_GAME_TITLE_KEYWORDS,
) -> bool:
    """純函式比對視窗標題與行程名稱，方便單元測試。"""
    proc_lower = process_name.strip().lower()
    if proc_lower and any(proc_lower == p.lower() for p in process_names):
        return True
    title_lower = title.strip().lower()
    if title_lower and any(kw.lower() in title_lower for kw in title_keywords):
        return True
    return False


def is_game_window_active(
    process_names: Iterable[str] = DEFAULT_GAME_PROCESSES,
    title_keywords: Iterable[str] = DEFAULT_GAME_TITLE_KEYWORDS,
) -> bool:
    """檢查目前前景視窗是否為 POE2 遊戲視窗。"""
    if sys.platform != "win32":
        return True
    title, proc_name = get_foreground_window_info()
    return matches_game_window(title, proc_name, process_names, title_keywords)
