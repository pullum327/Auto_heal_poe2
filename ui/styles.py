"""共用 UI 樣式與字型 — Gemini 藍白極簡風格。"""

FONT_FAMILY = '"Segoe UI", "Microsoft JhengHei", sans-serif'

# Gemini 藍白主色系常數
GEMINI_BLUE = "#1A73E8"
GEMINI_BLUE_LIGHT = "#4285F4"
GEMINI_BLUE_SOFT = "#E8F0FE"
GEMINI_INK = "#1A233A"
GEMINI_MUTED = "#5B6B88"

GLASS_DIALOG_SHELL = """
QDialog {
    background: transparent;
}
"""

# 面板自繪漸層色（純淨冰白 → 淡霧藍，高對比不透底）
OVERLAY_PANEL_RADIUS = 20
OVERLAY_GRADIENT_TOP = (252, 253, 255, 244)
OVERLAY_GRADIENT_MID = (244, 248, 255, 242)
OVERLAY_GRADIENT_BOTTOM = (234, 242, 255, 244)
OVERLAY_BORDER_OUTER = (196, 217, 252, 220)
OVERLAY_BORDER_INNER = (255, 255, 255, 230)
OVERLAY_SHADOW_COLOR = (26, 115, 232)

SETTINGS_PANEL_RADIUS = 22
SETTINGS_GRADIENT_TOP = (252, 254, 255)
SETTINGS_GRADIENT_MID = (245, 249, 255)
SETTINGS_GRADIENT_BOTTOM = (235, 243, 255)
SETTINGS_BORDER_OUTER = (190, 214, 252, 235)
SETTINGS_BORDER_INNER = (255, 255, 255, 220)
SETTINGS_HIGHLIGHT_TOP = (255, 255, 255, 200)

GLASS_DIALOG_PANEL = """
QFrame#glassDialogPanel {
    background: transparent;
    border: none;
}
"""

