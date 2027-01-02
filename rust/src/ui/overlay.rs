//! 精簡毛玻璃 2.0（風格 3）主浮層（Full HUD）與單行水平 Mini HUD 渲染。

use std::time::Instant;

use egui::{
    Align, Align2, CentralPanel, Color32, Context, CornerRadius, FontId, Frame, Layout, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportCommand,
};

use crate::config::{AppConfig, OverlayTab};
use crate::services::worker::WorkerStatus;
use crate::services::zone_watcher::{format_duration_mmss, ZoneKind};
use crate::ui::tablet_regex_panel::{
    is_mini_regex_picker_open, paint_overlay_tabs, render_mini_regex_controls,
    render_mini_regex_picker, render_tablet_regex_panel,
};
use crate::ui::theme::{
    css_rgba, header_vector_button, paint_dark_glass_window, paint_glow_switch,
    paint_interactive_glow_bar, paint_resource_card_bg, paint_status_pill, with_alpha,
    HeaderIconKind, HudStatusKind, ACCENT_HP, ACCENT_HP_SOFT, ACCENT_MP, ACCENT_MP_SOFT,
    BORDER_WINDOW, DIVIDER_LINE, STATUS_ACTIVE, STATUS_IDLE, STATUS_IDLE_TEXT, STATUS_PAUSED,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub const FULL_HUD_WIDTH: f32 = 384.0;
pub const FULL_HUD_HEIGHT: f32 = 278.0;
pub const FULL_HUD_STATS_HEIGHT: f32 = 310.0;
pub const FULL_HUD_TAB_EXTRA: f32 = 34.0;
pub const FULL_HUD_REGEX_HEIGHT: f32 = 216.0;

pub const MINI_HUD_WIDTH: f32 = 264.0;
pub const MINI_HUD_STATS_WIDTH: f32 = 352.0;
pub const MINI_HUD_HEIGHT: f32 = 52.0;
pub const MINI_HUD_REGEX_WIDTH: f32 = 348.0;
pub const MINI_HUD_REGEX_STATS_WIDTH: f32 = 436.0;
pub const MINI_HUD_REGEX_PICKER_HEIGHT: f32 = 148.0;

pub fn target_hud_size(cfg: &AppConfig) -> Vec2 {
    target_hud_size_ex(cfg, false)
}

pub fn target_hud_size_ex(cfg: &AppConfig, mini_regex_picker_open: bool) -> Vec2 {
    let regex_on = cfg.enable_tablet_regex;
    if cfg.mini_hud {
        let width = match (cfg.show_map_stats, regex_on) {
            (true, true) => MINI_HUD_REGEX_STATS_WIDTH,
            (false, true) => MINI_HUD_REGEX_WIDTH,
            (true, false) => MINI_HUD_STATS_WIDTH,
            (false, false) => MINI_HUD_WIDTH,
        };
        let height = if regex_on && mini_regex_picker_open {
            MINI_HUD_REGEX_PICKER_HEIGHT
        } else {
            MINI_HUD_HEIGHT
        };
        Vec2::new(width, height)
    } else if regex_on && cfg.overlay_tab == OverlayTab::TabletRegex {
        Vec2::new(FULL_HUD_WIDTH, FULL_HUD_REGEX_HEIGHT)
    } else {
        let extra = if regex_on { FULL_HUD_TAB_EXTRA } else { 0.0 };
        Vec2::new(
            FULL_HUD_WIDTH,
            if cfg.show_map_stats {
                FULL_HUD_STATS_HEIGHT
            } else {
                FULL_HUD_HEIGHT
            } + extra,
        )
    }
}

#[derive(Debug, Default)]
pub struct OverlayEvents {
    pub toggle_heal: bool,
    pub toggle_mana: bool,
    pub toggle_master: bool,
    pub toggle_only_combat_zone: bool,
    pub toggle_show_map_stats: bool,
    pub toggle_mini_hud: bool,
    pub minimize_to_tray: bool,
    pub new_heal_threshold: Option<i32>,
    pub new_mana_threshold: Option<i32>,
    pub open_settings: bool,
    pub auto_locate: bool,
    pub calibrate_life: bool,
    pub calibrate_mana: bool,
    pub quit: bool,
    pub set_overlay_tab: Option<OverlayTab>,
    pub set_tablet_regex_preset: Option<String>,
    pub copy_tablet_regex: Option<String>,
}

fn flash_strength(last_fire: Option<Instant>) -> f32 {
    let Some(t) = last_fire else {
        return 0.0;
    };
    let ms = t.elapsed().as_secs_f32() * 1000.0;
    if ms >= 250.0 {
        0.0
    } else {
        (1.0 - ms / 250.0).clamp(0.0, 1.0)
    }
}

pub fn compute_hud_status(cfg: &AppConfig, status: &WorkerStatus) -> (HudStatusKind, String, String) {
    let hk_master = cfg.hotkey_master_toggle.to_ascii_uppercase();
    if !cfg.master_enabled {
        (
            HudStatusKind::Paused,
            format!("已暫停 ({hk_master})"),
            format!("全域暫停中 · 按 {hk_master} 恢復"),
        )
    } else if status.blocked {
        let label = if status.message.contains("等待進入") {
            "待命中".to_string()
        } else if status.is_loading {
            "載入中".to_string()
        } else if cfg.only_in_combat_zone && !status.zone_kind.is_combat() {
            match status.zone_kind {
                ZoneKind::Hideout => "藏身處".to_string(),
                ZoneKind::Town => "城鎮中".to_string(),
                ZoneKind::Menu => "選角中".to_string(),
                ZoneKind::Unknown => "待偵測".to_string(),
                ZoneKind::Combat => unreachable!(),
            }
        } else if status.message.contains("定位") || status.message.contains("校正") {
            "需校正".to_string()
        } else {
            "偵測異常".to_string()
        };
        let tip = if status.message.is_empty() {
            "等待進入 POE2 遊戲畫面".to_string()
        } else {
            status.message.clone()
        };
        (HudStatusKind::Idle, label, tip)
    } else if status.game_active && (status.hp.is_some() || status.mp.is_some()) {
        let (label, tip) = if cfg.only_in_combat_zone && !status.zone_name.is_empty() {
            (
                "刷圖中".to_string(),
                format!("即時監控中 · {}", status.zone_name),
            )
        } else {
            (
                "監控中".to_string(),
                "即時監控 POE2 生命球與魔力球".to_string(),
            )
        };
        (HudStatusKind::Active, label, tip)
    } else {
        (
            HudStatusKind::Idle,
            "待命中".to_string(),
            "等待進入 POE2 視窗或偵測球體".to_string(),
        )
    }
}

pub fn render_overlay(
    ctx: &Context,
    cfg: &AppConfig,
    status: &WorkerStatus,
    toast_msg: Option<&str>,
    last_size: &mut Vec2,
) -> OverlayEvents {
    let picker_open =
        cfg.mini_hud && cfg.enable_tablet_regex && is_mini_regex_picker_open(ctx);
    let target_size = target_hud_size_ex(cfg, picker_open);
    if (*last_size - target_size).length_sq() > 1.0 {
        *last_size = target_size;
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(target_size));
    }

    let (status_kind, status_label, status_tip) = compute_hud_status(cfg, status);
    let heal_flash = flash_strength(status.last_heal_fire);
    let mana_flash = flash_strength(status.last_mana_fire);
    let time_sec = ctx.input(|i| i.time);

    if status_kind == HudStatusKind::Active || heal_flash > 0.0 || mana_flash > 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    if cfg.mini_hud {
        render_mini_capsule(
            ctx,
            cfg,
            status,
            toast_msg,
            status_kind,
            &status_tip,
            heal_flash,
            mana_flash,
            time_sec,
        )
    } else {
        render_full_hud(
            ctx,
            cfg,
            status,
            toast_msg,
            status_kind,
            &status_label,
            &status_tip,
            heal_flash,
            mana_flash,
            time_sec,
        )
    }
}

