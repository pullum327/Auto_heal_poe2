"""設定檔讀寫與預設值。"""

from __future__ import annotations

import json
import logging
import os
import sys
import tempfile
from copy import deepcopy
from pathlib import Path
from typing import Any

logger = logging.getLogger(__name__)


def app_dir() -> Path:
    """開發模式：專案目錄；打包後：exe 所在目錄。"""
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent
    return Path(__file__).resolve().parent


CONFIG_PATH = app_dir() / "config.json"

DEFAULT_CONFIG: dict[str, Any] = {
    "heal_key": "1",
    "mana_key": "2",
    "heal_threshold": 45,
    "mana_threshold": 45,
    "potion_cooldown": 1.0,
    "heal_cooldown": 1.0,
    "mana_cooldown": 1.0,
    "poll_interval_ms": 80,
    "moving_average_window": 5,
    "require_game_focus": True,
    "hotkey_heal_toggle": "f6",
    "hotkey_mana_toggle": "f7",
    "hotkey_master_toggle": "f8",
    "master_enabled": True,
    "heal_enabled": True,
    "mana_enabled": True,
    "life_orb_rect": None,
    "mana_orb_rect": None,
    "life_reference_hsv": None,
    "mana_reference_hsv": None,
    "overlay_x": 100,
    "overlay_y": 100,
    "orb_radius_percent": 7.5,
}


def default_config() -> dict[str, Any]:
    return deepcopy(DEFAULT_CONFIG)


def _migrate_config(raw: dict[str, Any]) -> dict[str, Any]:
    merged = default_config()
    merged.update(raw)
    merged.pop("heal_hysteresis", None)
    merged.pop("mana_hysteresis", None)

    legacy_cd = raw.get("potion_cooldown")
    if legacy_cd is not None:
        if "heal_cooldown" not in raw:
            merged["heal_cooldown"] = float(legacy_cd)
        if "mana_cooldown" not in raw:
            merged["mana_cooldown"] = float(legacy_cd)
    return merged


def load_config(path: Path | None = None) -> dict[str, Any]:
    cfg_path = path or CONFIG_PATH
    if not cfg_path.exists():
        cfg = default_config()
        save_config(cfg, path=cfg_path)
        return cfg

    try:
        with cfg_path.open(encoding="utf-8") as f:
            data = json.load(f)
        if not isinstance(data, dict):
            raise ValueError("config root must be a JSON object")
    except (json.JSONDecodeError, OSError, ValueError) as exc:
        logger.warning("設定檔讀取失敗，將還原預設值: %s", exc)
        backup = cfg_path.with_suffix(".json.bak")
        try:
            if cfg_path.exists():
                os.replace(cfg_path, backup)
        except OSError:
            pass
        cfg = default_config()
        save_config(cfg, path=cfg_path)
        return cfg

    return _migrate_config(data)


def save_config(config: dict[str, Any], path: Path | None = None) -> bool:
    cfg_path = path or CONFIG_PATH
    data = dict(config)
    data.pop("heal_hysteresis", None)
    data.pop("mana_hysteresis", None)

    tmp_path: Path | None = None
    try:
        cfg_path.parent.mkdir(parents=True, exist_ok=True)
        fd, tmp_name = tempfile.mkstemp(
            dir=str(cfg_path.parent),
            prefix=f".{cfg_path.stem}_",
            suffix=".tmp",
        )
        tmp_path = Path(tmp_name)
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(data, f, indent=2, ensure_ascii=False)
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp_path, cfg_path)
        return True
    except OSError as exc:
        logger.error("無法儲存設定檔 %s: %s", cfg_path, exc)
        if tmp_path is not None:
            try:
                tmp_path.unlink(missing_ok=True)
            except OSError:
                pass
        return False


def rect_from_config(value: list[int] | None) -> tuple[int, int, int, int] | None:
    if not value or len(value) != 4:
        return None
    try:
        x, y, w, h = (int(v) for v in value)
    except (TypeError, ValueError):
        return None
    if w <= 0 or h <= 0:
        return None
    return (x, y, w, h)


def rect_to_config(rect: tuple[int, int, int, int] | None) -> list[int] | None:
    if rect is None:
        return None
    return [int(v) for v in rect]