GLASS_DIALOG_CONTENT = f"""
QFrame#glassDialogPanel QLabel {{
    color: {GEMINI_INK};
    font-family: {FONT_FAMILY};
}}
QLabel#dialogTitle {{
    color: {GEMINI_INK};
    font-weight: 700;
}}
QLabel#dialogSubtitle {{
    color: {GEMINI_BLUE};
    font-size: 8.5pt;
    font-weight: 600;
}}
QLabel#sectionTitle {{
    color: {GEMINI_BLUE};
    font-size: 9.5pt;
    font-weight: 700;
    letter-spacing: 0.5px;
}}
QLabel#formLabel {{
    color: {GEMINI_MUTED};
    font-size: 9.5pt;
    font-weight: 500;
    min-width: 78px;
}}
QLabel#thresholdLife {{
    color: #D93025;
    font-weight: 700;
    font-size: 9.5pt;
}}
QLabel#thresholdMana {{
    color: {GEMINI_BLUE};
    font-weight: 700;
    font-size: 9.5pt;
}}
QFrame#settingsHeaderDivider {{
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 rgba(26, 115, 232, 0.05),
        stop:0.35 rgba(66, 133, 244, 0.35),
        stop:0.65 rgba(66, 133, 244, 0.35),
        stop:1 rgba(26, 115, 232, 0.05)
    );
    max-height: 1px;
    min-height: 1px;
    border: none;
}}
QScrollArea#settingsScroll {{
    background-color: transparent;
    border: none;
}}
QScrollArea#settingsScroll > QWidget > QWidget {{
    background-color: transparent;
}}
QWidget#settingsScrollContent {{
    background-color: transparent;
}}
QFrame#settingsSection {{
    background-color: #FFFFFF;
    border: 1px solid #DCE7FA;
    border-radius: 16px;
}}
QPushButton {{
    background-color: #FFFFFF;
    color: {GEMINI_INK};
    border: 1px solid #D2E1FA;
    padding: 9px 18px;
    border-radius: 12px;
    font-weight: 600;
    min-height: 20px;
}}
QPushButton:hover {{
    background-color: #EEF4FF;
    border-color: #9EC0F8;
    color: {GEMINI_BLUE};
}}
QPushButton:pressed {{
    background-color: #E0ECFF;
}}
QPushButton#primaryBtn {{
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #1A73E8, stop:0.55 #4285F4, stop:1 #5B9BFF
    );
    color: #FFFFFF;
    border: 1px solid #1A73E8;
    font-weight: 700;
    border-radius: 12px;
}}
QPushButton#primaryBtn:hover {{
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #1765CC, stop:0.55 #3377EA, stop:1 #4C8EF7
    );
    border-color: #1765CC;
}}
QPushButton#calLifeBtn {{
    background-color: #FFF5F5;
    color: #C62828;
    border: 1px solid #F7C8C8;
}}
QPushButton#calLifeBtn:hover {{
    background-color: #FDE8E8;
    border-color: #EF9A9A;
}}
QPushButton#calManaBtn {{
    background-color: #F0F6FF;
    color: #1565C0;
    border: 1px solid #BDD7FC;
}}
QPushButton#calManaBtn:hover {{
    background-color: #E2EEFF;
    border-color: #90BAF9;
}}
QPushButton#keyCaptureBtn {{
    background-color: #F6F9FF;
    color: {GEMINI_INK};
    border: 1px dashed #9BBBF5;
    min-width: 96px;
    font-weight: 700;
    letter-spacing: 0.8px;
    padding: 7px 14px;
}}
QPushButton#keyCaptureBtn:hover {{
    background-color: #EBF3FF;
    border-color: {GEMINI_BLUE};
    color: {GEMINI_BLUE};
}}
QPushButton#keyCaptureBtn[capturing="true"] {{
    border-style: solid;
    border-width: 2px;
    border-color: {GEMINI_BLUE};
    background-color: #E8F0FE;
    color: {GEMINI_BLUE};
}}
QLineEdit, QDoubleSpinBox, QSpinBox {{
    background-color: #F8FAFF;
    border: 1px solid #D2E1FA;
    border-radius: 10px;
    padding: 7px 10px;
    color: {GEMINI_INK};
    font-weight: 600;
    min-height: 18px;
}}
QLineEdit:focus, QDoubleSpinBox:focus, QSpinBox:focus {{
    background-color: #FFFFFF;
    border: 1.5px solid {GEMINI_BLUE};
}}
QDoubleSpinBox::up-button, QSpinBox::up-button,
QDoubleSpinBox::down-button, QSpinBox::down-button {{
    width: 24px;
    border: none;
    background: transparent;
}}
QDoubleSpinBox::up-button:hover, QSpinBox::up-button:hover,
QDoubleSpinBox::down-button:hover, QSpinBox::down-button:hover {{
    background: #E8F0FE;
    border-radius: 5px;
}}
QDoubleSpinBox::up-arrow, QSpinBox::up-arrow,
QDoubleSpinBox::down-arrow, QSpinBox::down-arrow {{
    width: 0px;
    height: 0px;
    border: none;
}}
QCheckBox {{
    color: {GEMINI_INK};
    font-size: 9pt;
    font-weight: 500;
    spacing: 8px;
}}
QCheckBox::indicator {{
    width: 17px;
    height: 17px;
    border-radius: 5px;
    border: 1.5px solid #AFC8F4;
    background-color: #FFFFFF;
}}
QCheckBox::indicator:hover {{
    border-color: {GEMINI_BLUE};
}}
QCheckBox::indicator:checked {{
    background-color: {GEMINI_BLUE};
    border-color: {GEMINI_BLUE};
}}
QSlider::groove:horizontal {{
    height: 6px;
    background: #E2ECFC;
    border-radius: 3px;
}}
QSlider::sub-page:horizontal {{
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #1A73E8, stop:1 #5B9BFF
    );
    border-radius: 3px;
}}
QSlider::handle:horizontal {{
    width: 16px;
    margin: -5px 0;
    background: #FFFFFF;
    border: 2px solid {GEMINI_BLUE};
    border-radius: 8px;
}}
QSlider#lifeSlider::sub-page:horizontal {{
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #D93025, stop:1 #FF6E66
    );
    border-radius: 3px;
}}
QSlider#lifeSlider::handle:horizontal {{
    border: 2px solid #D93025;
}}
QScrollBar:vertical {{
    width: 6px;
    background: transparent;
    margin: 4px 2px;
}}
QScrollBar::handle:vertical {{
    background: rgba(26, 115, 232, 0.25);
    border-radius: 3px;
    min-height: 28px;
}}
QScrollBar::handle:vertical:hover {{
    background: rgba(26, 115, 232, 0.45);
}}
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {{
    height: 0;
}}
"""

