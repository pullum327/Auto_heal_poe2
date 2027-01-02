//! 背景輪詢執行緒：動態追蹤 POE2 視窗比例座標、窄帶剖面差分偵測與自動補瓶。

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::config::{AppConfig, ScreenRect};
use crate::core::capture::WinScreenCapture;
use crate::core::gamepad::press_flask_binding;
use crate::core::orb_detector::{relative_to_rect, union_screen_rect, OrbDetector, OrbType};
use crate::core::potion_controller::PotionController;
use crate::core::window_focus::{
    find_game_client_rect, foreground_game_client_rect, is_game_window_active,
    strip_covered_by_foreign_window,
};
use crate::services::zone_watcher::{ZoneKind, ZoneWatcher};

#[derive(Debug, Clone, Default)]
pub struct WorkerStatus {
    pub hp: Option<f64>,
    pub mp: Option<f64>,
    pub blocked: bool,
    pub game_active: bool,
    pub message: String,
    pub zone_kind: ZoneKind,
    pub zone_name: String,
    pub is_loading: bool,
    pub current_map_elapsed_secs: Option<u64>,
    pub today_map_count: u32,
    pub client_log_path: Option<String>,
    pub last_heal_fire: Option<Instant>,
    pub last_mana_fire: Option<Instant>,
}

/// 依已啟用功能與區域狀態組合狀態訊息；回傳 (訊息, 是否阻擋觸發)。
#[allow(clippy::too_many_arguments)]
pub fn build_status(
    cfg: &AppConfig,
    life_calibrated: bool,
    life_anomaly: bool,
    mana_calibrated: bool,
    mana_anomaly: bool,
    game_active: bool,
    zone_kind: ZoneKind,
    zone_name: &str,
    is_loading: bool,
) -> (String, bool) {
    if !game_active && (cfg.heal_enabled || cfg.mana_enabled) {
        return ("等待進入 POE2 視窗".to_string(), true);
    }

    if is_loading && (cfg.heal_enabled || cfg.mana_enabled) {
        let msg = if zone_name.is_empty() {
            "載入地圖中（自動暫停）".to_string()
        } else {
            format!("載入地圖中 · {zone_name}")
        };
        return (msg, true);
    }

    if cfg.only_in_combat_zone && !zone_kind.is_combat() && (cfg.heal_enabled || cfg.mana_enabled) {
        let msg = match zone_kind {
            ZoneKind::Hideout => {
                if zone_name.is_empty() {
                    "藏身處暫停（進圖自動開啟）".to_string()
                } else {
                    format!("藏身處暫停 · {zone_name}（進圖自動開啟）")
                }
            }
            ZoneKind::Town => {
                if zone_name.is_empty() {
                    "城鎮暫停（進圖自動開啟）".to_string()
                } else {
                    format!("城鎮暫停 · {zone_name}（進圖自動開啟）")
                }
            }
            ZoneKind::Menu => "選角／登入畫面暫停".to_string(),
            ZoneKind::Unknown => "等待偵測地圖（請確認 Client.txt）".to_string(),
            ZoneKind::Combat => unreachable!(),
        };
        return (msg, true);
    }

    let mut parts: Vec<&'static str> = Vec::new();
    if cfg.heal_enabled && !life_calibrated {
        parts.push("請定位生命球");
    }
    if cfg.mana_enabled && !mana_calibrated {
        parts.push("請定位魔力球");
    }
    if cfg.heal_enabled && life_calibrated && life_anomaly {
        parts.push("生命球偵測異常");
    }
    if cfg.mana_enabled && mana_calibrated && mana_anomaly {
        parts.push("魔力球偵測異常");
    }

    let blocked = !parts.is_empty();
    (parts.join(" · "), blocked)
}