fn attach_context_menu(resp: &egui::Response, cfg: &AppConfig, events: &mut OverlayEvents) {
    resp.context_menu(|ui| {
        let mini_txt = if cfg.mini_hud {
            "展開完整 HUD"
        } else {
            "切換精簡膠囊模式 (Mini HUD)"
        };
        if ui.button(mini_txt).clicked() {
            events.toggle_mini_hud = true;
            ui.close_menu();
        }
        if ui.button("最小化至系統列").clicked() {
            events.minimize_to_tray = true;
            ui.close_menu();
        }
        let zone_txt = if cfg.only_in_combat_zone {
            "✓ 僅刷圖／戰鬥地圖啟用"
        } else {
            "  僅刷圖／戰鬥地圖啟用"
        };
        if ui.button(zone_txt).clicked() {
            events.toggle_only_combat_zone = true;
            ui.close_menu();
        }
        let stats_txt = if cfg.show_map_stats {
            "✓ 顯示本張圖計時／今日刷圖數"
        } else {
            "  顯示本張圖計時／今日刷圖數"
        };
        if ui.button(stats_txt).clicked() {
            events.toggle_show_map_stats = true;
            ui.close_menu();
        }
        ui.separator();
        if ui.button("一鍵自動定位球體").clicked() {
            events.auto_locate = true;
            ui.close_menu();
        }
        if ui.button("手動校正生命球").clicked() {
            events.calibrate_life = true;
            ui.close_menu();
        }
        if ui.button("手動校正魔力球").clicked() {
            events.calibrate_mana = true;
            ui.close_menu();
        }
        ui.separator();
        let pause_txt = if cfg.master_enabled {
            format!("暫停監控 ({})", cfg.hotkey_master_toggle.to_ascii_uppercase())
        } else {
            format!("恢復監控 ({})", cfg.hotkey_master_toggle.to_ascii_uppercase())
        };
        if ui.button(pause_txt).clicked() {
            events.toggle_master = true;
            ui.close_menu();
        }
        if ui.button("偏好設定").clicked() {
            events.open_settings = true;
            ui.close_menu();
        }
        ui.separator();
        if ui.button("結束程式").clicked() {
            events.quit = true;
            ui.close_menu();
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_full_hud(
    ctx: &Context,
    cfg: &AppConfig,
    status: &WorkerStatus,
    toast_msg: Option<&str>,
    status_kind: HudStatusKind,
    status_label: &str,
    status_tip: &str,
    heal_flash: f32,
    mana_flash: f32,
    time_sec: f64,
) -> OverlayEvents {
    let mut events = OverlayEvents::default();

    CentralPanel::default()
        .frame(Frame::NONE.fill(Color32::TRANSPARENT))
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect().shrink(2.0);
            paint_dark_glass_window(ui.painter(), panel_rect, 16, false);

            let bg_resp = ui.interact(
                panel_rect,
                egui::Id::new("hud_drag_area"),
                Sense::click_and_drag(),
            );
            if bg_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            attach_context_menu(&bg_resp, cfg, &mut events);

            let inner = panel_rect.shrink2(Vec2::new(16.0, 14.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                // --- 頂部標題列 ---
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 28.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(RichText::new("POE2").size(15.5).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new("Auto Flask").size(12.5).color(TEXT_SECONDARY));

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if header_vector_button(ui, HeaderIconKind::Close, "關閉程式") {
                                events.quit = true;
                            }
                            let hk_h = cfg.hotkey_heal_toggle.to_ascii_uppercase();
                            let hk_m = cfg.hotkey_mana_toggle.to_ascii_uppercase();
                            let hk_p = cfg.hotkey_master_toggle.to_ascii_uppercase();
                            if header_vector_button(
                                ui,
                                HeaderIconKind::Settings,
                                &format!("偏好設定 · 右鍵選單 · {hk_h}/{hk_m} 開關 · {hk_p} 暫停"),
                            ) {
                                events.open_settings = true;
                            }
                            if header_vector_button(
                                ui,
                                HeaderIconKind::MinimizeTray,
                                "最小化至系統列（背景持續運行）",
                            ) {
                                events.minimize_to_tray = true;
                            }
                            if header_vector_button(
                                ui,
                                HeaderIconKind::CollapseMini,
                                "精簡膠囊模式 (Mini HUD)",
                            ) {
                                events.toggle_mini_hud = true;
                            }

                            ui.add_space(4.0);
                            let pill_label = toast_msg.unwrap_or(status_label);
                            paint_status_pill(ui, status_kind, pill_label, status_tip, time_sec);
                        });
                    },
                );

                ui.add_space(12.0);

                if cfg.enable_tablet_regex {
                    if let Some(tab) = paint_overlay_tabs(ui, cfg.overlay_tab) {
                        events.set_overlay_tab = Some(tab);
                    }
                    ui.add_space(10.0);
                }

                if cfg.enable_tablet_regex && cfg.overlay_tab == OverlayTab::TabletRegex {
                    let regex_events = render_tablet_regex_panel(
                        ui,
                        &cfg.tablet_regex_preset,
                        ui.available_height(),
                    );
                    if regex_events.set_preset.is_some() {
                        events.set_tablet_regex_preset = regex_events.set_preset;
                    }
                    if regex_events.copy_regex.is_some() {
                        events.copy_tablet_regex = regex_events.copy_regex;
                    }
                    return;
                }

                let master_opacity = if cfg.master_enabled { 1.0_f32 } else { 0.58_f32 };
                let life_calibrated = cfg.life_orb_rect.is_some() || cfg.life_orb_rel.is_some();
                let mana_calibrated = cfg.mana_orb_rect.is_some() || cfg.mana_orb_rel.is_some();

                // --- HP 卡片（左側 4px 玫瑰紅色條 + 極淡漸層） ---
                let hp_res = render_resource_card(
                    ui,
                    "hp_card",
                    "HP 生命",
                    status.hp,
                    if life_calibrated { "NO SIGNAL" } else { "等待校正" },
                    cfg.heal_threshold,
                    cfg.heal_enabled,
                    &cfg.hotkey_heal_toggle.to_ascii_uppercase(),
                    ACCENT_HP,
                    ACCENT_HP_SOFT,
                    master_opacity,
                    heal_flash,
                );
                if hp_res.toggled {
                    events.toggle_heal = true;
                }
                if let Some(t) = hp_res.new_threshold {
                    events.new_heal_threshold = Some(t);
                }

                ui.add_space(10.0);

                // --- MP 卡片（左側 4px 科技藍色條 + 極淡漸層） ---
                let mp_res = render_resource_card(
                    ui,
                    "mp_card",
                    "MP 魔力",
                    status.mp,
                    if mana_calibrated { "NO SIGNAL" } else { "等待校正" },
                    cfg.mana_threshold,
                    cfg.mana_enabled,
                    &cfg.hotkey_mana_toggle.to_ascii_uppercase(),
                    ACCENT_MP,
                    ACCENT_MP_SOFT,
                    master_opacity,
                    mana_flash,
                );
                if mp_res.toggled {
                    events.toggle_mana = true;
                }
                if let Some(t) = mp_res.new_threshold {
                    events.new_mana_threshold = Some(t);
                }

                // --- 簡潔底部統計列（border-t border-white/10） ---
                if cfg.show_map_stats {
                    ui.add_space(12.0);
                    render_full_map_stats_footer(ui, status);
                }
            });
        });

    events
}

