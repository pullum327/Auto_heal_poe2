//! 精簡毛玻璃 2.0（Frosted Glass 2.0）設計 Token 與高質感自繪元件。
//! 使用 `css_rgba`（線性預乘而非 egui 預設 gamma 提亮），確保半透明深色玻璃與語意漸層在實際桌面與遊戲畫面上維持深邃對比、不泛白灰霧。

use egui::epaint::{Mesh, Vertex};
use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, Visuals,
};

/// 以標準 CSS sRGB alpha 混合語意建構預乘 `Color32`，避免 `Color32::from_rgba_unmultiplied`
/// 在低透明度（5%~15%）時因 gamma 轉換過度提亮而產生泛白灰霧感。
#[inline]
pub const fn css_rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let pr = ((r as u16 * a as u16 + 127) / 255) as u8;
    let pg = ((g as u16 * a as u16 + 127) / 255) as u8;
    let pb = ((b as u16 * a as u16 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(pr, pg, pb, a)
}

#[inline]
fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8
}

// --- 精簡毛玻璃 2.0 色彩系統 ---
pub const BG_WINDOW: Color32 = css_rgba(16, 18, 24, 224); // #101218 @ 88%（深邃不透白，疊遊戲清晰）
pub const BG_WINDOW_SOLID: Color32 = Color32::from_rgb(18, 20, 26); // #12141A
pub const BG_CARD_BASE: Color32 = css_rgba(25, 28, 36, 232); // #191C24（卡片深底）
pub const BG_INPUT_SLOT: Color32 = Color32::from_rgb(20, 24, 32); // #141820 深色槽位

pub const BORDER_WINDOW: Color32 = css_rgba(255, 255, 255, 36); // white 14%
pub const BORDER_CARD: Color32 = css_rgba(255, 255, 255, 24); // white 9.5%
pub const DIVIDER_LINE: Color32 = css_rgba(255, 255, 255, 22); // white 8.5%

pub const ACCENT_HP: Color32 = Color32::from_rgb(244, 63, 94); // #F43F5E (Rose 500)
pub const ACCENT_HP_SOFT: Color32 = Color32::from_rgb(254, 205, 211); // #FECDD3 (Rose 200)
pub const ACCENT_MP: Color32 = Color32::from_rgb(59, 130, 246); // #3B82F6 (Blue 500)
pub const ACCENT_MP_SOFT: Color32 = Color32::from_rgb(191, 219, 254); // #BFDBFE (Blue 200)
pub const ACCENT_PRIMARY_BTN: Color32 = Color32::from_rgb(37, 99, 235); // #2563EB (Blue 600)

pub const STATUS_IDLE: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B (Amber 500)
pub const STATUS_IDLE_TEXT: Color32 = Color32::from_rgb(253, 230, 138); // #FDE68A (Amber 200)
pub const STATUS_ACTIVE: Color32 = Color32::from_rgb(52, 211, 153); // #34D399 (Emerald 400)
pub const STATUS_ACTIVE_TEXT: Color32 = Color32::from_rgb(167, 243, 208); // #A7F3D0 (Emerald 200)
pub const STATUS_PAUSED: Color32 = Color32::from_rgb(244, 63, 94); // #F43F5E (Rose 500)
pub const STATUS_PAUSED_TEXT: Color32 = Color32::from_rgb(254, 205, 211); // #FECDD3 (Rose 200)

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(248, 250, 252); // #F8FAFC
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184); // #94A3B8
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139); // #64748B

pub fn apply_dark_glass_theme(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = css_rgba(18, 20, 26, 246);
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.extreme_bg_color = BG_INPUT_SLOT;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = css_rgba(59, 130, 246, 75);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_MP);

    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: css_rgba(0, 0, 0, 170),
    };

    visuals.widgets.noninteractive.bg_fill = BG_INPUT_SLOT;
    visuals.widgets.noninteractive.weak_bg_fill = BG_INPUT_SLOT;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_CARD);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = BG_INPUT_SLOT;
    visuals.widgets.inactive.weak_bg_fill = BG_INPUT_SLOT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_CARD);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(28, 34, 46);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(28, 34, 46);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, css_rgba(59, 130, 246, 160));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = Color32::from_rgb(32, 40, 56);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(32, 40, 56);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, ACCENT_MP);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);
}

