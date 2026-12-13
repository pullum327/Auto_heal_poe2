"""共用 UI 元件。"""

from __future__ import annotations

from typing import Literal

from PyQt6.QtCore import Qt, QPointF, QRectF, pyqtSignal
from PyQt6.QtGui import QFont, QColor, QPainter, QPainterPath, QPen, QLinearGradient
from PyQt6.QtWidgets import QCheckBox, QDoubleSpinBox, QPushButton, QSpinBox, QWidget

from ui.styles import PILL_HEAL_ON, PILL_MANA_ON, PILL_OFF

_SPECIAL_KEY_MAP: dict[int, str] = {
    Qt.Key.Key_F1: "f1",
    Qt.Key.Key_F2: "f2",
    Qt.Key.Key_F3: "f3",
    Qt.Key.Key_F4: "f4",
    Qt.Key.Key_F5: "f5",
    Qt.Key.Key_F6: "f6",
    Qt.Key.Key_F7: "f7",
    Qt.Key.Key_F8: "f8",
    Qt.Key.Key_F9: "f9",
    Qt.Key.Key_F10: "f10",
    Qt.Key.Key_F11: "f11",
    Qt.Key.Key_F12: "f12",
    Qt.Key.Key_Space: "space",
    Qt.Key.Key_Tab: "tab",
}

_MODIFIER_KEYS = {
    Qt.Key.Key_Control,
    Qt.Key.Key_Shift,
    Qt.Key.Key_Alt,
    Qt.Key.Key_Meta,
}


class PillToggle(QPushButton):
    toggled_state = pyqtSignal(bool)

    def __init__(
        self,
        label: str,
        variant: Literal["heal", "mana"],
        active: bool = False,
    ) -> None:
        super().__init__()
        self._label = label
        self._variant = variant
        self._active = active
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.clicked.connect(self._toggle)
        self._refresh()

    def is_active(self) -> bool:
        return self._active

    def set_active(self, active: bool) -> None:
        self._active = active
        self._refresh()

    def _toggle(self) -> None:
        self._active = not self._active
        self._refresh()
        self.toggled_state.emit(self._active)

    def _refresh(self) -> None:
        if self._active:
            style = PILL_HEAL_ON if self._variant == "heal" else PILL_MANA_ON
            self.setText(f"{self._label}  ON")
        else:
            self.setText(f"{self._label}  OFF")
            style = PILL_OFF
        self.setStyleSheet(style)


class KeyCaptureButton(QPushButton):
    def __init__(
        self,
        label: str = "點擊錄製",
        *,
        allow_modifiers: bool = False,
    ) -> None:
        super().__init__(label)
        self.setObjectName("keyCaptureBtn")
        self.setProperty("capturing", False)
        self._allow_modifiers = allow_modifiers
        self._capturing = False
        self._key = ""
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.clicked.connect(self._start_capture)

    def key(self) -> str:
        return self._key

    def set_key(self, key: str) -> None:
        self._key = key.strip().lower()
        self._set_capturing(False)
        self.setText(self._key.upper() if self._key else "點擊錄製")

    def _set_capturing(self, on: bool) -> None:
        self._capturing = on
        self.setProperty("capturing", on)
        self.style().unpolish(self)
        self.style().polish(self)

    def _start_capture(self) -> None:
        self._set_capturing(True)
        self.setText("請按下按鍵…")
        self.setFocus()

    def focusOutEvent(self, event) -> None:
        if self._capturing:
            self.set_key(self._key)
        super().focusOutEvent(event)

    def keyPressEvent(self, event) -> None:
        if not self._capturing:
            super().keyPressEvent(event)
            return

        key = event.key()
        if key == Qt.Key.Key_Escape:
            self.set_key(self._key)
            return
        if key in _MODIFIER_KEYS:
            # 等待使用者按下修飾鍵後的主鍵
            event.accept()
            return

        base_key = _SPECIAL_KEY_MAP.get(key, "")
        if not base_key:
            if Qt.Key.Key_A <= key <= Qt.Key.Key_Z:
                base_key = chr(key).lower()
            elif Qt.Key.Key_0 <= key <= Qt.Key.Key_9:
                base_key = chr(key)
            else:
                text = event.text()
                if text and len(text) == 1 and text.isprintable() and not text.isspace():
                    base_key = text.lower()

        if not base_key:
            self.set_key(self._key)
            return

        parts: list[str] = []
        if self._allow_modifiers:
            mods = event.modifiers()
            if mods & Qt.KeyboardModifier.ControlModifier:
                parts.append("ctrl")
            if mods & Qt.KeyboardModifier.AltModifier:
                parts.append("alt")
            if mods & Qt.KeyboardModifier.ShiftModifier:
                parts.append("shift")
        parts.append(base_key)

        self.set_key("+".join(parts))


