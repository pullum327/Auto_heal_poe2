//! 暗黑毛玻璃主浮層（Full HUD）與精簡膠囊模式（Mini HUD）雙形態渲染。

use std::time::Instant;

use egui::{
    Align, Align2, CentralPanel, Color32, Context, CornerRadius, FontId, Frame, Layout, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportCommand,
};

use crate::config::AppConfig;
use crate::services::worker::WorkerStatus;
use crate::ui::theme::{
    header_vector_button, paint_dark_glass_window, paint_glow_switch, paint_interactive_glow_bar,
    paint_resource_card_bg, paint_status_pill, with_alpha, HeaderIconKind, HudStatusKind,
    ACCENT_HP, ACCENT_MP, BORDER_WINDOW, DIVIDER_LINE, STATUS_ACTIVE, STATUS_IDLE, STATUS_PAUSED,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub const FULL_HUD_WIDTH: f32 = 420.0;
pub const FULL_HUD_HEIGHT: f32 = 330.0;

pub const MINI_HUD_WIDTH: f32 = 252.0;
pub const MINI_HUD_HEIGHT: f32 = 58.0;

#[derive(Debug, Default)]
pub struct OverlayEvents {
    pub toggle_heal: bool,
    pub toggle_mana: bool,
    pub toggle_master: bool,
    pub toggle_mini_hud: bool,
    pub minimize_to_tray: bool,
    pub new_heal_threshold: Option<i32>,
    pub new_mana_threshold: Option<i32>,
    pub open_settings: bool,
    pub auto_locate: bool,
    pub calibrate_life: bool,
    pub calibrate_mana: bool,
    pub quit: bool,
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
        (
            HudStatusKind::Active,
            "監控中".to_string(),
            "即時監控 POE2 生命球與魔力球".to_string(),
        )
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
    let target_size = if cfg.mini_hud {
        Vec2::new(MINI_HUD_WIDTH, MINI_HUD_HEIGHT)
    } else {
        Vec2::new(FULL_HUD_WIDTH, FULL_HUD_HEIGHT)
    };
    if (*last_size - target_size).length_sq() > 1.0 {
        *last_size = target_size;
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(target_size));
    }

    let (status_kind, status_label, status_tip) = compute_hud_status(cfg, status);
    let heal_flash = flash_strength(status.last_heal_fire);
    let mana_flash = flash_strength(status.last_mana_fire);
    let time_sec = ctx.input(|i| i.time);

    // 呼吸燈或 250ms 觸發閃光期間維持平滑重繪
    if status_kind == HudStatusKind::Active || heal_flash > 0.0 || mana_flash > 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    if cfg.mini_hud {
        render_mini_capsule(
            ctx,
            cfg,
            status,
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
            paint_dark_glass_window(ui.painter(), panel_rect, 14, false);

            // 背景拖曳區與右鍵選單
            let bg_resp = ui.interact(
                panel_rect,
                egui::Id::new("hud_drag_area"),
                Sense::click_and_drag(),
            );
            if bg_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            attach_context_menu(&bg_resp, cfg, &mut events);

            let inner = panel_rect.shrink2(Vec2::new(20.0, 18.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(7.0, 0.0);

                // --- 3.1 頂部標題列 (Header Bar) ---
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 32.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(RichText::new("POE2").size(17.5).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new("Auto Flask").size(15.5).color(TEXT_SECONDARY));

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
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

                            ui.add_space(2.0);
                            let pill_label = toast_msg.unwrap_or(status_label);
                            paint_status_pill(ui, status_kind, pill_label, status_tip, time_sec);
                        });
                    },
                );

                // 細緻分隔線（含左右裝飾小折角與寬鬆留白）
                ui.add_space(10.0);
                let (sep_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                let p = ui.painter();
                let y = sep_rect.top() + 1.0;
                p.line_segment(
                    [Pos2::new(sep_rect.left(), y), Pos2::new(sep_rect.right(), y)],
                    Stroke::new(1.0_f32, DIVIDER_LINE),
                );
                p.line_segment(
                    [Pos2::new(sep_rect.left(), y), Pos2::new(sep_rect.left(), y + 4.0)],
                    Stroke::new(1.0_f32, DIVIDER_LINE),
                );
                p.line_segment(
                    [Pos2::new(sep_rect.right(), y), Pos2::new(sep_rect.right(), y + 4.0)],
                    Stroke::new(1.0_f32, DIVIDER_LINE),
                );
                ui.add_space(12.0);

                // 暫停時整體卡片區透明度降至 0.6
                let master_opacity = if cfg.master_enabled { 1.0_f32 } else { 0.60_f32 };

                // --- 3.2 HP 資源監控卡片 ---
                let hp_res = render_resource_card(
                    ui,
                    "hp_card",
                    "HP 生命",
                    status.hp,
                    cfg.heal_threshold,
                    cfg.heal_enabled,
                    &cfg.hotkey_heal_toggle.to_ascii_uppercase(),
                    ACCENT_HP,
                    master_opacity,
                    heal_flash,
                );
                if hp_res.toggled {
                    events.toggle_heal = true;
                }
                if let Some(t) = hp_res.new_threshold {
                    events.new_heal_threshold = Some(t);
                }

                ui.add_space(14.0);

                // --- 3.2 MP 資源監控卡片 ---
                let mp_res = render_resource_card(
                    ui,
                    "mp_card",
                    "MP 魔力",
                    status.mp,
                    cfg.mana_threshold,
                    cfg.mana_enabled,
                    &cfg.hotkey_mana_toggle.to_ascii_uppercase(),
                    ACCENT_MP,
                    master_opacity,
                    mana_flash,
                );
                if mp_res.toggled {
                    events.toggle_mana = true;
                }
                if let Some(t) = mp_res.new_threshold {
                    events.new_mana_threshold = Some(t);
                }
            });
        });

    events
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
    threshold: i32,
    enabled: bool,
    hotkey: &str,
    accent: Color32,
    master_opacity: f32,
    flash_strength: f32,
) -> CardAction {
    let mut action = CardAction {
        toggled: false,
        new_threshold: None,
    };

    let card_opacity = master_opacity * if enabled { 1.0_f32 } else { 0.45_f32 };
    let card_h = 108.0_f32;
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

    let inner = card_rect.shrink2(Vec2::new(16.0, 13.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);

        // 第一行：左側 8px 圓點 + 標題；右側 發光 Switch + 熱鍵
        ui.horizontal(|ui| {
            let dot_color = if enabled {
                with_alpha(accent, card_opacity)
            } else {
                with_alpha(TEXT_MUTED, card_opacity)
            };
            let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(dot_r.center(), 4.0, dot_color);
            ui.label(
                RichText::new(title)
                    .size(14.5)
                    .strong()
                    .color(with_alpha(TEXT_PRIMARY, card_opacity)),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                ui.label(
                    RichText::new(hotkey)
                        .size(12.5)
                        .color(with_alpha(TEXT_SECONDARY, card_opacity)),
                );
                if paint_glow_switch(ui, enabled, accent, card_opacity) {
                    action.toggled = true;
                }
            });
        });

        // 第二行：左側 26px 粗體等寬數值；門檻刻度正上方顯示 `< 45%`
        let (row2_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
        let p = ui.painter();
        let pct_str = match value {
            Some(v) => format!("{:.0}%", v.clamp(0.0, 100.0)),
            None => "--%".to_string(),
        };
        p.text(
            Pos2::new(row2_rect.left(), row2_rect.center().y),
            Align2::LEFT_CENTER,
            pct_str,
            FontId::proportional(26.0),
            with_alpha(TEXT_PRIMARY, card_opacity),
        );

        let t_frac = (threshold as f32 / 100.0).clamp(0.10, 0.90);
        let label_x = (row2_rect.left() + row2_rect.width() * t_frac)
            .clamp(row2_rect.left() + 96.0, row2_rect.right() - 32.0);
        p.text(
            Pos2::new(label_x, row2_rect.bottom() - 7.0),
            Align2::CENTER_CENTER,
            format!("< {threshold}%"),
            FontId::proportional(13.0),
            with_alpha(TEXT_SECONDARY, card_opacity),
        );

        ui.add_space(2.0);

        // 第三行：可點擊/拖曳直接調整門檻的發光進度條
        let frac = value.map(|v| (v / 100.0) as f32).unwrap_or(0.0);
        if let Some(new_t) = paint_interactive_glow_bar(
            ui,
            egui::Id::new(id_salt),
            frac,
            threshold,
            accent,
            enabled,
            card_opacity,
            true,
        ) {
            action.new_threshold = Some(new_t);
        }
    });

    action
}

