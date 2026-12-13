//! 偏好設定視窗 — 暗黑毛玻璃風格（與主 HUD 完全一致，僅回寫編輯欄位）。

use egui::{
    Align, CentralPanel, Color32, Context, CornerRadius, Event, Frame, Key, Layout, Margin,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId,
};

use crate::config::AppConfig;
use crate::ui::theme::{
    dark_outline_button, dark_primary_button, header_vector_button, paint_dark_glass_window,
    paint_dark_glow_slider, paint_glow_switch, HeaderIconKind, ACCENT_HP, ACCENT_MP, BG_CARD_BASE,
    BG_INPUT, BG_WINDOW_SOLID, BORDER_CARD, BORDER_WINDOW, DIVIDER_LINE, TEXT_MUTED, TEXT_PRIMARY,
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
    pub hotkey_heal_toggle: String,
    pub hotkey_mana_toggle: String,
    pub hotkey_master_toggle: String,
    pub orb_radius_percent: f64,
    pub capturing: Option<CaptureField>,
    pub locate_feedback: String,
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
            hotkey_heal_toggle: cfg.hotkey_heal_toggle.clone(),
            hotkey_mana_toggle: cfg.hotkey_mana_toggle.clone(),
            hotkey_master_toggle: cfg.hotkey_master_toggle.clone(),
            orb_radius_percent: cfg.orb_radius_percent,
            capturing: None,
            locate_feedback: String::new(),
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
        cfg.hotkey_heal_toggle = self.hotkey_heal_toggle.clone();
        cfg.hotkey_mana_toggle = self.hotkey_mana_toggle.clone();
        cfg.hotkey_master_toggle = self.hotkey_master_toggle.clone();
        cfg.orb_radius_percent = self.orb_radius_percent;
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

pub fn show_settings_viewport(
    ctx: &Context,
    cfg: &AppConfig,
    draft: &mut SettingsDraft,
) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();

    let builder = ViewportBuilder::default()
        .with_title("POE2 Auto Flask — 設定")
        .with_inner_size([456.0, 628.0])
        .with_min_inner_size([432.0, 540.0])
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
                let panel_rect = ui.max_rect();
                paint_dark_glass_window(ui.painter(), panel_rect, 0, true);

                let drag_rect = egui::Rect::from_min_size(
                    panel_rect.min,
                    Vec2::new(panel_rect.width() - 48.0, 48.0),
                );
                let drag_resp = ui.interact(
                    drag_rect,
                    egui::Id::new("settings_drag_bar"),
                    Sense::drag(),
                );
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                let inner = panel_rect.shrink2(Vec2::new(18.0, 14.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

                    // --- Header ---
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("POE2").size(15.0).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new("偏好設定").size(13.0).color(TEXT_SECONDARY));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if header_vector_button(ui, HeaderIconKind::Close, "關閉") {
                                outcome.close = true;
                            }
                        });
                    });

                    let (sep, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(sep, CornerRadius::ZERO, DIVIDER_LINE);

                    let scroll_h = (ui.available_height() - 48.0).max(200.0);
                    ScrollArea::vertical()
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

                            // 區塊 1：球體定位與偵測曲線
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
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("生命：{life_tag}"))
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                    ui.label(RichText::new("·").size(11.0).color(TEXT_MUTED));
                                    ui.label(
                                        RichText::new(format!("魔力：{mana_tag}"))
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                });

                                if dark_primary_button(
                                    ui,
                                    "一鍵自動定位（POE2 滿血滿魔時按此）",
                                    ui.available_width(),
                                ) {
                                    outcome.auto_locate = true;
                                }

                                if !draft.locate_feedback.is_empty() {
                                    Frame::NONE
                                        .fill(Color32::from_rgba_unmultiplied(59, 130, 246, 28))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgba_unmultiplied(59, 130, 246, 95),
                                        ))
                                        .corner_radius(CornerRadius::same(7))
                                        .inner_margin(Margin::symmetric(10, 6))
                                        .show(ui, |ui| {
                                            ui.set_min_width(ui.available_width());
                                            ui.label(
                                                RichText::new(&draft.locate_feedback)
                                                    .size(11.0)
                                                    .color(Color32::from_rgb(147, 197, 253)),
                                            );
                                        });
                                }

                                ui.horizontal(|ui| {
                                    let btn_w = (ui.available_width() - 8.0) * 0.5;
                                    if dark_outline_button(ui, "手動校正生命球", btn_w, Some(ACCENT_HP)) {
                                        outcome.calibrate_life = true;
                                    }
                                    if dark_outline_button(ui, "手動校正魔力球", btn_w, Some(ACCENT_MP)) {
                                        outcome.calibrate_mana = true;
                                    }
                                });

                                number_row_f64(
                                    ui,
                                    "預設球體半徑",
                                    &mut draft.orb_radius_percent,
                                    5.0..=12.0,
                                    0.5,
                                    " %",
                                );
                            });

                            // 區塊 2：藥水觸發條件
                            dark_section_card(ui, "藥水觸發條件", |ui| {
                                key_row(
                                    ui,
                                    "補血按鍵",
                                    &draft.heal_key,
                                    draft.capturing == Some(CaptureField::HealKey),
                                    || draft.capturing = Some(CaptureField::HealKey),
                                );
                                key_row(
                                    ui,
                                    "補魔按鍵",
                                    &draft.mana_key,
                                    draft.capturing == Some(CaptureField::ManaKey),
                                    || draft.capturing = Some(CaptureField::ManaKey),
                                );

                                ui.add_space(2.0);
                                slider_row(ui, "補血門檻", &mut draft.heal_threshold, ACCENT_HP);
                                slider_row(ui, "補魔門檻", &mut draft.mana_threshold, ACCENT_MP);

                                ui.add_space(2.0);
                                number_row_f64(ui, "補血冷卻", &mut draft.heal_cooldown, 0.25..=5.0, 0.05, " s");
                                number_row_f64(ui, "補魔冷卻", &mut draft.mana_cooldown, 0.25..=5.0, 0.05, " s");
                                number_row_u64(ui, "輪詢間隔", &mut draft.poll_interval_ms, 30..=500, 10.0, " ms");
                                number_row_usize(ui, "移動平均", &mut draft.moving_average_window, 1..=15, 1.0, " 幀");

                                ui.add_space(2.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("僅在 POE2 前景時觸發（防止 Alt+Tab 誤按）")
                                            .size(12.0)
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if paint_glow_switch(ui, draft.require_game_focus, ACCENT_MP, 1.0) {
                                            draft.require_game_focus = !draft.require_game_focus;
                                        }
                                    });
                                });
                            });

                            // 區塊 3：全域熱鍵
                            dark_section_card(ui, "全域熱鍵（支援 Ctrl / Alt / Shift 組合鍵）", |ui| {
                                key_row(
                                    ui,
                                    "補血開關",
                                    &draft.hotkey_heal_toggle,
                                    draft.capturing == Some(CaptureField::HotkeyHeal),
                                    || draft.capturing = Some(CaptureField::HotkeyHeal),
                                );
                                key_row(
                                    ui,
                                    "補魔開關",
                                    &draft.hotkey_mana_toggle,
                                    draft.capturing == Some(CaptureField::HotkeyMana),
                                    || draft.capturing = Some(CaptureField::HotkeyMana),
                                );
                                key_row(
                                    ui,
                                    "全域暫停",
                                    &draft.hotkey_master_toggle,
                                    draft.capturing == Some(CaptureField::HotkeyMaster),
                                    || draft.capturing = Some(CaptureField::HotkeyMaster),
                                );
                            });
                        });

                    let (fsep, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(fsep, CornerRadius::ZERO, DIVIDER_LINE);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if dark_primary_button(ui, "儲存設定", 96.0) {
                            outcome.save = true;
                            outcome.close = true;
                        }
                        if dark_outline_button(ui, "取消", 76.0, None) {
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
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            ui.label(RichText::new(title).size(11.5).strong().color(TEXT_SECONDARY));
            add_contents(ui);
        });
}