class StatusDot(QWidget):
    """LED 風格狀態燈：運行（青綠）/ 暫停（琥珀）/ 警告（珊瑚紅）。"""

    _RUN = "run"
    _PAUSE = "pause"
    _WARN = "warn"

    def __init__(self, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self._state = self._RUN
        self.setFixedSize(12, 12)
        self.setToolTip("運行中")
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)

    def set_running(self, tooltip: str = "運行中") -> None:
        self._state = self._RUN
        self.setToolTip(tooltip)
        self.update()

    def set_paused(self, tooltip: str = "已暫停") -> None:
        self._state = self._PAUSE
        self.setToolTip(tooltip)
        self.update()

    def set_warning(self, tooltip: str = "偵測異常") -> None:
        self._state = self._WARN
        self.setToolTip(tooltip)
        self.update()

    def paintEvent(self, _event) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)

        cx = self.width() / 2.0
        cy = self.height() / 2.0
        core_r = 4.0

        if self._state == self._RUN:
            glow = QColor(30, 142, 62, 55)
            core_top = QColor(74, 214, 114)
            core_bot = QColor(30, 142, 62)
            ring = QColor(30, 142, 62, 110)
        elif self._state == self._WARN:
            glow = QColor(217, 48, 37, 55)
            core_top = QColor(246, 114, 106)
            core_bot = QColor(217, 48, 37)
            ring = QColor(217, 48, 37, 110)
        else:
            glow = QColor(242, 153, 0, 55)
            core_top = QColor(255, 198, 92)
            core_bot = QColor(232, 134, 0)
            ring = QColor(232, 134, 0, 110)

        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(glow)
        painter.drawEllipse(QPointF(cx, cy), core_r + 3.5, core_r + 3.5)

        grad = QLinearGradient(cx, cy - core_r, cx, cy + core_r)
        grad.setColorAt(0, core_top)
        grad.setColorAt(1, core_bot)
        painter.setBrush(grad)
        painter.drawEllipse(QPointF(cx, cy), core_r, core_r)

        painter.setBrush(Qt.BrushStyle.NoBrush)
        painter.setPen(QPen(ring, 1.2))
        painter.drawEllipse(QPointF(cx, cy), core_r - 0.3, core_r - 0.3)

        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(QColor(255, 255, 255, 140))
        painter.drawEllipse(QPointF(cx - 1.2, cy - 1.5), 1.6, 1.6)


class GeminiCheckBox(QCheckBox):
    """自繪 Gemini 藍白圓角核取方塊（具反鋸齒白色勾勾）。"""

    def __init__(self, text: str = "", parent: QWidget | None = None) -> None:
        super().__init__(text, parent)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setMinimumHeight(24)

    def paintEvent(self, _event) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)

        box_size = 18.0
        y = (self.height() - box_size) / 2.0
        box = QRectF(1.0, y, box_size, box_size)

        if self.isChecked():
            grad = QLinearGradient(box.left(), box.top(), box.right(), box.bottom())
            grad.setColorAt(0.0, QColor(26, 115, 232))
            grad.setColorAt(1.0, QColor(66, 133, 244))
            painter.setPen(Qt.PenStyle.NoPen)
            painter.setBrush(grad)
            painter.drawRoundedRect(box, 5.5, 5.5)

            check_pen = QPen(QColor(255, 255, 255), 2.1, Qt.PenStyle.SolidLine)
            check_pen.setCapStyle(Qt.PenCapStyle.RoundCap)
            check_pen.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
            painter.setPen(check_pen)
            path = QPainterPath()
            path.moveTo(box.left() + 4.5, box.top() + 9.5)
            path.lineTo(box.left() + 7.8, box.top() + 12.8)
            path.lineTo(box.left() + 13.8, box.top() + 5.8)
            painter.drawPath(path)
        else:
            painter.setPen(QPen(QColor(175, 200, 244), 1.5))
            painter.setBrush(QColor(255, 255, 255))
            painter.drawRoundedRect(box, 5.5, 5.5)

        text_rect = QRectF(box_size + 10.0, 0.0, self.width() - box_size - 10.0, self.height())
        painter.setPen(QPen(QColor(26, 35, 58)))
        painter.drawText(
            text_rect,
            Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignLeft,
            self.text(),
        )


def _paint_spin_chevrons(widget: QWidget) -> None:
    """在 SpinBox 右側繪製俐落反鋸齒上下箭頭。"""
    painter = QPainter(widget)
    painter.setRenderHint(QPainter.RenderHint.Antialiasing)
    pen = QPen(QColor(91, 107, 136), 1.6, Qt.PenStyle.SolidLine)
    pen.setCapStyle(Qt.PenCapStyle.RoundCap)
    pen.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
    painter.setPen(pen)

    cx = widget.width() - 13.0
    mid = widget.height() / 2.0

    up = QPainterPath()
    up.moveTo(cx - 3.5, mid - 3.0)
    up.lineTo(cx, mid - 6.5)
    up.lineTo(cx + 3.5, mid - 3.0)
    painter.drawPath(up)

    down = QPainterPath()
    down.moveTo(cx - 3.5, mid + 3.0)
    down.lineTo(cx, mid + 6.5)
    down.lineTo(cx + 3.5, mid + 3.0)
    painter.drawPath(down)


class GeminiSpinBox(QSpinBox):
    def paintEvent(self, event) -> None:
        super().paintEvent(event)
        _paint_spin_chevrons(self)


class GeminiDoubleSpinBox(QDoubleSpinBox):
    def paintEvent(self, event) -> None:
        super().paintEvent(event)
        _paint_spin_chevrons(self)


def ui_font(size: int = 10, bold: bool = False) -> QFont:
    f = QFont("Microsoft JhengHei", size)
    if bold:
        f.setWeight(QFont.Weight.Bold)
    return f
