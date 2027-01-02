//! 設定檔讀寫、預設值、視窗相對比例座標與逐列參考曲線（完全相容舊版 config.json）。

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::core::tablet_regex::{sanitize_tablet_regex_preset, DEFAULT_TABLET_REGEX_PRESET};

/// 主浮層分頁：藥水監控／碑牌正則。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayTab {
    #[default]
    Flask,
    TabletRegex,
}

/// 螢幕實體像素矩形 (x, y, width, height)。
pub type ScreenRect = [i32; 4];

/// 參考 HSV (hue: 0..360, sat: 0..1, val: 0..1)。
pub type HsvColor = [f64; 3];

/// 球體相對於 POE2 遊戲視窗 ClientRect 的錨點比例座標：
/// - 生命球（左下角錨點）：`[dx_from_left / H, dy_from_bottom / H, w / H, h / H]`
/// - 魔力球（右下角錨點）：`[dx_from_right / H, dy_from_bottom / H, w / H, h / H]`
/// 以視窗高度 H 等比縮放，切換 16:9 / 21:9 解析度或拖動遊戲視窗皆不跑偏。
pub type RelativeOrbRect = [f64; 4];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub heal_key: String,
    pub mana_key: String,
    pub heal_threshold: i32,
    pub mana_threshold: i32,
    pub potion_cooldown: f64,
    pub heal_cooldown: f64,
    pub mana_cooldown: f64,
    pub poll_interval_ms: u64,
    pub moving_average_window: usize,
    pub require_game_focus: bool,
    pub only_in_combat_zone: bool,
    pub show_map_stats: bool,
    pub client_log_path: String,
    pub hotkey_heal_toggle: String,
    pub hotkey_mana_toggle: String,
    pub hotkey_master_toggle: String,
    pub master_enabled: bool,
    pub heal_enabled: bool,
    pub mana_enabled: bool,
    pub life_orb_rect: Option<ScreenRect>,
    pub mana_orb_rect: Option<ScreenRect>,
    pub life_orb_rel: Option<RelativeOrbRect>,
    pub mana_orb_rel: Option<RelativeOrbRect>,
    pub life_reference_hsv: Option<HsvColor>,
    pub mana_reference_hsv: Option<HsvColor>,
    pub life_profile_rgb: Option<Vec<[u8; 3]>>,
    pub mana_profile_rgb: Option<Vec<[u8; 3]>>,
    pub overlay_x: i32,
    pub overlay_y: i32,
    pub mini_hud: bool,
    pub orb_radius_percent: f64,
    pub enable_tablet_regex: bool,
    pub tablet_regex_preset: String,
    pub overlay_tab: OverlayTab,
    pub auto_launch_with_poe2: bool,
    pub pad_layout: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            heal_key: "1".to_string(),
            mana_key: "2".to_string(),
            heal_threshold: 45,
            mana_threshold: 45,
            potion_cooldown: 1.0,
            heal_cooldown: 1.0,
            mana_cooldown: 1.0,
            poll_interval_ms: 80,
            moving_average_window: 5,
            require_game_focus: true,
            only_in_combat_zone: true,
            show_map_stats: true,
            client_log_path: String::new(),
            hotkey_heal_toggle: "f6".to_string(),
            hotkey_mana_toggle: "f7".to_string(),
            hotkey_master_toggle: "f8".to_string(),
            master_enabled: true,
            heal_enabled: true,
            mana_enabled: true,
            life_orb_rect: None,
            mana_orb_rect: None,
            life_orb_rel: None,
            mana_orb_rel: None,
            life_reference_hsv: None,
            mana_reference_hsv: None,
            life_profile_rgb: None,
            mana_profile_rgb: None,
            overlay_x: 100,
            overlay_y: 100,
            mini_hud: false,
            orb_radius_percent: 7.5,
            enable_tablet_regex: true,
            tablet_regex_preset: DEFAULT_TABLET_REGEX_PRESET.to_string(),
            overlay_tab: OverlayTab::Flask,
            auto_launch_with_poe2: false,
            pad_layout: "auto".to_string(),
        }
    }
}

