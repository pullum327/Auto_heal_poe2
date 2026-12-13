"""主浮層 UI — Gemini 藍白極簡風格（自繪冰白漸層面板、狀態提示條、動態熱鍵提示）。"""

from __future__ import annotations

from typing import Any

from PyQt6.QtCore import Qt, QPoint, QRect, pyqtSignal
from PyQt6.QtGui import QColor, QGuiApplication, QLinearGradient, QPainter, QPen
from PyQt6.QtWidgets import (
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QProgressBar,
    QMenu,
    QFrame,
    QSizePolicy,
)

from ui.styles import (
    GEMINI_BLUE,
    GEMINI_INK,
    GEMINI_MUTED,
    GLASS_MENU,
    GLASS_PANEL,
    GLASS_CARD,
    GLASS_DIVIDER,
    HP_BAR,
    MP_BAR,
    HEADER_ICON_BTN,
    OVERLAY_BORDER_INNER,
    OVERLAY_BORDER_OUTER,
    OVERLAY_GRADIENT_BOTTOM,
    OVERLAY_GRADIENT_MID,
    OVERLAY_GRADIENT_TOP,
    OVERLAY_PANEL_RADIUS,
    OVERLAY_SHADOW_COLOR,
    STATUS_BANNER_INFO,
    STATUS_BANNER_PAUSED,
    STATUS_BANNER_WARN,
)
from ui.widgets import PillToggle, StatusDot, ui_font

_HEADER_BTN_SIZE = 32
_OVERLAY_W = 336
_OVERLAY_H_COMPACT = 290
_OVERLAY_H_EXPANDED = 330


def clamp_overlay_position(x: int, y: int, width: int, height: int) -> tuple[int, int]:
    """確保浮層至少有部分落在可用螢幕範圍內（拔除外接螢幕時不會消失）。"""
    screens = QGuiApplication.screens()
    if not screens:
        return x, y
    target = QRect(x, y, width, height)
    for scr in screens:
        avail = scr.availableGeometry()
        if avail.intersects(target):
            return x, y
    primary = QGuiApplication.primaryScreen()
    avail = primary.availableGeometry() if primary else screens[0].availableGeometry()
    clamped_x = max(avail.left(), min(x, avail.right() - width))
    clamped_y = max(avail.top(), min(y, avail.bottom() - height))
    return clamped_x, clamped_y


def _make_header_icon_button(
    text: str,
    tooltip: str,
    *,
    is_close: bool = False,
) -> QPushButton:
    btn = QPushButton(text)
    btn.setObjectName("headerCloseBtn" if is_close else "headerIconBtn")
    btn.setFixedSize(_HEADER_BTN_SIZE, _HEADER_BTN_SIZE)
    btn.setStyleSheet(HEADER_ICON_BTN)
    btn.setToolTip(tooltip)
    btn.setCursor(Qt.CursorShape.PointingHandCursor)
    return btn


