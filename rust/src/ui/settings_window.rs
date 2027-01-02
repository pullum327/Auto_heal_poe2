//! 偏好設定視窗 — 精簡毛玻璃 2.0（風格 3）：
//! 深色槽位輸入框（#141820 + 右側內嵌單位）、雙欄緊湊格線、三欄熱鍵卡片、Client.txt 複製／開啟資料夾。

use std::path::Path;

use egui::{
    Align, CentralPanel, Color32, Context, CornerRadius, Event, Frame, Key, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId,
};

use crate::config::AppConfig;
use crate::core::gamepad::{
    begin_capture, binding_unit, display_binding_label_for, poll_captured_button,
    resolve_pad_family, status_text, PadFamily,
};
use crate::ui::gamepad_panel::{draw_gamepad_settings, PadBindTarget};
use crate::core::tablet_regex::resolve_tablet_regex_preset;
use crate::services::worker::WorkerStatus;
use crate::ui::tablet_regex_panel::preset_combo;
use crate::ui::theme::{
    dark_outline_button, dark_primary_button, header_vector_button, paint_dark_glass_window,
    paint_dark_glow_slider, paint_glow_switch, HeaderIconKind, ACCENT_HP, ACCENT_MP, BG_CARD_BASE,
    BG_INPUT_SLOT, BG_WINDOW_SOLID, BORDER_CARD, DIVIDER_LINE, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureField {
    HealKey,
    ManaKey,
    HotkeyHeal,
    HotkeyMana,
    HotkeyMaster,
}

#[derive(Debug, Clone)]
pub struct SettingsDraft {
    pub heal_key: String,
    pub mana_key: String,
    pub heal_threshold: i32,
    pub mana_threshold: i32,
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
    pub orb_radius_percent: f64,
    pub enable_tablet_regex: bool,
    pub tablet_regex_preset: String,
    pub auto_launch_with_poe2: bool,
    pub pad_layout: String,
    pub pad_bind_target: PadBindTarget,
    pub capturing: Option<CaptureField>,
    pub locate_feedback: String,
    pub log_action_feedback: String,
}

impl SettingsDraft {
    pub fn from_config(cfg: &AppConfig) -> Self {
        Self {
            heal_key: cfg.heal_key.clone(),
            mana_key: cfg.mana_key.clone(),
            heal_threshold: cfg.heal_threshold,
            mana_threshold: cfg.mana_threshold,
            heal_cooldown: cfg.heal_cooldown,
            mana_cooldown: cfg.mana_cooldown,
            poll_interval_ms: cfg.poll_interval_ms,
            moving_average_window: cfg.moving_average_window,
            require_game_focus: cfg.require_game_focus,
            only_in_combat_zone: cfg.only_in_combat_zone,
            show_map_stats: cfg.show_map_stats,
            client_log_path: cfg.client_log_path.clone(),
            hotkey_heal_toggle: cfg.hotkey_heal_toggle.clone(),
            hotkey_mana_toggle: cfg.hotkey_mana_toggle.clone(),
            hotkey_master_toggle: cfg.hotkey_master_toggle.clone(),
            orb_radius_percent: cfg.orb_radius_percent,
            enable_tablet_regex: cfg.enable_tablet_regex,
            tablet_regex_preset: cfg.tablet_regex_preset.clone(),
            auto_launch_with_poe2: cfg.auto_launch_with_poe2,
            pad_layout: cfg.pad_layout.clone(),
            pad_bind_target: PadBindTarget::Heal,
            capturing: None,
            locate_feedback: String::new(),
            log_action_feedback: String::new(),
        }
    }

    pub fn apply_to(&self, cfg: &mut AppConfig) {
        cfg.heal_key = self.heal_key.clone();
        cfg.mana_key = self.mana_key.clone();
        cfg.heal_threshold = self.heal_threshold;
        cfg.mana_threshold = self.mana_threshold;
        cfg.heal_cooldown = self.heal_cooldown;
        cfg.mana_cooldown = self.mana_cooldown;
        cfg.potion_cooldown = self.heal_cooldown;
        cfg.poll_interval_ms = self.poll_interval_ms;
        cfg.moving_average_window = self.moving_average_window;
        cfg.require_game_focus = self.require_game_focus;
        cfg.only_in_combat_zone = self.only_in_combat_zone;
        cfg.show_map_stats = self.show_map_stats;
        cfg.client_log_path = self.client_log_path.trim().to_string();
        cfg.hotkey_heal_toggle = self.hotkey_heal_toggle.clone();
        cfg.hotkey_mana_toggle = self.hotkey_mana_toggle.clone();
        cfg.hotkey_master_toggle = self.hotkey_master_toggle.clone();
        cfg.orb_radius_percent = self.orb_radius_percent;
        cfg.enable_tablet_regex = self.enable_tablet_regex;
        cfg.tablet_regex_preset = self.tablet_regex_preset.clone();
        cfg.auto_launch_with_poe2 = self.auto_launch_with_poe2;
        cfg.pad_layout = self.pad_layout.clone();
        cfg.sanitize();
    }
}

#[derive(Debug, Default)]
pub struct SettingsOutcome {
    pub save: bool,
    pub close: bool,
    pub auto_locate: bool,
    pub calibrate_life: bool,
    pub calibrate_mana: bool,
}

fn egui_key_to_name(key: Key) -> Option<&'static str> {
    match key {
        Key::Num0 => Some("0"),
        Key::Num1 => Some("1"),
        Key::Num2 => Some("2"),
        Key::Num3 => Some("3"),
        Key::Num4 => Some("4"),
        Key::Num5 => Some("5"),
        Key::Num6 => Some("6"),
        Key::Num7 => Some("7"),
        Key::Num8 => Some("8"),
        Key::Num9 => Some("9"),
        Key::A => Some("a"),
        Key::B => Some("b"),
        Key::C => Some("c"),
        Key::D => Some("d"),
        Key::E => Some("e"),
        Key::F => Some("f"),
        Key::G => Some("g"),
        Key::H => Some("h"),
        Key::I => Some("i"),
        Key::J => Some("j"),
        Key::K => Some("k"),
        Key::L => Some("l"),
        Key::M => Some("m"),
        Key::N => Some("n"),
        Key::O => Some("o"),
        Key::P => Some("p"),
        Key::Q => Some("q"),
        Key::R => Some("r"),
        Key::S => Some("s"),
        Key::T => Some("t"),
        Key::U => Some("u"),
        Key::V => Some("v"),
        Key::W => Some("w"),
        Key::X => Some("x"),
        Key::Y => Some("y"),
        Key::Z => Some("z"),
        Key::F1 => Some("f1"),
        Key::F2 => Some("f2"),
        Key::F3 => Some("f3"),
        Key::F4 => Some("f4"),
        Key::F5 => Some("f5"),
        Key::F6 => Some("f6"),
        Key::F7 => Some("f7"),
        Key::F8 => Some("f8"),
        Key::F9 => Some("f9"),
        Key::F10 => Some("f10"),
        Key::F11 => Some("f11"),
        Key::F12 => Some("f12"),
        Key::Space => Some("space"),
        Key::Tab => Some("tab"),
        _ => None,
    }
}

