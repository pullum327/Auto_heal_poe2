"""螢幕區域擷取（執行緒安全、可釋放資源）。"""

from __future__ import annotations

import threading
from typing import Any

import mss
import numpy as np


def _create_mss() -> Any:
    """相容 mss 9.x 與 10.x（避免 mss.mss DeprecationWarning）。"""
    cls = getattr(mss, "MSS", None)
    if cls is not None:
        return cls()
    return mss.mss()


class ScreenCapture:
    """使用 thread-local mss 實例，避免跨執行緒共用 Windows GDI handle。"""

    def __init__(self) -> None:
        self._local = threading.local()
        self._instances: list[Any] = []
        self._lock = threading.Lock()

    def _get_sct(self) -> Any:
        sct = getattr(self._local, "sct", None)
        if sct is None:
            sct = _create_mss()
            self._local.sct = sct
            with self._lock:
                self._instances.append(sct)
        return sct

    def grab_rect(self, x: int, y: int, w: int, h: int) -> np.ndarray:
        """擷取矩形區域，回傳 RGB uint8 array (h, w, 3)。"""
        if w <= 0 or h <= 0:
            return np.zeros((1, 1, 3), dtype=np.uint8)
        monitor = {"left": int(x), "top": int(y), "width": int(w), "height": int(h)}
        shot = self._get_sct().grab(monitor)
        img = np.array(shot, dtype=np.uint8)
        # mss 回傳 BGRA -> RGB
        return np.ascontiguousarray(img[:, :, :3][:, :, ::-1])

    def grab_virtual_screen(self) -> tuple[np.ndarray, int, int]:
        """擷取完整虛擬桌面（支援多螢幕），回傳 (rgb, offset_x, offset_y)。"""
        sct = self._get_sct()
        mon = sct.monitors[0]
        shot = sct.grab(mon)
        img = np.array(shot, dtype=np.uint8)
        rgb = np.ascontiguousarray(img[:, :, :3][:, :, ::-1])
        return rgb, int(mon["left"]), int(mon["top"])

    def monitors(self) -> list[dict[str, int]]:
        """回傳各實體螢幕邊界（不含 monitors[0] 全虛擬桌面）。"""
        sct = self._get_sct()
        return [dict(m) for m in sct.monitors[1:]]

    def close(self) -> None:
        """釋放所有執行緒建立的 mss 資源。"""
        with self._lock:
            instances = list(self._instances)
            self._instances.clear()
        for sct in instances:
            try:
                sct.close()
            except Exception:
                pass
        if hasattr(self._local, "sct"):
            delattr(self._local, "sct")

    def __enter__(self) -> ScreenCapture:
        return self

    def __exit__(self, *_args: object) -> None:
        self.close()
