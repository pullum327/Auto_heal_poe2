//! 暗黑毛玻璃（Dark Glassmorphism）設計 Token 與高質感自繪元件。

use egui::epaint::{Mesh, Vertex};
use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, Visuals,
};

// --- 規格書 2.1 色彩系統 (Color Palette) ---
pub const BG_WINDOW: Color32 = Color32::from_rgba_premultiplied(15, 17, 22, 218); // rgba(18,20,26,0.85)
pub const BG_WINDOW_SOLID: Color32 = Color32::from_rgb(18, 20, 26); // #12141A
pub const BG_CARD_BASE: Color32 = Color32::from_rgba_premultiplied(11, 11, 11, 11); // rgba(255,255,255,0.04)
pub const BG_INPUT: Color32 = Color32::from_rgba_premultiplied(16, 16, 16, 16);

pub const BORDER_WINDOW: Color32 = Color32::from_rgba_premultiplied(36, 36, 36, 36); // 0.14
pub const BORDER_CARD: Color32 = Color32::from_rgba_premultiplied(24, 24, 24, 24); // 0.09
pub const DIVIDER_LINE: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22); // 0.08

pub const ACCENT_HP: Color32 = Color32::from_rgb(239, 68, 68); // #EF4444
pub const ACCENT_MP: Color32 = Color32::from_rgb(59, 130, 246); // #3B82F6

pub const STATUS_IDLE: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B
pub const STATUS_ACTIVE: Color32 = Color32::from_rgb(16, 185, 129); // #10B981
pub const STATUS_PAUSED: Color32 = Color32::from_rgb(239, 68, 68); // #EF4444

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(248, 250, 252); // #F8FAFC
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184); // #94A3B8
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139); // #64748B

pub fn apply_dark_glass_theme(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = Color32::from_rgba_unmultiplied(22, 25, 34, 244);
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(59, 130, 246, 70);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_MP);

    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
    };

    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(26, 29, 38);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_CARD);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(30, 34, 44);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(30, 34, 44);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_WINDOW);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(40, 46, 60);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(40, 46, 60);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_MP);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = Color32::from_rgb(46, 54, 72);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, ACCENT_MP);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    ctx.set_visuals(visuals);
}

#[inline]
pub fn with_alpha(c: Color32, alpha_mul: f32) -> Color32 {
    c.linear_multiply(alpha_mul.clamp(0.0, 1.0))
}

/// 繪製暗黑毛玻璃主視窗底殼（深色半透明 + 頂部微弱高光 + 1px 亮玻璃框）。
pub fn paint_dark_glass_window(painter: &Painter, rect: Rect, radius: u8, solid: bool) {
    let bg = if solid { BG_WINDOW_SOLID } else { BG_WINDOW };
    painter.rect_filled(rect, CornerRadius::same(radius), bg);

    // 頂部極淡玻璃反光帶
    let sheen = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
        Pos2::new(rect.right() - 1.0, (rect.top() + 26.0).min(rect.bottom())),
    );
    painter.rect_filled(
        sheen,
        CornerRadius {
            nw: radius.saturating_sub(1),
            ne: radius.saturating_sub(1),
            sw: 0,
            se: 0,
        },
        Color32::from_rgba_unmultiplied(255, 255, 255, 8),
    );

    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0_f32, BORDER_WINDOW),
        StrokeKind::Inside,
    );
}