fn open_log_folder(path_str: &str) -> bool {
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        return false;
    }
    let p = Path::new(trimmed);
    let target_dir = if p.is_file() {
        p.parent().unwrap_or(p)
    } else if p.is_dir() {
        p
    } else if let Some(parent) = p.parent().filter(|d| d.exists()) {
        parent
    } else {
        return false;
    };

    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(target_dir)
            .spawn()
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = target_dir;
        false
    }
}

pub fn show_settings_viewport(
    ctx: &Context,
    cfg: &AppConfig,
    status: &WorkerStatus,
    draft: &mut SettingsDraft,
) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();

    let builder = ViewportBuilder::default()
        .with_title("POE2 Auto Flask — 偏好設定")
        .with_inner_size([520.0, 1040.0])
        .with_min_inner_size([468.0, 540.0])
        .with_decorations(false)
        .with_transparent(false)
        .with_always_on_top();

    ctx.show_viewport_immediate(ViewportId::from_hash_of("settings_viewport"), builder, |ctx, _| {
        if ctx.input(|i| i.viewport().close_requested()) {
            outcome.close = true;
        }

        if let Some(field) = draft.capturing {
            let allow_mods = matches!(
                field,
                CaptureField::HotkeyHeal
                    | CaptureField::HotkeyMana
                    | CaptureField::HotkeyMaster
            );
            let mut captured: Option<Option<String>> = None;
            ctx.input(|i| {
                for ev in &i.events {
                    if let Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = ev
                    {
                        if *key == Key::Escape {
                            captured = Some(None);
                            break;
                        }
                        if let Some(base) = egui_key_to_name(*key) {
                            let mut parts: Vec<&str> = Vec::new();
                            if allow_mods {
                                if modifiers.ctrl {
                                    parts.push("ctrl");
                                }
                                if modifiers.alt {
                                    parts.push("alt");
                                }
                                if modifiers.shift {
                                    parts.push("shift");
                                }
                            }
                            parts.push(base);
                            captured = Some(Some(parts.join("+")));
                            break;
                        }
                    }
                }
            });
            if captured.is_none()
                && matches!(field, CaptureField::HealKey | CaptureField::ManaKey)
            {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
                if let Some(btn) = poll_captured_button() {
                    captured = Some(Some(btn.id().to_string()));
                }
            }
            if let Some(maybe_key) = captured {
                if let Some(val) = maybe_key {
                    match field {
                        CaptureField::HealKey => draft.heal_key = val,
                        CaptureField::ManaKey => draft.mana_key = val,
                        CaptureField::HotkeyHeal => draft.hotkey_heal_toggle = val,
                        CaptureField::HotkeyMana => draft.hotkey_mana_toggle = val,
                        CaptureField::HotkeyMaster => draft.hotkey_master_toggle = val,
                    }
                }
                draft.capturing = None;
            }
        }

        CentralPanel::default()
            .frame(Frame::NONE.fill(BG_WINDOW_SOLID))
            .show(ctx, |ui| {
                let win_rect = ui.max_rect();
                paint_dark_glass_window(ui.painter(), win_rect, 12, true);

                let inner = win_rect.shrink2(Vec2::new(16.0, 14.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

                    // --- 標題列（支援拖曳） ---
                    let header_rect = ui
                        .allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 28.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.label(RichText::new("POE2").size(15.5).strong().color(TEXT_PRIMARY));
                                ui.label(RichText::new("偏好設定").size(12.5).color(TEXT_SECONDARY));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if header_vector_button(ui, HeaderIconKind::Close, "關閉設定") {
                                        outcome.close = true;
                                    }
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("精簡毛玻璃 2.0")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                });
                            },
                        )
                        .response
                        .rect;
                    let drag = ui.interact(
                        Rect::from_min_max(
                            header_rect.min,
                            egui::pos2(header_rect.right() - 32.0, header_rect.bottom()),
                        ),
                        egui::Id::new("settings_drag_bar"),
                        Sense::drag(),
                    );
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }

                    let (sep, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(sep, CornerRadius::ZERO, DIVIDER_LINE);

                    let scroll_h = (ui.available_height() - 44.0).max(160.0);
                    ScrollArea::vertical()
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

                            // --- 區塊 1：球體定位與偵測曲線 ---
                            dark_section_card(ui, "球體定位與偵測曲線", |ui| {
                                let life_tag = orb_calib_badge(
                                    cfg.life_orb_rel.is_some(),
                                    cfg.life_profile_rgb.is_some(),
                                    cfg.life_orb_rect.is_some(),
                                );
                                let mana_tag = orb_calib_badge(
                                    cfg.mana_orb_rel.is_some(),
                                    cfg.mana_profile_rgb.is_some(),
                                    cfg.mana_orb_rect.is_some(),
                                );
                                ui.label(
                                    RichText::new(format!("生命：{life_tag}  ·  魔力：{mana_tag}"))
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );

                                // 單排三鈕（一鍵自動定位 + 手動校正生命球 + 手動校正魔力球）
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let avail = ui.available_width();
                                    let manual_w = 126.0_f32;
                                    let auto_w = (avail - manual_w * 2.0 - 12.0).max(110.0);
                                    if dark_primary_button(ui, "一鍵自動定位", auto_w) {
                                        outcome.auto_locate = true;
                                    }
                                    if dark_outline_button(ui, "手動校正生命球", manual_w, Some(ACCENT_HP)) {
                                        outcome.calibrate_life = true;
                                    }
                                    if dark_outline_button(ui, "手動校正魔力球", manual_w, Some(ACCENT_MP)) {
                                        outcome.calibrate_mana = true;
                                    }
                                });

                                if !draft.locate_feedback.is_empty() {
                                    Frame::NONE
                                        .fill(Color32::from_rgba_unmultiplied(59, 130, 246, 26))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgba_unmultiplied(59, 130, 246, 90),
                                        ))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(10, 6))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(&draft.locate_feedback)
                                                    .size(11.5)
                                                    .color(Color32::from_rgb(191, 219, 254)),
                                            );
                                        });
                                }

                                slot_f64_row(
                                    ui,
                                    "預設球體半徑",
                                    &mut draft.orb_radius_percent,
                                    5.0..=12.0,
                                    0.25,
                                    "%",
                                    112.0,
                                );
                            });

                            // --- 區塊 2：藥水觸發條件（雙欄緊湊深色槽位＋發光門檻滑桿＋開關） ---
                            dark_section_card(ui, "藥水觸發條件", |ui| {
                                let col_gap = 12.0_f32;
                                let col_w = (ui.available_width() - col_gap) * 0.5;
                                let family = resolve_pad_family(&draft.pad_layout);

                                // 第 1 列：補血按鍵 | 補魔按鍵
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = col_gap;
                                    ui.allocate_ui(Vec2::new(col_w, 28.0), |ui| {
                                        slot_key_row(
                                            ui,
                                            "補血按鍵",
                                            &draft.heal_key,
                                            family,
                                            draft.capturing == Some(CaptureField::HealKey),
                                            || {
                                                draft.capturing = Some(CaptureField::HealKey);
                                                begin_capture();
                                            },
                                        );
                                    });
                                    ui.allocate_ui(Vec2::new(col_w, 28.0), |ui| {
                                        slot_key_row(
                                            ui,
                                            "補魔按鍵",
                                            &draft.mana_key,
                                            family,
                                            draft.capturing == Some(CaptureField::ManaKey),
                                            || {
                                                draft.capturing = Some(CaptureField::ManaKey);
                                                begin_capture();
                                            },
                                        );
                                    });
                                });
                                ui.label(
                                    RichText::new(status_text(&draft.heal_key, &draft.mana_key))
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                                ctx.request_repaint_after(std::time::Duration::from_millis(50));
                                let diagram_family = resolve_pad_family(&draft.pad_layout);
                                if let Some(btn) = draw_gamepad_settings(
                                    ui,
                                    &mut draft.pad_layout,
                                    diagram_family,
                                    &draft.heal_key,
                                    &draft.mana_key,
                                    &mut draft.pad_bind_target,
                                ) {
                                    match draft.capturing {
                                        Some(CaptureField::HealKey) => {
                                            draft.heal_key = btn.id().to_string();
                                            draft.capturing = None;
                                        }
                                        Some(CaptureField::ManaKey) => {
                                            draft.mana_key = btn.id().to_string();
                                            draft.capturing = None;
                                        }
                                        _ => match draft.pad_bind_target {
                                            PadBindTarget::Heal => {
                                                draft.heal_key = btn.id().to_string();
                                            }
                                            PadBindTarget::Mana => {
                                                draft.mana_key = btn.id().to_string();
                                            }
                                        },
                                    }
                                }

                                // 第 2 列：補血冷卻 | 補魔冷卻
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = col_gap;
                                    ui.allocate_ui(Vec2::new(col_w, 28.0), |ui| {
                                        slot_f64_row(
                                            ui,
                                            "補血冷卻",
                                            &mut draft.heal_cooldown,
                                            0.25..=5.0,
                                            0.05,
                                            "s",
                                            104.0,
                                        );
                                    });
                                    ui.allocate_ui(Vec2::new(col_w, 28.0), |ui| {
                                        slot_f64_row(
                                            ui,
                                            "補魔冷卻",
                                            &mut draft.mana_cooldown,
                                            0.25..=5.0,
                                            0.05,
                                            "s",
                                            104.0,
                                        );
                                    });
                                });

                                // 第 3 列：輪詢間隔 | 移動平均
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = col_gap;
                                    ui.allocate_ui(Vec2::new(col_w, 28.0), |ui| {
                                        slot_u64_row(
                                            ui,
                                            "輪詢間隔",
                                            &mut draft.poll_interval_ms,
                                            30..=500,
                                            10.0,
                                            "ms",
                                            104.0,
                                        );
                                    });
                                    ui.allocate_ui(Vec2::new(col_w, 28.0), |ui| {
                                        slot_usize_row(
                                            ui,
                                            "移動平均",
                                            &mut draft.moving_average_window,
                                            1..=15,
                                            1.0,
                                            "幀",
                                            104.0,
                                        );
                                    });
                                });

                                ui.add_space(2.0);
                                slider_row(ui, "補血門檻", &mut draft.heal_threshold, ACCENT_HP);
                                slider_row(ui, "補魔門檻", &mut draft.mana_threshold, ACCENT_MP);

                                // 分隔線 + 三個語意開關
                                let (tsep, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 1.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(tsep, CornerRadius::ZERO, DIVIDER_LINE);

                                toggle_option_row(
                                    ui,
                                    "僅在 POE2 前景時觸發（防止 Alt+Tab 誤按）",
                                    &mut draft.require_game_focus,
                                );
                                toggle_option_row(
                                    ui,
                                    "僅在刷圖／戰鬥地圖啟用（藏身處／城鎮自動暫停）",
                                    &mut draft.only_in_combat_zone,
                                );
                                toggle_option_row(
                                    ui,
                                    "顯示本張圖計時與今日刷圖數（主浮層＋Mini HUD）",
                                    &mut draft.show_map_stats,
                                );
                                toggle_option_row(
                                    ui,
                                    "開啟 POE2 時自動啟動（登入後背景待命）",
                                    &mut draft.auto_launch_with_poe2,
                                );
                            });

                            dark_section_card(ui, "碑牌／地圖正則", |ui| {
                                toggle_option_row(
                                    ui,
                                    "啟用碑牌正則分頁與 Mini HUD 複製",
                                    &mut draft.enable_tablet_regex,
                                );
                                ui.label(
                                    RichText::new("預設正則（點下拉選項即可複製，Mini HUD 與正則分頁會先選這一組）")
                                        .size(11.5)
                                        .color(TEXT_SECONDARY),
                                );
                                ui.add_enabled_ui(draft.enable_tablet_regex, |ui| {
                                    if let Some(id) = preset_combo(
                                        ui,
                                        "settings_tablet_regex_preset",
                                        &draft.tablet_regex_preset,
                                        ui.available_width(),
                                        false,
                                    ) {
                                        draft.tablet_regex_preset = id;
                                    }
                                });
                                let preview = resolve_tablet_regex_preset(&draft.tablet_regex_preset);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(preview.regex)
                                            .size(10.5)
                                            .monospace()
                                            .color(TEXT_MUTED),
                                    )
                                    .wrap(),
                                );
                            });

                            // --- 區塊 3：Client.txt 路徑與全域熱鍵（單行截斷＋複製/開啟＋三欄熱鍵卡） ---
                            dark_section_card(ui, "Client.txt 路徑與全域熱鍵", |ui| {
                                let effective_path = if !draft.client_log_path.trim().is_empty() {
                                    draft.client_log_path.trim().to_string()
                                } else {
                                    status.client_log_path.clone().unwrap_or_default()
                                };

                                ui.label(RichText::new("Client.txt 路徑（留空自動偵測）").size(11.5).color(TEXT_SECONDARY));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let btn_w = 50.0_f32;
                                    let edit_w = (ui.available_width() - btn_w * 2.0 - 12.0).max(120.0);

                                    let hint = if let Some(det) = &status.client_log_path {
                                        det.as_str()
                                    } else {
                                        "自動從 POE2 目錄偵測 logs\\Client.txt"
                                    };
                                    Frame::NONE
                                        .fill(BG_INPUT_SLOT)
                                        .stroke(Stroke::new(1.0_f32, BORDER_CARD))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(8, 4))
                                        .show(ui, |ui| {
                                            ui.set_width(edit_w - 18.0);
                                            ui.add(
                                                egui::TextEdit::singleline(&mut draft.client_log_path)
                                                    .frame(false)
                                                    .font(egui::TextStyle::Monospace)
                                                    .hint_text(hint)
                                                    .desired_width(f32::INFINITY),
                                            );
                                        });

                                    if dark_outline_button(ui, "複製", btn_w, None) {
                                        if !effective_path.is_empty() {
                                            ctx.copy_text(effective_path.clone());
                                            draft.log_action_feedback = "已複製 Client.txt 路徑".to_string();
                                        } else {
                                            draft.log_action_feedback = "尚未偵測到路徑".to_string();
                                        }
                                    }
                                    if dark_outline_button(ui, "開啟", btn_w, None) {
                                        if open_log_folder(&effective_path) {
                                            draft.log_action_feedback = "已開啟 logs 資料夾".to_string();
                                        } else {
                                            draft.log_action_feedback = "找不到對應資料夾".to_string();
                                        }
                                    }
                                });

                                let zone_hint = if !draft.log_action_feedback.is_empty() {
                                    format!(
                                        "{}  ·  目前區域：{}",
                                        draft.log_action_feedback,
                                        if status.zone_name.is_empty() {
                                            "偵測中"
                                        } else {
                                            status.zone_name.as_str()
                                        }
                                    )
                                } else if status.client_log_path.is_some() {
                                    format!(
                                        "目前區域：{}  ·  今日已刷 {} 張",
                                        if status.zone_name.is_empty() {
                                            "偵測中"
                                        } else {
                                            status.zone_name.as_str()
                                        },
                                        status.today_map_count
                                    )
                                } else {
                                    "尚未自動偵測到 Client.txt（啟動 POE2 後會自動鎖定）".to_string()
                                };
                                ui.label(RichText::new(zone_hint).size(10.5).color(TEXT_MUTED));

                                ui.add_space(2.0);
                                // 三欄熱鍵卡片（補血開關 | 補魔開關 | 全域暫停）
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let card_w = (ui.available_width() - 16.0) / 3.0;
                                    hotkey_card(
                                        ui,
                                        card_w,
                                        "補血開關",
                                        &draft.hotkey_heal_toggle,
                                        draft.capturing == Some(CaptureField::HotkeyHeal),
                                        || draft.capturing = Some(CaptureField::HotkeyHeal),
                                    );
                                    hotkey_card(
                                        ui,
                                        card_w,
                                        "補魔開關",
                                        &draft.hotkey_mana_toggle,
                                        draft.capturing == Some(CaptureField::HotkeyMana),
                                        || draft.capturing = Some(CaptureField::HotkeyMana),
                                    );
                                    hotkey_card(
                                        ui,
                                        card_w,
                                        "全域暫停",
                                        &draft.hotkey_master_toggle,
                                        draft.capturing == Some(CaptureField::HotkeyMaster),
                                        || draft.capturing = Some(CaptureField::HotkeyMaster),
                                    );
                                });
                            });
                        });

                    let (fsep, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(fsep, CornerRadius::ZERO, DIVIDER_LINE);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if dark_primary_button(ui, "儲存設定", 92.0) {
                            outcome.save = true;
                            outcome.close = true;
                        }
                        if dark_outline_button(ui, "取消", 74.0, None) {
                            outcome.close = true;
                        }
                    });
                });
            });
    });

    outcome
}

