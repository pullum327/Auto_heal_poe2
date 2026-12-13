//! 全螢幕點擊球心校正層 — 暗黑毛玻璃指引卡 + 乾淨快照聚光燈 + 實際取樣窄帶標示。

use egui::{
    Align2, Area, CentralPanel, Color32, ColorImage, Context, CornerRadius, Frame, Key, Margin,
    Order, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2,
    ViewportBuilder, ViewportId,
};

use crate::config::{HsvColor, RelativeOrbRect, ScreenRect};
use crate::core::capture::{RgbImage, WinScreenCapture};
use crate::core::orb_detector::{
    extract_reference_hsv_from_image, extract_vertical_profile, rect_to_relative, rgb_to_hsv,
    OrbType,
};
use crate::core::screen_coords::{
    monitor_bounds_at, orb_rect_from_center, radius_from_percent, virtual_screen_bounds,
};
use crate::core::window_focus::find_game_client_rect;
use crate::ui::theme::{
    dark_outline_button, dark_primary_button, ACCENT_HP, ACCENT_MP, BG_WINDOW, BORDER_WINDOW,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

#[derive(Debug, Clone)]
pub struct CalibrationResult {
    pub orb_type: OrbType,
    pub rect: ScreenRect,
    pub rel: Option<RelativeOrbRect>,
    pub radius_percent: f64,
    pub reference_hsv: Option<HsvColor>,
    pub profile_rgb: Option<Vec<[u8; 3]>>,
}

pub struct CalibrationSession {
    pub orb_type: OrbType,
    pub radius_percent: f64,
    virtual_bounds: ScreenRect,
    active_bounds: ScreenRect,
    game_client_rect: Option<ScreenRect>,
    snapshot: Option<(RgbImage, i32, i32)>,
    texture: Option<TextureHandle>,
    center_phys: Option<(i32, i32)>,
    preview_rect: Option<ScreenRect>,
    warning: String,
    hint_extra: String,
}

impl CalibrationSession {
    pub fn start(orb_type: OrbType, radius_percent: f64) -> Self {
        let game_client_rect = find_game_client_rect();
        let mut cap = WinScreenCapture::new();
        let snapshot = cap.grab_virtual_screen().ok();
        let virtual_bounds = match &snapshot {
            Some((img, left, top)) => [*left, *top, img.width as i32, img.height as i32],
            None => virtual_screen_bounds(),
        };
        Self {
            orb_type,
            radius_percent: radius_percent.clamp(5.0, 12.0),
            virtual_bounds,
            active_bounds: virtual_bounds,
            game_client_rect,
            snapshot,
            texture: None,
            center_phys: None,
            preview_rect: None,
            warning: String::new(),
            hint_extra: String::new(),
        }
    }

    fn ensure_texture(&mut self, ctx: &Context) -> Option<TextureHandle> {
        if self.texture.is_none() {
            if let Some((img, _, _)) = &self.snapshot {
                let color_img =
                    ColorImage::from_rgb([img.width as usize, img.height as usize], &img.data);
                let handle = ctx.load_texture(
                    "calibration_desktop_snapshot",
                    color_img,
                    TextureOptions::LINEAR,
                );
                self.texture = Some(handle);
            }
        }
        self.texture.clone()
    }

    fn update_preview(&mut self) {
        let Some((cx, cy)) = self.center_phys else {
            return;
        };
        let radius_px = radius_from_percent(self.radius_percent, self.active_bounds);
        self.preview_rect = Some(orb_rect_from_center(cx, cy, radius_px, self.active_bounds));
        let mut extra = format!("半徑 {:.1}%（{} px）", self.radius_percent, radius_px);
        if self.game_client_rect.is_some() {
            extra.push_str(" · 已鎖定 POE2 視窗相對座標");
        }
        if !self.warning.is_empty() {
            extra.push('\n');
            extra.push_str(&self.warning);
        }
        self.hint_extra = extra;
    }

    fn sample_hsv_at(&self, cx: i32, cy: i32) -> Option<HsvColor> {
        let (img, left, top) = self.snapshot.as_ref()?;
        let sx = cx - *left;
        let sy = cy - *top;
        if sx < 0 || sy < 0 || (sx as u32) >= img.width || (sy as u32) >= img.height {
            return None;
        }
        let [r, g, b] = img.pixel(sx as u32, sy as u32);
        Some(rgb_to_hsv(r, g, b))
    }

    fn build_result(&self, rect: ScreenRect) -> CalibrationResult {
        let crop = self.snapshot.as_ref().and_then(|(img, left, top)| {
            let x0 = (rect[0] - *left).max(0) as u32;
            let y0 = (rect[1] - *top).max(0) as u32;
            img.crop(x0, y0, rect[2].max(1) as u32, rect[3].max(1) as u32)
        });
        let reference_hsv = crop.as_ref().and_then(extract_reference_hsv_from_image);
        let profile_rgb = crop.as_ref().and_then(|c| {
            let prof = extract_vertical_profile(c, self.orb_type);
            if prof.len() >= 8 {
                Some(prof)
            } else {
                None
            }
        });
        let rel = self
            .game_client_rect
            .and_then(|client| rect_to_relative(self.orb_type, rect, client));

        CalibrationResult {
            orb_type: self.orb_type,
            rect,
            rel,
            radius_percent: self.radius_percent,
            reference_hsv,
            profile_rgb,
        }
    }
}

pub fn canvas_pos_to_physical(pos: Pos2, canvas: Rect, virtual_bounds: ScreenRect) -> (i32, i32) {
    let u = ((pos.x - canvas.left()) / canvas.width().max(1.0)).clamp(0.0, 1.0);
    let v = ((pos.y - canvas.top()) / canvas.height().max(1.0)).clamp(0.0, 1.0);
    let cx = virtual_bounds[0] + (u * virtual_bounds[2] as f32).round() as i32;
    let cy = virtual_bounds[1] + (v * virtual_bounds[3] as f32).round() as i32;
    (cx, cy)
}

pub fn physical_rect_to_canvas(
    rect: ScreenRect,
    canvas: Rect,
    virtual_bounds: ScreenRect,
) -> (Rect, Rect) {
    let vw = virtual_bounds[2].max(1) as f32;
    let vh = virtual_bounds[3].max(1) as f32;
    let u0 = ((rect[0] - virtual_bounds[0]) as f32 / vw).clamp(0.0, 1.0);
    let v0 = ((rect[1] - virtual_bounds[1]) as f32 / vh).clamp(0.0, 1.0);
    let u1 = ((rect[0] + rect[2] - virtual_bounds[0]) as f32 / vw).clamp(0.0, 1.0);
    let v1 = ((rect[1] + rect[3] - virtual_bounds[1]) as f32 / vh).clamp(0.0, 1.0);

    let screen_rect = Rect::from_min_max(
        Pos2::new(
            canvas.left() + u0 * canvas.width(),
            canvas.top() + v0 * canvas.height(),
        ),
        Pos2::new(
            canvas.left() + u1 * canvas.width(),
            canvas.top() + v1 * canvas.height(),
        ),
    );
    let uv_rect = Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1));
    (screen_rect, uv_rect)
}

