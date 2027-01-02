//! 碑牌／地圖正則分頁、預設下拉與複製按鈕。

use egui::{
    Color32, Context, CornerRadius, Id, RichText, Sense, Stroke, Ui, Vec2,
};

use crate::config::OverlayTab;
use crate::core::tablet_regex::{
    resolve_tablet_regex_preset, tablet_regex_chip_label, tablet_regex_picker_section,
    TabletRegexPreset, TABLET_REGEX_PRESETS,
};
use crate::ui::theme::{
    mini_picker_chip, mini_vector_icon_button, BG_INPUT_SLOT, BORDER_CARD, MiniIconKind, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

#[derive(Debug, Default)]
pub struct TabletRegexUiEvents {
    pub set_preset: Option<String>,
    pub copy_regex: Option<String>,
}

fn mini_regex_picker_id() -> Id {
    Id::new("mini_regex_picker_open")
}

pub fn is_mini_regex_picker_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(mini_regex_picker_id()).unwrap_or(false))
}

fn set_mini_regex_picker_open(ctx: &Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(mini_regex_picker_id(), open));
}

pub fn paint_overlay_tabs(ui: &mut Ui, current: OverlayTab) -> Option<OverlayTab> {
    let mut next = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let tab_w = ((ui.available_width() - 6.0) * 0.5).max(80.0);
        if overlay_tab_button(ui, "藥水", current == OverlayTab::Flask, tab_w) {
            next = Some(OverlayTab::Flask);
        }
        if overlay_tab_button(ui, "碑牌正則", current == OverlayTab::TabletRegex, tab_w) {
            next = Some(OverlayTab::TabletRegex);
        }
    });
    next
}

fn overlay_tab_button(ui: &mut Ui, label: &str, selected: bool, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    let cr = CornerRadius::same(7);
    let bg = if selected {
        Color32::from_rgb(37, 99, 235)
    } else if resp.hovered() {
        Color32::from_rgb(28, 34, 46)
    } else {
        BG_INPUT_SLOT
    };
    let fg = if selected { Color32::WHITE } else { TEXT_SECONDARY };
    let painter = ui.painter();
    painter.rect_filled(rect, cr, bg);
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(1.0_f32, if selected { Color32::from_rgb(59, 130, 246) } else { BORDER_CARD }),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.0),
        fg,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked() && !selected
}

pub fn render_tablet_regex_panel(
    ui: &mut Ui,
    current_preset_id: &str,
    _max_height: f32,
) -> TabletRegexUiEvents {
    let mut events = TabletRegexUiEvents::default();
    ui.label(
        RichText::new("點兩字晶片即可複製，貼到倉庫搜尋框")
            .size(11.0)
            .color(TEXT_MUTED),
    );
    ui.add_space(6.0);
    if let Some(preset) = paint_regex_chip_grid(ui, current_preset_id) {
        events.set_preset = Some(preset.id.to_string());
        events.copy_regex = Some(preset.regex.to_string());
    }
    events
}

fn paint_regex_chip_grid(ui: &mut Ui, current_preset_id: &str) -> Option<&'static TabletRegexPreset> {
    let current = resolve_tablet_regex_preset(current_preset_id);
    let mut chosen = None;
    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
    let mut index = 0;
    while index < TABLET_REGEX_PRESETS.len() {
        let section = tablet_regex_picker_section(&TABLET_REGEX_PRESETS[index]);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.add_sized(
                Vec2::new(28.0, 20.0),
                egui::Label::new(RichText::new(section).size(10.0).color(TEXT_MUTED)),
            );
            while index < TABLET_REGEX_PRESETS.len()
                && tablet_regex_picker_section(&TABLET_REGEX_PRESETS[index]) == section
            {
                let preset = &TABLET_REGEX_PRESETS[index];
                let selected = preset.id == current.id;
                let tip = format!("{} · {}\n點擊即可複製\n{}", preset.group, preset.label, preset.regex);
                if mini_picker_chip(ui, tablet_regex_chip_label(preset), selected, &tip) {
                    chosen = Some(preset);
                }
                index += 1;
            }
        });
    }
    chosen
}

pub fn render_mini_regex_controls(
    ui: &mut Ui,
    current_preset_id: &str,
    toast_msg: Option<&str>,
) -> TabletRegexUiEvents {
    let mut events = TabletRegexUiEvents::default();
    let current = resolve_tablet_regex_preset(current_preset_id);
    let mut picker_open = is_mini_regex_picker_open(ui.ctx());
    ui.spacing_mut().item_spacing.x = 4.0;
    let picker_kind = if picker_open {
        MiniIconKind::ChevronUp
    } else {
        MiniIconKind::ChevronDown
    };
    if mini_vector_icon_button(
        ui,
        picker_kind,
        &format!("預設正則：{}（點擊展開）", current.label),
    ) {
        picker_open = !picker_open;
        set_mini_regex_picker_open(ui.ctx(), picker_open);
        ui.ctx().request_repaint();
    }
    let copied = toast_msg == Some("已複製正則");
    let copy_kind = if copied {
        MiniIconKind::Copied
    } else {
        MiniIconKind::Copy
    };
    let copy_tip = if copied {
        "已複製正則".to_string()
    } else {
        format!("複製「{}」正則", current.label)
    };
    if mini_vector_icon_button(ui, copy_kind, &copy_tip) {
        events.copy_regex = Some(current.regex.to_string());
    }
    events
}

pub fn render_mini_regex_picker(ui: &mut Ui, current_preset_id: &str) -> TabletRegexUiEvents {
    let mut events = TabletRegexUiEvents::default();
    if !is_mini_regex_picker_open(ui.ctx()) {
        return events;
    }
    ui.add_space(2.0);
    if let Some(preset) = paint_regex_chip_grid(ui, current_preset_id) {
        events.set_preset = Some(preset.id.to_string());
        events.copy_regex = Some(preset.regex.to_string());
        set_mini_regex_picker_open(ui.ctx(), false);
    }
    events
}

fn style_dark_combo(ui: &mut Ui) {
    let v = ui.visuals_mut();
    v.override_text_color = Some(TEXT_PRIMARY);
    v.widgets.inactive.bg_fill = BG_INPUT_SLOT;
    v.widgets.inactive.weak_bg_fill = BG_INPUT_SLOT;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.hovered.bg_fill = Color32::from_rgb(28, 34, 46);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(28, 34, 46);
    v.widgets.active.bg_fill = Color32::from_rgb(32, 40, 56);
    v.widgets.open.bg_fill = Color32::from_rgb(32, 40, 56);
}

pub fn preset_combo(
    ui: &mut Ui,
    id_salt: &str,
    current_id: &str,
    width: f32,
    short: bool,
) -> Option<String> {
    style_dark_combo(ui);
    let current = resolve_tablet_regex_preset(current_id);
    let selected_text = if short {
        current.short_label
    } else {
        current.label
    };
    let mut chosen: Option<String> = None;
    egui::ComboBox::from_id_salt(id_salt)
        .width(width)
        .selected_text(selected_text)
        .show_ui(ui, |ui| {
            for preset in TABLET_REGEX_PRESETS {
                let text = if short {
                    format!("{} · {}", preset.group, preset.short_label)
                } else {
                    format!("{} · {}", preset.group, preset.label)
                };
                let resp = ui.selectable_label(preset.id == current.id, text);
                if resp.clicked() {
                    chosen = Some(preset.id.to_string());
                    ui.ctx().copy_text(preset.regex.to_string());
                }
                resp.on_hover_text(format!("點擊即可複製\n{}", preset.regex));
            }
        });
    chosen
}