fn orb_calib_badge(has_rel: bool, has_profile: bool, has_rect: bool) -> &'static str {
    if has_rel && has_profile {
        "曲線＋相對視窗"
    } else if has_profile {
        "曲線模式"
    } else if has_rect {
        "已校正"
    } else {
        "未校正"
    }
}

fn dark_section_card(ui: &mut Ui, title: &str, add_contents: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(BG_CARD_BASE)
        .stroke(Stroke::new(1.0_f32, BORDER_CARD))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(13, 9))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.5);
            ui.label(
                RichText::new(title)
                    .size(12.0)
                    .strong()
                    .color(Color32::from_rgb(226, 232, 240)),
            );
            add_contents(ui);
        });
}

fn toggle_option_row(ui: &mut Ui, label: &str, val: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(12.0)
                .color(Color32::from_rgb(203, 213, 225)),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if paint_glow_switch(ui, *val, ACCENT_MP, 1.0) {
                *val = !*val;
            }
        });
    });
}

fn slider_row(ui: &mut Ui, label: &str, val: &mut i32, accent: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(TEXT_SECONDARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{val}%"))
                    .size(12.0)
                    .monospace()
                    .strong()
                    .color(accent),
            );
        });
    });
    paint_dark_glow_slider(ui, val, 10, 90, accent);
}