#[inline]
pub fn with_alpha(c: Color32, alpha_mul: f32) -> Color32 {
    c.linear_multiply(alpha_mul.clamp(0.0, 1.0))
}

/// 繪製精簡毛玻璃 2.0 主視窗底殼（均勻深色透明度，無上下亮度斷層，統一圓角與 1px 描邊）。
pub fn paint_dark_glass_window(painter: &Painter, rect: Rect, radius: u8, solid: bool) {
    let bg = if solid { BG_WINDOW_SOLID } else { BG_WINDOW };
    let cr = CornerRadius::same(radius);
    painter.rect_filled(rect, cr, bg);
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(1.0_f32, BORDER_WINDOW),
        StrokeKind::Inside,
    );
}

/// 風格 3（精簡毛玻璃 2.0）資源卡片底框：
/// 深邃暗玻璃基底（#181B23）＋左側 4px 語意色條＋柔和不泛白的低飽和橫向微漸層＋1px 細緻玻璃框。
pub fn paint_resource_card_bg(
    painter: &Painter,
    rect: Rect,
    accent: Color32,
    active: bool,
    opacity_scale: f32,
    flash_strength: f32,
) {
    let cr = CornerRadius::same(11);

    // 深邃暗玻璃基底（對齊 CSS white/3% over #12141A -> #181B23，不再泛灰白）
    let base_a = (218.0 * opacity_scale).round().clamp(0.0, 255.0) as u8;
    let base_r: u8 = 23;
    let base_g: u8 = 26;
    let base_b: u8 = 34;
    painter.rect_filled(rect, cr, css_rgba(base_r, base_g, base_b, base_a));

    if active {
        // 以真 sRGB 混色計算左側微色調（13% accent 疊加在 #171A22 上，觸發時提亮至 ~32%）
        let tint_t = (0.13 + 0.20 * flash_strength) * opacity_scale;
        let lr = lerp_u8(base_r, accent.r(), tint_t);
        let lg = lerp_u8(base_g, accent.g(), tint_t);
        let lb = lerp_u8(base_b, accent.b(), tint_t);

        let grad_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 5.0, rect.top() + 1.5),
            Pos2::new(rect.left() + rect.width() * 0.68, rect.bottom() - 1.5),
        );
        let c_left = css_rgba(lr, lg, lb, base_a);
        let c_right = css_rgba(base_r, base_g, base_b, 0);

        let mut mesh = Mesh::default();
        mesh.vertices = vec![
            Vertex { pos: grad_rect.left_top(), uv: Pos2::ZERO, color: c_left },
            Vertex { pos: grad_rect.right_top(), uv: Pos2::ZERO, color: c_right },
            Vertex { pos: grad_rect.right_bottom(), uv: Pos2::ZERO, color: c_right },
            Vertex { pos: grad_rect.left_bottom(), uv: Pos2::ZERO, color: c_left },
        ];
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        painter.add(Shape::mesh(mesh));
    }

    // 左側 4px 語意色條（內縮避開外框圓角，不溢出）
    let bar_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 1.5, rect.top() + 6.0),
        Pos2::new(rect.left() + 5.5, rect.bottom() - 6.0),
    );
    let bar_color = if active {
        with_alpha(accent, opacity_scale)
    } else {
        css_rgba(100, 116, 139, (125.0 * opacity_scale) as u8)
    };
    painter.rect_filled(bar_rect, CornerRadius::same(2), bar_color);

    // 觸發瞬間柔和外暈
    if active && flash_strength > 0.02 {
        let glow_a = (110.0 * flash_strength * opacity_scale).round() as u8;
        painter.rect_stroke(
            rect.expand(1.0),
            CornerRadius::same(12),
            Stroke::new(1.6_f32, css_rgba(accent.r(), accent.g(), accent.b(), glow_a)),
            StrokeKind::Outside,
        );
    }

    // 外框：平時為細緻淡白玻璃線（white 10%），觸發瞬間閃亮語意色
    let border = if active && flash_strength > 0.02 {
        let a = ((0.28 + 0.62 * flash_strength) * 255.0 * opacity_scale).clamp(0.0, 255.0) as u8;
        css_rgba(accent.r(), accent.g(), accent.b(), a)
    } else {
        css_rgba(255, 255, 255, (26.0 * opacity_scale) as u8)
    };
    painter.rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);
}