fn read_orb_fills(
    capture: &mut WinScreenCapture,
    life: &mut OrbDetector,
    mana: &mut OrbDetector,
) -> (Option<f64>, Option<f64>) {
    match (life.strip_screen_rect(), mana.strip_screen_rect()) {
        (Some(life_strip), Some(mana_strip)) => {
            let band = union_screen_rect(life_strip, mana_strip);
            let grabbed = {
                let life_out = life.strip_buffer_mut();
                let mana_out = mana.strip_buffer_mut();
                capture.grab_band_into_strips(band, life_strip, life_out, mana_strip, mana_out)
            };
            match grabbed {
                Ok(()) => (life.analyze_current_strip(), mana.analyze_current_strip()),
                Err(_) => (life.mark_capture_failed(), mana.mark_capture_failed()),
            }
        }
        (Some(_), None) => (life.read_fill_percent(capture), None),
        (None, Some(_)) => (None, mana.read_fill_percent(capture)),
        (None, None) => (None, None),
    }
}

fn status_needs_repaint(prev: &WorkerStatus, next: &WorkerStatus) -> bool {
    prev.hp != next.hp
        || prev.mp != next.mp
        || prev.blocked != next.blocked
        || prev.game_active != next.game_active
        || prev.message != next.message
        || prev.zone_kind != next.zone_kind
        || prev.zone_name != next.zone_name
        || prev.is_loading != next.is_loading
        || prev.current_map_elapsed_secs != next.current_map_elapsed_secs
        || prev.today_map_count != next.today_map_count
        || prev.last_heal_fire != next.last_heal_fire
        || prev.last_mana_fire != next.last_mana_fire
}

fn orb_ready_for_trigger(
    master_enabled: bool,
    orb_enabled: bool,
    zone_allowed: bool,
    detector: &OrbDetector,
) -> bool {
    master_enabled
        && orb_enabled
        && zone_allowed
        && detector.is_calibrated()
        && !detector.anomaly_detected()
        && detector.is_last_frame_valid()
}

fn resolve_orb_rect(
    orb_type: OrbType,
    cfg: &AppConfig,
    game_client_rect: Option<ScreenRect>,
) -> Option<ScreenRect> {
    let (rel, abs) = match orb_type {
        OrbType::Life => (cfg.life_orb_rel, cfg.life_orb_rect),
        OrbType::Mana => (cfg.mana_orb_rel, cfg.mana_orb_rect),
    };
    if let (Some(r), Some(client)) = (rel, game_client_rect) {
        return Some(relative_to_rect(orb_type, r, client));
    }
    abs
}

pub struct PotionWorker {
    config: Arc<Mutex<AppConfig>>,
    config_ver: Arc<AtomicU64>,
    status: Arc<Mutex<WorkerStatus>>,
    stop_flag: Arc<AtomicBool>,
    wake_pair: Arc<(Mutex<bool>, Condvar)>,
    handle: Option<JoinHandle<()>>,
}

