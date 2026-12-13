"""config 工具函式、容錯與遷移測試。"""

from pathlib import Path
import tempfile
import unittest

from config import (
    load_config,
    rect_from_config,
    rect_to_config,
    save_config,
)


class TestConfigRect(unittest.TestCase):
    def test_rect_from_config_valid(self) -> None:
        self.assertEqual(rect_from_config([10, 20, 30, 40]), (10, 20, 30, 40))

    def test_rect_from_config_invalid(self) -> None:
        self.assertIsNone(rect_from_config(None))
        self.assertIsNone(rect_from_config([1, 2]))
        self.assertIsNone(rect_from_config([]))
        self.assertIsNone(rect_from_config([10, 20, 0, 40]))
        self.assertIsNone(rect_from_config([10, 20, -5, 40]))

    def test_rect_to_config_roundtrip(self) -> None:
        r = (5, 6, 7, 8)
        self.assertEqual(rect_from_config(rect_to_config(r)), r)


class TestConfigPersistence(unittest.TestCase):
    def test_corrupted_json_recovers_and_backs_up(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg_path = Path(tmp) / "config.json"
            cfg_path.write_text("{broken json", encoding="utf-8")

            cfg = load_config(path=cfg_path)
            self.assertEqual(cfg["heal_key"], "1")
            self.assertTrue(cfg_path.exists())
            self.assertTrue(cfg_path.with_suffix(".json.bak").exists())

    def test_legacy_potion_cooldown_migrates_to_split_cooldowns(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg_path = Path(tmp) / "config.json"
            cfg_path.write_text('{"potion_cooldown": 1.75}', encoding="utf-8")

            cfg = load_config(path=cfg_path)
            self.assertAlmostEqual(cfg["heal_cooldown"], 1.75)
            self.assertAlmostEqual(cfg["mana_cooldown"], 1.75)

    def test_atomic_save_and_reload(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg_path = Path(tmp) / "config.json"
            ok = save_config(
                {"heal_key": "q", "heal_cooldown": 0.6, "mana_cooldown": 1.4},
                path=cfg_path,
            )
            self.assertTrue(ok)
            loaded = load_config(path=cfg_path)
            self.assertEqual(loaded["heal_key"], "q")
            self.assertAlmostEqual(loaded["heal_cooldown"], 0.6)
            self.assertAlmostEqual(loaded["mana_cooldown"], 1.4)


if __name__ == "__main__":
    unittest.main()
