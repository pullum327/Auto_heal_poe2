"""點擊球心校正覆蓋層（開遮罩前先取乾淨底圖，避免參考色受半透明黑幕汙染）。"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Callable, Literal

import numpy as np
from PyQt6.QtCore import Qt, QRect
from PyQt6.QtGui import QFont, QPainter, QPen, QColor, QGuiApplication
from PyQt6.QtWidgets import QWidget, QLabel, QVBoxLayout, QHBoxLayout, QPushButton

from core.capture import ScreenCapture
from core.orb_detector import _rgb_to_hsv, extract_reference_hsv_from_image
from core.screen_coords import (
    bounds_at_qt_point,
    orb_rect_from_center,
    physical_rect_to_qt,
    primary_monitor_physical_bounds,
    qt_global_to_physical,
    radius_from_percent,
)
from ui.styles import CALIB_OVERLAY_BTN, CALIB_HINT_LIFE, CALIB_HINT_MANA


@dataclass(frozen=True)
class CalibrationResult:
    rect: tuple[int, int, int, int]
    radius_percent: float
    reference_hsv: tuple[float, float, float] | None


def _sample_hsv_from_snapshot(
    snapshot: np.ndarray | None,
    snap_left: int,
    snap_top: int,
    cx: int,
    cy: int,
) -> tuple[float, float, float] | None:
    if snapshot is None or snapshot.size == 0:
        return None
    h, w, _ = snapshot.shape
    sx = cx - snap_left
    sy = cy - snap_top
    if not (0 <= sx < w and 0 <= sy < h):
        return None
    px = snapshot[sy, sx, :].astype(np.float64)
    hsv = _rgb_to_hsv(px.reshape(1, 3))[0]
    return float(hsv[0]), float(hsv[1]), float(hsv[2])


def _crop_from_snapshot(
    snapshot: np.ndarray | None,
    snap_left: int,
    snap_top: int,
    rect: tuple[int, int, int, int],
) -> np.ndarray | None:
    if snapshot is None or snapshot.size == 0:
        return None
    sh, sw, _ = snapshot.shape
    x, y, w, h = rect
    x0 = max(0, x - snap_left)
    y0 = max(0, y - snap_top)
    x1 = min(sw, x + w - snap_left)
    y1 = min(sh, y + h - snap_top)
    if x1 <= x0 or y1 <= y0:
        return None
    return snapshot[y0:y1, x0:x1, :]


def _color_warning(
    orb_type: Literal["life", "mana"],
    hsv: tuple[float, float, float],
) -> str:
    h, s, v = hsv
    if s < 0.15 or v < 0.1:
        return ""
    is_red = (h < 40.0 or h > 320.0) and s > 0.2
    is_blue = (170.0 <= h <= 265.0) and s > 0.15
    if orb_type == "life":
        if not is_red and is_blue:
            return "提示：此處偏藍，似乎不是生命球"
    else:
        if not is_blue and is_red:
            return "提示：此處偏紅，似乎不是魔力球"
    return ""


class ClickCalibrationOverlay(QWidget):
    def __init__(
        self,
        orb_type: Literal["life", "mana"],
        title: str,
        radius_percent: float,
        on_done: Callable[[CalibrationResult | None], None],
        snapshot: tuple[np.ndarray, int, int] | None = None,
    ) -> None:
        super().__init__()
        self._orb_type = orb_type
        self._on_done = on_done
        self._title = title
        self._radius_percent = radius_percent
        self._bounds = primary_monitor_physical_bounds()
        self._radius_px = radius_from_percent(radius_percent, self._bounds)
        self._center: tuple[int, int] | None = None
        self._preview_rect: tuple[int, int, int, int] | None = None
        self._preview_qt: QRect | None = None
        self._warning = ""
        self._accent = (
            QColor(217, 48, 37) if orb_type == "life" else QColor(26, 115, 232)
        )
        self._snapshot_img = snapshot[0] if snapshot is not None else None
        self._snapshot_left = snapshot[1] if snapshot is not None else 0
        self._snapshot_top = snapshot[2] if snapshot is not None else 0
        self._finished = False

        virtual = QRect()
        for scr in QGuiApplication.screens():
            virtual = virtual.united(scr.geometry())
        if virtual.isValid():
            self.setGeometry(virtual)
        else:
            self.setGeometry(0, 0, 1920, 1080)

        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool,
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAttribute(Qt.WidgetAttribute.WA_DeleteOnClose, True)
        self.setCursor(Qt.CursorShape.CrossCursor)
        self.setMouseTracking(True)

        layout = QVBoxLayout(self)
        layout.setContentsMargins(24, 24, 24, 24)

        self._hint = QLabel(self._hint_text())
        self._hint.setStyleSheet(
            CALIB_HINT_LIFE if orb_type == "life" else CALIB_HINT_MANA
        )
        self._hint.setFont(QFont("Microsoft JhengHei", 11))
        self._hint.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents, True)
        layout.addWidget(self._hint, alignment=Qt.AlignmentFlag.AlignTop)
        layout.addStretch()

        btn_row = QHBoxLayout()
        btn_row.setSpacing(12)
        confirm = QPushButton("確認  Enter")
        cancel = QPushButton("取消  Esc")
        cancel.setObjectName("calCancelBtn")
        for b in (confirm, cancel):
            b.setStyleSheet(CALIB_OVERLAY_BTN)
            b.setCursor(Qt.CursorShape.PointingHandCursor)
        confirm.clicked.connect(self._confirm)
        cancel.clicked.connect(lambda: self._finish(None))
        btn_row.addStretch()
        btn_row.addWidget(cancel)
        btn_row.addWidget(confirm)
        layout.addLayout(btn_row)

    def _hint_text(self, extra: str = "") -> str:
        orb_name = "生命球（紅）" if self._orb_type == "life" else "魔力球（藍）"
        base = (
            f"{self._title}\n"
            f"點擊 {orb_name} 液體中心 · 滾輪調整大小 · Enter 確認 · Esc 取消"
        )
        if extra:
            return base + "\n" + extra
        return base

    def paintEvent(self, event) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        painter.fillRect(self.rect(), QColor(15, 28, 56, 138))

        if self._preview_qt and self._preview_qt.width() > 2:
            # 轉成目前覆蓋層本地座標（支援副螢幕位於主螢幕左/上方負座標）
            r = self._preview_qt.translated(-self.geometry().topLeft())
            pen = QPen(self._accent, 3, Qt.PenStyle.SolidLine)
            painter.setPen(pen)
            painter.setBrush(
                QColor(
                    self._accent.red(),
                    self._accent.green(),
                    self._accent.blue(),
                    40,
                )
            )
            painter.drawRect(r)

            # 繪製實際取樣內圓參考線（0.85 半徑）
            inner_margin = int(round(min(r.width(), r.height()) * 0.075))
            inner = r.adjusted(inner_margin, inner_margin, -inner_margin, -inner_margin)
            circle_pen = QPen(QColor(255, 255, 255, 210), 1.5, Qt.PenStyle.DashLine)
            painter.setPen(circle_pen)
            painter.setBrush(Qt.BrushStyle.NoBrush)
            painter.drawEllipse(inner)

            cx = r.center().x()
            cy = r.center().y()
            cross = QPen(QColor(255, 255, 255, 220), 1.2, Qt.PenStyle.DashLine)
            painter.setPen(cross)
            painter.drawLine(cx - 12, cy, cx + 12, cy)
            painter.drawLine(cx, cy - 12, cx, cy + 12)

            # 白底藍字尺寸標籤膠囊
            dim_text = f"{r.width()} × {r.height()} px"
            fm = painter.fontMetrics()
            tw = fm.horizontalAdvance(dim_text)
            th = fm.height()
            badge_rect = QRect(
                r.left(),
                max(8, r.top() - th - 14),
                tw + 16,
                th + 8,
            )
            painter.setPen(QPen(QColor(196, 217, 252), 1))
            painter.setBrush(QColor(255, 255, 255, 240))
            painter.drawRoundedRect(badge_rect, 8, 8)
            painter.setPen(QPen(QColor(26, 35, 58)))
            painter.drawText(badge_rect, Qt.AlignmentFlag.AlignCenter, dim_text)

    def mousePressEvent(self, event) -> None:
        if event.button() != Qt.MouseButton.LeftButton:
            return
        self._bounds = bounds_at_qt_point(event.globalPosition())
        self._radius_px = radius_from_percent(self._radius_percent, self._bounds)
        cx, cy = qt_global_to_physical(
            event.globalPosition(),
            prefer_cursor_api=True,
        )
        self._center = (cx, cy)
        self._update_preview()

        hsv = _sample_hsv_from_snapshot(
            self._snapshot_img,
            self._snapshot_left,
            self._snapshot_top,
            cx,
            cy,
        )
        self._warning = _color_warning(self._orb_type, hsv) if hsv else ""
        extra = f"半徑 {self._radius_percent:.1f}%（{self._radius_px} px）"
        if self._warning:
            extra += f"\n{self._warning}"
        self._hint.setText(self._hint_text(extra))
        self.update()

    def wheelEvent(self, event) -> None:
        delta = event.angleDelta().y()
        step = 0.5 if delta > 0 else -0.5
        self._radius_percent = max(5.0, min(12.0, self._radius_percent + step))
        self._radius_px = radius_from_percent(self._radius_percent, self._bounds)
        if self._center:
            self._update_preview()
            extra = f"半徑 {self._radius_percent:.1f}%（{self._radius_px} px）"
            if self._warning:
                extra += f"\n{self._warning}"
            self._hint.setText(self._hint_text(extra))
            self.update()

    def keyPressEvent(self, event) -> None:
        if event.key() in (Qt.Key.Key_Return, Qt.Key.Key_Enter):
            self._confirm()
        elif event.key() == Qt.Key.Key_Escape:
            self._finish(None)
        else:
            super().keyPressEvent(event)

    def _update_preview(self) -> None:
        if self._center is None:
            return
        cx, cy = self._center
        self._preview_rect = orb_rect_from_center(cx, cy, self._radius_px, self._bounds)
        self._preview_qt = physical_rect_to_qt(self._preview_rect, self._bounds)

    def _confirm(self) -> None:
        if self._preview_rect is None:
            self._hint.setText(self._hint_text("請先點擊球體中心"))
            return
        crop = _crop_from_snapshot(
            self._snapshot_img,
            self._snapshot_left,
            self._snapshot_top,
            self._preview_rect,
        )
        ref_hsv = (
            extract_reference_hsv_from_image(crop) if crop is not None else None
        )
        result = CalibrationResult(
            rect=self._preview_rect,
            radius_percent=self._radius_percent,
            reference_hsv=ref_hsv,
        )
        self._finish(result)

    def _finish(self, result: CalibrationResult | None) -> None:
        if self._finished:
            return
        self._finished = True
        self.hide()
        self.close()
        self._on_done(result)


def run_calibration(
    orb_type: Literal["life", "mana"],
    orb_label: str,
    radius_percent: float,
    on_complete: Callable[[CalibrationResult | None], None],
) -> ClickCalibrationOverlay:
    """顯示覆蓋層前先擷取乾淨桌面影像，確保取色不受半透明遮罩干擾。"""
    snapshot: tuple[np.ndarray, int, int] | None = None
    try:
        with ScreenCapture() as cap:
            snapshot = cap.grab_virtual_screen()
    except Exception:
        snapshot = None

    overlay = ClickCalibrationOverlay(
        orb_type,
        orb_label,
        radius_percent,
        on_complete,
        snapshot=snapshot,
    )
    overlay.show()
    overlay.raise_()
    overlay.activateWindow()
    return overlay