GLASS_MENU = f"""
QMenu {{
    background: #FFFFFF;
    color: {GEMINI_INK};
    border: 1px solid #D0E1FC;
    border-radius: 14px;
    padding: 6px 4px;
    font-size: 9.5pt;
    font-family: {FONT_FAMILY};
}}
QMenu::item {{
    padding: 9px 24px;
    border-radius: 9px;
    margin: 2px 6px;
    font-weight: 500;
}}
QMenu::item:selected {{
    background: #E8F0FE;
    color: {GEMINI_BLUE};
    font-weight: 600;
}}
QMenu::separator {{
    height: 1px;
    background: #E6EFFC;
    margin: 5px 12px;
}}
"""

GLASS_PANEL = """
QFrame#glassPanel {
    background: transparent;
    border: none;
}
"""

GLASS_CARD = """
QFrame#statCard {
    background: #FFFFFF;
    border: 1px solid #DCE7FA;
    border-radius: 14px;
}
"""

GLASS_DIVIDER = """
QFrame#divider {
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 rgba(26, 115, 232, 0.04),
        stop:0.5 rgba(66, 133, 244, 0.30),
        stop:1 rgba(26, 115, 232, 0.04)
    );
    max-height: 1px;
    min-height: 1px;
    border: none;
}
"""


def glass_dialog_stylesheet() -> str:
    return GLASS_DIALOG_SHELL


def glass_dialog_panel_stylesheet() -> str:
    return GLASS_DIALOG_PANEL + GLASS_DIALOG_CONTENT


HP_BAR = """
QProgressBar {
    border: none;
    border-radius: 5px;
    background: #FDECEC;
    min-height: 9px;
    max-height: 9px;
}
QProgressBar::chunk {
    border-radius: 5px;
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #D93025, stop:1 #FF6E66
    );
}
"""

MP_BAR = """
QProgressBar {
    border: none;
    border-radius: 5px;
    background: #E8F0FE;
    min-height: 9px;
    max-height: 9px;
}
QProgressBar::chunk {
    border-radius: 5px;
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #1A73E8, stop:0.6 #4285F4, stop:1 #66B2FF
    );
}
"""

PILL_OFF = f"""
QPushButton {{
    background: #EEF4FF;
    color: {GEMINI_MUTED};
    border: 1px solid #D4E3FC;
    border-radius: 15px;
    padding: 9px 14px;
    font-weight: 600;
    font-size: 9pt;
}}
QPushButton:hover {{
    background: #E1EDFF;
    color: {GEMINI_BLUE};
    border-color: #A8C7FA;
}}
"""

PILL_HEAL_ON = """
QPushButton {
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #D93025, stop:1 #F26058
    );
    color: #FFFFFF;
    border: 1px solid #D93025;
    border-radius: 15px;
    padding: 9px 14px;
    font-weight: 700;
    font-size: 9pt;
}
QPushButton:hover {
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #C5221F, stop:1 #E8524A
    );
}
"""

