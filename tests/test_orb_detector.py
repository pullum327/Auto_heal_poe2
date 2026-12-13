"""OrbDetector 單元測試（合成影像、Hue 環繞、文字抗干擾與異常狀態機）。"""

import unittest
import warnings

import numpy as np

from core.orb_detector import (
    OrbDetector,
    _rgb_to_hsv,
    circular_mean_hsv,
    extract_reference_hsv_from_image,
)


class _FakeCapture:
    def __init__(self, frames: list[np.ndarray]) -> None:
        self._frames = list(frames)
        self._idx = 0

    def grab_rect(self, x: int, y: int, w: int, h: int) -> np.ndarray:
        frame = self._frames[min(self._idx, len(self._frames) - 1)]
        self._idx += 1
        return frame


class TestOrbDetector(unittest.TestCase):
    def _detector(self, orb_type: str = "life") -> OrbDetector:
        return OrbDetector(orb_type)

    def test_rgb_to_hsv_no_divide_warning(self) -> None:
        gray = np.array([[0, 0, 0], [128, 128, 128], [255, 255, 255]], dtype=np.float64)
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            hsv = _rgb_to_hsv(gray)
        runtime_warnings = [w for w in caught if issubclass(w.category, RuntimeWarning)]
        self.assertEqual(runtime_warnings, [])
        self.assertTrue(np.all(hsv[:, 1] == 0.0))

    def test_circular_mean_hue_red_wraparound(self) -> None:
        """紅球跨越 0°/360° 時，平均色相仍應在紅色區間（不應誤算成 ~180° 藍色）。"""
        hsv = np.array(
            [
                [358.0, 0.80, 0.80],
                [359.0, 0.82, 0.78],
                [1.0, 0.79, 0.81],
                [2.0, 0.81, 0.79],
            ],
            dtype=np.float64,
        )
        h, s, v = circular_mean_hsv(hsv)
        self.assertTrue(h < 10.0 or h > 350.0, f"unexpected wrapped hue: {h}")
        self.assertAlmostEqual(s, 0.805, places=2)
        self.assertAlmostEqual(v, 0.795, places=2)

    def test_extract_reference_hsv_ignores_center_white_text(self) -> None:
        img = np.zeros((120, 120, 3), dtype=np.uint8)
        img[:, :] = (200, 30, 35)
        # 中心一點放白色文字
        img[60, 60] = (255, 255, 255)
        ref = extract_reference_hsv_from_image(img)
        self.assertIsNotNone(ref)
        h, s, v = ref  # type: ignore[misc]
        self.assertTrue(h < 15.0 or h > 345.0)
        self.assertGreater(s, 0.7)
        self.assertGreater(v, 0.7)

    def test_full_red_orb_high_fill(self) -> None:
        d = self._detector("life")
        img = np.zeros((120, 120, 3), dtype=np.uint8)
        img[:, :] = (200, 40, 30)
        fill = d._compute_fill(img)
        self.assertGreater(fill, 90.0)

    def test_dark_orb_low_fill(self) -> None:
        d = self._detector("life")
        img = np.zeros((120, 120, 3), dtype=np.uint8) + 25
        fill = d._compute_fill(img)
        self.assertLess(fill, 15.0)

    def test_half_orb_mid_fill(self) -> None:
        d = self._detector("mana")
        img = np.zeros((120, 120, 3), dtype=np.uint8) + 25
        img[60:, :, :] = (30, 80, 200)
        fill = d._compute_fill(img)
        self.assertGreater(fill, 35.0)
        self.assertLess(fill, 65.0)

    def test_gray_empty_ring_low_fill(self) -> None:
        """上半灰透明空槽 + 底部紅液體（低血情境）。"""
        d = self._detector("life")
        img = np.zeros((120, 120, 3), dtype=np.uint8)
        img[:68, :, :] = (85, 82, 88)
        img[68:, :, :] = (200, 45, 35)
        fill = d._compute_fill(img)
        self.assertLess(fill, 50.0)

    def test_ref_hsv_gray_not_counted_as_full(self) -> None:
        """有校正色時，灰色空槽（含微偏紅灰底）不應被當成滿血。"""
        d = self._detector("life")
        d.set_reference_hsv((5.0, 0.75, 0.78))
        img = np.zeros((120, 120, 3), dtype=np.uint8)
        img[:, :] = (90, 80, 82)
        fill = d._compute_fill(img)
        self.assertLess(fill, 20.0)

    def test_ref_hsv_liquid_still_high_fill(self) -> None:
        d = self._detector("life")
        d.set_reference_hsv((5.0, 0.75, 0.78))
        img = np.zeros((120, 120, 3), dtype=np.uint8)
        img[:, :] = (200, 40, 30)
        fill = d._compute_fill(img)
        self.assertGreater(fill, 90.0)

    def test_white_hp_text_inside_full_orb_does_not_drop_reading(self) -> None:
        """滿血球體中央覆蓋白色血量數字時，仍應維持高填充比例。"""
        d = self._detector("life")
        img = np.zeros((120, 120, 3), dtype=np.uint8)
        img[:, :] = (200, 35, 30)
        # 模擬中央白色數值條帶
        img[52:68, 25:95, :] = (245, 245, 245)
        fill = d._compute_fill(img)
        self.assertGreater(fill, 90.0)

    def test_anomaly_frames_do_not_pollute_history(self) -> None:
        """突然出現全黑異常幀時，不應把 0% 灌進移動平均造成誤觸發。"""
        normal = np.zeros((120, 120, 3), dtype=np.uint8)
        normal[:, :] = (200, 35, 30)
        # 加一點變化避免純色被判為異常
        normal[::2, :, 0] = 190
        black = np.zeros((120, 120, 3), dtype=np.uint8)

        cap = _FakeCapture([normal, normal, black, black])
        d = OrbDetector("life", capture=cap)  # type: ignore[arg-type]
        d.set_rect((0, 0, 120, 120))
        d.set_moving_average_window(4)

        v1 = d.read_fill_percent()
        v2 = d.read_fill_percent()
        v3 = d.read_fill_percent()
        v4 = d.read_fill_percent()
        self.assertGreater(v1 or 0.0, 90.0)
        self.assertAlmostEqual(v2 or 0.0, v3 or 0.0)
        self.assertAlmostEqual(v3 or 0.0, v4 or 0.0)


if __name__ == "__main__":
    unittest.main()
