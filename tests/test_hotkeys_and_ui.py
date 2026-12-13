"""熱鍵正規化、前景視窗比對、校正警示與 UI 邏輯測試。"""

import os
import unittest
from unittest.mock import patch

from PyQt6.QtCore import Qt
from PyQt6.QtGui import QKeyEvent
from PyQt6.QtWidgets import QApplication
from pynput import keyboard

from config import default_config
from core.keyboard_sender import normalize_key_name, press_key
from core.window_focus import matches_game_window
from services.hotkey_service import HotkeyService, _parse_hotkey, normalize_pynput_key
from ui.calibration_dialog import _color_warning
from ui.overlay import OverlayWindow
from ui.settings_dialog import SettingsDialog
from ui.widgets import KeyCaptureButton


_QAPP: QApplication | None = None


def _ensure_qapp() -> QApplication:
    global _QAPP
    app = QApplication.instance()
    if app is None:
        os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
        app = QApplication([])
    _QAPP = app  # type: ignore[assignment]
    return app  # type: ignore[return-value]


class TestWindowFocusAndKeyboard(unittest.TestCase):
    def test_matches_game_window_by_process_or_title(self) -> None:
        self.assertTrue(matches_game_window("", "PathOfExileSteam.exe"))
        self.assertTrue(matches_game_window("Path of Exile 2", "unknown.exe"))
        self.assertFalse(matches_game_window("Google Chrome", "chrome.exe"))
        self.assertFalse(matches_game_window("Discord", "Discord.exe"))

    def test_keyboard_sender_normalizes_and_catches_errors(self) -> None:
        self.assertEqual(normalize_key_name(" Return "), "enter")
        self.assertEqual(normalize_key_name("Escape"), "esc")
        self.assertEqual(normalize_key_name(" "), "space")
        with patch("core.keyboard_sender.pydirectinput.press", side_effect=RuntimeError("boom")):
            self.assertFalse(press_key("1"))


class TestHotkeyService(unittest.TestCase):
    def test_normalize_modifier_and_ctrl_vk(self) -> None:
        self.assertEqual(normalize_pynput_key(keyboard.Key.ctrl_l), keyboard.Key.ctrl)
        self.assertEqual(normalize_pynput_key(keyboard.Key.alt_r), keyboard.Key.alt)
        self.assertEqual(normalize_pynput_key(keyboard.Key.shift_r), keyboard.Key.shift)
        # Windows 按住 Ctrl+A 時 char 會是 '\x01' 但 vk=65
        ctrl_a = keyboard.KeyCode(vk=65, char="\x01")
        self.assertEqual(normalize_pynput_key(ctrl_a), keyboard.KeyCode.from_char("a"))

    def test_combo_matches_left_ctrl_and_prioritizes_longer_combo(self) -> None:
        app = _ensure_qapp()
        svc = HotkeyService()
        fired: list[str] = []
        changed = svc.set_bindings(
            "ctrl+f6",
            "f6",
            "f8",
            lambda: fired.append("heal"),
            lambda: fired.append("mana"),
            lambda: fired.append("master"),
        )
        self.assertTrue(changed)
        # 相同綁定再呼叫應回傳 False（不無謂重啟 listener）
        self.assertFalse(
            svc.set_bindings(
                "CTRL+F6",
                "F6",
                "F8",
                lambda: fired.append("heal"),
                lambda: fired.append("mana"),
                lambda: fired.append("master"),
            )
        )

        svc._on_press(keyboard.Key.ctrl_l)
        svc._on_press(keyboard.Key.f6)
        app.processEvents()
        self.assertEqual(fired, ["heal"])
        svc._on_release(keyboard.Key.f6)
        svc._on_release(keyboard.Key.ctrl_l)

    def test_parse_hotkey_supports_ctrl_combo(self) -> None:
        combo = _parse_hotkey("ctrl+f6")
        self.assertEqual(combo, frozenset({keyboard.Key.ctrl, keyboard.Key.f6}))


class TestCalibrationAndUI(unittest.TestCase):
    def test_color_warning_uses_true_blue_hue_range(self) -> None:
        # 藍色 (H=220) 對生命球應跳提示，對魔力球不應提示
        self.assertIn("偏藍", _color_warning("life", (220.0, 0.75, 0.75)))
        self.assertEqual(_color_warning("mana", (220.0, 0.75, 0.75)), "")
        # 綠色 (H=120) 不應被當成藍色魔力球
        self.assertEqual(_color_warning("life", (120.0, 0.75, 0.75)), "")
        # 紅色 (H=5) 對魔力球應跳提示
        self.assertIn("偏紅", _color_warning("mana", (5.0, 0.80, 0.80)))

    def test_settings_dialog_updates_do_not_clobber_calibration_fields(self) -> None:
        _ensure_qapp()
        cfg = default_config()
        cfg["life_orb_rect"] = [10, 20, 100, 100]
        cfg["life_reference_hsv"] = [5.0, 0.8, 0.8]
        cfg["heal_enabled"] = False
        cfg["overlay_x"] = 420

        saved: dict = {}
        dlg = SettingsDialog(
            cfg,
            on_save=lambda u: saved.update(u),
            on_calibrate_life=lambda: None,
            on_calibrate_mana=lambda: None,
        )
        updates = dlg.collect_updates()
        for protected_key in (
            "life_orb_rect",
            "mana_orb_rect",
            "life_reference_hsv",
            "mana_reference_hsv",
            "heal_enabled",
            "mana_enabled",
            "master_enabled",
            "overlay_x",
            "overlay_y",
        ):
            self.assertNotIn(protected_key, updates)
        dlg.close()

    def test_overlay_displays_anomaly_and_dynamic_hotkeys(self) -> None:
        _ensure_qapp()
        cfg = default_config()
        cfg["hotkey_heal_toggle"] = "ctrl+f1"
        cfg["hotkey_mana_toggle"] = "ctrl+f2"
        cfg["hotkey_master_toggle"] = "f9"

        win = OverlayWindow(cfg)
        self.assertIn("CTRL+F1", win._hint_label.text())
        self.assertIn("F9", win._hint_label.text())

        win.update_status(-1.0, -1.0, True, "等待進入 POE2 視窗")
        self.assertFalse(win._status_label.isHidden())
        self.assertIn("POE2", win._status_label.text())

        win.update_status(85.0, 90.0, False, "")
        self.assertTrue(win._status_label.isHidden())
        self.assertEqual(win.hp_label.text(), "85%")
        win.close()

    def test_key_capture_button_records_combo_and_ignores_bare_modifier(self) -> None:
        _ensure_qapp()
        btn = KeyCaptureButton(allow_modifiers=True)
        btn.set_key("f6")
        btn._start_capture()

        # 單按 Ctrl 不應結束錄製或清空按鍵
        mod_evt = QKeyEvent(
            QKeyEvent.Type.KeyPress,
            Qt.Key.Key_Control,
            Qt.KeyboardModifier.ControlModifier,
        )
        btn.keyPressEvent(mod_evt)
        self.assertTrue(btn._capturing)

        # 按下 Ctrl+F7 應錄成 ctrl+f7
        combo_evt = QKeyEvent(
            QKeyEvent.Type.KeyPress,
            Qt.Key.Key_F7,
            Qt.KeyboardModifier.ControlModifier,
        )
        btn.keyPressEvent(combo_evt)
        self.assertFalse(btn._capturing)
        self.assertEqual(btn.key(), "ctrl+f7")


if __name__ == "__main__":
    unittest.main()
