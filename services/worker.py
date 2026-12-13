"""背景輪詢執行緒：擷取、偵測、觸發補瓶（執行緒安全、前景視窗保護）。"""

from __future__ import annotations

import logging
import threading
import time
from typing import Any

from PyQt6.QtCore import QThread, pyqtSignal

from config import rect_from_config
from core.capture import ScreenCapture
from core.keyboard_sender import press_key
from core.orb_detector import OrbDetector
from core.potion_controller import PotionController
from core.window_focus import is_game_window_active

logger = logging.getLogger(__name__)


def _build_status(
    cfg: dict[str, Any],
    life: OrbDetector,
    mana: OrbDetector,
    *,
    game_active: bool = True,
) -> tuple[str, bool]:
    """依已啟用功能組合狀態訊息；blocked 表示至少一項啟用中的功能被阻擋。"""
    heal_on = bool(cfg.get("heal_enabled", True))
    mana_on = bool(cfg.get("mana_enabled", True))
    parts: list[str] = []

    if not game_active and (heal_on or mana_on):
        return "等待進入 POE2 視窗", True

    if heal_on and not life.is_calibrated:
        parts.append("請校正生命球")
    if mana_on and not mana.is_calibrated:
        parts.append("請校正魔力球")
    if heal_on and life.is_calibrated and life.anomaly_detected:
        parts.append("生命球偵測異常")
    if mana_on and mana.is_calibrated and mana.anomaly_detected:
        parts.append("魔力球偵測異常")

    status_msg = " · ".join(parts)
    blocked = bool(parts)
    return status_msg, blocked


class PotionWorker(QThread):
    status_updated = pyqtSignal(float, float, bool, str)
    potion_fired = pyqtSignal(str)

    def __init__(self, parent=None) -> None:
        super().__init__(parent)
        self._lock = threading.Lock()
        self._stop_event = threading.Event()
        self._config: dict[str, Any] = {}
        self._life = OrbDetector("life")
        self._mana = OrbDetector("mana")
        self._heal_ctrl = PotionController()
        self._mana_ctrl = PotionController()

    def apply_config(self, config: dict[str, Any]) -> None:
        with self._lock:
            self._config = dict(config)
            life_rect = rect_from_config(config.get("life_orb_rect"))
            mana_rect = rect_from_config(config.get("mana_orb_rect"))
            self._life.set_rect(life_rect)
            self._mana.set_rect(mana_rect)

            life_ref = config.get("life_reference_hsv")
            mana_ref = config.get("mana_reference_hsv")
            self._life.set_reference_hsv(tuple(life_ref) if life_ref else None)
            self._mana.set_reference_hsv(tuple(mana_ref) if mana_ref else None)

            window = int(config.get("moving_average_window", 5))
            self._life.set_moving_average_window(window)
            self._mana.set_moving_average_window(window)

            fallback_cd = float(config.get("potion_cooldown", 1.0))
            heal_cd = float(config.get("heal_cooldown", fallback_cd))
            mana_cd = float(config.get("mana_cooldown", fallback_cd))

            self._heal_ctrl.update_settings(
                threshold=float(config.get("heal_threshold", 45)),
                cooldown=heal_cd,
            )
            self._mana_ctrl.update_settings(
                threshold=float(config.get("mana_threshold", 45)),
                cooldown=mana_cd,
            )

    def stop_worker(self) -> None:
        self._stop_event.set()

    def run(self) -> None:
        self._stop_event.clear()
        with ScreenCapture() as capture:
            with self._lock:
                self._life.set_capture(capture)
                self._mana.set_capture(capture)

            try:
                while not self._stop_event.is_set():
                    loop_start = time.monotonic()
                    try:
                        interval = self._step()
                    except Exception:
                        logger.exception("背景輪詢迴圈發生未預期錯誤")
                        interval = 0.2

                    elapsed = time.monotonic() - loop_start
                    wait_sec = max(0.005, interval - elapsed)
                    self._stop_event.wait(wait_sec)
            finally:
                with self._lock:
                    self._life.set_capture(None)
                    self._mana.set_capture(None)

    def _step(self) -> float:
        with self._lock:
            cfg = dict(self._config)
            interval = max(30, int(cfg.get("poll_interval_ms", 80))) / 1000.0
            require_focus = bool(cfg.get("require_game_focus", True))

        game_active = True if not require_focus else is_game_window_active()

        if not game_active:
            with self._lock:
                status_msg, blocked = _build_status(
                    cfg, self._life, self._mana, game_active=False
                )
            self.status_updated.emit(-1.0, -1.0, blocked, status_msg)
            return interval

        fire_heal_key: str | None = None
        fire_mana_key: str | None = None

        with self._lock:
            hp = self._life.read_fill_percent()
            mp = self._mana.read_fill_percent()
            status_msg, blocked = _build_status(
                cfg, self._life, self._mana, game_active=True
            )

            master = bool(cfg.get("master_enabled", True))
            heal_on = bool(cfg.get("heal_enabled", True))
            mana_on = bool(cfg.get("mana_enabled", True))

            heal_ready = (
                heal_on
                and self._life.is_calibrated
                and not self._life.anomaly_detected
            )
            mana_ready = (
                mana_on
                and self._mana.is_calibrated
                and not self._mana.anomaly_detected
            )

            if master and heal_ready and hp is not None:
                if self._heal_ctrl.should_fire(hp):
                    fire_heal_key = str(cfg.get("heal_key", "1"))

            if master and mana_ready and mp is not None:
                if self._mana_ctrl.should_fire(mp):
                    fire_mana_key = str(cfg.get("mana_key", "2"))

        hp_val = hp if hp is not None else -1.0
        mp_val = mp if mp is not None else -1.0
        self.status_updated.emit(hp_val, mp_val, blocked, status_msg)

        if fire_heal_key:
            if press_key(fire_heal_key):
                self.potion_fired.emit("heal")

        if fire_mana_key:
            if press_key(fire_mana_key):
                self.potion_fired.emit("mana")

        return interval