fn slider_row(ui: &mut Ui, label: &str, val: &mut i32, accent: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.5).color(TEXT_SECONDARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{val}%")).size(12.5).strong().color(accent));
        });
    });
    paint_dark_glow_slider(ui, val, 10, 90, accent);
}

fn key_row(
    ui: &mut Ui,
    label: &str,
    current_key: &str,
    capturing: bool,
    on_start: impl FnOnce(),
) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(92.0, 28.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
            },
        );
        let btn_w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, 28.0), Sense::click());
        let cr = CornerRadius::same(6);
        let (bg, border, fg, text) = if capturing {
            (
                Color32::from_rgba_unmultiplied(59, 130, 246, 38),
                Stroke::new(1.5_f32, ACCENT_MP),
                Color32::from_rgb(147, 197, 253),
                "請按下按鍵… (Esc 取消)".to_string(),
            )
        } else if resp.hovered() {
            (
                Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                Stroke::new(1.0_f32, ACCENT_MP),
                TEXT_PRIMARY,
                current_key.to_ascii_uppercase(),
            )
        } else {
            (
                BG_INPUT,
                Stroke::new(1.0_f32, BORDER_WINDOW),
                TEXT_PRIMARY,
                current_key.to_ascii_uppercase(),
            )
        };
        let painter = ui.painter();
        painter.rect_filled(rect, cr, bg);
        painter.rect_stroke(rect, cr, border, StrokeKind::Inside);
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(12.0),
            fg,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            on_start();
        }
    });
}

fn number_row_f64(
    ui: &mut Ui,
    label: &str,
    val: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    suffix: &str,
) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(92.0, 26.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
            },
        );
        ui.add(
            egui::DragValue::new(val)
                .range(range)
                .speed(step)
                .fixed_decimals(2)
                .suffix(suffix),
        );
    });
}

fn number_row_u64(
    ui: &mut Ui,
    label: &str,
    val: &mut u64,
    range: std::ops::RangeInclusive<u64>,
    step: f64,
    suffix: &str,
) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(92.0, 26.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
            },
        );
        ui.add(
            egui::DragValue::new(val)
                .range(range)
                .speed(step)
                .suffix(suffix),
        );
    });
}

fn number_row_usize(
    ui: &mut Ui,
    label: &str,
    val: &mut usize,
    range: std::ops::RangeInclusive<usize>,
    step: f64,
    suffix: &str,
) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(92.0, 26.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
            },
        );
        ui.add(
            egui::DragValue::new(val)
                .range(range)
                .speed(step)
                .suffix(suffix),
        );
    });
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
