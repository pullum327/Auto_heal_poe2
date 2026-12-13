//! 球體填充比例偵測（方案 1：避開高光/雕像/護盾的垂直窄帶 + 逐列參考曲線差分比對）。

use std::collections::VecDeque;

use crate::config::{HsvColor, RelativeOrbRect, ScreenRect};
use crate::core::capture::{RgbImage, ScreenCapture};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrbType {
    Life,
    Mana,
}

impl OrbType {
    /// 針對 POE2 實拍 HUD 設計的「避開左上玻璃高光、左右雕像與外圈護盾」三條乾淨垂直取樣偏移（相對寬度）。
    /// - 生命球（左下）：雕像在左、高光在左上、ES 護盾在最右緣 -> 取偏中右 `[+0.02, +0.10, +0.18]`
    /// - 魔力球（右下）：雕像在右、高光在左上 -> 取偏中左 `[-0.14, -0.04, +0.06]`
    pub const fn strip_column_ratios(self) -> [f64; 3] {
        match self {
            OrbType::Life => [0.02, 0.10, 0.18],
            OrbType::Mana => [-0.14, -0.04, 0.06],
        }
    }
}

/// 單一 RGB (0..255) 轉 HSV (h: 0..360, s: 0..1, v: 0..1)。
#[inline]
pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> HsvColor {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let cmax = rf.max(gf).max(bf);
    let cmin = rf.min(gf).min(bf);
    let delta = cmax - cmin;

    let h = if delta <= 1e-6 {
        0.0
    } else if (cmax - rf).abs() <= 1e-12 {
        (((gf - bf) / delta).rem_euclid(6.0)) * 60.0
    } else if (cmax - gf).abs() <= 1e-12 {
        ((bf - rf) / delta + 2.0) * 60.0
    } else {
        ((rf - gf) / delta + 4.0) * 60.0
    };

    let s = if cmax > 1e-6 { delta / cmax } else { 0.0 };
    [h, s, cmax]
}

fn median_f64(mut vals: Vec<f64>) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals[mid]
    } else {
        (vals[mid - 1] + vals[mid]) * 0.5
    }
}

#[inline]
fn median3_u8(a: u8, b: u8, c: u8) -> u8 {
    let min_ab = a.min(b);
    let max_ab = a.max(b);
    c.clamp(min_ab, max_ab)
}

#[inline]
fn luma(rgb: [u8; 3]) -> f64 {
    0.299 * rgb[0] as f64 + 0.587 * rgb[1] as f64 + 0.114 * rgb[2] as f64
}

/// 計算 HSV 陣列的色相圓周平均（修正紅球 0°/360° 環繞誤差）與 S/V 中位數。
pub fn circular_mean_hsv(samples: &[HsvColor]) -> HsvColor {
    if samples.is_empty() {
        return [0.0, 0.0, 0.0];
    }
    let mut sin_sum = 0.0;
    let mut cos_sum = 0.0;
    let mut s_vals = Vec::with_capacity(samples.len());
    let mut v_vals = Vec::with_capacity(samples.len());

    for &[h, s, v] in samples {
        let rad = h.to_radians();
        sin_sum += rad.sin();
        cos_sum += rad.cos();
        s_vals.push(s);
        v_vals.push(v);
    }

    let n = samples.len() as f64;
    let mean_h = (sin_sum / n).atan2(cos_sum / n).to_degrees().rem_euclid(360.0);
    [mean_h, median_f64(s_vals), median_f64(v_vals)]
}

/// 沿著避開高光/雕像/護盾的乾淨垂直窄帶，擷取 `PROFILE_SAMPLES` 列的中位數 RGB 曲線（滿球參考曲線）。
pub const PROFILE_SAMPLES: usize = 48;