/// 風格 3 深色槽位按鍵輸入（左側按鍵字樣，右側內嵌 `KEY` 單位）。
fn slot_key_row(
    ui: &mut Ui,
    label: &str,
    current_key: &str,
    family: PadFamily,
    capturing: bool,
    on_start: impl FnOnce(),
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let slot_w = 104.0_f32;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(slot_w, 26.0), Sense::click());
            let cr = CornerRadius::same(6);
            let (bg, border, fg, text) = if capturing {
                (
                    Color32::from_rgba_unmultiplied(59, 130, 246, 36),
                    Stroke::new(1.4_f32, ACCENT_MP),
                    Color32::from_rgb(147, 197, 253),
                    "鍵或手把…".to_string(),
                )
            } else if resp.hovered() {
                (
                    Color32::from_rgb(28, 34, 46),
                    Stroke::new(1.0_f32, ACCENT_MP),
                    TEXT_PRIMARY,
                    display_binding_label_for(current_key, family),
                )
            } else {
                (
                    BG_INPUT_SLOT,
                    Stroke::new(1.0_f32, BORDER_CARD),
                    TEXT_PRIMARY,
                    display_binding_label_for(current_key, family),
                )
            };

            let p = ui.painter();
            p.rect_filled(rect, cr, bg);
            p.rect_stroke(rect, cr, border, StrokeKind::Inside);
            p.text(
                egui::pos2(rect.left() + 9.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                text,
                egui::FontId::monospace(12.0),
                fg,
            );
            if !capturing {
                p.text(
                    egui::pos2(rect.right() - 8.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    binding_unit(current_key),
                    egui::FontId::monospace(10.0),
                    TEXT_MUTED,
                );
            }

            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                on_start();
            }
        });
    });
}