/// 設定視窗專用的全寬暗黑發光滑桿。
pub fn paint_dark_glow_slider(
    ui: &mut Ui,
    val: &mut i32,
    min: i32,
    max: i32,
    accent: Color32,
) -> bool {
    let total_h = 20.0_f32;
    let track_h = 6.0_f32;
    let (alloc, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), total_h),
        Sense::click_and_drag(),
    );
    let painter = ui.painter();

    let pad_x = 8.0_f32;
    let track = Rect::from_min_max(
        Pos2::new(alloc.left() + pad_x, alloc.center().y - track_h * 0.5),
        Pos2::new(
            (alloc.right() - pad_x).max(alloc.left() + pad_x + 10.0),
            alloc.center().y + track_h * 0.5,
        ),
    );
    let cr = CornerRadius::same(3);

    painter.rect_filled(track, cr, css_rgba(255, 255, 255, 32));

    let mut changed = false;
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let u = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
            let next = (min as f32 + u * (max - min) as f32).round() as i32;
            let clamped = next.clamp(min, max);
            if clamped != *val {
                *val = clamped;
                changed = true;
            }
        }
    }

    let frac = ((*val - min) as f32 / (max - min).max(1) as f32).clamp(0.0, 1.0);
    let knob_x = track.left() + track.width() * frac;
    let fill_w = (knob_x - track.left()).max(0.0);

    if fill_w > 1.0 {
        let fill_rect = Rect::from_min_size(track.min, Vec2::new(fill_w, track_h));
        painter.rect_filled(
            fill_rect.expand2(Vec2::new(1.0, 1.5)),
            CornerRadius::same(4),
            css_rgba(accent.r(), accent.g(), accent.b(), 64),
        );
        painter.rect_filled(fill_rect, cr, accent);
    }

    let center = Pos2::new(knob_x, alloc.center().y);
    let knob_r = if resp.hovered() || resp.dragged() { 7.5 } else { 6.5 };
    painter.circle_filled(center, knob_r + 2.5, css_rgba(accent.r(), accent.g(), accent.b(), 68));
    painter.circle_filled(center, knob_r, Color32::WHITE);
    painter.circle_stroke(center, knob_r, Stroke::new(1.8_f32, accent));

    changed
}

/// 精簡毛玻璃 2.0 進度條（7px 圓角軌道 + 2px 白色門檻刻度 + 拖曳調整門檻）。
pub fn paint_interactive_glow_bar(
    ui: &mut Ui,
    id: egui::Id,
    fraction: f32,
    threshold_pct: i32,
    accent: Color32,
    active: bool,
    opacity_scale: f32,
    interactive: bool,
) -> Option<i32> {
    let track_h = 7.0_f32;
    let total_h = 16.0_f32;
    let sense = if interactive {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (alloc, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), total_h), sense);
    let painter = ui.painter();

    let bar_y = alloc.center().y - track_h * 0.5;
    let track = Rect::from_min_size(
        Pos2::new(alloc.left(), bar_y),
        Vec2::new(alloc.width(), track_h),
    );
    let cr = CornerRadius::same(4);

    // 深色槽位軌道底（真實 12% 白，不刺眼）
    painter.rect_filled(
        track,
        cr,
        css_rgba(255, 255, 255, (32.0 * opacity_scale) as u8),
    );

    let fill_color = if active {
        with_alpha(accent, opacity_scale)
    } else {
        with_alpha(TEXT_MUTED, opacity_scale)
    };

    let frac = fraction.clamp(0.0, 1.0);
    if frac > 0.005 {
        let fill_w = (track.width() * frac).max(6.0).min(track.width());
        let fill_rect = Rect::from_min_size(track.min, Vec2::new(fill_w, track_h));

        if active {
            let glow_rect = fill_rect.expand2(Vec2::new(1.0, 2.0));
            painter.rect_filled(
                glow_rect,
                CornerRadius::same(5),
                css_rgba(accent.r(), accent.g(), accent.b(), (52.0 * opacity_scale) as u8),
            );
        }

        painter.rect_filled(fill_rect, cr, fill_color);
    }

    // 門檻標記線（寬 2px、高 14px 跨越進度條）
    let t_frac = (threshold_pct as f32 / 100.0).clamp(0.10, 0.90);
    let tx = track.left() + track.width() * t_frac;
    let tick_color = if resp.hovered() || resp.dragged() {
        Color32::WHITE
    } else {
        css_rgba(248, 250, 252, (235.0 * opacity_scale) as u8)
    };
    let tick_rect = Rect::from_center_size(Pos2::new(tx, alloc.center().y), Vec2::new(2.0, 14.0));
    painter.rect_filled(tick_rect, CornerRadius::same(1), tick_color);

    let mut updated: Option<i32> = None;
    if interactive {
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let u = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.10, 0.90);
                let pct = (u * 100.0).round() as i32;
                if pct != threshold_pct {
                    updated = Some(pct);
                }
            }
        }
        let _ = id;
    }

    updated
}