/// 繪製帶 135° 微紅/微藍玻璃漸層與觸發閃光回饋的資源卡片底框。
pub fn paint_resource_card_bg(
    painter: &Painter,
    rect: Rect,
    accent: Color32,
    active: bool,
    opacity_scale: f32,
    flash_strength: f32,
) {
    let cr = CornerRadius::same(10);

    if active {
        // 基底暗玻璃色
        let base_dark = Color32::from_rgba_unmultiplied(
            18,
            20,
            26,
            (130.0 * opacity_scale).round() as u8,
        );
        painter.rect_filled(rect, cr, base_dark);

        // 135° 左上→右下微發光色調漸層（使用內縮 1px 的四頂點 Mesh）
        let inner = rect.shrink(1.0);
        let tl_alpha = ((40.0 + 36.0 * flash_strength) * opacity_scale).min(130.0) as u8;
        let mid_alpha = ((16.0 + 18.0 * flash_strength) * opacity_scale).min(80.0) as u8;
        let br_alpha = (6.0 * opacity_scale) as u8;

        let c_tl = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), tl_alpha);
        let c_tr = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), mid_alpha);
        let c_bl = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), mid_alpha);
        let c_br = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), br_alpha);

        let mut mesh = Mesh::default();
        mesh.vertices = vec![
            Vertex { pos: inner.left_top(), uv: Pos2::ZERO, color: c_tl },
            Vertex { pos: inner.right_top(), uv: Pos2::ZERO, color: c_tr },
            Vertex { pos: inner.right_bottom(), uv: Pos2::ZERO, color: c_br },
            Vertex { pos: inner.left_bottom(), uv: Pos2::ZERO, color: c_bl },
        ];
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        painter.add(Shape::mesh(mesh));

        // 250ms 觸發閃光外暈
        if flash_strength > 0.02 {
            let glow_a = (95.0 * flash_strength * opacity_scale).round() as u8;
            painter.rect_stroke(
                rect.expand(1.5),
                CornerRadius::same(11),
                Stroke::new(
                    2.0_f32,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), glow_a),
                ),
                StrokeKind::Outside,
            );
        }

        // 邊框：預設 0.35，觸發瞬間提升至 0.95
        let border_alpha = ((0.35 + 0.60 * flash_strength) * 255.0 * opacity_scale)
            .clamp(0.0, 255.0) as u8;
        let border = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), border_alpha);
        painter.rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    } else {
        // 停用降噪狀態：中性暗灰底 + 細微灰邊框
        painter.rect_filled(rect, cr, with_alpha(BG_CARD_BASE, opacity_scale));
        painter.rect_stroke(
            rect,
            cr,
            Stroke::new(1.0_f32, with_alpha(BORDER_CARD, opacity_scale)),
            StrokeKind::Inside,
        );
    }
}

/// 設定視窗專用的全寬暗黑發光滑桿（取代 egui 預設短白粗條）。
pub fn paint_dark_glow_slider(
    ui: &mut Ui,
    val: &mut i32,
    min: i32,
    max: i32,
    accent: Color32,
) -> bool {
    let total_h = 22.0_f32;
    let track_h = 6.0_f32;
    let (alloc, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), total_h),
        Sense::click_and_drag(),
    );
    let painter = ui.painter();

    let pad_x = 9.0_f32;
    let track = Rect::from_min_max(
        Pos2::new(alloc.left() + pad_x, alloc.center().y - track_h * 0.5),
        Pos2::new((alloc.right() - pad_x).max(alloc.left() + pad_x + 10.0), alloc.center().y + track_h * 0.5),
    );
    let cr = CornerRadius::same(3);

    // 暗玻璃軌道底色
    painter.rect_filled(track, cr, Color32::from_rgba_unmultiplied(255, 255, 255, 30));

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
            fill_rect.expand2(Vec2::new(1.0, 2.0)),
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 65),
        );
        painter.rect_filled(fill_rect, cr, accent);
    }

    // 發光圓形滑塊
    let center = Pos2::new(knob_x, alloc.center().y);
    let knob_r = if resp.hovered() || resp.dragged() { 8.5 } else { 7.5 };
    painter.circle_filled(
        center,
        knob_r + 3.0,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 65),
    );
    painter.circle_filled(center, knob_r, Color32::from_rgb(248, 250, 252));
    painter.circle_stroke(center, knob_r, Stroke::new(2.0_f32, accent));

    changed
}