impl PotionWorker {
    pub fn start(
        initial_config: AppConfig,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let config = Arc::new(Mutex::new(initial_config));
        let config_ver = Arc::new(AtomicU64::new(1));
        let status = Arc::new(Mutex::new(WorkerStatus::default()));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let wake_pair = Arc::new((Mutex::new(false), Condvar::new()));

        let cfg_clone = Arc::clone(&config);
        let ver_clone = Arc::clone(&config_ver);
        let status_clone = Arc::clone(&status);
        let stop_clone = Arc::clone(&stop_flag);
        let wake_clone = Arc::clone(&wake_pair);

        let handle = thread::spawn(move || {
            let mut capture = WinScreenCapture::new();
            let mut life = OrbDetector::new(OrbType::Life);
            let mut mana = OrbDetector::new(OrbType::Mana);
            let mut heal_ctrl = PotionController::new(45.0, 1.0);
            let mut mana_ctrl = PotionController::new(45.0, 1.0);
            let mut zone_watcher = ZoneWatcher::new();
            let mut applied_ver = 0u64;
            let mut cached_cfg = AppConfig::default();
            let mut last_heal_fire: Option<Instant> = None;
            let mut last_mana_fire: Option<Instant> = None;
            let mut last_published = WorkerStatus::default();

            while !stop_clone.load(Ordering::Relaxed) {
                let loop_start = Instant::now();

                let cur_ver = ver_clone.load(Ordering::Acquire);
                if cur_ver != applied_ver {
                    if let Ok(g) = cfg_clone.lock() {
                        cached_cfg = g.clone();
                        applied_ver = cur_ver;
                    } else {
                        break;
                    }
                    life.set_reference_hsv(cached_cfg.life_reference_hsv);
                    mana.set_reference_hsv(cached_cfg.mana_reference_hsv);
                    life.set_profile_rgb(cached_cfg.life_profile_rgb.clone());
                    mana.set_profile_rgb(cached_cfg.mana_profile_rgb.clone());
                    life.set_moving_average_window(cached_cfg.moving_average_window);
                    mana.set_moving_average_window(cached_cfg.moving_average_window);
                    heal_ctrl.update_settings(
                        cached_cfg.heal_threshold as f64,
                        cached_cfg.heal_cooldown,
                    );
                    mana_ctrl.update_settings(
                        cached_cfg.mana_threshold as f64,
                        cached_cfg.mana_cooldown,
                    );
                }

                let (game_active, game_client_rect) = if cached_cfg.require_game_focus {
                    let fg_rect = foreground_game_client_rect();
                    let active = fg_rect.is_some() || is_game_window_active();
                    (active, fg_rect)
                } else {
                    (true, find_game_client_rect())
                };

                // 增量輪詢 POE2 Client.txt 取得目前區域、讀圖狀態與刷圖統計
                let zone_state = zone_watcher.poll(&cached_cfg.client_log_path);
                let zone_kind = zone_state.kind;
                let zone_name = zone_state.friendly_name();
                let is_loading = zone_state.is_loading;
                let current_map_elapsed_secs = zone_state.current_map_elapsed_secs;
                let today_map_count = zone_state.today_map_count;
                let client_log_path = zone_state
                    .log_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned());
                let zone_allowed =
                    !is_loading && (!cached_cfg.only_in_combat_zone || zone_kind.is_combat());

                // 動態依 POE2 視窗位置與解析度解析球體座標（視窗移動/縮放自動跟隨）
                let life_rect = resolve_orb_rect(OrbType::Life, &cached_cfg, game_client_rect);
                let mana_rect = resolve_orb_rect(OrbType::Mana, &cached_cfg, game_client_rect);
                life.set_rect(life_rect);
                mana.set_rect(mana_rect);

                let new_status = if !game_active {
                    heal_ctrl.reset_zero_lock();
                    mana_ctrl.reset_zero_lock();
                    let (msg, blocked) = build_status(
                        &cached_cfg,
                        life.is_calibrated(),
                        life.anomaly_detected(),
                        mana.is_calibrated(),
                        mana.anomaly_detected(),
                        false,
                        zone_kind,
                        &zone_name,
                        is_loading,
                    );
                    WorkerStatus {
                        hp: None,
                        mp: None,
                        blocked,
                        game_active: false,
                        message: msg,
                        zone_kind,
                        zone_name,
                        is_loading,
                        current_map_elapsed_secs,
                        today_map_count,
                        client_log_path,
                        last_heal_fire,
                        last_mana_fire,
                    }
                } else {
                    let (mut hp, mut mp) = read_orb_fills(&mut capture, &mut life, &mut mana);
                    let life_covered = life
                        .strip_screen_rect()
                        .is_some_and(strip_covered_by_foreign_window);
                    let mana_covered = mana
                        .strip_screen_rect()
                        .is_some_and(strip_covered_by_foreign_window);
                    if life_covered {
                        hp = last_published.hp.or(hp);
                    }
                    if mana_covered {
                        mp = last_published.mp.or(mp);
                    }
                    let (msg, blocked) = build_status(
                        &cached_cfg,
                        life.is_calibrated(),
                        life.anomaly_detected(),
                        mana.is_calibrated(),
                        mana.anomaly_detected(),
                        true,
                        zone_kind,
                        &zone_name,
                        is_loading,
                    );

                    let heal_ready = orb_ready_for_trigger(
                        cached_cfg.master_enabled,
                        cached_cfg.heal_enabled,
                        zone_allowed,
                        &life,
                    ) && !life_covered;
                    let mana_ready = orb_ready_for_trigger(
                        cached_cfg.master_enabled,
                        cached_cfg.mana_enabled,
                        zone_allowed,
                        &mana,
                    ) && !mana_covered;

                    if !zone_allowed {
                        heal_ctrl.reset_zero_lock();
                        mana_ctrl.reset_zero_lock();
                    }

                    if heal_ready {
                        if let Some(hp_val) = hp {
                            if heal_ctrl.should_fire(hp_val) && press_flask_binding(&cached_cfg.heal_key) {
                                last_heal_fire = Some(Instant::now());
                            }
                        }
                    } else if let Some(hp_val) = hp {
                        heal_ctrl.observe_fill(hp_val);
                    }

                    if mana_ready {
                        if let Some(mp_val) = mp {
                            if mana_ctrl.should_fire(mp_val) && press_flask_binding(&cached_cfg.mana_key) {
                                last_mana_fire = Some(Instant::now());
                            }
                        }
                    } else if let Some(mp_val) = mp {
                        mana_ctrl.observe_fill(mp_val);
                    }

                    WorkerStatus {
                        hp,
                        mp,
                        blocked,
                        game_active: true,
                        message: msg,
                        zone_kind,
                        zone_name,
                        is_loading,
                        current_map_elapsed_secs,
                        today_map_count,
                        client_log_path,
                        last_heal_fire,
                        last_mana_fire,
                    }
                };

                let should_repaint = status_needs_repaint(&last_published, &new_status);
                if let Ok(mut st) = status_clone.lock() {
                    *st = new_status.clone();
                }
                last_published = new_status;
                if should_repaint {
                    (repaint_cb)();
                }

                let interval = Duration::from_millis(cached_cfg.poll_interval_ms.clamp(30, 500));
                let elapsed = loop_start.elapsed();
                let wait = interval
                    .saturating_sub(elapsed)
                    .max(Duration::from_millis(5));

                let (lock, cvar) = &*wake_clone;
                if let Ok(mut woken) = lock.lock() {
                    if !*woken && !stop_clone.load(Ordering::Relaxed) {
                        let _ = cvar.wait_timeout(woken, wait);
                    } else {
                        *woken = false;
                    }
                }
            }
        });