/// 精簡毛玻璃 2.0 Toggle Switch（40×21px，純淨圓角膠囊＋純白滑球）。
pub fn paint_glow_switch(
    ui: &mut Ui,
    on: bool,
    accent: Color32,
    opacity_scale: f32,
) -> bool {
    let size = Vec2::new(40.0, 21.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let cr = CornerRadius::same(11);

    if on {
        let fill = css_rgba(accent.r(), accent.g(), accent.b(), (240.0 * opacity_scale) as u8);
        painter.rect_filled(rect, cr, fill);
    } else {
        let fill = css_rgba(
            255,
            255,
            255,
            (if resp.hovered() { 56.0 } else { 38.0 } * opacity_scale) as u8,
        );
        painter.rect_filled(rect, cr, fill);
    }

    let knob_r = 7.8_f32;
    let knob_x = if on {
        rect.right() - knob_r - 2.6
    } else {
        rect.left() + knob_r + 2.6
    };
    let knob_color = css_rgba(255, 255, 255, (250.0 * opacity_scale) as u8);
    painter.circle_filled(Pos2::new(knob_x, rect.center().y), knob_r, knob_color);

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// 頂部語意著色狀態膠囊（風格 3：翡翠綠／琥珀橘／警戒紅深色半透明膠囊）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudStatusKind {
    Active,
    Idle,
    Paused,
}

pub fn paint_status_pill(
    ui: &mut Ui,
    kind: HudStatusKind,
    label: &str,
    tooltip: &str,
    time_sec: f64,
) {
    let (dot_color, bg_color, border_color, text_color) = match kind {
        HudStatusKind::Active => (
            STATUS_ACTIVE,
            css_rgba(16, 185, 129, 38),
            css_rgba(52, 211, 153, 96),
            STATUS_ACTIVE_TEXT,
        ),
        HudStatusKind::Idle => (
            STATUS_IDLE,
            css_rgba(245, 158, 11, 38),
            css_rgba(251, 191, 36, 96),
            STATUS_IDLE_TEXT,
        ),
        HudStatusKind::Paused => (
            STATUS_PAUSED,
            css_rgba(244, 63, 94, 38),
            css_rgba(251, 113, 133, 96),
            STATUS_PAUSED_TEXT,
        ),
    };

    let resp = egui::Frame::NONE
        .fill(bg_color)
        .stroke(Stroke::new(1.0_f32, border_color))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                let p = ui.painter();

                if kind == HudStatusKind::Active {
                    let pulse = ((time_sec * 3.0).sin() * 0.5 + 0.5) as f32;
                    let glow_r = 3.2 + pulse * 2.5;
                    let glow_a = (55.0 + pulse * 75.0) as u8;
                    p.circle_filled(
                        dot_r.center(),
                        glow_r,
                        css_rgba(dot_color.r(), dot_color.g(), dot_color.b(), glow_a),
                    );
                }
                p.circle_filled(dot_r.center(), 3.0, dot_color);
                ui.label(egui::RichText::new(label).size(11.5).strong().color(text_color));
            });
        })
        .response;
    resp.on_hover_text(tooltip);
}

/// 標題列向量圖示按鈕（全部純向量繪製、無 Emoji／缺字風險）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderIconKind {
    CollapseMini,
    ExpandFull,
    MinimizeTray,
    Settings,
    Close,
}