/// 規格書 3.2 帶發光軌道、門檻刻度線且「可點擊／拖曳直接調整門檻」的進度條。
/// 若使用者互動修改門檻，回傳 `Some(new_threshold_percent)`。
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
    let total_h = 18.0_f32;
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
    let cr = CornerRadius::same(3);

    // 軌道底色 rgba(255,255,255,0.12)
    painter.rect_filled(
        track,
        cr,
        Color32::from_rgba_unmultiplied(255, 255, 255, (32.0 * opacity_scale) as u8),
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

        // 啟用時柔和外發光
        if active {
            let glow_rect = fill_rect.expand2(Vec2::new(1.5, 2.5));
            painter.rect_filled(
                glow_rect,
                CornerRadius::same(5),
                Color32::from_rgba_unmultiplied(
                    accent.r(),
                    accent.g(),
                    accent.b(),
                    (65.0 * opacity_scale) as u8,
                ),
            );
        }

        painter.rect_filled(fill_rect, cr, fill_color);

        // 軌道上方微亮反光線
        if active && fill_w > 8.0 {
            let hi = Rect::from_min_size(
                Pos2::new(fill_rect.left() + 2.0, fill_rect.top() + 0.5),
                Vec2::new(fill_w - 4.0, 1.5),
            );
            painter.rect_filled(
                hi,
                CornerRadius::same(1),
                Color32::from_rgba_unmultiplied(255, 255, 255, (80.0 * opacity_scale) as u8),
            );
        }
    }

    // 門檻標記線（寬 2px、高 14px、垂直置中跨越進度條）
    let t_frac = (threshold_pct as f32 / 100.0).clamp(0.10, 0.90);
    let tx = track.left() + track.width() * t_frac;
    let tick_color = if resp.hovered() || resp.dragged() {
        Color32::WHITE
    } else {
        Color32::from_rgba_unmultiplied(248, 250, 252, (205.0 * opacity_scale) as u8)
    };
    let tick_rect = Rect::from_center_size(Pos2::new(tx, alloc.center().y), Vec2::new(2.0, 16.0));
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

/// 規格書 3.2 發光 Toggle Switch（38×20px，ON 帶微發光與淺色圓球）。
pub fn paint_glow_switch(
    ui: &mut Ui,
    on: bool,
    accent: Color32,
    opacity_scale: f32,
) -> bool {
    let size = Vec2::new(38.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let cr = CornerRadius::same(10);

    if on {
        // 微發光底暈
        painter.rect_filled(
            rect.expand(1.5),
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(
                accent.r(),
                accent.g(),
                accent.b(),
                (68.0 * opacity_scale) as u8,
            ),
        );
        let fill = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            (195.0 * opacity_scale) as u8,
        );
        painter.rect_filled(rect, cr, fill);
        painter.rect_stroke(
            rect,
            cr,
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, (75.0 * opacity_scale) as u8),
            ),
            StrokeKind::Inside,
        );
    } else {
        let fill = Color32::from_rgba_unmultiplied(
            100,
            116,
            139,
            (if resp.hovered() { 110.0 } else { 75.0 } * opacity_scale) as u8,
        );
        painter.rect_filled(rect, cr, fill);
        painter.rect_stroke(
            rect,
            cr,
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, (40.0 * opacity_scale) as u8),
            ),
            StrokeKind::Inside,
        );
    }

    let knob_r = 7.2_f32;
    let knob_x = if on {
        rect.right() - knob_r - 3.0
    } else {
        rect.left() + knob_r + 3.0
    };
    let knob_color = if on {
        Color32::from_rgba_unmultiplied(255, 240, 244, (245.0 * opacity_scale) as u8)
    } else {
        Color32::from_rgba_unmultiplied(203, 213, 225, (215.0 * opacity_scale) as u8)
    };
    painter.circle_filled(Pos2::new(knob_x, rect.center().y), knob_r, knob_color);

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// 規格書 3.1 / 4.1 頂部動態狀態膠囊（圓角 999px、6px 圓點、監控中呼吸燈動畫）。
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
    let dot_color = match kind {
        HudStatusKind::Active => STATUS_ACTIVE,
        HudStatusKind::Idle => STATUS_IDLE,
        HudStatusKind::Paused => STATUS_PAUSED,
    };

    let resp = egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(egui::Margin::symmetric(11, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                let p = ui.painter();

                // 監控中呼吸燈動畫
                if kind == HudStatusKind::Active {
                    let pulse = ((time_sec * 3.0).sin() * 0.5 + 0.5) as f32;
                    let glow_r = 3.5 + pulse * 2.8;
                    let glow_a = (45.0 + pulse * 75.0) as u8;
                    p.circle_filled(
                        dot_r.center(),
                        glow_r,
                        Color32::from_rgba_unmultiplied(
                            dot_color.r(),
                            dot_color.g(),
                            dot_color.b(),
                            glow_a,
                        ),
                    );
                }
                p.circle_filled(dot_r.center(), 3.4, dot_color);
                ui.label(egui::RichText::new(label).size(12.0).color(TEXT_PRIMARY));
            });
        })
        .response;
    resp.on_hover_text(tooltip);
}

/// 標題列 24x24 幽靈圖示按鈕（Hover 時顯示 rgba(255,255,255,0.10) 圓角底）。
#[derive(Debug, Clone, Copy)]
pub enum HeaderIconKind {
    CollapseMini,
    ExpandFull,
    MinimizeTray,
    Settings,
    Close,
}

