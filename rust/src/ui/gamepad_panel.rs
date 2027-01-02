//! 設定用手把示意圖：直接使用參考圖裁出的五款手把，並可點選綁定喝水鍵。

use egui::{
    pos2, Color32, ColorImage, Context, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2,
};

use crate::core::gamepad::{
    button_held, display_binding_label_for, held_pad_mask, is_pad_binding, parse_pad_button,
    PadButton, PadFamily,
};
use crate::ui::theme::{
    mini_picker_chip, ACCENT_HP, ACCENT_MP, BG_INPUT_SLOT, BORDER_CARD, TEXT_MUTED, TEXT_SECONDARY,
};

const DS4_PNG: &[u8] = include_bytes!("../../assets/pads/dualshock4.png");
const DUALSENSE_PNG: &[u8] = include_bytes!("../../assets/pads/dualsense.png");
const STEAM_PNG: &[u8] = include_bytes!("../../assets/pads/steam.png");
const XBOX_PNG: &[u8] = include_bytes!("../../assets/pads/xbox.png");
const SWITCH_PNG: &[u8] = include_bytes!("../../assets/pads/switch.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadBindTarget {
    Heal,
    Mana,
}

#[derive(Clone, Copy)]
struct UvHit {
    button: PadButton,
    u: f32,
    v: f32,
    su: f32,
    sv: f32,
}

pub fn draw_gamepad_settings(
    ui: &mut Ui,
    layout: &mut String,
    family: PadFamily,
    heal_key: &str,
    mana_key: &str,
    bind_target: &mut PadBindTarget,
) -> Option<PadButton> {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("手把樣式").size(12.0).color(TEXT_SECONDARY));
        for option in [
            PadFamily::Auto,
            PadFamily::DualShock4,
            PadFamily::DualSense,
            PadFamily::Steam,
            PadFamily::Xbox,
            PadFamily::Switch,
        ] {
            let selected = PadFamily::parse(layout) == option;
            if mini_picker_chip(ui, option.title(), selected, option.title()) {
                *layout = option.id().to_string();
            }
        }
    });
    ui.label(
        egui::RichText::new(format!("目前顯示 {}", family_full_name(family)))
            .size(11.0)
            .color(TEXT_MUTED),
    );
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("點圖綁定").size(12.0).color(TEXT_SECONDARY));
        if mini_picker_chip(ui, "補血", *bind_target == PadBindTarget::Heal, "點手把鍵綁到補血")
        {
            *bind_target = PadBindTarget::Heal;
        }
        if mini_picker_chip(ui, "補魔", *bind_target == PadBindTarget::Mana, "點手把鍵綁到補魔")
        {
            *bind_target = PadBindTarget::Mana;
        }
    });

    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 248.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), BG_INPUT_SLOT);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, BORDER_CARD),
        StrokeKind::Inside,
    );

    let held = held_pad_mask();
    let heal_btn = parse_pad_button(heal_key).filter(|_| is_pad_binding(heal_key));
    let mana_btn = parse_pad_button(mana_key).filter(|_| is_pad_binding(mana_key));
    let mut clicked = None;

    let shoulder_y = rect.top() + 16.0;
    for (button, x) in [
        (PadButton::Lt, rect.center().x - 132.0),
        (PadButton::Lb, rect.center().x - 78.0),
        (PadButton::Rb, rect.center().x + 78.0),
        (PadButton::Rt, rect.center().x + 132.0),
    ] {
        let hit = Rect::from_center_size(pos2(x, shoulder_y), Vec2::new(48.0, 18.0));
        if interact_button(ui, hit, button, heal_btn, mana_btn, held, family, true) {
            clicked = Some(button);
        }
    }

    if let Some(tex) = pad_texture(ui.ctx(), family) {
        let img = fit_image(rect.shrink2(Vec2::new(18.0, 28.0)), tex.size_vec2());
        ui.painter().image(
            tex.id(),
            img,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        for hit in face_hits(family) {
            let button_rect = uv_rect(img, hit.u, hit.v, hit.su, hit.sv);
            if interact_button(
                ui,
                button_rect,
                hit.button,
                heal_btn,
                mana_btn,
                held,
                family,
                false,
            ) {
                clicked = Some(hit.button);
            }
        }
    }

    ui.horizontal(|ui| {
        legend_dot(ui, ACCENT_HP, "補血");
        legend_dot(ui, ACCENT_MP, "補魔");
        ui.label(
            egui::RichText::new(format!(
                "補血 {}　補魔 {}",
                display_binding_label_for(heal_key, family),
                display_binding_label_for(mana_key, family)
            ))
            .size(11.0)
            .color(TEXT_MUTED),
        );
    });
    clicked
}

