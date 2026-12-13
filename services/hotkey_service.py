"""全域熱鍵服務（正規化修飾鍵、透過 Qt Signal 安全派發回主執行緒）。"""

from __future__ import annotations

import logging
from typing import Callable

from PyQt6.QtCore import QObject, Qt, pyqtSignal
from pynput import keyboard

logger = logging.getLogger(__name__)

_MODIFIER_MAP: dict[keyboard.Key, keyboard.Key] = {
    keyboard.Key.ctrl: keyboard.Key.ctrl,
    keyboard.Key.ctrl_l: keyboard.Key.ctrl,
    keyboard.Key.ctrl_r: keyboard.Key.ctrl,
    keyboard.Key.alt: keyboard.Key.alt,
    keyboard.Key.alt_l: keyboard.Key.alt,
    keyboard.Key.alt_r: keyboard.Key.alt,
    keyboard.Key.alt_gr: keyboard.Key.alt,
    keyboard.Key.shift: keyboard.Key.shift,
    keyboard.Key.shift_l: keyboard.Key.shift,
    keyboard.Key.shift_r: keyboard.Key.shift,
}

_NAME_MAP: dict[str, keyboard.Key] = {
    "ctrl": keyboard.Key.ctrl,
    "control": keyboard.Key.ctrl,
    "alt": keyboard.Key.alt,
    "shift": keyboard.Key.shift,
    "space": keyboard.Key.space,
    "tab": keyboard.Key.tab,
    "f1": keyboard.Key.f1,
    "f2": keyboard.Key.f2,
    "f3": keyboard.Key.f3,
    "f4": keyboard.Key.f4,
    "f5": keyboard.Key.f5,
    "f6": keyboard.Key.f6,
    "f7": keyboard.Key.f7,
    "f8": keyboard.Key.f8,
    "f9": keyboard.Key.f9,
    "f10": keyboard.Key.f10,
    "f11": keyboard.Key.f11,
    "f12": keyboard.Key.f12,
}


def normalize_pynput_key(
    key: keyboard.Key | keyboard.KeyCode | None,
) -> keyboard.Key | keyboard.KeyCode | None:
    """將左右修飾鍵與 Ctrl+字元產生的控制碼統一正規化。"""
    if key is None:
        return None
    if isinstance(key, keyboard.Key):
        return _MODIFIER_MAP.get(key, key)
    if isinstance(key, keyboard.KeyCode):
        vk = getattr(key, "vk", None)
        if isinstance(vk, int):
            if 65 <= vk <= 90:  # A-Z
                return keyboard.KeyCode.from_char(chr(vk).lower())
            if 48 <= vk <= 57:  # 0-9
                return keyboard.KeyCode.from_char(chr(vk))
        if key.char and len(key.char) == 1:
            return keyboard.KeyCode.from_char(key.char.lower())
    return key


def _parse_hotkey(hotkey: str) -> frozenset[keyboard.Key | keyboard.KeyCode]:
    parts = hotkey.lower().replace("+", " ").split()
    keys: set[keyboard.Key | keyboard.KeyCode] = set()
    for p in parts:
        if p in _NAME_MAP:
            keys.add(_NAME_MAP[p])
        elif len(p) == 1:
            keys.add(keyboard.KeyCode.from_char(p))
    return frozenset(keys)


class HotkeyService(QObject):
    _dispatch = pyqtSignal(str)

    def __init__(self, parent: QObject | None = None) -> None:
        super().__init__(parent)
        self._listener: keyboard.Listener | None = None
        self._pressed: set[keyboard.Key | keyboard.KeyCode] = set()
        self._bindings: list[tuple[frozenset, str]] = []
        self._callbacks: dict[str, Callable[[], None]] = {}
        self._fired_combos: set[frozenset] = set()
        self._current_spec: tuple[str, str, str] | None = None
        self._dispatch.connect(
            self._handle_dispatch,
            Qt.ConnectionType.QueuedConnection,
        )

    def set_bindings(
        self,
        heal_hotkey: str,
        mana_hotkey: str,
        master_hotkey: str,
        on_heal: Callable[[], None],
        on_mana: Callable[[], None],
        on_master: Callable[[], None],
    ) -> bool:
        """設定熱鍵綁定；回傳熱鍵組合是否有變更。"""
        spec = (
            heal_hotkey.strip().lower(),
            mana_hotkey.strip().lower(),
            master_hotkey.strip().lower(),
        )
        changed = spec != self._current_spec
        self._current_spec = spec
        self._callbacks = {
            "heal": on_heal,
            "mana": on_mana,
            "master": on_master,
        }
        # 長組合鍵優先比對（避免 Ctrl+F6 先命中單鍵 F6）
        raw_bindings = [
            (_parse_hotkey(spec[0]), "heal"),
            (_parse_hotkey(spec[1]), "mana"),
            (_parse_hotkey(spec[2]), "master"),
        ]
        raw_bindings.sort(key=lambda item: len(item[0]), reverse=True)
        self._bindings = raw_bindings
        return changed

    def start(self) -> None:
        self.stop()
        self._listener = keyboard.Listener(
            on_press=self._on_press,
            on_release=self._on_release,
        )
        self._listener.start()

    def stop(self) -> None:
        if self._listener:
            self._listener.stop()
            self._listener = None
        self._pressed.clear()
        self._fired_combos.clear()

    def _handle_dispatch(self, action: str) -> None:
        callback = self._callbacks.get(action)
        if callback is None:
            return
        try:
            callback()
        except Exception:
            logger.exception("熱鍵回呼執行失敗: %s", action)

    def _on_press(self, key: keyboard.Key | keyboard.KeyCode | None) -> None:
        norm = normalize_pynput_key(key)
        if norm is None:
            return
        self._pressed.add(norm)
        for combo, action in self._bindings:
            if combo and combo <= self._pressed and combo not in self._fired_combos:
                self._fired_combos.add(combo)
                self._dispatch.emit(action)
                break

    def _on_release(self, key: keyboard.Key | keyboard.KeyCode | None) -> None:
        norm = normalize_pynput_key(key)
        if norm is None:
            return
        self._pressed.discard(norm)
        for combo, _ in self._bindings:
            if combo and not (combo <= self._pressed):
                self._fired_combos.discard(combo)