fn render_full_map_stats_footer(ui: &mut Ui, status: &WorkerStatus) {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
    let p = ui.painter();

    // 頂部 1px 淡白分隔線
    p.line_segment(
        [Pos2::new(rect.left(), rect.top()), Pos2::new(rect.right(), rect.top())],
        Stroke::new(1.0_f32, DIVIDER_LINE),
    );

    let cy = rect.top() + 13.5;
    let in_combat = status.zone_kind.is_combat() && !status.is_loading;

    let left_text = match status.current_map_elapsed_secs {
        Some(secs) => {
            let mmss = format_duration_mmss(secs);
            if status.zone_kind.is_combat() {
                if !status.zone_name.is_empty() {
                    format!("本圖 {mmss}  ·  {}", status.zone_name)
                } else {
                    format!("本圖 {mmss}")
                }
            } else {
                format!("上圖 {mmss}")
            }
        }
        None => "本圖 --:--".to_string(),
    };

    p.text(
        Pos2::new(rect.left() + 2.0, cy),
        Align2::LEFT_CENTER,
        left_text,
        FontId::monospace(11.5),
        if in_combat { TEXT_PRIMARY } else { TEXT_SECONDARY },
    );
    p.text(
        Pos2::new(rect.right() - 2.0, cy),
        Align2::RIGHT_CENTER,
        format!("今日 {} 張", status.today_map_count),
        FontId::monospace(11.5),
        TEXT_SECONDARY,
    );

    resp.on_hover_text(format!(
        "目前區域：{}\n今日不重複刷圖：{} 張（同張圖回藏身處不重複計數、計時自動暫停與續計）",
        if status.zone_name.is_empty() {
            "未知"
        } else {
            status.zone_name.as_str()
        },
        status.today_map_count
    ));
}