pub fn extract_vertical_profile(img: &RgbImage, orb_type: OrbType) -> Vec<[u8; 3]> {
    if img.width < 4 || img.height < 8 {
        return Vec::new();
    }
    let w = img.width as f64;
    let h = img.height as f64;
    let cx = w * 0.5;
    let cy = h * 0.5;
    // 取 0.80 內圓，避開頂部/底部金屬外框與最右側 ES 護盾弧線
    let r = w.min(h) * 0.5 * 0.80;
    let y_top = (cy - r).max(0.0);
    let y_bot = (cy + r).min(h - 1.0);
    if y_bot <= y_top {
        return Vec::new();
    }

    let ratios = orb_type.strip_column_ratios();
    let cols = [
        (cx + w * ratios[0]).round().clamp(0.0, w - 1.0) as u32,
        (cx + w * ratios[1]).round().clamp(0.0, w - 1.0) as u32,
        (cx + w * ratios[2]).round().clamp(0.0, w - 1.0) as u32,
    ];

    let mut out = Vec::with_capacity(PROFILE_SAMPLES);
    let denom = (PROFILE_SAMPLES - 1).max(1) as f64;
    for i in 0..PROFILE_SAMPLES {
        let y = (y_top + (y_bot - y_top) * (i as f64 / denom))
            .round()
            .clamp(0.0, h - 1.0) as u32;
        let p0 = img.pixel(cols[0], y);
        let p1 = img.pixel(cols[1], y);
        let p2 = img.pixel(cols[2], y);
        out.push([
            median3_u8(p0[0], p1[0], p2[0]),
            median3_u8(p0[1], p1[1], p2[1]),
            median3_u8(p0[2], p1[2], p2[2]),
        ]);
    }
    out
}

/// 從球體影像乾淨區域取樣並計算抗環繞參考 HSV（作為舊版備援與顯示用途）。
pub fn extract_reference_hsv_from_image(img: &RgbImage) -> Option<HsvColor> {
    if img.width < 2 || img.height < 2 {
        return None;
    }
    let cx = (img.width / 2) as i32;
    let cy = (img.height / 2) as i32;
    let step = (img.width.min(img.height) / 16).max(2) as i32;
    let offsets = [
        (0, 0),
        (-step, 0),
        (step, 0),
        (0, -step),
        (0, step),
        (-step, -step),
        (step, -step),
        (-step, step),
        (step, step),
    ];

    let mut all = Vec::with_capacity(offsets.len());
    for (dx, dy) in offsets {
        let px = cx + dx;
        let py = cy + dy;
        if px >= 0 && py >= 0 && (px as u32) < img.width && (py as u32) < img.height {
            let [r, g, b] = img.pixel(px as u32, py as u32);
            all.push(rgb_to_hsv(r, g, b));
        }
    }
    if all.is_empty() {
        return None;
    }

    let vivid: Vec<HsvColor> = all
        .iter()
        .copied()
        .filter(|&[_, s, v]| s >= 0.20 && v >= 0.15)
        .collect();
    if vivid.is_empty() {
        Some(circular_mean_hsv(&all))
    } else {
        Some(circular_mean_hsv(&vivid))
    }
}

/// 將實體像素矩形轉換為「相對於 POE2 視窗 ClientRect 左下/右下角 + 視窗高度 H」的比例座標。
pub fn rect_to_relative(
    orb_type: OrbType,
    rect: ScreenRect,
    client_rect: ScreenRect,
) -> Option<RelativeOrbRect> {
    let [cl, ct, cw, ch] = client_rect;
    if cw <= 0 || ch <= 0 || rect[2] <= 0 || rect[3] <= 0 {
        return None;
    }
    let hf = ch as f64;
    let [rx, ry, rw, rh] = rect;
    let dx = match orb_type {
        OrbType::Life => (rx - cl) as f64 / hf,
        OrbType::Mana => ((cl + cw) - (rx + rw)) as f64 / hf,
    };
    let dy_bottom = ((ct + ch) - (ry + rh)) as f64 / hf;
    Some([dx, dy_bottom, rw as f64 / hf, rh as f64 / hf])
}