fn family_full_name(family: PadFamily) -> &'static str {
    match family {
        PadFamily::Auto => "自動",
        PadFamily::DualShock4 => "DualShock 4",
        PadFamily::DualSense => "DualSense",
        PadFamily::Steam => "Steam Controller",
        PadFamily::Xbox => "Xbox",
        PadFamily::Switch => "Switch Pro",
    }
}

fn pad_texture(ctx: &Context, family: PadFamily) -> Option<TextureHandle> {
    let family = if family == PadFamily::Auto {
        PadFamily::Xbox
    } else {
        family
    };
    let id = Id::new(("pad_ref_tex", family.id()));
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(tex);
    }
    let bytes = match family {
        PadFamily::DualShock4 => DS4_PNG,
        PadFamily::DualSense => DUALSENSE_PNG,
        PadFamily::Steam => STEAM_PNG,
        PadFamily::Switch => SWITCH_PNG,
        PadFamily::Xbox | PadFamily::Auto => XBOX_PNG,
    };
    let image = decode_png(bytes)?;
    let tex = ctx.load_texture(family.id(), image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

fn decode_png(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

fn fit_image(area: Rect, size: Vec2) -> Rect {
    let scale = (area.width() / size.x).min(area.height() / size.y);
    let draw = size * scale;
    Rect::from_center_size(area.center(), draw)
}

fn uv_rect(img: Rect, u: f32, v: f32, su: f32, sv: f32) -> Rect {
    Rect::from_center_size(
        pos2(img.left() + img.width() * u, img.top() + img.height() * v),
        Vec2::new(img.width() * su, img.height() * sv),
    )
}

fn face_hits(family: PadFamily) -> Vec<UvHit> {
    match family {
        PadFamily::DualShock4 => vec![
            hit(PadButton::Back, 0.30, 0.16, 0.08, 0.08),
            hit(PadButton::Start, 0.70, 0.16, 0.08, 0.08),
            hit(PadButton::Y, 0.800, 0.197, 0.08, 0.11),
            hit(PadButton::X, 0.732, 0.302, 0.08, 0.11),
            hit(PadButton::B, 0.868, 0.302, 0.08, 0.11),
            hit(PadButton::A, 0.800, 0.407, 0.08, 0.11),
            hit(PadButton::DpadUp, 0.197, 0.221, 0.08, 0.12),
            hit(PadButton::DpadLeft, 0.146, 0.302, 0.09, 0.11),
            hit(PadButton::DpadRight, 0.250, 0.302, 0.09, 0.11),
            hit(PadButton::DpadDown, 0.198, 0.381, 0.08, 0.12),
            hit(PadButton::Ls, 0.342, 0.500, 0.13, 0.20),
            hit(PadButton::Rs, 0.649, 0.500, 0.13, 0.20),
        ],
        PadFamily::DualSense => vec![
            hit(PadButton::Back, 0.269, 0.149, 0.07, 0.08),
            hit(PadButton::Start, 0.728, 0.149, 0.07, 0.08),
            hit(PadButton::Y, 0.800, 0.204, 0.08, 0.11),
            hit(PadButton::X, 0.740, 0.293, 0.08, 0.11),
            hit(PadButton::B, 0.860, 0.293, 0.08, 0.11),
            hit(PadButton::A, 0.800, 0.382, 0.08, 0.11),
            hit(PadButton::DpadUp, 0.198, 0.227, 0.08, 0.12),
            hit(PadButton::DpadLeft, 0.146, 0.304, 0.09, 0.11),
            hit(PadButton::DpadRight, 0.250, 0.304, 0.09, 0.11),
            hit(PadButton::DpadDown, 0.197, 0.381, 0.08, 0.12),
            hit(PadButton::Ls, 0.348, 0.515, 0.13, 0.20),
            hit(PadButton::Rs, 0.649, 0.515, 0.13, 0.20),
        ],
        PadFamily::Steam => {
            let mut hits = vec![
                hit(PadButton::Y, 0.794, 0.172, 0.08, 0.10),
                hit(PadButton::X, 0.738, 0.248, 0.08, 0.10),
                hit(PadButton::B, 0.851, 0.248, 0.08, 0.10),
                hit(PadButton::A, 0.795, 0.327, 0.08, 0.10),
                hit(PadButton::Ls, 0.356, 0.356, 0.13, 0.17),
                hit(PadButton::Rs, 0.636, 0.355, 0.13, 0.17),
                hit(PadButton::Back, 0.42, 0.18, 0.07, 0.08),
                hit(PadButton::Start, 0.58, 0.18, 0.07, 0.08),
            ];
            hits.extend(dpad_hits(0.200, 0.249, 0.16, 0.22));
            hits
        }
        PadFamily::Xbox | PadFamily::Auto => {
            let mut hits = vec![
                hit(PadButton::Y, 0.754, 0.195, 0.09, 0.12),
                hit(PadButton::X, 0.687, 0.290, 0.09, 0.12),
                hit(PadButton::B, 0.823, 0.290, 0.09, 0.12),
                hit(PadButton::A, 0.754, 0.384, 0.09, 0.12),
                hit(PadButton::Ls, 0.243, 0.279, 0.13, 0.18),
                hit(PadButton::Rs, 0.634, 0.489, 0.13, 0.18),
                hit(PadButton::Back, 0.43, 0.20, 0.07, 0.08),
                hit(PadButton::Start, 0.57, 0.20, 0.07, 0.08),
            ];
            hits.extend(dpad_hits(0.371, 0.500, 0.15, 0.20));
            hits
        }
        PadFamily::Switch => {
            let mut hits = vec![
                hit(PadButton::Y, 0.753, 0.177, 0.09, 0.12),
                hit(PadButton::X, 0.678, 0.280, 0.09, 0.12),
                hit(PadButton::B, 0.828, 0.280, 0.09, 0.12),
                hit(PadButton::A, 0.753, 0.374, 0.09, 0.12),
                hit(PadButton::Ls, 0.234, 0.273, 0.13, 0.18),
                hit(PadButton::Rs, 0.625, 0.474, 0.13, 0.18),
                hit(PadButton::Back, 0.40, 0.16, 0.07, 0.08),
                hit(PadButton::Start, 0.60, 0.16, 0.07, 0.08),
            ];
            hits.extend(dpad_hits(0.356, 0.486, 0.15, 0.21));
            hits
        }
    }
}

fn dpad_hits(u: f32, v: f32, su: f32, sv: f32) -> [UvHit; 4] {
    [
        hit(PadButton::DpadUp, u, v - sv * 0.28, su * 0.42, sv * 0.42),
        hit(PadButton::DpadDown, u, v + sv * 0.28, su * 0.42, sv * 0.42),
        hit(PadButton::DpadLeft, u - su * 0.28, v, su * 0.42, sv * 0.42),
        hit(PadButton::DpadRight, u + su * 0.28, v, su * 0.42, sv * 0.42),
    ]
}

fn hit(button: PadButton, u: f32, v: f32, su: f32, sv: f32) -> UvHit {
    UvHit {
        button,
        u,
        v,
        su,
        sv,
    }
}

fn interact_button(
    ui: &mut Ui,
    rect: Rect,
    button: PadButton,
    heal_btn: Option<PadButton>,
    mana_btn: Option<PadButton>,
    held: u32,
    family: PadFamily,
    labeled: bool,
) -> bool {
    let resp = ui.interact(rect, ui.id().with(button.id()), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let heal = heal_btn == Some(button);
    let mana = mana_btn == Some(button);
    let pressed = button_held(held, button);
    if labeled || heal || mana || pressed || resp.hovered() {
        let fill = if heal {
            ACCENT_HP
        } else if mana {
            ACCENT_MP
        } else if pressed {
            Color32::from_rgb(236, 238, 242)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 36)
        };
        let painter = ui.painter();
        if labeled {
            painter.rect_filled(rect, CornerRadius::same(5), fill);
            painter.rect_stroke(
                rect,
                CornerRadius::same(5),
                Stroke::new(1.0_f32, BORDER_CARD),
                StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                button.label_for(family),
                egui::FontId::proportional(10.0),
                if heal || mana || pressed {
                    Color32::from_rgb(15, 23, 42)
                } else {
                    Color32::from_rgb(226, 232, 240)
                },
            );
        } else {
            painter.circle_stroke(
                rect.center(),
                rect.width().min(rect.height()) * 0.48,
                Stroke::new(2.0_f32, fill),
            );
        }
    }
    resp.clicked()
}

fn legend_dot(ui: &mut Ui, color: Color32, label: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
    ui.label(egui::RichText::new(label).size(11.0).color(TEXT_SECONDARY));
}
