"""遊戲按鍵模擬封裝。"""

from __future__ import annotations

import logging

import pydirectinput

logger = logging.getLogger(__name__)

# 避免 pydirectinput 預設延遲過長
pydirectinput.PAUSE = 0.02


def normalize_key_name(key: str) -> str:
    if key == " ":
        return "space"
    k = key.strip().lower()
    aliases = {
        "return": "enter",
        "escape": "esc",
    }
    return aliases.get(k, k)


def press_key(key: str) -> bool:
    normalized = normalize_key_name(key)
    if not normalized:
        return False
    try:
        pydirectinput.press(normalized)
        return True
    except Exception:
        logger.exception("按鍵模擬失敗: %r", normalized)
        return False