/// 依目前的 POE2 視窗 ClientRect 還原球體實體像素矩形（移動視窗或換解析度自動跟隨）。
pub fn relative_to_rect(
    orb_type: OrbType,
    rel: RelativeOrbRect,
    client_rect: ScreenRect,
) -> ScreenRect {
    let [cl, ct, cw, ch] = client_rect;
    let hf = ch.max(1) as f64;
    let rw = (rel[2] * hf).round().max(16.0) as i32;
    let rh = (rel[3] * hf).round().max(16.0) as i32;
    let rx = match orb_type {
        OrbType::Life => cl + (rel[0] * hf).round() as i32,
        OrbType::Mana => (cl + cw) - (rel[0] * hf).round() as i32 - rw,
    };
    let ry = (ct + ch) - (rel[1] * hf).round() as i32 - rh;
    [rx, ry, rw, rh]
}

/// 計算球體垂直取樣窄帶的實際擷取子矩形（只需抓窄條，比抓整顆球快 3~4 倍）。
pub fn strip_grab_rect(rect: ScreenRect, orb_type: OrbType) -> (ScreenRect, [u32; 3]) {
    let [rx, ry, rw, rh] = rect;
    let w = rw as f64;
    let cx = w * 0.5;
    let ratios = orb_type.strip_column_ratios();
    let c0 = (cx + w * ratios[0]).round().clamp(0.0, (rw - 1).max(0) as f64) as i32;
    let c1 = (cx + w * ratios[1]).round().clamp(0.0, (rw - 1).max(0) as f64) as i32;
    let c2 = (cx + w * ratios[2]).round().clamp(0.0, (rw - 1).max(0) as f64) as i32;
    let min_c = c0.min(c1).min(c2);
    let max_c = c0.max(c1).max(c2);
    let pad = 2;
    let sx = (min_c - pad).max(0);
    let ex = (max_c + pad).min(rw - 1);
    let sw = (ex - sx + 1).max(1);

    let sub_rect = [rx + sx, ry, sw, rh];
    let local_cols = [
        (c0 - sx).max(0) as u32,
        (c1 - sx).max(0) as u32,
        (c2 - sx).max(0) as u32,
    ];
    (sub_rect, local_cols)
}

pub struct OrbDetector {
    orb_type: OrbType,
    rect: Option<ScreenRect>,
    ref_hsv: Option<HsvColor>,
    profile_rgb: Option<Vec<[u8; 3]>>,
    history: VecDeque<f64>,
    window: usize,
    anomaly_count: usize,
    last_raw: Option<f64>,
}

impl OrbDetector {
    pub const ANOMALY_THRESHOLD: usize = 10;
    const SURFACE_RUN_ROWS: usize = 3;

    pub fn new(orb_type: OrbType) -> Self {
        Self {
            orb_type,
            rect: None,
            ref_hsv: None,
            profile_rgb: None,
            history: VecDeque::with_capacity(8),
            window: 5,
            anomaly_count: 0,
            last_raw: None,
        }
    }

    pub fn set_rect(&mut self, rect: Option<ScreenRect>) {
        if rect != self.rect {
            self.rect = rect;
            self.reset_state();
        }
    }

    pub fn set_reference_hsv(&mut self, hsv: Option<HsvColor>) {
        self.ref_hsv = hsv;
    }

    pub fn set_profile_rgb(&mut self, profile: Option<Vec<[u8; 3]>>) {
        self.profile_rgb = profile;
    }

    pub fn set_moving_average_window(&mut self, window: usize) {
        self.window = window.max(1);
        while self.history.len() > self.window {
            self.history.pop_front();
        }
    }

    pub fn reset_state(&mut self) {
        self.history.clear();
        self.anomaly_count = 0;
        self.last_raw = None;
    }

    pub fn is_calibrated(&self) -> bool {
        self.rect.is_some()
    }

    pub fn anomaly_detected(&self) -> bool {
        self.anomaly_count >= Self::ANOMALY_THRESHOLD
    }