pub fn header_vector_button(ui: &mut Ui, kind: HeaderIconKind, tooltip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();

    if hovered {
        let hover_bg = match kind {
            HeaderIconKind::Close => Color32::from_rgba_unmultiplied(239, 68, 68, 42),
            _ => Color32::from_rgba_unmultiplied(255, 255, 255, 26),
        };
        painter.rect_filled(rect, CornerRadius::same(6), hover_bg);
    }

    let fg = match kind {
        HeaderIconKind::Close if hovered => Color32::from_rgb(252, 165, 165),
        _ if hovered => TEXT_PRIMARY,
        _ => TEXT_SECONDARY,
    };

    let c = rect.center();
    let stroke = Stroke::new(1.4_f32, fg);
    match kind {
        HeaderIconKind::CollapseMini => {
            // 兩條細橫線代表縮成雙細條膠囊
            painter.line_segment([Pos2::new(c.x - 5.0, c.y - 2.2), Pos2::new(c.x + 5.0, c.y - 2.2)], Stroke::new(1.5_f32, if hovered { ACCENT_HP } else { fg }));
            painter.line_segment([Pos2::new(c.x - 5.0, c.y + 2.2), Pos2::new(c.x + 5.0, c.y + 2.2)], Stroke::new(1.5_f32, if hovered { ACCENT_MP } else { fg }));
        }
        HeaderIconKind::ExpandFull => {
            // 向外展開小方框角標
            painter.line_segment([Pos2::new(c.x - 4.5, c.y + 4.5), Pos2::new(c.x + 4.5, c.y - 4.5)], stroke);
            painter.line_segment([Pos2::new(c.x + 0.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y - 4.5)], stroke);
            painter.line_segment([Pos2::new(c.x + 4.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y - 0.5)], stroke);
        }
        HeaderIconKind::MinimizeTray => {
            // 下方底線（最小化至系統列）
            painter.line_segment([Pos2::new(c.x - 4.5, c.y + 3.5), Pos2::new(c.x + 4.5, c.y + 3.5)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x, c.y + 1.0)], stroke);
            painter.line_segment([Pos2::new(c.x - 2.5, c.y - 1.2), Pos2::new(c.x, c.y + 1.2)], stroke);
            painter.line_segment([Pos2::new(c.x + 2.5, c.y - 1.2), Pos2::new(c.x, c.y + 1.2)], stroke);
        }
        HeaderIconKind::Settings => {
            painter.text(c, Align2::CENTER_CENTER, "⚙", FontId::proportional(14.0), fg);
        }
        HeaderIconKind::Close => {
            painter.line_segment([Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)], stroke);
            painter.line_segment([Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)], stroke);
        }
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(tooltip);
    clicked
}

/// 暗黑毛玻璃主要按鈕（#3B82F6）。
pub fn dark_primary_button(ui: &mut Ui, label: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    let hovered = resp.hovered();
    let cr = CornerRadius::same(7);
    let bg = if hovered {
        Color32::from_rgb(37, 99, 235)
    } else {
        ACCENT_MP
    };
    let painter = ui.painter();
    painter.rect_filled(rect, cr, bg);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.5),
        Color32::WHITE,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// 暗黑毛玻璃次要按鈕。
pub fn dark_outline_button(
    ui: &mut Ui,
    label: &str,
    width: f32,
    dot_accent: Option<Color32>,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    let hovered = resp.hovered();
    let cr = CornerRadius::same(7);
    let bg = if hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 11)
    };
    let border = if hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 65)
    } else {
        BORDER_WINDOW
    };

    let painter = ui.painter();
    painter.rect_filled(rect, cr, bg);
    painter.rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);

    if let Some(dot_c) = dot_accent {
        let galley = painter.layout_no_wrap(
            label.to_string(),
            FontId::proportional(12.5),
            if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY },
        );
        let total_w = 14.0 + galley.size().x;
        let start_x = rect.center().x - total_w * 0.5;
        painter.circle_filled(Pos2::new(start_x + 3.5, rect.center().y), 3.2, dot_c);
        painter.galley(
            Pos2::new(start_x + 12.0, rect.center().y - galley.size().y * 0.5),
            galley,
            TEXT_PRIMARY,
        );
    } else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.5),
            if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY },
        );
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}