        Self {
            config,
            config_ver,
            status,
            stop_flag,
            wake_pair,
            handle: Some(handle),
        }
    }

    pub fn apply_config(&self, cfg: &AppConfig) {
        if let Ok(mut guard) = self.config.lock() {
            *guard = cfg.clone();
        }
        self.config_ver.fetch_add(1, Ordering::Release);
        let (lock, cvar) = &*self.wake_pair;
        if let Ok(mut woken) = lock.lock() {
            *woken = true;
            cvar.notify_one();
        }
    }

    pub fn latest_status(&self) -> WorkerStatus {
        self.status.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        let (lock, cvar) = &*self.wake_pair;
        if let Ok(mut woken) = lock.lock() {
            *woken = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for PotionWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_status_waiting_for_game() {
        let cfg = AppConfig::default();
        let (msg, blocked) = build_status(
            &cfg,
            true,
            false,
            true,
            false,
            false,
            ZoneKind::Combat,
            "寒冰洞穴",
            false,
        );
        assert!(msg.contains("POE2"));
        assert!(blocked);
    }

    #[test]
    fn test_build_status_heal_only_calibration() {
        let mut cfg = AppConfig::default();
        cfg.heal_enabled = true;
        cfg.mana_enabled = false;
        let (msg, blocked) = build_status(
            &cfg,
            false,
            false,
            false,
            false,
            true,
            ZoneKind::Combat,
            "寒冰洞穴",
            false,
        );
        assert!(msg.contains("生命球"));
        assert!(!msg.contains("魔力球"));
        assert!(blocked);
    }

    #[test]
    fn test_build_status_pauses_in_hideout_and_loading_screen() {
        let mut cfg = AppConfig::default();
        cfg.only_in_combat_zone = true;

        let (msg_ho, blocked_ho) = build_status(
            &cfg,
            true,
            false,
            true,
            false,
            true,
            ZoneKind::Hideout,
            "藏身處：救贖烽塔",
            false,
        );
        assert!(blocked_ho);
        assert!(msg_ho.contains("藏身處"));

        let (msg_map, blocked_map) = build_status(
            &cfg,
            true,
            false,
            true,
            false,
            true,
            ZoneKind::Combat,
            "寒冰洞穴",
            false,
        );
        assert!(!blocked_map);
        assert!(msg_map.is_empty());

        // 即使關閉「僅在戰鬥地圖啟用」，讀圖載入中仍必須阻擋觸發
        cfg.only_in_combat_zone = false;
        let (msg_load, blocked_load) = build_status(
            &cfg,
            true,
            false,
            true,
            false,
            true,
            ZoneKind::Combat,
            "寒冰洞穴",
            true,
        );
        assert!(blocked_load);
        assert!(msg_load.contains("載入"));

        // 讀圖完成且關閉「僅在戰鬥地圖啟用」時，藏身處也可正常運作（方便測試門檻）
        let (msg_off, blocked_off) = build_status(
            &cfg,
            true,
            false,
            true,
            false,
            true,
            ZoneKind::Hideout,
            "藏身處：救贖烽塔",
            false,
        );
        assert!(!blocked_off);
        assert!(msg_off.is_empty());
    }

    #[test]
    fn test_black_screen_and_capture_error_block_trigger_immediately() {
        use crate::core::capture::{RgbImage, ScreenCapture};

        struct MockCap {
            frames: Vec<Result<RgbImage, String>>,
            idx: usize,
        }
        impl ScreenCapture for MockCap {
            fn grab_rect(&mut self, _x: i32, _y: i32, w: i32, h: i32) -> Result<RgbImage, String> {
                let item = &self.frames[self.idx.min(self.frames.len() - 1)];
                self.idx += 1;
                match item {
                    Ok(full) => {
                        let cw = (w as u32).min(full.width);
                        let ch = (h as u32).min(full.height);
                        Ok(full.crop(0, 0, cw, ch).unwrap())
                    }
                    Err(e) => Err(e.clone()),
                }
            }
        }

        // Low-HP orb (~30% filled) with non-flat texture so it is a valid reading
        let mut low_hp = RgbImage {
            width: 120,
            height: 120,
            data: vec![24u8; 120 * 120 * 3],
        };
        for y in 78..120 {
            for x in 0..120 {
                let r = if y % 2 == 0 { 180 } else { 170 };
                low_hp.set_pixel(x, y, [r, 26, 26]);
            }
        }
        let black = RgbImage {
            width: 120,
            height: 120,
            data: vec![0u8; 120 * 120 * 3],
        };

        let mut d = OrbDetector::new(OrbType::Life);
        d.set_rect(Some([0, 0, 120, 120]));
        d.set_moving_average_window(3);

        let mut cap = MockCap {
            frames: vec![
                Ok(low_hp),
                Ok(black.clone()),
                Ok(black),
                Err("BitBlt 失敗".to_string()),
            ],
            idx: 0,
        };
        let mut ctrl = PotionController::new(45.0, 0.25);

        let first = d.read_fill_percent(&mut cap).unwrap();
        assert!(first > 15.0 && first < 45.0);
        assert!(orb_ready_for_trigger(true, true, true, &d));
        assert!(!orb_ready_for_trigger(true, true, false, &d));

        // Next 3 frames are black screens and a capture error -> must NEVER fire!
        let mut invalid_fires = 0usize;
        for step in 1..=3 {
            let val = d.read_fill_percent(&mut cap);
            if orb_ready_for_trigger(true, true, true, &d) {
                if let Some(hp) = val {
                    if ctrl.should_fire_at(hp, step as f64) {
                        invalid_fires += 1;
                    }
                }
            }
        }
        assert_eq!(
            invalid_fires, 0,
            "black screens and capture errors must block triggers immediately on frame 1"
        );
    }
}