    pub fn read_fill_percent<C: ScreenCapture>(&mut self, capture: &mut C) -> Option<f64> {
        let rect = self.rect?;
        // 僅擷取乾淨垂直窄帶，大幅降低每幀 BitBlt 像素量
        let (strip_rect, local_cols) = strip_grab_rect(rect, self.orb_type);
        let img = match capture.grab_rect(strip_rect[0], strip_rect[1], strip_rect[2], strip_rect[3]) {
            Ok(img) if img.width > 0 && img.height > 0 => img,
            _ => {
                self.anomaly_count += 1;
                return self.smoothed();
            }
        };

        let raw = self.compute_fill_from_strip(&img, rect[2], local_cols);
        self.last_raw = Some(raw);

        if Self::is_frame_anomaly(&img, raw) {
            self.anomaly_count += 1;
            return self.smoothed();
        }

        self.anomaly_count = 0;
        self.history.push_back(raw);
        while self.history.len() > self.window {
            self.history.pop_front();
        }
        self.smoothed()
    }

    fn smoothed(&self) -> Option<f64> {
        if self.history.is_empty() {
            return self.last_raw;
        }
        let sum: f64 = self.history.iter().sum();
        Some(sum / self.history.len() as f64)
    }

    /// 方案 1 核心：比對單列目前中位數 RGB 與滿球同高度的參考 RGB（免疫底部暗紅、左上高光與固定浮水印）。
    #[inline]
    fn is_row_liquid_by_profile(&self, cur: [u8; 3], ref_rgb: [u8; 3]) -> bool {
        let cr = cur[0] as f64;
        let cg = cur[1] as f64;
        let cb = cur[2] as f64;
        let rr = ref_rgb[0] as f64;
        let rg = ref_rgb[1] as f64;
        let rb = ref_rgb[2] as f64;

        match self.orb_type {
            OrbType::Life => {
                let ref_dom = (rr - rg.max(rb)).max(0.0);
                let cur_dom = (cr - cg.max(cb)).max(0.0);
                if ref_dom >= 24.0 {
                    let dom_ratio = cur_dom / ref_dom;
                    let r_ratio = cr / rr.max(1.0);
                    cr > 26.0
                        && cur_dom >= 14.0
                        && (dom_ratio >= 0.42 || (r_ratio >= 0.55 && cur_dom >= 22.0))
                } else {
                    // 滿球時此列本來是偏白高光或覆蓋浮水印：看整體亮度與紅通道是否明顯驟降
                    let ref_l = luma(ref_rgb).max(1.0);
                    let cur_l = luma(cur);
                    cur_dom >= 22.0 || (cr >= rr * 0.68 && cur_l >= ref_l * 0.68 && cr >= cg.min(cb))
                }
            }
            OrbType::Mana => {
                let ref_dom = (rb - rr).max(0.0);
                let cur_dom = (cb - cr).max(0.0);
                if ref_dom >= 24.0 {
                    let dom_ratio = cur_dom / ref_dom;
                    let b_ratio = cb / rb.max(1.0);
                    cb > 26.0
                        && cur_dom >= 14.0
                        && cb >= cg * 0.80
                        && (dom_ratio >= 0.42 || (b_ratio >= 0.55 && cur_dom >= 22.0))
                } else {
                    let ref_l = luma(ref_rgb).max(1.0);
                    let cur_l = luma(cur);
                    (cur_dom >= 22.0 && cb >= cg * 0.80)
                        || (cb >= rb * 0.68 && cur_l >= ref_l * 0.68)
                }
            }
        }
    }

