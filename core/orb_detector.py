"""球體填充比例偵測（向量化 HSV 計算、空槽排除優先、抗數值文字干擾）。"""

from __future__ import annotations

from collections import deque

import numpy as np

from core.capture import ScreenCapture


def _rgb_to_hsv(rgb: np.ndarray) -> np.ndarray:
    """rgb: (N, 3) float 0-255 -> hsv (N, 3) h:0-360, s,v:0-1"""
    rgb_f = np.asarray(rgb, dtype=np.float64)
    r = rgb_f[:, 0] / 255.0
    g = rgb_f[:, 1] / 255.0
    b = rgb_f[:, 2] / 255.0
    cmax = np.maximum(np.maximum(r, g), b)
    cmin = np.minimum(np.minimum(r, g), b)
    delta = cmax - cmin

    h = np.zeros_like(cmax)
    mask = delta > 1e-6
    if np.any(mask):
        dm = delta[mask]
        rm, gm, bm = r[mask], g[mask], b[mask]
        cm = cmax[mask]
        hm = np.zeros_like(cm)

        idx_r = cm == rm
        idx_g = (cm == gm) & (~idx_r)
        idx_b = (~idx_r) & (~idx_g)

        hm[idx_r] = (((gm[idx_r] - bm[idx_r]) / dm[idx_r]) % 6.0) * 60.0
        hm[idx_g] = ((bm[idx_g] - rm[idx_g]) / dm[idx_g] + 2.0) * 60.0
        hm[idx_b] = ((rm[idx_b] - gm[idx_b]) / dm[idx_b] + 4.0) * 60.0
        h[mask] = hm

    s = np.zeros_like(cmax)
    nonzero_v = cmax > 1e-6
    s[nonzero_v] = delta[nonzero_v] / cmax[nonzero_v]
    v = cmax
    return np.stack([h, s, v], axis=1)


def circular_mean_hsv(hsv: np.ndarray) -> tuple[float, float, float]:
    """對 HSV 陣列計算色相圓周平均（修正紅球 0°/360° 環繞誤差）與 S/V 中位數。"""
    rad = np.deg2rad(hsv[:, 0])
    mean_sin = float(np.mean(np.sin(rad)))
    mean_cos = float(np.mean(np.cos(rad)))
    mean_h = float(np.rad2deg(np.arctan2(mean_sin, mean_cos)) % 360.0)
    med_s = float(np.median(hsv[:, 1]))
    med_v = float(np.median(hsv[:, 2]))
    return mean_h, med_s, med_v


