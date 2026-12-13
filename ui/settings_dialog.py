"""設定對話框 — Gemini 藍白極簡風格（僅回傳實際編輯欄位，避免覆蓋校正座標與即時開關）。"""

from __future__ import annotations

from typing import Any, Callable, Literal

from PyQt6.QtCore import QEvent, QPoint, Qt
from PyQt6.QtGui import QColor, QLinearGradient, QPainter, QPen
from PyQt6.QtWidgets import (
    QDialog,
    QVBoxLayout,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QSlider,
    QFormLayout,
    QWidget,
    QScrollArea,
    QFrame,
    QAbstractButton,
    QAbstractSpinBox,
    QScrollBar,
)

from ui.styles import (
    GEMINI_BLUE,
    OVERLAY_SHADOW_COLOR,
    SETTINGS_BORDER_INNER,
    SETTINGS_BORDER_OUTER,
    SETTINGS_GRADIENT_BOTTOM,
    SETTINGS_GRADIENT_MID,
    SETTINGS_GRADIENT_TOP,
    SETTINGS_HIGHLIGHT_TOP,
    SETTINGS_PANEL_RADIUS,
    glass_dialog_stylesheet,
    glass_dialog_panel_stylesheet,
    SETTINGS_HEADER_BTN,
)
from ui.widgets import (
    GeminiCheckBox,
    GeminiDoubleSpinBox,
    GeminiSpinBox,
    KeyCaptureButton,
    ui_font,
)

_HEADER_BTN_SIZE = 32