    /// 備援規則（無 profile_rgb 時使用）：空槽排除優先 + RGB/HSV 判斷。
    #[inline]
    fn is_pixel_liquid_fallback(&self, rgb: [u8; 3]) -> bool {
        let r = rgb[0] as f64;
        let g = rgb[1] as f64;
        let b = rgb[2] as f64;

        let peak = r.max(g).max(b);
        let trough = r.min(g).min(b);
        let spread = peak - trough;

        let [h, s, v] = rgb_to_hsv(rgb[0], rgb[1], rgb[2]);

        let empty_black = peak <= 38.0
            || v <= 0.15
            || (v <= 0.22 && s <= 0.35)
            || (v <= 0.28 && s <= 0.18 && peak <= 58.0);
        let empty_gray = (spread < 40.0 && peak < 135.0 && s < 0.24)
            || (s < 0.20 && v > 0.12 && v < 0.60 && spread < 45.0)
            || (s < 0.16 && v > 0.12 && v < 0.65);
        if empty_black || empty_gray {
            return false;
        }

        let rgb_dom = match self.orb_type {
            OrbType::Mana => {
                (b > 50.0 && b > r * 1.12 && b >= g * 0.85)
                    || (b > 40.0 && (b - r) > 18.0 && b >= g * 0.85)
            }
            OrbType::Life => {
                (r > 50.0 && r > g * 1.12 && r > b * 1.12)
                    || (r > 40.0 && (r - g) > 18.0 && (r - b) > 18.0)
            }
        };
        if rgb_dom {
            return true;
        }

        if let Some([rh, rs, rv]) = self.ref_hsv {
            let dh_raw = (h - rh).abs();
            let dh = dh_raw.min(360.0 - dh_raw);
            dh < 38.0
                && s >= 0.20
                && v >= 0.18
                && (s - rs).abs() < 0.42
                && (v - rv).abs() < 0.45
        } else {
            let hue_ok = match self.orb_type {
                OrbType::Mana => (170.0..=265.0).contains(&h),
                OrbType::Life => h <= 38.0 || h >= 322.0,
            };
            hue_ok && s >= 0.20 && v >= 0.18
        }
    }

    /// 供測試與完整球體影像使用的入口。
    #[allow(dead_code)]
    pub fn compute_fill(&self, img: &RgbImage) -> f64 {
        if img.width < 4 || img.height < 8 {
            return 0.0;
        }
        let w = img.width as f64;
        let cx = w * 0.5;
        let ratios = self.orb_type.strip_column_ratios();
        let cols = [
            (cx + w * ratios[0]).round().clamp(0.0, w - 1.0) as u32,
            (cx + w * ratios[1]).round().clamp(0.0, w - 1.0) as u32,
            (cx + w * ratios[2]).round().clamp(0.0, w - 1.0) as u32,
        ];
        self.compute_fill_from_strip(img, img.width as i32, cols)
    }

    fn compute_fill_from_strip(&self, img: &RgbImage, orb_width: i32, cols: [u32; 3]) -> f64 {
        if img.width == 0 || img.height < 4 {
            return 0.0;
        }
        let h = img.height as f64;
        let cy = h * 0.5;
        let r = (orb_width.max(1) as f64).min(h) * 0.5 * 0.80;
        let y_top = (cy - r).max(0.0);
        let y_bot = (cy + r).min(h - 1.0);
        if y_bot <= y_top {
            return 0.0;
        }

        let sample_count = self
            .profile_rgb
            .as_ref()
            .map(|p| p.len())
            .unwrap_or(PROFILE_SAMPLES)
            .max(8);
        let denom = (sample_count - 1).max(1) as f64;
        let max_col = img.width - 1;
        let c0 = cols[0].min(max_col);
        let c1 = cols[1].min(max_col);
        let c2 = cols[2].min(max_col);

        let mut row_liquid = Vec::with_capacity(sample_count);
        for i in 0..sample_count {
            let y = (y_top + (y_bot - y_top) * (i as f64 / denom))
                .round()
                .clamp(0.0, h - 1.0) as u32;
            let p0 = img.pixel(c0, y);
            let p1 = img.pixel(c1, y);
            let p2 = img.pixel(c2, y);
            let med = [
                median3_u8(p0[0], p1[0], p2[0]),
                median3_u8(p0[1], p1[1], p2[1]),
                median3_u8(p0[2], p1[2], p2[2]),
            ];

            let is_liq = match self.profile_rgb.as_ref() {
                Some(prof) if prof.len() == sample_count => {
                    self.is_row_liquid_by_profile(med, prof[i])
                }
                _ => self.is_pixel_liquid_fallback(med),
            };
            row_liquid.push(is_liq);
        }

        let total_rows = row_liquid.len();
        let liquid_total = row_liquid.iter().filter(|&&b| b).count();
        let liquid_ratio = liquid_total as f64 / total_rows as f64;

        // 由上往下找第一個連續 SURFACE_RUN_ROWS 列皆為液體的液面位置
        let run = Self::SURFACE_RUN_ROWS;
        if total_rows >= run {
            let mut top_surface: Option<usize> = None;
            for i in 0..=(total_rows - run) {
                if row_liquid[i..i + run].iter().all(|&b| b) {
                    top_surface = Some(i);
                    break;
                }
            }
            if let Some(top_idx) = top_surface {
                let below = &row_liquid[top_idx..];
                let below_liquid = below.iter().filter(|&&b| b).count();
                let below_density = below_liquid as f64 / below.len() as f64;
                if below_density >= 0.55 {
                    let surface_fill =
                        ((total_rows - top_idx) as f64 / total_rows as f64) * 100.0;
                    return surface_fill.clamp(0.0, 100.0);
                }
            }
        }

        (liquid_ratio * 100.0).clamp(0.0, 100.0)
    }