struct CardAction {
    toggled: bool,
    new_threshold: Option<i32>,
}

#[allow(clippy::too_many_arguments)]
fn render_resource_card(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    value: Option<f64>,
    empty_label: &str,
    threshold: i32,
    enabled: bool,
    hotkey: &str,
    accent: Color32,
    soft_label_color: Color32,
    master_opacity: f32,
    flash_strength: f32,
) -> CardAction {
    let mut action = CardAction {
        toggled: false,
        new_threshold: None,
    };

    let card_opacity = master_opacity * if enabled { 1.0_f32 } else { 0.48_f32 };
    let card_h = 94.0_f32;
    let (card_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), card_h), Sense::hover());

    paint_resource_card_bg(
        ui.painter(),
        card_rect,
        accent,
        enabled,
        card_opacity,
        flash_strength,
    );

    // 左側多留 4px 避開 4px 語意色條（使用 new_child 獨立繪製，不更動父層 cursor 位置）
    let inner = Rect::from_min_max(
        Pos2::new(card_rect.left() + 16.0, card_rect.top() + 10.0),
        Pos2::new(card_rect.right() - 12.0, card_rect.bottom() - 10.0),
    );
    let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    let ui = &mut child_ui;
    {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

        // 上半部：左（小標題 + 粗體數值或空值狀態），右（< 門檻 + Toggle + 熱鍵）
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 48.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let label_col = if enabled {
                        with_alpha(soft_label_color, card_opacity)
                    } else {
                        with_alpha(TEXT_SECONDARY, card_opacity)
                    };
                    ui.label(RichText::new(title).size(11.5).strong().color(label_col));

                    match value {
                        Some(v) => {
                            let pct_str = format!("{:.0}%", v.clamp(0.0, 100.0));
                            ui.label(
                                RichText::new(pct_str)
                                    .size(22.0)
                                    .strong()
                                    .color(with_alpha(TEXT_PRIMARY, card_opacity)),
                            );
                        }
                        None => {
                            ui.label(
                                RichText::new(empty_label)
                                    .size(13.5)
                                    .strong()
                                    .color(with_alpha(STATUS_IDLE_TEXT, card_opacity)),
                            );
                        }
                    }
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new(hotkey)
                            .size(11.5)
                            .monospace()
                            .color(with_alpha(TEXT_SECONDARY, card_opacity)),
                    );
                    if paint_glow_switch(ui, enabled, accent, card_opacity) {
                        action.toggled = true;
                    }
                    ui.label(
                        RichText::new(format!("< {threshold}%"))
                            .size(12.0)
                            .monospace()
                            .color(with_alpha(TEXT_SECONDARY, card_opacity)),
                    );
                });
            },
        );

        ui.add_space(6.0);

        // 下半部：可拖曳門檻進度條
        let frac = value.map(|v| (v / 100.0) as f32).unwrap_or(0.0);
        if let Some(next_t) = paint_interactive_glow_bar(
            ui,
            egui::Id::new(id_salt).with("bar"),
            frac,
            threshold,
            accent,
            enabled,
            card_opacity,
            true,
        ) {
            action.new_threshold = Some(next_t);
        }
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn render_mini_capsule(
    ctx: &Context,
    cfg: &AppConfig,
    status: &WorkerStatus,
    toast_msg: Option<&str>,
    status_kind: HudStatusKind,
    status_tip: &str,
    heal_flash: f32,
    mana_flash: f32,
    time_sec: f64,
) -> OverlayEvents {
    let mut events = OverlayEvents::default();

    CentralPanel::default()
        .frame(Frame::NONE.fill(Color32::TRANSPARENT))
        .show(ctx, |ui| {
            let capsule_rect = ui.max_rect().shrink(2.0);
            let cr = CornerRadius::same(16);
            let painter = ui.painter();

            // 精簡毛玻璃 2.0 均勻外殼（無上下亮度斷層）
            paint_dark_glass_window(painter, capsule_rect, 16, false);

            // 補水觸發瞬間外框閃光
            if heal_flash > 0.02 || mana_flash > 0.02 {
                let (c, s) = if heal_flash >= mana_flash {
                    (ACCENT_HP, heal_flash)
                } else {
                    (ACCENT_MP, mana_flash)
                };
                painter.rect_stroke(
                    capsule_rect,
                    cr,
                    Stroke::new(1.5_f32, css_rgba(c.r(), c.g(), c.b(), (220.0 * s) as u8)),
                    StrokeKind::Inside,
                );
            } else {
                painter.rect_stroke(
                    capsule_rect,
                    cr,
                    Stroke::new(1.0_f32, BORDER_WINDOW),
                    StrokeKind::Inside,
                );
            }

            let bg_resp = ui.interact(
                capsule_rect,
                egui::Id::new("mini_hud_drag"),
                Sense::click_and_drag(),
            );
            if bg_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            attach_context_menu(&bg_resp, cfg, &mut events);

            let inner = capsule_rect.shrink2(Vec2::new(12.0, 8.0));
            let master_op = if cfg.master_enabled { 1.0_f32 } else { 0.55_f32 };
            let life_calibrated = cfg.life_orb_rect.is_some() || cfg.life_orb_rel.is_some();
            let mana_calibrated = cfg.mana_orb_rect.is_some() || cfg.mana_orb_rel.is_some();

            // 風格 3 單行：狀態點 | 雙細條 | 統計 | 正則晶片／複製圖示 | 展開
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let picker_open = cfg.enable_tablet_regex && is_mini_regex_picker_open(ui.ctx());
                let top_h = if picker_open { 36.0 } else { inner.height() };
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), top_h),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;

                    // 左側狀態點
                    let dot_color = match status_kind {
                        HudStatusKind::Active => STATUS_ACTIVE,
                        HudStatusKind::Idle => STATUS_IDLE,
                        HudStatusKind::Paused => STATUS_PAUSED,
                    };
                    let (dot_r, dot_resp) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    if status_kind == HudStatusKind::Active {
                        let pulse = ((time_sec * 3.0).sin() * 0.5 + 0.5) as f32;
                        ui.painter().circle_filled(
                            dot_r.center(),
                            3.4 + pulse * 2.4,
                            css_rgba(
                                dot_color.r(),
                                dot_color.g(),
                                dot_color.b(),
                                (65.0 + pulse * 70.0) as u8,
                            ),
                        );
                    }
                    ui.painter().circle_filled(dot_r.center(), 3.6, dot_color);
                    dot_resp.on_hover_text(status_tip);

                    // 中間雙細條（計算扣除右側統計、正則圖示與展開按鈕的寬度）
                    let mut right_reserve = if cfg.show_map_stats { 114.0 } else { 32.0 };
                    if cfg.enable_tablet_regex {
                        right_reserve += 54.0;
                    }
                    let bars_w = (ui.available_width() - right_reserve).max(96.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(bars_w, top_h),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            render_mini_bar_line(
                                ui,
                                status.hp,
                                if life_calibrated { "NO SIG" } else { "待校正" },
                                cfg.heal_threshold,
                                ACCENT_HP,
                                cfg.heal_enabled,
                                master_op,
                            );
                            render_mini_bar_line(
                                ui,
                                status.mp,
                                if mana_calibrated { "NO SIG" } else { "待校正" },
                                cfg.mana_threshold,
                                ACCENT_MP,
                                cfg.mana_enabled,
                                master_op,
                            );
                        },
                    );

                    // 右側：垂直分隔線 + 合併統計（今日張數 · 本圖計時）
                    if cfg.show_map_stats {
                        let (sep_r, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, top_h - 4.0), Sense::hover());
                        ui.painter().line_segment(
                            [sep_r.center_top(), sep_r.center_bottom()],
                            Stroke::new(1.0_f32, DIVIDER_LINE),
                        );

                        let mmss = status
                            .current_map_elapsed_secs
                            .map(format_duration_mmss)
                            .unwrap_or_else(|| "--:--".to_string());
                        let stats_str = format!("{} · {mmss}", status.today_map_count);
                        let in_combat = status.zone_kind.is_combat() && !status.is_loading;
                        let lbl = ui.label(
                            RichText::new(stats_str)
                                .size(11.0)
                                .monospace()
                                .color(if in_combat { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                        );
                        lbl.on_hover_text(format!(
                            "今日 {} 張 · {}（{}）",
                            status.today_map_count,
                            if status.zone_kind.is_combat() { "本圖" } else { "上圖" },
                            if status.zone_name.is_empty() {
                                "未知"
                            } else {
                                status.zone_name.as_str()
                            }
                        ));
                    }

                    if cfg.enable_tablet_regex {
                        let regex_events = render_mini_regex_controls(
                            ui,
                            &cfg.tablet_regex_preset,
                            toast_msg,
                        );
                        if regex_events.set_preset.is_some() {
                            events.set_tablet_regex_preset = regex_events.set_preset;
                        }
                        if regex_events.copy_regex.is_some() {
                            events.copy_tablet_regex = regex_events.copy_regex;
                        }
                    }

                    // 最右側：淺玻璃展開按鈕
                    if header_vector_button(ui, HeaderIconKind::ExpandFull, "展開完整 HUD") {
                        events.toggle_mini_hud = true;
                    }
                    },
                );

                if picker_open {
                    let picker_events = render_mini_regex_picker(ui, &cfg.tablet_regex_preset);
                    if picker_events.set_preset.is_some() {
                        events.set_tablet_regex_preset = picker_events.set_preset;
                    }
                    if picker_events.copy_regex.is_some() {
                        events.copy_tablet_regex = picker_events.copy_regex;
                    }
                }
            });
        });

    events
}

