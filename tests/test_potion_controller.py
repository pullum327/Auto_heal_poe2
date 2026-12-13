"""PotionController 單元測試（可注入時鐘，零 sleep）。"""

import unittest

from core.potion_controller import PotionController


class TestPotionController(unittest.TestCase):
    def test_no_fire_above_threshold(self) -> None:
        ctrl = PotionController(threshold=45.0, cooldown=0.1, clock=lambda: 10.0)
        self.assertFalse(ctrl.should_fire(50.0))

    def test_no_fire_at_zero_percent(self) -> None:
        ctrl = PotionController(threshold=45.0, cooldown=0.1, clock=lambda: 10.0)
        self.assertFalse(ctrl.should_fire(0.0))

    def test_fire_below_threshold(self) -> None:
        ctrl = PotionController(threshold=45.0, cooldown=0.1, clock=lambda: 10.0)
        self.assertTrue(ctrl.should_fire(30.0))

    def test_cooldown_blocks_repeat_until_elapsed(self) -> None:
        now = [100.0]
        ctrl = PotionController(threshold=45.0, cooldown=0.5, clock=lambda: now[0])
        self.assertTrue(ctrl.should_fire(20.0))
        now[0] = 100.2
        self.assertFalse(ctrl.should_fire(20.0))
        now[0] = 100.55
        self.assertTrue(ctrl.should_fire(20.0))


if __name__ == "__main__":
    unittest.main()