PILL_MANA_ON = """
QPushButton {
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #1A73E8, stop:0.6 #4285F4, stop:1 #5E9BFF
    );
    color: #FFFFFF;
    border: 1px solid #1A73E8;
    border-radius: 15px;
    padding: 9px 14px;
    font-weight: 700;
    font-size: 9pt;
}
QPushButton:hover {
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #1765CC, stop:1 #4B8DF8
    );
}
"""

SETTINGS_HEADER_BTN = f"""
QPushButton#headerCloseBtn {{
    background-color: #EDF3FF;
    color: {GEMINI_MUTED};
    border: 1px solid #D4E3FC;
    border-radius: 11px;
    padding: 0px;
    margin: 0px;
    min-width: 32px;
    max-width: 32px;
    min-height: 32px;
    max-height: 32px;
    font-size: 13px;
    font-weight: 600;
}}
QPushButton#headerCloseBtn:hover {{
    background-color: #FDE8E8;
    color: #C62828;
    border-color: #F5B8B8;
}}
"""

HEADER_ICON_BTN = f"""
QPushButton#headerIconBtn,
QPushButton#headerCloseBtn {{
    background: #FFFFFF;
    color: {GEMINI_MUTED};
    border: 1px solid #D6E4FC;
    border-radius: 11px;
    padding: 0;
    margin: 0;
    font-size: 14px;
    font-weight: 600;
}}
QPushButton#headerIconBtn:hover {{
    background: #E8F0FE;
    color: {GEMINI_BLUE};
    border-color: #9EC0F8;
}}
QPushButton#headerCloseBtn:hover {{
    background: #FDECEC;
    color: #D93025;
    border-color: #F5B8B8;
}}
"""

CALIB_OVERLAY_BTN = f"""
QPushButton {{
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #1A73E8, stop:1 #4285F4
    );
    color: #FFFFFF;
    padding: 10px 24px;
    border-radius: 12px;
    border: 1px solid #1A73E8;
    font-weight: 700;
    min-width: 112px;
}}
QPushButton:hover {{
    background: qlineargradient(
        x1:0, y1:0, x2:1, y2:0,
        stop:0 #1765CC, stop:1 #3377EA
    );
}}
QPushButton#calCancelBtn {{
    background: rgba(255, 255, 255, 0.94);
    color: {GEMINI_INK};
    border: 1px solid #C8DCFA;
}}
QPushButton#calCancelBtn:hover {{
    background: #EEF4FF;
    color: {GEMINI_BLUE};
    border-color: #9EC0F8;
}}
"""

CALIB_HINT_LIFE = f"""
QLabel {{
    color: {GEMINI_INK};
    background: rgba(255, 255, 255, 0.95);
    border: 1.5px solid #F2A9A4;
    border-left: 5px solid #D93025;
    padding: 14px 18px;
    border-radius: 14px;
    font-size: 10.5pt;
    font-weight: 600;
}}
"""

CALIB_HINT_MANA = f"""
QLabel {{
    color: {GEMINI_INK};
    background: rgba(255, 255, 255, 0.95);
    border: 1.5px solid #B6D2FC;
    border-left: 5px solid {GEMINI_BLUE};
    padding: 14px 18px;
    border-radius: 14px;
    font-size: 10.5pt;
    font-weight: 600;
}}
"""

STATUS_BANNER_PAUSED = """
QLabel {
    background: #FFF4E5;
    color: #B45309;
    border: 1px solid #FCD9A4;
    border-radius: 10px;
    padding: 5px 10px;
    font-size: 8pt;
    font-weight: 600;
}
"""

STATUS_BANNER_INFO = f"""
QLabel {{
    background: #E8F0FE;
    color: {GEMINI_BLUE};
    border: 1px solid #C2D8FC;
    border-radius: 10px;
    padding: 5px 10px;
    font-size: 8pt;
    font-weight: 600;
}}
"""

STATUS_BANNER_WARN = """
QLabel {
    background: #FDECEC;
    color: #C62828;
    border: 1px solid #F7C2C0;
    border-radius: 10px;
    padding: 5px 10px;
    font-size: 8pt;
    font-weight: 600;
}
"""
