//! POE2 Auto Flask — 暗黑毛玻璃 HUD + 精簡膠囊模式（Mini HUD）+ 原生 Win32 系統列。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod core;
mod services;
mod ui;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{Vec2, ViewportBuilder, ViewportCommand};

use crate::config::{default_config_path, load_config, save_config, AppConfig};
use crate::core::gamepad;
use crate::core::orb_detector::OrbType;
use crate::core::orb_locator::auto_locate_game_orbs;
use crate::core::screen_coords::clamp_overlay_pos;
use crate::services::autostart::{
    acquire_single_instance, activate_existing_instance, is_poe2_running, sync_windows_autostart,
    watch_mode_requested, watch_overlay_action, WatchOverlayAction,
};
use crate::services::hotkey_service::{HotkeyAction, HotkeyBindings, HotkeyService};
use crate::services::tray_service::{
    find_own_window_hwnd, set_native_window_visible, TrayAction, TrayService, TrayState,
};
use crate::services::worker::{PotionWorker, WorkerStatus};
use crate::ui::calibration_window::{
    show_calibration_viewport, CalibrationOutcome, CalibrationSession,
};
use crate::ui::fonts::configure_fonts;
use crate::ui::overlay::{compute_hud_status, render_overlay, target_hud_size};
use crate::ui::settings_window::{show_settings_viewport, SettingsDraft};
use crate::ui::theme::apply_dark_glass_theme;

struct AutoFlaskApp {
    config_path: PathBuf,
    config: AppConfig,
    worker: PotionWorker,
    hotkeys: HotkeyService,
    tray: TrayService,
    overlay_visible: bool,
    settings_draft: Option<SettingsDraft>,
    calibration: Option<CalibrationSession>,
    last_overlay_size: Vec2,
    last_saved_pos: (i32, i32),
    toast: Option<(String, Instant)>,
    watch_mode: bool,
    game_was_running: bool,
    watch_user_hold: bool,
}

impl AutoFlaskApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        config_path: PathBuf,
        config: AppConfig,
        watch_mode: bool,
        overlay_visible: bool,
    ) -> Self {
        configure_fonts(&cc.egui_ctx);
        apply_dark_glass_theme(&cc.egui_ctx);

        let ctx_w = cc.egui_ctx.clone();
        let repaint_worker: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            ctx_w.request_repaint();
        });

        let ctx_h = cc.egui_ctx.clone();
        let repaint_hotkeys: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            ctx_h.request_repaint();
        });

        let ctx_t = cc.egui_ctx.clone();
        let repaint_tray: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            ctx_t.request_repaint();
        });

        gamepad::sync_bridge(&config.heal_key, &config.mana_key);
        let worker = PotionWorker::start(config.clone(), repaint_worker);
        let hotkeys = HotkeyService::start(
            HotkeyBindings {
                heal: config.hotkey_heal_toggle.clone(),
                mana: config.hotkey_mana_toggle.clone(),
                master: config.hotkey_master_toggle.clone(),
            },
            repaint_hotkeys,
        );

        let initial_tray = Self::make_tray_state(&config, overlay_visible, &WorkerStatus::default());
        let tray = TrayService::start(initial_tray, repaint_tray);

        let initial_size = target_hud_size(&config);
        let last_saved_pos = (config.overlay_x, config.overlay_y);

        Self {
            config_path,
            config,
            worker,
            hotkeys,
            tray,
            overlay_visible,
            settings_draft: None,
            calibration: None,
            last_overlay_size: initial_size,
            last_saved_pos,
            toast: None,
            watch_mode,
            game_was_running: overlay_visible && watch_mode,
            watch_user_hold: false,
        }
    }

    fn make_tray_state(cfg: &AppConfig, visible: bool, status: &WorkerStatus) -> TrayState {
        let (_, label, _) = compute_hud_status(cfg, status);
        TrayState {
            overlay_visible: visible,
            mini_hud: cfg.mini_hud,
            heal_enabled: cfg.heal_enabled,
            mana_enabled: cfg.mana_enabled,
            master_enabled: cfg.master_enabled,
            hotkey_heal: cfg.hotkey_heal_toggle.to_ascii_uppercase(),
            hotkey_mana: cfg.hotkey_mana_toggle.to_ascii_uppercase(),
            hotkey_master: cfg.hotkey_master_toggle.to_ascii_uppercase(),
            tooltip: format!("POE2 Auto Flask — {label}"),
        }
    }

    fn sync_tray(&self, status: &WorkerStatus) {
        self.tray
            .sync_state(Self::make_tray_state(&self.config, self.overlay_visible, status));
    }

    fn persist_and_sync(&mut self) {
        self.config.sanitize();
        if let Err(err) = save_config(&self.config, &self.config_path) {
            log::error!("儲存設定失敗: {err}");
        }
        self.worker.apply_config(&self.config);
        gamepad::sync_bridge(&self.config.heal_key, &self.config.mana_key);
        self.hotkeys.update_if_changed(HotkeyBindings {
            heal: self.config.hotkey_heal_toggle.clone(),
            mana: self.config.hotkey_mana_toggle.clone(),
            master: self.config.hotkey_master_toggle.clone(),
        });
        if let Err(err) = sync_windows_autostart(self.config.auto_launch_with_poe2) {
            log::error!("同步 POE2 自動啟動失敗: {err}");
        }
        let st = self.worker.latest_status();
        self.sync_tray(&st);
    }

    fn set_overlay_visible(&mut self, ctx: &egui::Context, visible: bool) {
        self.overlay_visible = visible;
        let hwnd = self.tray.main_hwnd();
        if hwnd != 0 {
            set_native_window_visible(hwnd, visible);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Visible(visible));
        }
        if !visible {
            self.settings_draft = None;
        }
        let st = self.worker.latest_status();
        self.sync_tray(&st);
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_secs(3)));
    }

    fn run_auto_locate(&mut self) {
        let report = auto_locate_game_orbs();
        let mut updated = false;
        if let Some(life) = report.life {
            self.config.life_orb_rect = Some(life.rect);
            self.config.life_orb_rel = Some(life.rel);
            self.config.life_reference_hsv = life.ref_hsv;
            self.config.life_profile_rgb = if life.profile_rgb.len() >= 8 {
                Some(life.profile_rgb)
            } else {
                None
            };
            updated = true;
        }
        if let Some(mana) = report.mana {
            self.config.mana_orb_rect = Some(mana.rect);
            self.config.mana_orb_rel = Some(mana.rel);
            self.config.mana_reference_hsv = mana.ref_hsv;
            self.config.mana_profile_rgb = if mana.profile_rgb.len() >= 8 {
                Some(mana.profile_rgb)
            } else {
                None
            };
            updated = true;
        }
        if updated {
            self.persist_and_sync();
        }
        if let Some(draft) = self.settings_draft.as_mut() {
            draft.locate_feedback = report.message.clone();
        }
        self.show_toast(if updated { "定位完成" } else { "定位失敗" });
    }

    fn start_calibration(&mut self, orb_type: OrbType) {
        let radius = self
            .settings_draft
            .as_ref()
            .map(|d| d.orb_radius_percent)
            .unwrap_or(self.config.orb_radius_percent);
        self.calibration = Some(CalibrationSession::start(orb_type, radius));
    }
}