pub fn color_warning(orb_type: OrbType, hsv: HsvColor) -> &'static str {
    let [h, s, v] = hsv;
    if s < 0.15 || v < 0.10 {
        return "";
    }
    let is_red = (h < 40.0 || h > 320.0) && s > 0.20;
    let is_blue = (170.0..=265.0).contains(&h) && s > 0.15;
    match orb_type {
        OrbType::Life => {
            if !is_red && is_blue {
                "提示：此處偏藍，似乎不是生命球"
            } else {
                ""
            }
        }
        OrbType::Mana => {
            if !is_blue && is_red {
                "提示：此處偏紅，似乎不是魔力球"
            } else {
                ""
            }
        }
    }
}

#[derive(Debug)]
pub enum CalibrationOutcome {
    Running,
    Cancelled,
    Confirmed(CalibrationResult),
}

pub fn show_calibration_viewport(
    ctx: &Context,
    session: &mut CalibrationSession,
) -> CalibrationOutcome {
    let mut outcome = CalibrationOutcome::Running;

    let ppp = ctx.pixels_per_point().max(1.0);
    let [vl, vt, vw, vh] = session.virtual_bounds;
    let pos_logical = [vl as f32 / ppp, vt as f32 / ppp];
    let size_logical = [vw as f32 / ppp, vh as f32 / ppp];

    let builder = ViewportBuilder::default()
        .with_title("球體校正")
        .with_position(pos_logical)
        .with_inner_size(size_logical)
        .with_decorations(false)
        .with_transparent(false)
        .with_always_on_top()
        .with_taskbar(false);

    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("calibration_viewport"),
        builder,
        |ctx, _| {
            if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape)) {
                outcome = CalibrationOutcome::Cancelled;
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Enter)) {
                if let Some(rect) = session.preview_rect {
                    outcome = CalibrationOutcome::Confirmed(session.build_result(rect));
                    return;
                } else {
                    session.hint_extra = "請先點擊球體中心".to_string();
                }
            }

            let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
            if scroll_y.abs() > 0.1 {
                let step = if scroll_y > 0.0 { 0.5 } else { -0.5 };
                session.radius_percent = (session.radius_percent + step).clamp(5.0, 12.0);
                session.update_preview();
            }

            let tex = session.ensure_texture(ctx);
            let accent = match session.orb_type {
                OrbType::Life => ACCENT_HP,
                OrbType::Mana => ACCENT_MP,
            };

            CentralPanel::default()
                .frame(Frame::NONE.fill(Color32::from_rgb(12, 14, 20)))
                .show(ctx, |ui| {
                    let full_rect = ui.max_rect();
                    let painter = ui.painter();

                    if let Some(ref handle) = tex {
                        painter.image(
                            handle.id(),
                            full_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    painter.rect_filled(
                        full_rect,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(12, 14, 20, 118),
                    );

                    let bg_resp = ui.interact(
                        full_rect,
                        egui::Id::new("calibration_canvas"),
                        Sense::click(),
                    );
                    if bg_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                    }

                    if bg_resp.clicked() {
                        if let Some(pos) = bg_resp.interact_pointer_pos() {
                            let (cx, cy) =
                                canvas_pos_to_physical(pos, full_rect, session.virtual_bounds);
                            session.active_bounds = monitor_bounds_at(cx, cy);
                            session.center_phys = Some((cx, cy));
                            session.warning = session
                                .sample_hsv_at(cx, cy)
                                .map(|hsv| color_warning(session.orb_type, hsv).to_string())
                                .unwrap_or_default();
                            session.update_preview();
                        }
                    }

                    if let Some(rect) = session.preview_rect {
                        let (pr, uv) =
                            physical_rect_to_canvas(rect, full_rect, session.virtual_bounds);

                        if let Some(ref handle) = tex {
                            painter.image(handle.id(), pr, uv, Color32::WHITE);
                        }

                        painter.rect_stroke(
                            pr,
                            CornerRadius::ZERO,
                            Stroke::new(2.0_f32, accent),
                            StrokeKind::Outside,
                        );

                        let inner_r = pr.width().min(pr.height()) * 0.5 * 0.80;
                        painter.circle_stroke(
                            pr.center(),
                            inner_r,
                            Stroke::new(
                                1.2_f32,
                                Color32::from_rgba_unmultiplied(255, 255, 255, 195),
                            ),
                        );

                        let ratios = session.orb_type.strip_column_ratios();
                        let strip_min_x = pr.center().x + pr.width() * ratios[0] as f32;
                        let strip_max_x = pr.center().x + pr.width() * ratios[2] as f32;
                        let strip_rect = Rect::from_min_max(
                            Pos2::new(strip_min_x - 2.0, pr.center().y - inner_r),
                            Pos2::new(strip_max_x + 2.0, pr.center().y + inner_r),
                        );
                        painter.rect_filled(
                            strip_rect,
                            CornerRadius::same(2),
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38),
                        );
                        painter.rect_stroke(
                            strip_rect,
                            CornerRadius::same(2),
                            Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(255, 255, 255, 225),
                            ),
                            StrokeKind::Inside,
                        );

                        let dim_text = format!("{} × {} px", rect[2], rect[3]);
                        let badge_rect = Rect::from_min_size(
                            Pos2::new(pr.left(), (pr.top() - 26.0).max(8.0)),
                            Vec2::new(98.0, 20.0),
                        );
                        painter.rect_filled(badge_rect, CornerRadius::same(6), BG_WINDOW);
                        painter.rect_stroke(
                            badge_rect,
                            CornerRadius::same(6),
                            Stroke::new(1.0_f32, BORDER_WINDOW),
                            StrokeKind::Inside,
                        );
                        painter.text(
                            badge_rect.center(),
                            Align2::CENTER_CENTER,
                            dim_text,
                            egui::FontId::proportional(11.0),
                            TEXT_PRIMARY,
                        );
                    }
                });

            Area::new(egui::Id::new("calibration_hint_card"))
                .order(Order::Foreground)
                .anchor(Align2::LEFT_TOP, Vec2::new(20.0, 20.0))
                .interactable(false)
                .show(ctx, |ui| {
                    let (title, orb_name) = match session.orb_type {
                        OrbType::Life => ("校正生命球", "生命球（紅）"),
                        OrbType::Mana => ("校正魔力球", "魔力球（藍）"),
                    };

                    Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(18, 20, 26, 236))
                        .stroke(Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 140),
                        ))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(16, 11))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 3.5, accent);
                                ui.label(RichText::new(title).size(13.5).strong().color(TEXT_PRIMARY));
                            });
                            ui.label(
                                RichText::new(format!(
                                    "點擊 {orb_name} 中心 · 滾輪調半徑 · 確認白色取樣窄帶在液體內 · Enter 確認"
                                ))
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                            );
                            if !session.hint_extra.is_empty() {
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(&session.hint_extra)
                                        .size(11.5)
                                        .strong()
                                        .color(if session.warning.is_empty() {
                                            Color32::from_rgb(147, 197, 253)
                                        } else {
                                            ACCENT_HP
                                        }),
                                );
                            }
                        });
                });

            Area::new(egui::Id::new("calibration_action_bar"))
                .order(Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -24.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if dark_outline_button(ui, "取消  Esc", 92.0, None) {
                            outcome = CalibrationOutcome::Cancelled;
                        }
                        if dark_primary_button(ui, "確認  Enter", 108.0) {
                            if let Some(rect) = session.preview_rect {
                                outcome = CalibrationOutcome::Confirmed(session.build_result(rect));
                            } else {
                                session.hint_extra = "請先點擊球體中心".to_string();
                            }
                        }
                    });
                });
        },
    );

    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_warning_true_blue_and_red() {
        assert!(color_warning(OrbType::Life, [220.0, 0.75, 0.75]).contains("偏藍"));
        assert_eq!(color_warning(OrbType::Mana, [220.0, 0.75, 0.75]), "");
        assert_eq!(color_warning(OrbType::Life, [120.0, 0.75, 0.75]), "");
        assert!(color_warning(OrbType::Mana, [5.0, 0.80, 0.80]).contains("偏紅"));
    }

    #[test]
    fn test_canvas_and_physical_coordinate_roundtrip() {
        let virtual_bounds = [-1920, 0, 3840, 1080];
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(2560.0, 720.0));

        let (cx, cy) = canvas_pos_to_physical(Pos2::new(1280.0, 360.0), canvas, virtual_bounds);
        assert_eq!((cx, cy), (0, 540));

        let (pr, uv) = physical_rect_to_canvas([-100, 440, 200, 200], canvas, virtual_bounds);
        assert!((pr.center().x - 1280.0).abs() < 1.0);
        assert!((pr.center().y - 360.0).abs() < 1.0);
        assert!((uv.center().x - 0.5).abs() < 1e-3);
        assert!((uv.center().y - 0.5).abs() < 1e-3);
    }
}