class OverlayPanel(QFrame):
    """自繪 Gemini 冰白霧藍面板，於深色遊戲背景上保有極高可讀性。"""

    def __init__(self, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self.setAutoFillBackground(False)

    def paintEvent(self, event) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = self.rect().adjusted(1, 1, -1, -1)
        radius = OVERLAY_PANEL_RADIUS

        grad = QLinearGradient(0, r.top(), 0, r.bottom())
        grad.setColorAt(0.0, QColor(*OVERLAY_GRADIENT_TOP))
        grad.setColorAt(0.5, QColor(*OVERLAY_GRADIENT_MID))
        grad.setColorAt(1.0, QColor(*OVERLAY_GRADIENT_BOTTOM))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(grad)
        painter.drawRoundedRect(r, radius, radius)

        # 頂部柔和 Gemini 藍光暈帶
        top_glow = QLinearGradient(r.left(), r.top(), r.right(), r.top() + 48)
        top_glow.setColorAt(0.0, QColor(66, 133, 244, 24))
        top_glow.setColorAt(0.5, QColor(120, 174, 255, 14))
        top_glow.setColorAt(1.0, QColor(255, 255, 255, 0))
        painter.setBrush(top_glow)
        painter.drawRoundedRect(r, radius, radius)

        painter.setPen(QPen(QColor(*OVERLAY_BORDER_OUTER), 1.2))
        painter.setBrush(Qt.BrushStyle.NoBrush)
        painter.drawRoundedRect(r, radius, radius)

        painter.setPen(QPen(QColor(*OVERLAY_BORDER_INNER), 1.0))
        inner = r.adjusted(2, 2, -2, -2)
        painter.drawRoundedRect(inner, radius - 2, radius - 2)

        super().paintEvent(event)


class OverlayWindow(QWidget):
    request_settings = pyqtSignal()
    request_calibrate_life = pyqtSignal()
    request_calibrate_mana = pyqtSignal()
    request_quit = pyqtSignal()
    config_changed = pyqtSignal(dict)

    def __init__(self, config: dict[str, Any]) -> None:
        super().__init__()
        self._config = dict(config)
        self._drag_pos: QPoint | None = None
        self._pause_message = ""
        self._worker_anomaly = False
        self._worker_message = ""
        self._heal_threshold = float(config.get("heal_threshold", 45))
        self._mana_threshold = float(config.get("mana_threshold", 45))

        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool,
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setFont(ui_font(9))

        ox, oy = clamp_overlay_position(
            int(config.get("overlay_x", 100)),
            int(config.get("overlay_y", 100)),
            _OVERLAY_W,
            _OVERLAY_H_COMPACT,
        )
        self.setGeometry(ox, oy, _OVERLAY_W, _OVERLAY_H_COMPACT)
        self.setMinimumWidth(_OVERLAY_W)

        outer = QVBoxLayout(self)
        outer.setContentsMargins(10, 10, 10, 10)

        self._panel = OverlayPanel()
        self._panel.setObjectName("glassPanel")
        self._panel.setStyleSheet(GLASS_PANEL)
        outer.addWidget(self._panel)

        layout = QVBoxLayout(self._panel)
        layout.setContentsMargins(16, 14, 16, 14)
        layout.setSpacing(10)

        header = QHBoxLayout()
        header.setSpacing(8)

        sparkle = QLabel("✦")
        sparkle.setFont(ui_font(15, bold=True))
        sparkle.setStyleSheet(f"color: {GEMINI_BLUE};")

        title = QLabel("POE2")
        title.setFont(ui_font(13, bold=True))
        title.setStyleSheet(f"color: {GEMINI_INK}; letter-spacing: 1.5px;")

        badge = QLabel("Auto Flask")
        badge.setStyleSheet(
            f"background: #E8F0FE; color: {GEMINI_BLUE}; "
            "border-radius: 7px; padding: 2px 7px; font-size: 7.5pt; font-weight: 700;"
        )

        title_row = QHBoxLayout()
        title_row.setSpacing(6)
        title_row.addWidget(sparkle, alignment=Qt.AlignmentFlag.AlignVCenter)
        title_row.addWidget(title, alignment=Qt.AlignmentFlag.AlignVCenter)
        title_row.addWidget(badge, alignment=Qt.AlignmentFlag.AlignVCenter)

        self._status_dot = StatusDot()

        settings_btn = _make_header_icon_button("⚙", "設定")
        settings_btn.clicked.connect(self.request_settings.emit)
        close_btn = _make_header_icon_button("✕", "關閉程式", is_close=True)
        close_btn.clicked.connect(self.request_quit.emit)

        header.addLayout(title_row)
        header.addStretch()
        header.addWidget(self._status_dot, alignment=Qt.AlignmentFlag.AlignVCenter)
        header.addWidget(settings_btn, alignment=Qt.AlignmentFlag.AlignVCenter)
        header.addWidget(close_btn, alignment=Qt.AlignmentFlag.AlignVCenter)
        layout.addLayout(header)

        divider = QFrame()
        divider.setObjectName("divider")
        divider.setStyleSheet(GLASS_DIVIDER)
        divider.setFrameShape(QFrame.Shape.HLine)
        layout.addWidget(divider)

        layout.addWidget(self._build_stat_card("life", "生命", HP_BAR))
        layout.addWidget(self._build_stat_card("mana", "魔力", MP_BAR))

        toggle_row = QHBoxLayout()
        toggle_row.setSpacing(10)
        self.heal_btn = PillToggle("補血", "heal", bool(config.get("heal_enabled", True)))
        self.mana_btn = PillToggle("補魔", "mana", bool(config.get("mana_enabled", True)))
        toggle_row.addWidget(self.heal_btn, stretch=1)
        toggle_row.addWidget(self.mana_btn, stretch=1)
        layout.addLayout(toggle_row)

        self.heal_btn.toggled_state.connect(self._on_heal_toggle)
        self.mana_btn.toggled_state.connect(self._on_mana_toggle)

        self._status_label = QLabel("")
        self._status_label.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self._status_label.setStyleSheet(STATUS_BANNER_INFO)
        self._status_label.setVisible(False)
        layout.addWidget(self._status_label)

        self._hint_label = QLabel("")
        self._hint_label.setStyleSheet(f"color: {GEMINI_MUTED}; font-size: 7.5pt;")
        self._hint_label.setAlignment(Qt.AlignmentFlag.AlignCenter)
        layout.addWidget(self._hint_label)

        self.setContextMenuPolicy(Qt.ContextMenuPolicy.CustomContextMenu)
        self.customContextMenuRequested.connect(self._show_menu)
        self._sync_hotkey_labels()
        self._sync_master_state()
        self._refresh_status_indicators()

    def paintEvent(self, event) -> None:
        """柔和藍色外陰影，讓白底浮層在深色遊戲畫面上更具立體層次。"""
        if hasattr(self, "_panel"):
            painter = QPainter(self)
            painter.setRenderHint(QPainter.RenderHint.Antialiasing)
            base = self._panel.geometry()
            r, g, b = OVERLAY_SHADOW_COLOR
            for spread, alpha in ((9, 18), (5, 26), (2, 34)):
                shadow = base.adjusted(-spread, -spread + 2, spread, spread + 3)
                painter.setPen(Qt.PenStyle.NoPen)
                painter.setBrush(QColor(r, g, b, alpha))
                painter.drawRoundedRect(
                    shadow,
                    OVERLAY_PANEL_RADIUS + spread // 2,
                    OVERLAY_PANEL_RADIUS + spread // 2,
                )
        super().paintEvent(event)

    def _build_stat_card(self, kind: str, name: str, bar_style: str) -> QFrame:
        card = QFrame()
        card.setObjectName("statCard")
        card.setStyleSheet(GLASS_CARD)
        card.setMinimumHeight(58)

        row = QHBoxLayout(card)
        row.setContentsMargins(13, 10, 13, 10)
        row.setSpacing(10)

        accent = "#D93025" if kind == "life" else GEMINI_BLUE
        dot = QLabel("●")
        dot.setStyleSheet(f"color: {accent}; font-size: 10pt;")
        dot.setFixedWidth(16)

        col = QVBoxLayout()
        col.setSpacing(5)

        header = QHBoxLayout()
        label = QLabel(name)
        label.setStyleSheet(
            f"color: {GEMINI_MUTED}; font-size: 9pt; font-weight: 600;"
        )
        pct = QLabel("—")
        pct.setStyleSheet("color: #94A3B8; font-weight: 700; font-size: 12.5pt;")
        pct.setAlignment(Qt.AlignmentFlag.AlignRight)
        header.addWidget(label)
        header.addStretch()
        header.addWidget(pct)

        bar = QProgressBar()
        bar.setRange(0, 100)
        bar.setTextVisible(False)
        bar.setStyleSheet(bar_style)
        bar.setSizePolicy(QSizePolicy.Policy.Expanding, QSizePolicy.Policy.Fixed)

        col.addLayout(header)
        col.addWidget(bar)
        row.addWidget(dot)
        row.addLayout(col, stretch=1)

        if kind == "life":
            self.hp_label = pct
            self.hp_bar = bar
        else:
            self.mp_label = pct
            self.mp_bar = bar

        return card

    def get_config(self) -> dict[str, Any]:
        return self._config

    def apply_config(self, config: dict[str, Any]) -> None:
        self._config = dict(config)
        self._heal_threshold = float(config.get("heal_threshold", 45))
        self._mana_threshold = float(config.get("mana_threshold", 45))
        self.heal_btn.set_active(bool(config.get("heal_enabled", True)))
        self.mana_btn.set_active(bool(config.get("mana_enabled", True)))
        self._sync_hotkey_labels()
        self._sync_master_state()
        self._refresh_status_indicators()

    def _sync_hotkey_labels(self) -> None:
        hk_heal = str(self._config.get("hotkey_heal_toggle", "f6")).upper()
        hk_mana = str(self._config.get("hotkey_mana_toggle", "f7")).upper()
        hk_master = str(self._config.get("hotkey_master_toggle", "f8")).upper()
        self._hint_label.setText(
            f"拖曳 · 右鍵選單 · {hk_heal}/{hk_mana} 開關 · {hk_master} 暫停"
        )

    def _pct_style(self, value: float, threshold: float, accent: str) -> str:
        if value < 0:
            return "color: #94A3B8; font-weight: 700; font-size: 12.5pt;"
        if value < threshold:
            return "color: #D9480F; font-weight: 700; font-size: 12.5pt;"
        return f"color: {accent}; font-weight: 700; font-size: 12.5pt;"

    def update_status(
        self,
        hp: float,
        mp: float,
        anomaly: bool,
        message: str,
    ) -> None:
        self._worker_anomaly = anomaly
        self._worker_message = message

        if hp < 0:
            self.hp_label.setText("—")
            self.hp_bar.setValue(0)
            self.hp_label.setStyleSheet(self._pct_style(-1, 0, "#D93025"))
        else:
            self.hp_label.setText(f"{hp:.0f}%")
            self.hp_bar.setValue(int(max(0, min(100, hp))))
            self.hp_label.setStyleSheet(
                self._pct_style(hp, self._heal_threshold, "#D93025")
            )

        if mp < 0:
            self.mp_label.setText("—")
            self.mp_bar.setValue(0)
            self.mp_label.setStyleSheet(self._pct_style(-1, 0, GEMINI_BLUE))
        else:
            self.mp_label.setText(f"{mp:.0f}%")
            self.mp_bar.setValue(int(max(0, min(100, mp))))
            self.mp_label.setStyleSheet(
                self._pct_style(mp, self._mana_threshold, GEMINI_BLUE)
            )

        self._refresh_status_indicators()

    def _refresh_status_indicators(self) -> None:
        master_on = bool(self._config.get("master_enabled", True))
        hk_master = str(self._config.get("hotkey_master_toggle", "f8")).upper()

        if not master_on:
            self._status_dot.set_paused(f"已暫停（{hk_master} 恢復）")
            self._status_label.setStyleSheet(STATUS_BANNER_PAUSED)
            self._status_label.setText(self._pause_message)
            show_banner = True
        elif self._worker_anomaly and self._worker_message:
            if "等待進入" in self._worker_message:
                self._status_dot.set_paused(self._worker_message)
                self._status_label.setStyleSheet(STATUS_BANNER_INFO)
                self._status_label.setText(f"✦ {self._worker_message}")
            else:
                self._status_dot.set_warning(self._worker_message)
                self._status_label.setStyleSheet(STATUS_BANNER_WARN)
                self._status_label.setText(f"⚠ {self._worker_message}")
            show_banner = True
        else:
            self._status_dot.set_running("運行中")
            self._status_label.setText("")
            show_banner = False

        self._status_label.setVisible(show_banner)
        target_h = _OVERLAY_H_EXPANDED if show_banner else _OVERLAY_H_COMPACT
        if self.height() != target_h:
            self.setFixedHeight(target_h)

    def toggle_master(self) -> None:
        enabled = not bool(self._config.get("master_enabled", True))
        self._config["master_enabled"] = enabled
        self._sync_master_state()
        self._refresh_status_indicators()
        self.config_changed.emit({"master_enabled": enabled})

    def toggle_heal(self) -> None:
        self.heal_btn.set_active(not self.heal_btn.is_active())
        self._on_heal_toggle(self.heal_btn.is_active())

    def toggle_mana(self) -> None:
        self.mana_btn.set_active(not self.mana_btn.is_active())
        self._on_mana_toggle(self.mana_btn.is_active())

    def _sync_master_state(self) -> None:
        if self._config.get("master_enabled", True):
            self._pause_message = ""
        else:
            hk_master = str(self._config.get("hotkey_master_toggle", "f8")).upper()
            self._pause_message = f"⏸ 全域暫停中 · 按 {hk_master} 恢復"

    def _on_heal_toggle(self, active: bool) -> None:
        self._config["heal_enabled"] = active
        self.config_changed.emit({"heal_enabled": active})

    def _on_mana_toggle(self, active: bool) -> None:
        self._config["mana_enabled"] = active
        self.config_changed.emit({"mana_enabled": active})

    def _show_menu(self, pos) -> None:
        menu = QMenu(self)
        menu.setStyleSheet(GLASS_MENU)
        menu.addAction("⚙  設定", self.request_settings.emit)
        menu.addSeparator()
        menu.addAction("◎  校正生命球", self.request_calibrate_life.emit)
        menu.addAction("◎  校正魔力球", self.request_calibrate_mana.emit)
        menu.addSeparator()
        menu.addAction("✕  退出", self.request_quit.emit)
        menu.exec(self.mapToGlobal(pos))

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
        was_dragging = self._drag_pos is not None
        self._drag_pos = None
        if was_dragging and event.button() == Qt.MouseButton.LeftButton:
            self._config["overlay_x"] = self.x()
            self._config["overlay_y"] = self.y()
            self.config_changed.emit(
                {"overlay_x": self.x(), "overlay_y": self.y()}
            )

    def closeEvent(self, event) -> None:
        self._config["overlay_x"] = self.x()
        self._config["overlay_y"] = self.y()
        super().closeEvent(event)