/// 風格 3 通用深色槽位外殼（#141820 + border-white/10 + 右側內嵌單位）。
fn dark_slot_frame(
    ui: &mut Ui,
    label: &str,
    unit: &str,
    slot_w: f32,
    add_widget: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            Frame::NONE
                .fill(BG_INPUT_SLOT)
                .stroke(Stroke::new(1.0_f32, BORDER_CARD))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.set_width((slot_w - 16.0).max(52.0));
                    ui.set_height(20.0);
                    // 明確切回 left_to_right：左邊白字數值、右邊淡灰內嵌單位
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.scope(|ui| {
                            let v = ui.visuals_mut();
                            v.override_text_color = Some(TEXT_PRIMARY);
                            v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                            v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                            v.widgets.inactive.bg_stroke = Stroke::NONE;
                            v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
                            v.widgets.hovered.bg_fill = Color32::TRANSPARENT;
                            v.widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
                            v.widgets.hovered.bg_stroke = Stroke::NONE;
                            v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
                            add_widget(ui);
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(unit).size(10.5).monospace().color(TEXT_MUTED));
                        });
                    });
                });
        });
    });
}

fn slot_f64_row(
    ui: &mut Ui,
    label: &str,
    val: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    unit: &str,
    slot_w: f32,
) {
    dark_slot_frame(ui, label, unit, slot_w, |ui| {
        ui.add(
            egui::DragValue::new(val)
                .range(range)
                .speed(step)
                .fixed_decimals(2),
        );
    });
}