fn sanitize_flask_binding(raw: &str, default: &str) -> String {
    if raw == " " || raw.trim().eq_ignore_ascii_case("space") {
        return "space".to_string();
    }
    let trimmed = raw.trim();
    if crate::core::gamepad::is_pad_binding(trimmed) {
        return crate::core::gamepad::parse_pad_button(trimmed)
            .map(|btn| btn.id().to_string())
            .unwrap_or_else(|| default.to_string());
    }
    let norm = crate::core::keyboard_sender::normalize_key_name(trimmed);
    if crate::core::keyboard_sender::key_name_to_vk(&norm).is_some() {
        norm
    } else {
        default.to_string()
    }
}

impl AppConfig {
    pub fn valid_rect(rect: Option<ScreenRect>) -> Option<ScreenRect> {
        rect.filter(|r| r[2] > 0 && r[3] > 0)
    }

    pub fn valid_rel(rel: Option<RelativeOrbRect>) -> Option<RelativeOrbRect> {
        rel.filter(|r| r[2] > 0.02 && r[3] > 0.02 && r[2] < 0.8 && r[3] < 0.8)
    }

    pub fn sanitize(&mut self) {
        self.heal_threshold = self.heal_threshold.clamp(10, 90);
        self.mana_threshold = self.mana_threshold.clamp(10, 90);
        self.heal_cooldown = self.heal_cooldown.clamp(0.25, 5.0);
        self.mana_cooldown = self.mana_cooldown.clamp(0.25, 5.0);
        self.potion_cooldown = self.heal_cooldown;
        self.poll_interval_ms = self.poll_interval_ms.clamp(30, 500);
        self.moving_average_window = self.moving_average_window.clamp(1, 15);
        self.orb_radius_percent = self.orb_radius_percent.clamp(5.0, 12.0);
        self.life_orb_rect = Self::valid_rect(self.life_orb_rect);
        self.mana_orb_rect = Self::valid_rect(self.mana_orb_rect);
        self.life_orb_rel = Self::valid_rel(self.life_orb_rel);
        self.mana_orb_rel = Self::valid_rel(self.mana_orb_rel);
        if self.life_profile_rgb.as_ref().is_some_and(|v| v.len() < 8) {
            self.life_profile_rgb = None;
        }
        if self.mana_profile_rgb.as_ref().is_some_and(|v| v.len() < 8) {
            self.mana_profile_rgb = None;
        }
        self.heal_key = sanitize_flask_binding(&self.heal_key, "1");
        self.mana_key = sanitize_flask_binding(&self.mana_key, "2");
        self.pad_layout = crate::core::gamepad::sanitize_pad_layout(&self.pad_layout);
        if self.hotkey_heal_toggle.trim().is_empty() {
            self.hotkey_heal_toggle = "f6".to_string();
        }
        if self.hotkey_mana_toggle.trim().is_empty() {
            self.hotkey_mana_toggle = "f7".to_string();
        }
        if self.hotkey_master_toggle.trim().is_empty() {
            self.hotkey_master_toggle = "f8".to_string();
        }
        self.tablet_regex_preset = sanitize_tablet_regex_preset(&self.tablet_regex_preset);
        if !self.enable_tablet_regex {
            self.overlay_tab = OverlayTab::Flask;
        }
    }
}

/// 取得預設設定檔路徑（exe 同目錄下的 config.json）。
pub fn default_config_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("config.json");
        }
    }
    PathBuf::from("config.json")
}