    fn is_frame_anomaly(img: &RgbImage, fill: f64) -> bool {
        if img.data.is_empty() {
            return true;
        }
        let n = img.data.len() as f64;
        let sum: f64 = img.data.iter().map(|&v| v as f64).sum();
        let mean = sum / n;
        let var: f64 = img
            .data
            .iter()
            .map(|&v| {
                let d = v as f64 - mean;
                d * d
            })
            .sum::<f64>()
            / n;
        let std = var.sqrt();

        if mean < 5.0 && std < 3.0 {
            return true;
        }
        if std < 2.0 && (fill <= 0.5 || fill >= 99.5) {
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeCapture {
        frames: Vec<RgbImage>,
        idx: usize,
    }

    impl ScreenCapture for FakeCapture {
        fn grab_rect(&mut self, _x: i32, _y: i32, w: i32, h: i32) -> Result<RgbImage, String> {
            let full = &self.frames[self.idx.min(self.frames.len() - 1)];
            self.idx += 1;
            let cw = (w as u32).min(full.width);
            let ch = (h as u32).min(full.height);
            Ok(full.crop(0, 0, cw, ch).unwrap())
        }
    }

    fn solid_img(w: u32, h: u32, rgb: [u8; 3]) -> RgbImage {
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        for _ in 0..(w * h) {
            data.extend_from_slice(&rgb);
        }
        RgbImage {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    fn test_profile_diff_handles_dark_bottom_and_watermark() {
        // 模擬真實 POE2 生命球：上緣高光、中間鮮紅、底部極暗紅
        let mut full_orb = solid_img(120, 120, [160, 28, 28]);
        for y in 0..35 {
            for x in 0..120 {
                full_orb.set_pixel(x, y, [195, 130, 132]); // 偏白反光/浮水印帶
            }
        }
        for y in 85..120 {
            for x in 0..120 {
                full_orb.set_pixel(x, y, [78, 16, 16]); // 底部極暗紅陰影
            }
        }

        let profile = extract_vertical_profile(&full_orb, OrbType::Life);
        let mut d = OrbDetector::new(OrbType::Life);
        d.set_profile_rgb(Some(profile));

        // 滿血應接近 100%（底部暗紅與頂部反光都不會被誤殺）
        assert!(d.compute_fill(&full_orb) > 95.0);

        // 掉血到 35%（上半部變暗灰空槽 + 頂部殘留灰白浮水印）
        let mut low_orb = full_orb.clone();
        for y in 0..76 {
            for x in 0..120 {
                let px = if y < 35 { [75, 76, 78] } else { [24, 24, 26] };
                low_orb.set_pixel(x, y, px);
            }
        }
        let low_fill = d.compute_fill(&low_orb);
        assert!(low_fill > 20.0 && low_fill < 45.0, "unexpected low fill: {low_fill}");
    }

    #[test]
    fn test_relative_coords_preserve_across_resolution_and_ultrawide() {
        // 1920x1080 視窗下校正好生命球與魔力球
        let client_1080 = [0, 0, 1920, 1080];
        let life_1080 = [54, 900, 162, 162];
        let mana_1080 = [1704, 900, 162, 162];

        let life_rel = rect_to_relative(OrbType::Life, life_1080, client_1080).unwrap();
        let mana_rel = rect_to_relative(OrbType::Mana, mana_1080, client_1080).unwrap();

        // 切換到 3440x1440 超寬螢幕且視窗平移到 (100, 50)
        let client_uw = [100, 50, 3440, 1440];
        let life_uw = relative_to_rect(OrbType::Life, life_rel, client_uw);
        let mana_uw = relative_to_rect(OrbType::Mana, mana_rel, client_uw);

        // 高度放大 1.333x -> 寬高從 162 變 216，生命球貼左下、魔力球貼右下
        assert_eq!(life_uw[2], 216);
        assert_eq!(mana_uw[2], 216);
        assert_eq!(life_uw[0] - client_uw[0], 72); // 54 * 4/3
        assert_eq!((client_uw[0] + client_uw[2]) - (mana_uw[0] + mana_uw[2]), 72);
    }

    #[test]
    fn test_circular_mean_red_wraparound() {
        let samples = [
            [358.0, 0.80, 0.80],
            [359.0, 0.82, 0.78],
            [1.0, 0.79, 0.81],
            [2.0, 0.81, 0.79],
        ];
        let [h, s, v] = circular_mean_hsv(&samples);
        assert!(h < 10.0 || h > 350.0, "unexpected wrapped hue: {h}");
        assert!((s - 0.805).abs() < 0.01);
        assert!((v - 0.795).abs() < 0.01);
    }

    #[test]
    fn test_full_red_and_dark_fallback() {
        let d = OrbDetector::new(OrbType::Life);
        assert!(d.compute_fill(&solid_img(120, 120, [200, 40, 30])) > 90.0);
        assert!(d.compute_fill(&solid_img(120, 120, [25, 25, 25])) < 15.0);
    }

    #[test]
    fn test_half_blue_orb_mid_fill() {
        let d = OrbDetector::new(OrbType::Mana);
        let mut img = solid_img(120, 120, [25, 25, 25]);
        for y in 60..120 {
            for x in 0..120 {
                img.set_pixel(x, y, [30, 80, 200]);
            }
        }
        let fill = d.compute_fill(&img);
        assert!(fill > 35.0 && fill < 65.0, "fill was {fill}");
    }

    #[test]
    fn test_anomaly_frames_do_not_pollute_history() {
        let mut normal = solid_img(120, 120, [200, 35, 30]);
        for y in (0..120).step_by(2) {
            for x in 0..120 {
                normal.set_pixel(x, y, [190, 35, 30]);
            }
        }
        let black = solid_img(120, 120, [0, 0, 0]);
        let mut cap = FakeCapture {
            frames: vec![normal.clone(), normal, black.clone(), black],
            idx: 0,
        };
        let mut d = OrbDetector::new(OrbType::Life);
        d.set_rect(Some([0, 0, 120, 120]));
        d.set_moving_average_window(4);

        let v1 = d.read_fill_percent(&mut cap).unwrap();
        let v2 = d.read_fill_percent(&mut cap).unwrap();
        let v3 = d.read_fill_percent(&mut cap).unwrap();
        let v4 = d.read_fill_percent(&mut cap).unwrap();
        assert!(v1 > 90.0);
        assert!((v2 - v3).abs() < 1e-6);
        assert!((v3 - v4).abs() < 1e-6);
    }
}