fn slot_u64_row(
    ui: &mut Ui,
    label: &str,
    val: &mut u64,
    range: std::ops::RangeInclusive<u64>,
    step: f64,
    unit: &str,
    slot_w: f32,
) {
    dark_slot_frame(ui, label, unit, slot_w, |ui| {
        ui.add(egui::DragValue::new(val).range(range).speed(step));
    });
}

fn slot_usize_row(
    ui: &mut Ui,
    label: &str,
    val: &mut usize,
    range: std::ops::RangeInclusive<usize>,
    step: f64,
    unit: &str,
    slot_w: f32,
) {
    dark_slot_frame(ui, label, unit, slot_w, |ui| {
        ui.add(egui::DragValue::new(val).range(range).speed(step));
    });
}

/// 風格 3 三欄置中熱鍵卡片（上：淡灰標籤，下：粗體等寬熱鍵；點擊錄製）。
fn hotkey_card(
    ui: &mut Ui,
    width: f32,
    label: &str,
    current_key: &str,
    capturing: bool,
    on_start: impl FnOnce(),
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::click());
    let cr = CornerRadius::same(7);
    let (bg, border, key_color, key_text) = if capturing {
        (
            Color32::from_rgba_unmultiplied(59, 130, 246, 36),
            Stroke::new(1.4_f32, ACCENT_MP),
            Color32::from_rgb(147, 197, 253),
            "按下按鍵…".to_string(),
        )
    } else if resp.hovered() {
        (
            Color32::from_rgb(28, 34, 46),
            Stroke::new(1.0_f32, ACCENT_MP),
            Color32::WHITE,
            current_key.to_ascii_uppercase(),
        )
    } else {
        (
            BG_INPUT_SLOT,
            Stroke::new(1.0_f32, BORDER_CARD),
            TEXT_PRIMARY,
            current_key.to_ascii_uppercase(),
        )
    };

    let p = ui.painter();
    p.rect_filled(rect, cr, bg);
    p.rect_stroke(rect, cr, border, StrokeKind::Inside);
    p.text(
        egui::pos2(rect.center().x, rect.top() + 14.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(10.5),
        TEXT_SECONDARY,
    );
    p.text(
        egui::pos2(rect.center().x, rect.bottom() - 14.0),
        egui::Align2::CENTER_CENTER,
        key_text,
        egui::FontId::monospace(12.5),
        key_color,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        on_start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_draft_does_not_clobber_calibration_fields() {
        let mut cfg = AppConfig::default();
        cfg.life_orb_rect = Some([10, 20, 120, 120]);
        cfg.life_orb_rel = Some([0.04, 0.01, 0.14, 0.14]);
        cfg.life_profile_rgb = Some(vec![[180, 30, 30]; 48]);
        cfg.heal_enabled = false;
        cfg.overlay_x = 420;

        let mut draft = SettingsDraft::from_config(&cfg);
        draft.heal_threshold = 60;
        draft.mana_cooldown = 1.8;

        cfg.life_orb_rect = Some([50, 60, 140, 140]);
        cfg.mana_enabled = false;

        draft.apply_to(&mut cfg);
        assert_eq!(cfg.heal_threshold, 60);
        assert!((cfg.mana_cooldown - 1.8).abs() < 1e-6);
        assert_eq!(cfg.life_orb_rect, Some([50, 60, 140, 140]));
        assert_eq!(cfg.life_orb_rel, Some([0.04, 0.01, 0.14, 0.14]));
        assert_eq!(cfg.life_profile_rgb.as_ref().map(|v| v.len()), Some(48));
        assert!(!cfg.mana_enabled);
        assert_eq!(cfg.overlay_x, 420);
    }
}