/// 讀取設定檔：自動遷移舊欄位 `potion_cooldown`，若 JSON 損毀則備份 `.bak` 並還原預設值。
pub fn load_config(path: &Path) -> AppConfig {
    if !path.exists() {
        let cfg = AppConfig::default();
        let _ = save_config(&cfg, path);
        return cfg;
    }

    let raw_text = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            log::warn!("讀取設定檔失敗 ({err})，還原預設值");
            return fallback_and_backup(path);
        }
    };

    let raw_value: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&raw_text) {
        Ok(v) if v.is_object() => v,
        Ok(_) => {
            log::warn!("設定檔根節點非 JSON 物件，還原預設值");
            return fallback_and_backup(path);
        }
        Err(err) => {
            log::warn!("設定檔 JSON 損毀 ({err})，備份並還原預設值");
            return fallback_and_backup(path);
        }
    };

    let mut cfg: AppConfig = match serde_json::from_value(raw_value.clone()) {
        Ok(c) => c,
        Err(err) => {
            log::warn!("設定檔部分欄位格式異常 ({err})，改用逐欄容錯載入以保留有效設定");
            parse_config_tolerant(&raw_value)
        }
    };

    if let Some(obj) = raw_value.as_object() {
        if let Some(legacy_cd) = obj.get("potion_cooldown").and_then(|v| v.as_f64()) {
            if !obj.contains_key("heal_cooldown") {
                cfg.heal_cooldown = legacy_cd;
            }
            if !obj.contains_key("mana_cooldown") {
                cfg.mana_cooldown = legacy_cd;
            }
        }
    }

    cfg.sanitize();
    cfg
}

fn parse_config_tolerant(raw_value: &serde_json::Value) -> AppConfig {
    let mut cfg = AppConfig::default();
    let Some(obj) = raw_value.as_object() else {
        return cfg;
    };

    fn de<T: serde::de::DeserializeOwned>(
        obj: &serde_json::Map<String, serde_json::Value>,
        key: &str,
    ) -> Option<T> {
        obj.get(key).and_then(|v| serde_json::from_value(v.clone()).ok())
    }

    if let Some(v) = de(obj, "heal_key") { cfg.heal_key = v; }
    if let Some(v) = de(obj, "mana_key") { cfg.mana_key = v; }
    if let Some(v) = de(obj, "heal_threshold") { cfg.heal_threshold = v; }
    if let Some(v) = de(obj, "mana_threshold") { cfg.mana_threshold = v; }
    if let Some(v) = de(obj, "potion_cooldown") { cfg.potion_cooldown = v; }
    if let Some(v) = de(obj, "heal_cooldown") { cfg.heal_cooldown = v; }
    if let Some(v) = de(obj, "mana_cooldown") { cfg.mana_cooldown = v; }
    if let Some(v) = de(obj, "poll_interval_ms") { cfg.poll_interval_ms = v; }
    if let Some(v) = de(obj, "moving_average_window") { cfg.moving_average_window = v; }
    if let Some(v) = de(obj, "require_game_focus") { cfg.require_game_focus = v; }
    if let Some(v) = de(obj, "only_in_combat_zone") { cfg.only_in_combat_zone = v; }
    if let Some(v) = de(obj, "show_map_stats") { cfg.show_map_stats = v; }
    if let Some(v) = de(obj, "client_log_path") { cfg.client_log_path = v; }
    if let Some(v) = de(obj, "hotkey_heal_toggle") { cfg.hotkey_heal_toggle = v; }
    if let Some(v) = de(obj, "hotkey_mana_toggle") { cfg.hotkey_mana_toggle = v; }
    if let Some(v) = de(obj, "hotkey_master_toggle") { cfg.hotkey_master_toggle = v; }
    if let Some(v) = de(obj, "master_enabled") { cfg.master_enabled = v; }
    if let Some(v) = de(obj, "heal_enabled") { cfg.heal_enabled = v; }
    if let Some(v) = de(obj, "mana_enabled") { cfg.mana_enabled = v; }
    if let Some(v) = de(obj, "life_orb_rect") { cfg.life_orb_rect = v; }
    if let Some(v) = de(obj, "mana_orb_rect") { cfg.mana_orb_rect = v; }
    if let Some(v) = de(obj, "life_orb_rel") { cfg.life_orb_rel = v; }
    if let Some(v) = de(obj, "mana_orb_rel") { cfg.mana_orb_rel = v; }
    if let Some(v) = de(obj, "life_reference_hsv") { cfg.life_reference_hsv = v; }
    if let Some(v) = de(obj, "mana_reference_hsv") { cfg.mana_reference_hsv = v; }
    if let Some(v) = de(obj, "life_profile_rgb") { cfg.life_profile_rgb = v; }
    if let Some(v) = de(obj, "mana_profile_rgb") { cfg.mana_profile_rgb = v; }
    if let Some(v) = de(obj, "overlay_x") { cfg.overlay_x = v; }
    if let Some(v) = de(obj, "overlay_y") { cfg.overlay_y = v; }
    if let Some(v) = de(obj, "mini_hud") { cfg.mini_hud = v; }
    if let Some(v) = de(obj, "orb_radius_percent") { cfg.orb_radius_percent = v; }
    if let Some(v) = de(obj, "enable_tablet_regex") { cfg.enable_tablet_regex = v; }
    if let Some(v) = de(obj, "tablet_regex_preset") { cfg.tablet_regex_preset = v; }
    if let Some(v) = de(obj, "overlay_tab") { cfg.overlay_tab = v; }
    if let Some(v) = de(obj, "auto_launch_with_poe2") { cfg.auto_launch_with_poe2 = v; }
    if let Some(v) = de(obj, "pad_layout") { cfg.pad_layout = v; }

    cfg
}