/// 精簡膠囊模式（Mini HUD）：雙細條暗黑毛玻璃膠囊，支援拖曳、右鍵與一鍵展開。
#[allow(clippy::too_many_arguments)]
fn render_mini_capsule(
    ctx: &Context,
    cfg: &AppConfig,
    status: &WorkerStatus,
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
            let cr = CornerRadius::same(24);
            let painter = ui.painter();

            // 暗黑毛玻璃膠囊外殼
            paint_dark_glass_window(painter, capsule_rect, 24, false);

            // 補水觸發瞬間膠囊外框閃光
            if heal_flash > 0.02 || mana_flash > 0.02 {
                let (c, s) = if heal_flash >= mana_flash {
                    (ACCENT_HP, heal_flash)
                } else {
                    (ACCENT_MP, mana_flash)
                };
                painter.rect_stroke(
                    capsule_rect,
                    cr,
                    Stroke::new(
                        1.6_f32,
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (220.0 * s) as u8),
                    ),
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

            // 整顆膠囊支援自由拖曳與右鍵選單
            let bg_resp = ui.interact(
                capsule_rect,
                egui::Id::new("mini_hud_drag"),
                Sense::click_and_drag(),
            );
            if bg_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            attach_context_menu(&bg_resp, cfg, &mut events);

            let inner = capsule_rect.shrink2(Vec2::new(12.0, 7.0));
            let master_op = if cfg.master_enabled { 1.0_f32 } else { 0.55_f32 };

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // 左側狀態呼吸點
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
                            3.2 + pulse * 2.5,
                            Color32::from_rgba_unmultiplied(
                                dot_color.r(),
                                dot_color.g(),
                                dot_color.b(),
                                (55.0 + pulse * 65.0) as u8,
                            ),
                        );
                    }
                    ui.painter().circle_filled(dot_r.center(), 3.2, dot_color);
                    dot_resp.on_hover_text(status_tip);

                    // 中間雙細條（HP 上、MP 下）
                    let bars_w = (ui.available_width() - 32.0).max(80.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(bars_w, inner.height()),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            render_mini_bar_line(
                                ui,
                                status.hp,
                                cfg.heal_threshold,
                                ACCENT_HP,
                                cfg.heal_enabled,
                                master_op,
                            );
                            render_mini_bar_line(
                                ui,
                                status.mp,
                                cfg.mana_threshold,
                                ACCENT_MP,
                                cfg.mana_enabled,
                                master_op,
                            );
                        },
                    );

                    // 右側一鍵展開按鈕
                    if header_vector_button(ui, HeaderIconKind::ExpandFull, "展開完整 HUD") {
                        events.toggle_mini_hud = true;
                    }
                });
            });
        });

    events
}