def extract_reference_hsv_from_image(img: np.ndarray) -> tuple[float, float, float] | None:
    """從球體影像中心區域取樣並計算抗環繞參考 HSV。"""
    if img.ndim != 3 or img.shape[0] < 2 or img.shape[1] < 2:
        return None
    h, w, _ = img.shape
    cx, cy = w // 2, h // 2
    step = max(2, min(w, h) // 16)
    offsets = [
        (0, 0),
        (-step, 0),
        (step, 0),
        (0, -step),
        (0, step),
        (-step, -step),
        (step, -step),
        (-step, step),
        (step, step),
    ]
    pixels_list: list[np.ndarray] = []
    for dx, dy in offsets:
        px = cx + dx
        py = cy + dy
        if 0 <= px < w and 0 <= py < h:
            pixels_list.append(img[py, px, :].astype(np.float64))
    if not pixels_list:
        return None
    pixels = np.stack(pixels_list)
    hsv = _rgb_to_hsv(pixels)
    # 過濾掉明顯過暗或接近白色的中心數值文字像素，避免汙染參考色
    vivid = (hsv[:, 1] >= 0.2) & (hsv[:, 2] >= 0.15)
    selected = hsv[vivid] if np.any(vivid) else hsv
    return circular_mean_hsv(selected)


class OrbDetector:
    """從球體矩形區域估算填充百分比（向量化分類、空槽優先排除、液面高度偵測）。"""

    SAMPLE_COUNT = 60
    ANOMALY_THRESHOLD = 10
    SAMPLE_COLUMN_RATIOS = (-0.26, -0.13, 0.0, 0.13, 0.26)
    SURFACE_RUN_ROWS = 3

    def __init__(
        self,
        orb_type: str,
        capture: ScreenCapture | None = None,
    ) -> None:
        self.orb_type = orb_type  # "life" | "mana"
        self._capture = capture
        self._rect: tuple[int, int, int, int] | None = None
        self._ref_hsv: tuple[float, float, float] | None = None
        self._history: deque[float] = deque(maxlen=5)
        self._anomaly_count = 0
        self._last_raw: float | None = None

    @property
    def capture(self) -> ScreenCapture:
        if self._capture is None:
            self._capture = ScreenCapture()
        return self._capture

    def set_capture(self, capture: ScreenCapture | None) -> None:
        self._capture = capture

    def set_rect(self, rect: tuple[int, int, int, int] | None) -> None:
        if rect != self._rect:
            self._rect = rect
            self.reset_state()

    def set_reference_hsv(self, hsv: tuple[float, float, float] | None) -> None:
        self._ref_hsv = hsv

    def set_moving_average_window(self, window: int) -> None:
        self._history = deque(self._history, maxlen=max(1, window))

    def reset_state(self) -> None:
        self._history.clear()
        self._anomaly_count = 0
        self._last_raw = None

    @property
    def is_calibrated(self) -> bool:
        return self._rect is not None

    @property
    def anomaly_detected(self) -> bool:
        return self._anomaly_count >= self.ANOMALY_THRESHOLD

    def read_fill_percent(self) -> float | None:
        if self._rect is None:
            return None
        x, y, w, h = self._rect
        try:
            img = self.capture.grab_rect(x, y, w, h)
        except Exception:
            self._register_anomaly()
            return self._smoothed()

        if img.size == 0:
            self._register_anomaly()
            return self._smoothed()

        raw = self._compute_fill(img)
        self._last_raw = raw

        if self._is_frame_anomaly(img, raw):
            self._anomaly_count += 1
            return self._smoothed()

        self._anomaly_count = 0
        self._history.append(raw)
        return self._smoothed()

    def capture_reference_from_rect(
        self,
        pre_captured_img: np.ndarray | None = None,
    ) -> tuple[float, float, float] | None:
        """從球體中心區域取樣作為參考色（可直接使用校正前擷取的乾淨影像）。"""
        if pre_captured_img is not None:
            return extract_reference_hsv_from_image(pre_captured_img)
        if self._rect is None:
            return None
        x, y, w, h = self._rect
        try:
            img = self.capture.grab_rect(x, y, w, h)
        except Exception:
            return None
        return extract_reference_hsv_from_image(img)

    def _smoothed(self) -> float | None:
        if not self._history:
            return self._last_raw
        return sum(self._history) / len(self._history)

    def _register_anomaly(self) -> None:
        self._anomaly_count += 1

    def _sample_columns(self, w: int) -> np.ndarray:
        cx = w / 2.0
        cols = [int(round(cx + w * ratio)) for ratio in self.SAMPLE_COLUMN_RATIOS]
        clipped = [max(0, min(w - 1, c)) for c in cols]
        return np.array(clipped, dtype=np.intp)

    def _classify_liquid_mask(self, rgb: np.ndarray) -> np.ndarray:
        """向量化判斷 (N, 3) RGB 是否為液體像素：先排除黑/灰空槽，再檢查液體色。"""
        rgb_f = np.asarray(rgb, dtype=np.float64)
        r = rgb_f[:, 0]
        g = rgb_f[:, 1]
        b = rgb_f[:, 2]

        peak = np.maximum(np.maximum(r, g), b)
        trough = np.minimum(np.minimum(r, g), b)
        spread = peak - trough

        hsv = _rgb_to_hsv(rgb_f)
        h = hsv[:, 0]
        s = hsv[:, 1]
        v = hsv[:, 2]

        # 1. 空槽排除優先（純黑、暗圈、半透明中性灰）
        empty_black = (
            (peak <= 38.0)
            | (v <= 0.15)
            | ((v <= 0.22) & (s <= 0.35))
            | ((v <= 0.28) & (s <= 0.18) & (peak <= 58.0))
        )
        empty_gray = (
            ((spread < 40.0) & (peak < 135.0) & (s < 0.24))
            | ((s < 0.20) & (v > 0.12) & (v < 0.60) & (spread < 45.0))
            | ((s < 0.16) & (v > 0.12) & (v < 0.65))
        )
        is_empty = empty_black | empty_gray

        # 2. RGB 主色優勢
        if self.orb_type == "mana":
            rgb_dom = (
                ((b > 50.0) & (b > r * 1.12) & (b >= g * 0.85))
                | ((b > 40.0) & ((b - r) > 18.0) & (b >= g * 0.85))
            )
        else:
            rgb_dom = (
                ((r > 50.0) & (r > g * 1.12) & (r > b * 1.12))
                | ((r > 40.0) & ((r - g) > 18.0) & ((r - b) > 18.0))
            )

        # 3. 校正參考 HSV 或未校正色相回退
        if self._ref_hsv is not None:
            rh, rs, rv = self._ref_hsv
            dh = np.abs(h - rh)
            dh = np.minimum(dh, 360.0 - dh)
            hsv_match = (
                (dh < 38.0)
                & (s >= 0.20)
                & (v >= 0.18)
                & (np.abs(s - rs) < 0.42)
                & (np.abs(v - rv) < 0.45)
            )
        else:
            if self.orb_type == "mana":
                hue_ok = (h >= 170.0) & (h <= 265.0)
            else:
                hue_ok = (h <= 38.0) | (h >= 322.0)
            hsv_match = hue_ok & (s >= 0.20) & (v >= 0.18)

        return (~is_empty) & (rgb_dom | hsv_match)

    def _compute_fill(self, img: np.ndarray) -> float:
        h, w, _ = img.shape
        cx_center = w / 2.0
        cy_center = h / 2.0
        circle_r = min(w, h) / 2.0 * 0.85

        cols = self._sample_columns(w)
        # 由上往下取樣（row 0 = 球頂, row -1 = 球底）
        ys_all = np.linspace(0, h - 1, self.SAMPLE_COUNT).astype(np.intp)
        ys = ys_all[np.abs(ys_all - cy_center) <= circle_r]
        if ys.size == 0:
            return 0.0

        # 取得 (R, C, 3) 網格並一次向量化分類
        grid = img[ys[:, None], cols[None, :], :]  # (R, C, 3)
        n_rows, n_cols, _ = grid.shape
        flat_liquid = self._classify_liquid_mask(grid.reshape(-1, 3)).reshape(
            n_rows, n_cols
        )

        # 僅計入落在圓內的採樣點
        dy = ys[:, None] - cy_center
        dx = cols[None, :] - cx_center
        in_circle = (dx * dx + dy * dy) <= (circle_r * circle_r)
        valid_counts = np.sum(in_circle, axis=1)
        has_valid = valid_counts > 0
        if not np.any(has_valid):
            return 0.0

        liquid_counts = np.sum(flat_liquid & in_circle, axis=1)
        row_is_liquid = liquid_counts[has_valid] >= np.maximum(
            1, (valid_counts[has_valid] + 1) // 2
        )

        total_rows = int(row_is_liquid.size)
        liquid_ratio = float(np.mean(row_is_liquid))

        # 尋找由上往下第一個連續 SURFACE_RUN_ROWS 列皆為液體的液面位置
        # 若液面以下大部分確實為液體，採用液面高度（可忽略血球中間白色數值文字造成的缺口）
        run = self.SURFACE_RUN_ROWS
        if total_rows >= run:
            top_surface: int | None = None
            for i in range(total_rows - run + 1):
                if bool(np.all(row_is_liquid[i : i + run])):
                    top_surface = i
                    break
            if top_surface is not None:
                below_density = float(np.mean(row_is_liquid[top_surface:]))
                if below_density >= 0.55:
                    surface_fill = (total_rows - top_surface) / total_rows * 100.0
                    return max(0.0, min(100.0, surface_fill))

        return max(0.0, min(100.0, liquid_ratio * 100.0))

    def _is_frame_anomaly(self, img: np.ndarray, fill: float) -> bool:
        mean = float(img.mean())
        std = float(img.std())
        if mean < 5.0 and std < 3.0:
            return True
        if std < 2.0 and (fill <= 0.5 or fill >= 99.5):
            return True
        return False