class SettingsPanel(QFrame):
    """自繪 Gemini 純白霧藍面板（實色底，避免穿透遊戲畫面）。"""

    def __init__(self, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self.setAutoFillBackground(False)

    def paintEvent(self, event) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = self.rect().adjusted(1, 1, -1, -1)
        radius = SETTINGS_PANEL_RADIUS

        grad = QLinearGradient(0, r.top(), 0, r.bottom())
        grad.setColorAt(0.0, QColor(*SETTINGS_GRADIENT_TOP))
        grad.setColorAt(0.45, QColor(*SETTINGS_GRADIENT_MID))
        grad.setColorAt(1.0, QColor(*SETTINGS_GRADIENT_BOTTOM))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(grad)
        painter.drawRoundedRect(r, radius, radius)

        highlight = QLinearGradient(0, r.top(), r.right(), r.top() + 72)
        highlight.setColorAt(0.0, QColor(66, 133, 244, 20))
        highlight.setColorAt(0.45, QColor(*SETTINGS_HIGHLIGHT_TOP))
        highlight.setColorAt(1.0, QColor(255, 255, 255, 0))
        painter.setBrush(highlight)
        painter.drawRoundedRect(r, radius, radius)

        painter.setPen(QPen(QColor(*SETTINGS_BORDER_OUTER), 1.2))
        painter.setBrush(Qt.BrushStyle.NoBrush)
        painter.drawRoundedRect(r, radius, radius)

        painter.setPen(QPen(QColor(*SETTINGS_BORDER_INNER), 1.0))
        inner = r.adjusted(2, 2, -2, -2)
        painter.drawRoundedRect(inner, radius - 2, radius - 2)

        super().paintEvent(event)


class SettingsDialog(QDialog):
    def __init__(
        self,
        config: dict[str, Any],
        on_save: Callable[[dict[str, Any]], None],
        on_calibrate_life: Callable[[], None],
        on_calibrate_mana: Callable[[], None],
        parent: QWidget | None = None,
    ) -> None:
        super().__init__(parent)
        self._on_save = on_save
        self._on_calibrate_life = on_calibrate_life
        self._on_calibrate_mana = on_calibrate_mana
        self._drag_pos: QPoint | None = None

        self.setWindowTitle("POE2 自動補瓶 — 設定")
        self.setMinimumSize(464, 580)
        self.resize(488, 650)
        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Dialog,
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setStyleSheet(glass_dialog_stylesheet())
        self.setFont(ui_font(10))

        outer = QVBoxLayout(self)
        outer.setContentsMargins(12, 12, 12, 12)

        self._panel = SettingsPanel()
        self._panel.setObjectName("glassDialogPanel")
        self._panel.setStyleSheet(glass_dialog_panel_stylesheet())
        outer.addWidget(self._panel)

        root = QVBoxLayout(self._panel)
        root.setContentsMargins(20, 18, 20, 16)
        root.setSpacing(12)

        header = QHBoxLayout()
        header.setSpacing(8)
        sparkle = QLabel("✦")
        sparkle.setFont(ui_font(17, bold=True))
        sparkle.setStyleSheet(f"color: {GEMINI_BLUE};")

        title_col = QVBoxLayout()
        title_col.setSpacing(0)
        title = QLabel("偏好設定")
        title.setObjectName("dialogTitle")
        title.setFont(ui_font(15, bold=True))
        subtitle = QLabel("POE2 Auto Flask")
        subtitle.setObjectName("dialogSubtitle")
        title_col.addWidget(title)
        title_col.addWidget(subtitle)

        close_btn = QPushButton("✕")
        close_btn.setObjectName("headerCloseBtn")
        close_btn.setFixedSize(_HEADER_BTN_SIZE, _HEADER_BTN_SIZE)
        close_btn.setStyleSheet(SETTINGS_HEADER_BTN)
        close_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        close_btn.setToolTip("關閉")
        close_btn.clicked.connect(self.reject)

        header.addWidget(sparkle, alignment=Qt.AlignmentFlag.AlignVCenter)
        header.addLayout(title_col)
        header.addStretch()
        header.addWidget(close_btn, alignment=Qt.AlignmentFlag.AlignVCenter)
        root.addLayout(header)

        header_divider = QFrame()
        header_divider.setObjectName("settingsHeaderDivider")
        header_divider.setFrameShape(QFrame.Shape.HLine)
        root.addWidget(header_divider)

        scroll = QScrollArea()
        scroll.setObjectName("settingsScroll")
        scroll.setWidgetResizable(True)
        scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        scroll.setFrameShape(QFrame.Shape.NoFrame)
        content = QWidget()
        content.setObjectName("settingsScrollContent")
        layout = QVBoxLayout(content)
        layout.setSpacing(12)
        layout.setContentsMargins(2, 4, 6, 4)

        # --- 區塊 1：藥水觸發設定 ---
        potion_section = self._settings_section()
        potion_layout = QVBoxLayout(potion_section)
        potion_layout.setContentsMargins(16, 14, 16, 16)
        potion_layout.setSpacing(12)
        potion_layout.addWidget(self._section_title("✦ 藥水觸發設定"))

        keys_form = QFormLayout()
        keys_form.setSpacing(10)
        self.heal_key_btn = KeyCaptureButton(allow_modifiers=False)
        self.heal_key_btn.set_key(str(config.get("heal_key", "1")))
        self.mana_key_btn = KeyCaptureButton(allow_modifiers=False)
        self.mana_key_btn.set_key(str(config.get("mana_key", "2")))
        keys_form.addRow(self._form_label("補血按鍵"), self.heal_key_btn)
        keys_form.addRow(self._form_label("補魔按鍵"), self.mana_key_btn)
        potion_layout.addLayout(keys_form)

        self.heal_slider, self.heal_label = self._make_slider(
            int(config.get("heal_threshold", 45)), "補血門檻", "life"
        )
        self.mana_slider, self.mana_label = self._make_slider(
            int(config.get("mana_threshold", 45)), "補魔門檻", "mana"
        )
        potion_layout.addWidget(self.heal_label)
        potion_layout.addWidget(self.heal_slider)
        potion_layout.addWidget(self.mana_label)
        potion_layout.addWidget(self.mana_slider)

        misc_form = QFormLayout()
        misc_form.setSpacing(10)
        fallback_cd = float(config.get("potion_cooldown", 1.0))

        self.heal_cooldown_spin = GeminiDoubleSpinBox()
        self.heal_cooldown_spin.setRange(0.25, 5.0)
        self.heal_cooldown_spin.setSingleStep(0.05)
        self.heal_cooldown_spin.setDecimals(2)
        self.heal_cooldown_spin.setSuffix(" s")
        self.heal_cooldown_spin.setValue(
            float(config.get("heal_cooldown", fallback_cd))
        )
        misc_form.addRow(self._form_label("補血冷卻"), self.heal_cooldown_spin)

        self.mana_cooldown_spin = GeminiDoubleSpinBox()
        self.mana_cooldown_spin.setRange(0.25, 5.0)
        self.mana_cooldown_spin.setSingleStep(0.05)
        self.mana_cooldown_spin.setDecimals(2)
        self.mana_cooldown_spin.setSuffix(" s")
        self.mana_cooldown_spin.setValue(
            float(config.get("mana_cooldown", fallback_cd))
        )
        misc_form.addRow(self._form_label("補魔冷卻"), self.mana_cooldown_spin)

        self.poll_spin = GeminiSpinBox()
        self.poll_spin.setRange(30, 500)
        self.poll_spin.setSuffix(" ms")
        self.poll_spin.setValue(int(config.get("poll_interval_ms", 80)))
        misc_form.addRow(self._form_label("輪詢間隔"), self.poll_spin)

        self.avg_spin = GeminiSpinBox()
        self.avg_spin.setRange(1, 15)
        self.avg_spin.setValue(int(config.get("moving_average_window", 5)))
        misc_form.addRow(self._form_label("移動平均"), self.avg_spin)
        potion_layout.addLayout(misc_form)

        self.focus_check = GeminiCheckBox("僅在 POE2 視窗前景時觸發（防止 Alt+Tab 誤按）")
        self.focus_check.setChecked(bool(config.get("require_game_focus", True)))
        potion_layout.addWidget(self.focus_check)
        layout.addWidget(potion_section)

        # --- 區塊 2：全域熱鍵 ---
        hotkey_section = self._settings_section()
        hotkey_box = QVBoxLayout(hotkey_section)
        hotkey_box.setContentsMargins(16, 14, 16, 16)
        hotkey_box.setSpacing(10)
        hotkey_box.addWidget(self._section_title("✦ 全域熱鍵（支援組合鍵）"))

        hotkey_form = QFormLayout()
        hotkey_form.setSpacing(10)
        self.hotkey_heal_btn = KeyCaptureButton(allow_modifiers=True)
        self.hotkey_heal_btn.set_key(str(config.get("hotkey_heal_toggle", "f6")))
        self.hotkey_mana_btn = KeyCaptureButton(allow_modifiers=True)
        self.hotkey_mana_btn.set_key(str(config.get("hotkey_mana_toggle", "f7")))
        self.hotkey_master_btn = KeyCaptureButton(allow_modifiers=True)
        self.hotkey_master_btn.set_key(str(config.get("hotkey_master_toggle", "f8")))
        hotkey_form.addRow(self._form_label("補血開關"), self.hotkey_heal_btn)
        hotkey_form.addRow(self._form_label("補魔開關"), self.hotkey_mana_btn)
        hotkey_form.addRow(self._form_label("全域暫停"), self.hotkey_master_btn)
        hotkey_box.addLayout(hotkey_form)
        layout.addWidget(hotkey_section)

        # --- 區塊 3：球體校正 ---
        cal_section = self._settings_section()
        cal_form = QVBoxLayout(cal_section)
        cal_form.setContentsMargins(16, 14, 16, 16)
        cal_form.setSpacing(12)
        cal_form.addWidget(self._section_title("✦ 球體偵測校正"))

        self.radius_spin = GeminiDoubleSpinBox()
        self.radius_spin.setRange(5.0, 12.0)
        self.radius_spin.setSingleStep(0.5)
        self.radius_spin.setSuffix(" %")
        self.radius_spin.setValue(float(config.get("orb_radius_percent", 7.5)))
        radius_row = QHBoxLayout()
        radius_row.addWidget(self._form_label("球體半徑 %"))
        radius_row.addWidget(self.radius_spin)
        cal_form.addLayout(radius_row)

        cal_layout = QHBoxLayout()
        cal_layout.setSpacing(10)
        btn_life = QPushButton("◎  校正生命球")
        btn_life.setObjectName("calLifeBtn")
        btn_life.setCursor(Qt.CursorShape.PointingHandCursor)
        btn_mana = QPushButton("◎  校正魔力球")
        btn_mana.setObjectName("calManaBtn")
        btn_mana.setCursor(Qt.CursorShape.PointingHandCursor)
        btn_life.clicked.connect(self._calibrate_life)
        btn_mana.clicked.connect(self._calibrate_mana)
        cal_layout.addWidget(btn_life)
        cal_layout.addWidget(btn_mana)
        cal_form.addLayout(cal_layout)
        layout.addWidget(cal_section)

        layout.addStretch()
        scroll.setWidget(content)
        root.addWidget(scroll, stretch=1)

        btn_row = QHBoxLayout()
        btn_row.setContentsMargins(0, 4, 0, 0)
        btn_row.setSpacing(10)
        save_btn = QPushButton("儲存設定")
        save_btn.setObjectName("primaryBtn")
        save_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        cancel_btn = QPushButton("取消")
        cancel_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        save_btn.clicked.connect(self._save)
        cancel_btn.clicked.connect(self.reject)
        btn_row.addStretch()
        btn_row.addWidget(cancel_btn)
        btn_row.addWidget(save_btn)
        root.addLayout(btn_row)

        self._attach_drag_handlers(self._panel)

    def set_radius_percent(self, value: float) -> None:
        self.radius_spin.setValue(float(value))

    def collect_updates(self) -> dict[str, Any]:
        """僅回傳此對話框可編輯的欄位，絕不覆蓋校正座標、參考色或即時開關。"""
        heal_cd = self.heal_cooldown_spin.value()
        mana_cd = self.mana_cooldown_spin.value()
        return {
            "heal_key": self.heal_key_btn.key() or "1",
            "mana_key": self.mana_key_btn.key() or "2",
            "heal_threshold": self.heal_slider.value(),
            "mana_threshold": self.mana_slider.value(),
            "potion_cooldown": heal_cd,
            "heal_cooldown": heal_cd,
            "mana_cooldown": mana_cd,
            "poll_interval_ms": self.poll_spin.value(),
            "moving_average_window": self.avg_spin.value(),
            "require_game_focus": self.focus_check.isChecked(),
            "orb_radius_percent": self.radius_spin.value(),
            "hotkey_heal_toggle": self.hotkey_heal_btn.key() or "f6",
            "hotkey_mana_toggle": self.hotkey_mana_btn.key() or "f7",
            "hotkey_master_toggle": self.hotkey_master_btn.key() or "f8",
        }

    def paintEvent(self, event) -> None:
        """外緣柔和 Gemini 藍陰影（僅邊距區，不影響面板內可讀性）。"""
        if hasattr(self, "_panel"):
            painter = QPainter(self)
            painter.setRenderHint(QPainter.RenderHint.Antialiasing)
            base = self._panel.geometry()
            r, g, b = OVERLAY_SHADOW_COLOR
            for spread, alpha in ((11, 18), (6, 26), (3, 36)):
                shadow = base.adjusted(-spread, -spread + 2, spread, spread + 4)
                painter.setPen(Qt.PenStyle.NoPen)
                painter.setBrush(QColor(r, g, b, alpha))
                painter.drawRoundedRect(
                    shadow,
                    SETTINGS_PANEL_RADIUS + spread // 2,
                    SETTINGS_PANEL_RADIUS + spread // 2,
                )
        super().paintEvent(event)

    def _attach_drag_handlers(self, root: QWidget) -> None:
        root.installEventFilter(self)
        for child in root.findChildren(QWidget):
            child.installEventFilter(self)

    @staticmethod
    def _is_interactive(widget: QWidget) -> bool:
        return isinstance(
            widget,
            (QAbstractButton, QSlider, QAbstractSpinBox, QScrollBar, KeyCaptureButton),
        )

    def eventFilter(self, obj: QWidget, event: QEvent) -> bool:
        if event.type() == QEvent.Type.MouseButtonPress:
            if (
                event.button() == Qt.MouseButton.LeftButton
                and not self._is_interactive(obj)
            ):
                self._drag_pos = (
                    event.globalPosition().toPoint() - self.frameGeometry().topLeft()
                )
        elif event.type() == QEvent.Type.MouseMove:
            if self._drag_pos is not None and event.buttons() & Qt.MouseButton.LeftButton:
                self.move(event.globalPosition().toPoint() - self._drag_pos)
                return True
        elif event.type() == QEvent.Type.MouseButtonRelease:
            self._drag_pos = None
        return super().eventFilter(obj, event)

    def mousePressEvent(self, event) -> None:
        if event.button() == Qt.MouseButton.LeftButton:
            self._drag_pos = (
                event.globalPosition().toPoint() - self.frameGeometry().topLeft()
            )
            event.accept()

    def mouseMoveEvent(self, event) -> None:
        if self._drag_pos is not None and event.buttons() & Qt.MouseButton.LeftButton:
            self.move(event.globalPosition().toPoint() - self._drag_pos)
            event.accept()

    def mouseReleaseEvent(self, event) -> None:
        self._drag_pos = None

    @staticmethod
    def _settings_section() -> QFrame:
        section = QFrame()
        section.setObjectName("settingsSection")
        return section

    def _section_title(self, text: str) -> QLabel:
        lbl = QLabel(text)
        lbl.setObjectName("sectionTitle")
        return lbl

    def _form_label(self, text: str) -> QLabel:
        lbl = QLabel(text)
        lbl.setObjectName("formLabel")
        return lbl

    def _make_slider(
        self, value: int, prefix: str, orb: Literal["life", "mana"]
    ) -> tuple[QSlider, QLabel]:
        slider = QSlider(Qt.Orientation.Horizontal)
        slider.setObjectName("lifeSlider" if orb == "life" else "manaSlider")
        slider.setRange(10, 90)
        slider.setValue(value)
        label = QLabel(f"{prefix}  {value}%")
        label.setObjectName("thresholdLife" if orb == "life" else "thresholdMana")
        slider.valueChanged.connect(
            lambda v, p=prefix, lb=label: lb.setText(f"{p}  {v}%")
        )
        return slider, label

    def _calibrate_life(self) -> None:
        self._on_calibrate_life()

    def _calibrate_mana(self) -> None:
        self._on_calibrate_mana()

    def _save(self) -> None:
        self._on_save(self.collect_updates())
        self.accept()