fn render_mini_bar_line(
    ui: &mut Ui,
    value: Option<f64>,
    threshold: i32,
    accent: Color32,
    enabled: bool,
    master_op: f32,
) {
    let op = master_op * if enabled { 1.0 } else { 0.45 };
    let (row_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 16.0), Sense::hover());
    let p = ui.painter();

    let text_w = 34.0_f32;
    let bar_w = (row_rect.width() - text_w - 6.0).max(40.0);
    let track = Rect::from_min_size(
        Pos2::new(row_rect.left(), row_rect.center().y - 2.5),
        Vec2::new(bar_w, 5.0),
    );
    let cr = CornerRadius::same(2);

    p.rect_filled(
        track,
        cr,
        Color32::from_rgba_unmultiplied(255, 255, 255, (30.0 * op) as u8),
    );

    let frac = value.map(|v| (v / 100.0) as f32).unwrap_or(0.0).clamp(0.0, 1.0);
    if frac > 0.005 {
        let fw = (track.width() * frac).max(4.0).min(track.width());
        let fill_rect = Rect::from_min_size(track.min, Vec2::new(fw, 5.0));
        if enabled {
            p.rect_filled(
                fill_rect.expand2(Vec2::new(1.0, 1.5)),
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (60.0 * op) as u8),
            );
        }
        let col = if enabled {
            with_alpha(accent, op)
        } else {
            with_alpha(TEXT_MUTED, op)
        };
        p.rect_filled(fill_rect, cr, col);
    }

    // 門檻小刻度
    let tx = track.left() + track.width() * (threshold as f32 / 100.0).clamp(0.10, 0.90);
    p.rect_filled(
        Rect::from_center_size(Pos2::new(tx, row_rect.center().y), Vec2::new(1.5, 9.0)),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(248, 250, 252, (190.0 * op) as u8),
    );

    let pct_str = match value {
        Some(v) => format!("{:.0}%", v.clamp(0.0, 100.0)),
        None => "--%".to_string(),
    };
    p.text(
        Pos2::new(row_rect.right(), row_rect.center().y),
        Align2::RIGHT_CENTER,
        pct_str,
        FontId::proportional(11.0),
        with_alpha(TEXT_PRIMARY, op),
    );
}