pub fn header_vector_button(ui: &mut Ui, kind: HeaderIconKind, tooltip: &str) -> bool {
    let is_expand = kind == HeaderIconKind::ExpandFull;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();

    if is_expand {
        let bg = if hovered {
            css_rgba(255, 255, 255, 30)
        } else {
            css_rgba(255, 255, 255, 16)
        };
        painter.rect_filled(rect, CornerRadius::same(6), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, BORDER_CARD),
            StrokeKind::Inside,
        );
    } else if hovered {
        let hover_bg = match kind {
            HeaderIconKind::Close => css_rgba(244, 63, 94, 48),
            _ => css_rgba(255, 255, 255, 26),
        };
        painter.rect_filled(rect, CornerRadius::same(6), hover_bg);
    }

    let fg = match kind {
        HeaderIconKind::Close if hovered => Color32::from_rgb(254, 205, 211),
        _ if hovered => TEXT_PRIMARY,
        _ => TEXT_SECONDARY,
    };

    let c = rect.center();
    let stroke = Stroke::new(1.4_f32, fg);
    match kind {
        HeaderIconKind::CollapseMini => {
            painter.line_segment(
                [Pos2::new(c.x - 4.8, c.y - 2.1), Pos2::new(c.x + 4.8, c.y - 2.1)],
                Stroke::new(1.5_f32, if hovered { ACCENT_HP } else { fg }),
            );
            painter.line_segment(
                [Pos2::new(c.x - 4.8, c.y + 2.1), Pos2::new(c.x + 4.8, c.y + 2.1)],
                Stroke::new(1.5_f32, if hovered { ACCENT_MP } else { fg }),
            );
        }
        HeaderIconKind::ExpandFull => {
            painter.line_segment(
                [Pos2::new(c.x - 4.0, c.y + 4.0), Pos2::new(c.x + 4.0, c.y - 4.0)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + 0.2, c.y - 4.0), Pos2::new(c.x + 4.0, c.y - 4.0)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y - 0.2)],
                stroke,
            );
        }
        HeaderIconKind::MinimizeTray => {
            painter.line_segment(
                [Pos2::new(c.x - 4.2, c.y + 3.5), Pos2::new(c.x + 4.2, c.y + 3.5)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - 3.8), Pos2::new(c.x, c.y + 1.0)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - 2.4, c.y - 1.2), Pos2::new(c.x, c.y + 1.2)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + 2.4, c.y - 1.2), Pos2::new(c.x, c.y + 1.2)],
                stroke,
            );
        }
        HeaderIconKind::Settings => {
            painter.circle_stroke(c, 3.6, Stroke::new(1.3_f32, fg));
            painter.circle_filled(c, 1.3, fg);
            for i in 0..6 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_3;
                let (sin_a, cos_a) = ang.sin_cos();
                let p1 = Pos2::new(c.x + cos_a * 3.8, c.y + sin_a * 3.8);
                let p2 = Pos2::new(c.x + cos_a * 5.6, c.y + sin_a * 5.6);
                painter.line_segment([p1, p2], Stroke::new(1.4_f32, fg));
            }
        }
        HeaderIconKind::Close => {
            painter.line_segment(
                [Pos2::new(c.x - 3.8, c.y - 3.8), Pos2::new(c.x + 3.8, c.y + 3.8)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + 3.8, c.y - 3.8), Pos2::new(c.x - 3.8, c.y + 3.8)],
                stroke,
            );
        }
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(tooltip);
    clicked
}

/// Mini HUD 用的精簡向量圖示按鈕（複製／已複製），風格對齊標題列圖示。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniIconKind {
    Copy,
    Copied,
    ChevronDown,
    ChevronUp,
}