impl eframe::App for AutoFlaskApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 首次取得主視窗 HWND 交給系統列服務
        if self.tray.main_hwnd() == 0 {
            let hwnd = find_own_window_hwnd("POE2 Auto Flask");
            if hwnd != 0 {
                self.tray.set_main_hwnd(hwnd);
                if !self.overlay_visible {
                    set_native_window_visible(hwnd, false);
                }
            }
        }

        if let Some((_, until)) = &self.toast {
            if Instant::now() >= *until {
                self.toast = None;
            }
        }

        // 1. 處理全域熱鍵事件
        let hk_actions = self.hotkeys.poll_actions();
        if !hk_actions.is_empty() {
            for action in hk_actions {
                match action {
                    HotkeyAction::ToggleHeal => self.config.heal_enabled = !self.config.heal_enabled,
                    HotkeyAction::ToggleMana => self.config.mana_enabled = !self.config.mana_enabled,
                    HotkeyAction::ToggleMaster => {
                        self.config.master_enabled = !self.config.master_enabled
                    }
                }
            }
            self.persist_and_sync();
        }

        // 2. 處理系統列（System Tray）點擊與右鍵選單動作
        let tray_actions = self.tray.poll_actions();
        for action in tray_actions {
            match action {
                TrayAction::ToggleVisibility => {
                    let next = !self.overlay_visible;
                    self.watch_user_hold = next && !self.game_was_running;
                    self.set_overlay_visible(ctx, next);
                }
                TrayAction::ShowOverlay => {
                    self.watch_user_hold = !self.game_was_running;
                    self.set_overlay_visible(ctx, true);
                }
                TrayAction::ToggleMiniHud => {
                    self.config.mini_hud = !self.config.mini_hud;
                    self.watch_user_hold = !self.game_was_running;
                    self.set_overlay_visible(ctx, true);
                    self.persist_and_sync();
                }
                TrayAction::ToggleHeal => {
                    self.config.heal_enabled = !self.config.heal_enabled;
                    self.persist_and_sync();
                }
                TrayAction::ToggleMana => {
                    self.config.mana_enabled = !self.config.mana_enabled;
                    self.persist_and_sync();
                }
                TrayAction::ToggleMaster => {
                    self.config.master_enabled = !self.config.master_enabled;
                    self.persist_and_sync();
                }
                TrayAction::AutoLocate => {
                    self.run_auto_locate();
                }
                TrayAction::OpenSettings => {
                    self.watch_user_hold = !self.game_was_running;
                    self.set_overlay_visible(ctx, true);
                    if self.settings_draft.is_none() {
                        self.settings_draft = Some(SettingsDraft::from_config(&self.config));
                    }
                }
                TrayAction::Quit => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        // 3. 追蹤拖曳後的主視窗座標
        if self.overlay_visible && !ctx.input(|i| i.pointer.primary_down()) {
            if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
                let pos = (outer.min.x.round() as i32, outer.min.y.round() as i32);
                if (pos.0 - self.last_saved_pos.0).abs() > 2
                    || (pos.1 - self.last_saved_pos.1).abs() > 2
                {
                    self.last_saved_pos = pos;
                    self.config.overlay_x = pos.0;
                    self.config.overlay_y = pos.1;
                    let _ = save_config(&self.config, &self.config_path);
                }
            }
        }

        // 3.5 背景待命：偵測到 POE2 再開浮層，遊戲結束後收回系統列
        if self.watch_mode && self.config.auto_launch_with_poe2 {
            let game_running = is_poe2_running();
            if game_running {
                self.watch_user_hold = false;
            }
            match watch_overlay_action(
                game_running,
                self.game_was_running,
                self.overlay_visible,
                self.watch_user_hold,
            ) {
                WatchOverlayAction::Show => self.set_overlay_visible(ctx, true),
                WatchOverlayAction::Hide => self.set_overlay_visible(ctx, false),
                WatchOverlayAction::None => {
                    if !self.overlay_visible {
                        let hwnd = self.tray.main_hwnd();
                        if hwnd != 0 {
                            set_native_window_visible(hwnd, false);
                        } else {
                            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                        }
                    }
                }
            }
            self.game_was_running = game_running;
            ctx.request_repaint_after(Duration::from_millis(800));
        }

        // 4. 取得最新狀態並同步系統列 Tooltip
        let status = self.worker.latest_status();
        self.sync_tray(&status);

        // 5. 繪製主浮層（Full HUD 或 Mini HUD 精簡膠囊）
        let toast_ref = self.toast.as_ref().map(|(m, _)| m.as_str());
        let events = render_overlay(
            ctx,
            &self.config,
            &status,
            toast_ref,
            &mut self.last_overlay_size,
        );

        let mut cfg_dirty = false;
        if events.toggle_heal {
            self.config.heal_enabled = !self.config.heal_enabled;
            cfg_dirty = true;
        }
        if events.toggle_mana {
            self.config.mana_enabled = !self.config.mana_enabled;
            cfg_dirty = true;
        }
        if events.toggle_master {
            self.config.master_enabled = !self.config.master_enabled;
            cfg_dirty = true;
        }
        if events.toggle_only_combat_zone {
            self.config.only_in_combat_zone = !self.config.only_in_combat_zone;
            if let Some(d) = self.settings_draft.as_mut() {
                d.only_in_combat_zone = self.config.only_in_combat_zone;
            }
            cfg_dirty = true;
        }
        if events.toggle_show_map_stats {
            self.config.show_map_stats = !self.config.show_map_stats;
            if let Some(d) = self.settings_draft.as_mut() {
                d.show_map_stats = self.config.show_map_stats;
            }
            cfg_dirty = true;
        }
        if events.toggle_mini_hud {
            self.config.mini_hud = !self.config.mini_hud;
            cfg_dirty = true;
        }
        if let Some(tab) = events.set_overlay_tab {
            if self.config.overlay_tab != tab {
                self.config.overlay_tab = tab;
                cfg_dirty = true;
            }
        }
        if let Some(preset) = events.set_tablet_regex_preset {
            if self.config.tablet_regex_preset != preset {
                self.config.tablet_regex_preset = preset;
                if let Some(d) = self.settings_draft.as_mut() {
                    d.tablet_regex_preset = self.config.tablet_regex_preset.clone();
                }
                cfg_dirty = true;
            }
        }
        if let Some(regex) = events.copy_tablet_regex {
            ctx.copy_text(regex);
            self.show_toast("已複製正則");
        }
        if let Some(t) = events.new_heal_threshold {
            self.config.heal_threshold = t.clamp(10, 90);
            if let Some(d) = self.settings_draft.as_mut() {
                d.heal_threshold = self.config.heal_threshold;
            }
            cfg_dirty = true;
        }
        if let Some(t) = events.new_mana_threshold {
            self.config.mana_threshold = t.clamp(10, 90);
            if let Some(d) = self.settings_draft.as_mut() {
                d.mana_threshold = self.config.mana_threshold;
            }
            cfg_dirty = true;
        }
        if cfg_dirty {
            self.persist_and_sync();
        }

        if events.minimize_to_tray {
            self.set_overlay_visible(ctx, false);
        }
        if events.open_settings && self.settings_draft.is_none() {
            self.settings_draft = Some(SettingsDraft::from_config(&self.config));
        }
        if events.auto_locate {
            self.run_auto_locate();
        }
        if events.calibrate_life {
            self.start_calibration(OrbType::Life);
        }
        if events.calibrate_mana {
            self.start_calibration(OrbType::Mana);
        }
        if events.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        // 6. 偏好設定視窗（校正中暫時隱藏）
        if self.calibration.is_none() {
            if let Some(mut draft) = self.settings_draft.take() {
                let outcome = show_settings_viewport(ctx, &self.config, &status, &mut draft);
                if outcome.save {
                    draft.apply_to(&mut self.config);
                    if !self.config.enable_tablet_regex {
                        self.config.overlay_tab = crate::config::OverlayTab::Flask;
                    }
                    self.persist_and_sync();
                }
                if !outcome.close {
                    self.settings_draft = Some(draft);
                }
                if outcome.auto_locate {
                    self.run_auto_locate();
                }
                if outcome.calibrate_life {
                    self.start_calibration(OrbType::Life);
                }
                if outcome.calibrate_mana {
                    self.start_calibration(OrbType::Mana);
                }
            }
        }

        // 7. 全螢幕球體校正覆蓋層
        if let Some(mut session) = self.calibration.take() {
            match show_calibration_viewport(ctx, &mut session) {
                CalibrationOutcome::Running => {
                    self.calibration = Some(session);
                }
                CalibrationOutcome::Cancelled => {}
                CalibrationOutcome::Confirmed(result) => {
                    let orb_name = match result.orb_type {
                        OrbType::Life => {
                            self.config.life_orb_rect = Some(result.rect);
                            self.config.life_orb_rel = result.rel;
                            self.config.life_reference_hsv = result.reference_hsv;
                            self.config.life_profile_rgb = result.profile_rgb;
                            "生命球"
                        }
                        OrbType::Mana => {
                            self.config.mana_orb_rect = Some(result.rect);
                            self.config.mana_orb_rel = result.rel;
                            self.config.mana_reference_hsv = result.reference_hsv;
                            self.config.mana_profile_rgb = result.profile_rgb;
                            "魔力球"
                        }
                    };
                    self.config.orb_radius_percent = result.radius_percent;
                    if let Some(draft) = self.settings_draft.as_mut() {
                        draft.orb_radius_percent = result.radius_percent;
                        draft.locate_feedback = format!("已完成{orb_name}校正並記錄色彩曲線");
                    }
                    self.persist_and_sync();
                    self.show_toast(format!("{orb_name}已校正"));
                }
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.worker.stop();
        self.hotkeys.stop();
        self.tray.stop();
        gamepad::stop_bridge();
        let _ = save_config(&self.config, &self.config_path);
    }
}

/// 視窗圖示（64x64 RGBA，由 assets/app.ico 同源產生）。
fn app_icon_data() -> egui::IconData {
    const SIZE: u32 = 64;
    static RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");
    egui::IconData {
        rgba: RGBA.to_vec(),
        width: SIZE,
        height: SIZE,
    }
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let watch_mode = watch_mode_requested();
    if !acquire_single_instance() {
        if !watch_mode {
            activate_existing_instance();
        }
        return Ok(());
    }

    let config_path = default_config_path();
    let config = load_config(&config_path);
    if let Err(err) = sync_windows_autostart(config.auto_launch_with_poe2) {
        log::error!("同步 POE2 自動啟動失敗: {err}");
    }

    let watch_mode = watch_mode && config.auto_launch_with_poe2;
    let overlay_visible = !watch_mode || is_poe2_running();
    let init_size = target_hud_size(&config);
    let (init_w, init_h) = (init_size.x, init_size.y);
    let (ox, oy) = clamp_overlay_pos(
        config.overlay_x,
        config.overlay_y,
        init_w as i32,
        init_h as i32,
    );

    let viewport = ViewportBuilder::default()
        .with_title("POE2 Auto Flask")
        .with_inner_size([init_w, init_h])
        .with_position([ox as f32, oy as f32])
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_visible(overlay_visible)
        .with_icon(Arc::new(app_icon_data()));

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "POE2 Auto Flask",
        options,
        Box::new(move |cc| {
            Ok(Box::new(AutoFlaskApp::new(
                cc,
                config_path,
                config,
                watch_mode,
                overlay_visible,
            )))
        }),
    )
}