fn render_mini_bar_line(
    ui: &mut Ui,
    value: Option<f64>,
    empty_label: &str,
    threshold: i32,
    accent: Color32,
    enabled: bool,
    master_op: f32,
) {
    let op = master_op * if enabled { 1.0 } else { 0.45 };
    let (row_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 14.0), Sense::hover());
    let p = ui.painter();

    let text_w = 42.0_f32;
    let bar_w = (row_rect.width() - text_w - 6.0).max(40.0);
    let track = Rect::from_min_size(
        Pos2::new(row_rect.left(), row_rect.center().y - 3.0),
        Vec2::new(bar_w, 6.0),
    );
    let cr = CornerRadius::same(3);

    p.rect_filled(
        track,
        cr,
        css_rgba(255, 255, 255, (32.0 * op) as u8),
    );

    let frac = value.map(|v| (v / 100.0) as f32).unwrap_or(0.0).clamp(0.0, 1.0);
    if frac > 0.005 {
        let fw = (track.width() * frac).max(4.0).min(track.width());
        let fill_rect = Rect::from_min_size(track.min, Vec2::new(fw, 6.0));
        let col = if enabled {
            with_alpha(accent, op)
        } else {
            with_alpha(TEXT_MUTED, op)
        };
        p.rect_filled(fill_rect, cr, col);
    }

    // 2px 白色門檻刻度
    let tx = track.left() + track.width() * (threshold as f32 / 100.0).clamp(0.10, 0.90);
    p.rect_filled(
        Rect::from_center_size(Pos2::new(tx, row_rect.center().y), Vec2::new(2.0, 10.0)),
        CornerRadius::ZERO,
        css_rgba(248, 250, 252, (235.0 * op) as u8),
    );

    let (txt, col) = match value {
        Some(v) => (
            format!("{:.0}%", v.clamp(0.0, 100.0)),
            with_alpha(TEXT_PRIMARY, op),
        ),
        None => (empty_label.to_string(), with_alpha(STATUS_IDLE_TEXT, op)),
    };
    p.text(
        Pos2::new(row_rect.right(), row_rect.center().y),
        Align2::RIGHT_CENTER,
        txt,
        FontId::monospace(10.5),
        col,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OverlayTab;

    #[test]
    fn hud_size_grows_for_regex_tab_and_mini_picker() {
        let mut cfg = AppConfig::default();
        cfg.enable_tablet_regex = false;
        cfg.show_map_stats = false;
        cfg.mini_hud = false;
        assert_eq!(target_hud_size(&cfg), Vec2::new(FULL_HUD_WIDTH, FULL_HUD_HEIGHT));

        cfg.enable_tablet_regex = true;
        assert_eq!(
            target_hud_size(&cfg),
            Vec2::new(FULL_HUD_WIDTH, FULL_HUD_HEIGHT + FULL_HUD_TAB_EXTRA)
        );

        cfg.overlay_tab = OverlayTab::TabletRegex;
        assert_eq!(
            target_hud_size(&cfg),
            Vec2::new(FULL_HUD_WIDTH, FULL_HUD_REGEX_HEIGHT)
        );

        cfg.mini_hud = true;
        cfg.show_map_stats = true;
        assert_eq!(
            target_hud_size(&cfg),
            Vec2::new(MINI_HUD_REGEX_STATS_WIDTH, MINI_HUD_HEIGHT)
        );
        assert_eq!(
            target_hud_size_ex(&cfg, true),
            Vec2::new(MINI_HUD_REGEX_STATS_WIDTH, MINI_HUD_REGEX_PICKER_HEIGHT)
        );
    }
}