pub fn mini_vector_icon_button(ui: &mut Ui, kind: MiniIconKind, tooltip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    let bg = if hovered {
        css_rgba(255, 255, 255, 30)
    } else {
        css_rgba(255, 255, 255, 16)
    };
    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, BORDER_CARD),
        StrokeKind::Inside,
    );

    let fg = if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY };
    let c = rect.center();
    match kind {
        MiniIconKind::Copy => {
            let stroke = Stroke::new(1.25_f32, fg);
            let back = Rect::from_min_size(Pos2::new(c.x - 2.4, c.y - 5.0), Vec2::new(7.0, 8.2));
            let front = Rect::from_min_size(Pos2::new(c.x - 4.6, c.y - 3.0), Vec2::new(7.0, 8.2));
            painter.rect_stroke(back, CornerRadius::same(1), stroke, StrokeKind::Inside);
            painter.rect_filled(front, CornerRadius::same(1), css_rgba(16, 18, 24, 230));
            painter.rect_stroke(front, CornerRadius::same(1), stroke, StrokeKind::Inside);
        }
        MiniIconKind::Copied => {
            let stroke = Stroke::new(1.5_f32, STATUS_ACTIVE);
            painter.line_segment(
                [Pos2::new(c.x - 3.6, c.y + 0.2), Pos2::new(c.x - 1.0, c.y + 2.8)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - 1.0, c.y + 2.8), Pos2::new(c.x + 4.0, c.y - 2.8)],
                stroke,
            );
        }
        MiniIconKind::ChevronDown => {
            let stroke = Stroke::new(1.4_f32, fg);
            painter.line_segment(
                [Pos2::new(c.x - 3.4, c.y - 1.4), Pos2::new(c.x, c.y + 2.0)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y + 2.0), Pos2::new(c.x + 3.4, c.y - 1.4)],
                stroke,
            );
        }
        MiniIconKind::ChevronUp => {
            let stroke = Stroke::new(1.4_f32, fg);
            painter.line_segment(
                [Pos2::new(c.x - 3.4, c.y + 1.4), Pos2::new(c.x, c.y - 2.0)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - 2.0), Pos2::new(c.x + 3.4, c.y + 1.4)],
                stroke,
            );
        }
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(tooltip);
    clicked
}

/// Mini HUD 清單晶片：最短標籤，選中時以藍底標示。
pub fn mini_picker_chip(ui: &mut Ui, label: &str, selected: bool, tooltip: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(10.5),
        if selected { Color32::WHITE } else { TEXT_PRIMARY },
    );
    let width = (galley.size().x + 12.0).max(28.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    let bg = if selected {
        Color32::from_rgb(37, 99, 235)
    } else if hovered {
        css_rgba(255, 255, 255, 30)
    } else {
        css_rgba(255, 255, 255, 16)
    };
    painter.rect_filled(rect, CornerRadius::same(5), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(
            1.0_f32,
            if selected {
                Color32::from_rgb(59, 130, 246)
            } else {
                BORDER_CARD
            },
        ),
        StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        if selected { Color32::WHITE } else { TEXT_PRIMARY },
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(tooltip);
    clicked
}

/// 精簡毛玻璃 2.0 主要按鈕（Blue 600 #2563EB）。
pub fn dark_primary_button(ui: &mut Ui, label: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let hovered = resp.hovered();
    let cr = CornerRadius::same(6);
    let bg = if hovered { ACCENT_MP } else { ACCENT_PRIMARY_BTN };
    let painter = ui.painter();
    painter.rect_filled(rect, cr, bg);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// 精簡毛玻璃 2.0 次要按鈕（border-white/15 bg-white/6）。
pub fn dark_outline_button(
    ui: &mut Ui,
    label: &str,
    width: f32,
    dot_accent: Option<Color32>,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let hovered = resp.hovered();
    let cr = CornerRadius::same(6);
    let bg = if hovered {
        css_rgba(255, 255, 255, 28)
    } else {
        css_rgba(255, 255, 255, 14)
    };
    let border = if hovered {
        css_rgba(255, 255, 255, 64)
    } else {
        BORDER_WINDOW
    };

    let painter = ui.painter();
    painter.rect_filled(rect, cr, bg);
    painter.rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);

    if let Some(dot_c) = dot_accent {
        let galley = painter.layout_no_wrap(
            label.to_string(),
            FontId::proportional(12.0),
            if hovered { TEXT_PRIMARY } else { Color32::from_rgb(226, 232, 240) },
        );
        let total_w = 13.0 + galley.size().x;
        let start_x = rect.center().x - total_w * 0.5;
        painter.circle_filled(Pos2::new(start_x + 3.2, rect.center().y), 3.2, dot_c);
        painter.galley(
            Pos2::new(start_x + 11.0, rect.center().y - galley.size().y * 0.5),
            galley,
            TEXT_PRIMARY,
        );
    } else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.0),
            if hovered { TEXT_PRIMARY } else { Color32::from_rgb(226, 232, 240) },
        );
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}