fn fallback_and_backup(path: &Path) -> AppConfig {
    let backup = path.with_extension("json.bak");
    if path.exists() {
        let _ = fs::rename(path, &backup);
    }
    let cfg = AppConfig::default();
    let _ = save_config(&cfg, path);
    cfg
}

/// 原子寫入設定檔（先寫暫存檔再取代，避免寫入中斷毀損）。
pub fn save_config(config: &AppConfig, path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let json = serde_json::to_string_pretty(config)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    let tmp_path = path.with_extension(format!("json.tmp.{}", std::process::id()));
    {
        let mut file = fs::File::create(&tmp_path)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        let copy_res = fs::copy(&tmp_path, path);
        let _ = fs::remove_file(&tmp_path);
        if let Err(copy_err) = copy_res {
            return Err(std::io::Error::new(
                copy_err.kind(),
                format!("儲存設定檔失敗 (rename: {rename_err}; copy: {copy_err})"),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "poe2_auto_flask_test_{}_{}.json",
            std::process::id(),
            name
        ))
    }

    #[test]
    fn test_corrupted_json_recovers_and_backs_up() {
        let path = temp_path("corrupt");
        let bak = path.with_extension("json.bak");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak);

        fs::write(&path, "{broken json").unwrap();
        let cfg = load_config(&path);
        assert_eq!(cfg.heal_key, "1");
        assert!(path.exists());
        assert!(bak.exists());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak);
    }

    #[test]
    fn test_legacy_potion_cooldown_migration() {
        let path = temp_path("migrate");
        let _ = fs::remove_file(&path);

        fs::write(&path, r#"{"potion_cooldown": 1.75}"#).unwrap();
        let cfg = load_config(&path);
        assert!((cfg.heal_cooldown - 1.75).abs() < 1e-6);
        assert!((cfg.mana_cooldown - 1.75).abs() < 1e-6);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_atomic_save_and_reload_with_profile_and_rel() {
        let path = temp_path("save_rel");
        let _ = fs::remove_file(&path);

        let mut cfg = AppConfig::default();
        cfg.heal_key = "q".to_string();
        cfg.heal_cooldown = 0.6;
        cfg.mana_cooldown = 1.4;
        cfg.life_orb_rect = Some([10, 20, 120, 120]);
        cfg.life_orb_rel = Some([0.04, 0.01, 0.14, 0.14]);
        cfg.life_profile_rgb = Some(vec![[180, 35, 30]; 48]);
        save_config(&cfg, &path).unwrap();

        let loaded = load_config(&path);
        assert_eq!(loaded.heal_key, "q");
        assert_eq!(loaded.life_orb_rel, Some([0.04, 0.01, 0.14, 0.14]));
        assert_eq!(loaded.life_profile_rgb.as_ref().map(|v| v.len()), Some(48));

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_save_config_returns_err_when_target_unwritable() {
        let dir_path = std::env::temp_dir().join(format!(
            "poe2_auto_flask_unwritable_dir_{}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&dir_path);
        let cfg = AppConfig::default();
        let res = save_config(&cfg, &dir_path);
        let _ = fs::remove_dir_all(&dir_path);
        assert!(
            res.is_err(),
            "save_config must return Err when target cannot be overwritten, got {res:?}"
        );
    }

    #[test]
    fn test_load_config_preserves_valid_fields_on_legacy_empty_rect_or_bad_field() {
        let path = temp_path("partial_bad_fields");
        let bak = path.with_extension("json.bak");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak);

        let profile_json = serde_json::to_string(&vec![[180u8, 30, 30]; 48]).unwrap();
        let raw = format!(
            r#"{{
  "heal_key": "q",
  "mana_threshold": 65,
  "life_orb_rect": [],
  "mana_orb_rect": [1704, 900, 162, 162],
  "life_orb_rel": [0.05, 0.02, 0.15, 0.15],
  "life_profile_rgb": {profile_json},
  "overlay_x": 120.5
}}"#
        );
        fs::write(&path, raw).unwrap();

        let loaded = load_config(&path);
        let bak_exists = bak.exists();
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak);

        assert!(!bak_exists, "valid JSON object should not wipe config into .bak");
        assert_eq!(loaded.heal_key, "q");
        assert_eq!(loaded.mana_threshold, 65);
        assert_eq!(loaded.life_orb_rect, None);
        assert_eq!(loaded.mana_orb_rect, Some([1704, 900, 162, 162]));
        assert_eq!(loaded.life_orb_rel, Some([0.05, 0.02, 0.15, 0.15]));
        assert_eq!(loaded.life_profile_rgb.as_ref().map(|v| v.len()), Some(48));
    }

    #[test]
    fn test_sanitize_preserves_spacebar_key_binding() {
        let mut cfg = AppConfig::default();
        cfg.heal_key = " ".to_string();
        cfg.mana_key = " ".to_string();
        cfg.sanitize();
        assert_eq!(cfg.heal_key, "space");
        assert_eq!(cfg.mana_key, "space");
    }

    #[test]
    fn test_sanitize_keeps_gamepad_flask_bindings() {
        let mut cfg = AppConfig::default();
        cfg.heal_key = "PAD:L1".to_string();
        cfg.mana_key = "pad:rt".to_string();
        cfg.pad_layout = "PS5".to_string();
        cfg.sanitize();
        assert_eq!(cfg.heal_key, "pad:lb");
        assert_eq!(cfg.mana_key, "pad:rt");
        assert_eq!(cfg.pad_layout, "dualsense");

        cfg.heal_key = "not-a-key".to_string();
        cfg.sanitize();
        assert_eq!(cfg.heal_key, "1");
    }

    #[test]
    fn test_sanitize_unknown_tablet_regex_preset_and_disabled_tab() {
        let mut cfg = AppConfig::default();
        cfg.tablet_regex_preset = "missing".to_string();
        cfg.enable_tablet_regex = false;
        cfg.overlay_tab = OverlayTab::TabletRegex;
        cfg.sanitize();
        assert_eq!(cfg.tablet_regex_preset, DEFAULT_TABLET_REGEX_PRESET);
        assert_eq!(cfg.overlay_tab, OverlayTab::Flask);
    }

    #[test]
    fn test_legacy_config_enables_tablet_regex_defaults() {
        let path = temp_path("legacy_regex");
        let _ = fs::remove_file(&path);
        fs::write(&path, r#"{"heal_key":"1"}"#).unwrap();
        let cfg = load_config(&path);
        let _ = fs::remove_file(&path);
        assert!(cfg.enable_tablet_regex);
        assert_eq!(cfg.tablet_regex_preset, DEFAULT_TABLET_REGEX_PRESET);
        assert_eq!(cfg.overlay_tab, OverlayTab::Flask);
        assert!(!cfg.auto_launch_with_poe2);
    }
}
