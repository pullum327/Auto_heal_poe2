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

/// 合併兩個螢幕矩形，供一次 BitBlt 同時覆蓋生命與魔力取樣帶。
pub fn union_screen_rect(a: ScreenRect, b: ScreenRect) -> ScreenRect {
    let left = a[0].min(b[0]);
    let top = a[1].min(b[1]);
    let right = (a[0] + a[2]).max(b[0] + b[2]);
    let bottom = (a[1] + a[3]).max(b[1] + b[3]);
    [left, top, (right - left).max(1), (bottom - top).max(1)]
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
    strip_img: RgbImage,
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
            strip_img: RgbImage::default(),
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

    /// 僅在最近一幀為有效（非黑屏／非純色遮擋／非擷取失敗）且已取得讀值時允許觸發喝水。
    pub fn is_last_frame_valid(&self) -> bool {
        self.anomaly_count == 0 && self.last_raw.is_some()
    }

    pub fn strip_screen_rect(&self) -> Option<ScreenRect> {
        self.rect.map(|rect| strip_grab_rect(rect, self.orb_type).0)
    }

    pub fn strip_buffer_mut(&mut self) -> &mut RgbImage {
        &mut self.strip_img
    }

    pub fn analyze_current_strip(&mut self) -> Option<f64> {
        let rect = self.rect?;
        if self.strip_img.width == 0 || self.strip_img.height == 0 {
            return self.mark_capture_failed();
        }
        self.analyze_strip_image(rect)
    }

    pub fn mark_capture_failed(&mut self) -> Option<f64> {
        self.anomaly_count += 1;
        self.smoothed()
    }

    pub fn read_fill_percent<C: ScreenCapture>(&mut self, capture: &mut C) -> Option<f64> {
        let rect = self.rect?;
        // 僅擷取乾淨垂直窄帶，大幅降低每幀 BitBlt 像素量
        let (strip_rect, _) = strip_grab_rect(rect, self.orb_type);
        if capture
            .grab_rect_into(
                strip_rect[0],
                strip_rect[1],
                strip_rect[2],
                strip_rect[3],
                &mut self.strip_img,
            )
            .is_err()
            || self.strip_img.width == 0
            || self.strip_img.height == 0
        {
            return self.mark_capture_failed();
        }
        self.analyze_strip_image(rect)
    }

    /// 從已擷取的共用畫面帶讀取填充比例，避免生命／魔力各做一次 BitBlt。
    #[cfg(test)]
    pub fn read_fill_from_band(
        &mut self,
        band: &RgbImage,
        band_rect: ScreenRect,
    ) -> Option<f64> {
        let rect = self.rect?;
        let (strip_rect, _) = strip_grab_rect(rect, self.orb_type);
        let local_x = strip_rect[0] - band_rect[0];
        let local_y = strip_rect[1] - band_rect[1];
        if local_x < 0 || local_y < 0 {
            return self.mark_capture_failed();
        }
        if band.crop_into(
            local_x as u32,
            local_y as u32,
            strip_rect[2] as u32,
            strip_rect[3] as u32,
            &mut self.strip_img,
        ) && self.strip_img.width > 0
            && self.strip_img.height > 0
        {
            self.analyze_strip_image(rect)
        } else {
            self.mark_capture_failed()
        }
    }

    fn analyze_strip_image(&mut self, rect: ScreenRect) -> Option<f64> {
        let (_, local_cols) = strip_grab_rect(rect, self.orb_type);
        let raw = self.compute_fill_from_strip(&self.strip_img, rect[2], local_cols);
        self.last_raw = Some(raw);

        if Self::is_frame_anomaly(&self.strip_img, raw) {
            self.anomaly_count += 1;
            return self.smoothed();
        }

        self.anomaly_count = 0;
        self.history.push_back(raw);
        while self.history.len() > self.window {
            self.history.pop_front();
        }
        // 原始幀為 0%（角色死亡或完全空槽）時立即回傳 0.0%，不讓移動平均線殘留值誤觸發補水
        if raw <= 0.0 {
            return Some(0.0);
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
                    // 低主色參考列（偏白高光／固定浮水印／暗邊框）：
                    // 絕不把無色差中性灰或暗色基準列當成液體，需呈現真實紅液主色或維持明亮粉紅高光色調
                    let ref_l = luma(ref_rgb);
                    let cur_l = luma(cur);
                    (cur_dom >= 22.0 && cr > 45.0)
                        || (ref_dom >= 8.0
                            && ref_l >= 110.0
                            && cur_dom >= (ref_dom * 0.65).max(8.0)
                            && cr >= rr * 0.78
                            && cur_l >= ref_l * 0.78)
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
                    let ref_l = luma(ref_rgb);
                    let cur_l = luma(cur);
                    (cur_dom >= 22.0 && cb > 45.0 && cb >= cg * 0.80)
                        || (ref_dom >= 8.0
                            && ref_l >= 110.0
                            && cur_dom >= (ref_dom * 0.65).max(8.0)
                            && cb >= cg * 0.85
                            && cb >= rb * 0.78
                            && cur_l >= ref_l * 0.78)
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

        let empty_black = peak <= 46.0
            || v <= 0.18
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
                (b > 55.0 && b > r * 1.25 && b >= g * 0.85 && (b - r) > 22.0)
                    || (b > 48.0 && (b - r) > 26.0 && b >= g * 0.85)
            }
            OrbType::Life => {
                (r > 55.0 && r > g * 1.45 && r > b * 1.45 && (r - g) > 28.0 && (r - b) > 28.0)
                    || (r > 48.0 && (r - g) > 32.0 && (r - b) > 32.0 && r > g * 1.35)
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
                OrbType::Life => h <= 22.0 || h >= 335.0,
            };
            hue_ok && s >= 0.28 && v >= 0.22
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
        let bottom_band = (total_rows / 6).max(4).min(total_rows);
        let bottom_has_liquid = row_liquid[total_rows - bottom_band..].iter().any(|&b| b);
        if !bottom_has_liquid {
            // 球體液面由下往上填充：底部區域全空代表上方零星像素僅為浮動雜訊／高光
            return 0.0;
        }

        // 收集連續液體區段並合併 <= MAX_INTERNAL_GAP 列的細微雜訊／浮水印斷口，
        // 再取錨定於球體底部的最底層主液體區段頂緣作為液面，避免上方孤立雜訊膨脹讀值。
        const MAX_INTERNAL_GAP: usize = 3;
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut cur_start: Option<usize> = None;
        for (i, &liq) in row_liquid.iter().enumerate() {
            if liq {
                if cur_start.is_none() {
                    cur_start = Some(i);
                }
            } else if let Some(s) = cur_start.take() {
                runs.push((s, i));
            }
        }
        if let Some(s) = cur_start {
            runs.push((s, total_rows));
        }

        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (s, e) in runs {
            if let Some(last) = merged.last_mut() {
                if s.saturating_sub(last.1) <= MAX_INTERNAL_GAP {
                    last.1 = e;
                    continue;
                }
            }
            merged.push((s, e));
        }

        let bottom_anchor = total_rows - bottom_band;
        if let Some(&(seg_start, seg_end)) = merged
            .iter()
            .rev()
            .find(|&&(s, e)| e > bottom_anchor && (e - s) >= Self::SURFACE_RUN_ROWS)
        {
            let _ = seg_end;
            let surface_fill = ((total_rows - seg_start) as f64 / total_rows as f64) * 100.0;
            return surface_fill.clamp(0.0, 100.0);
        }

        // 極殘血（不足 SURFACE_RUN_ROWS 列）時僅計底部連通區段
        if let Some(&(seg_start, seg_end)) = merged.iter().rev().find(|&&(_, e)| e > bottom_anchor) {
            let count = row_liquid[seg_start..seg_end].iter().filter(|&&b| b).count();
            return ((count as f64 / total_rows as f64) * 100.0).clamp(0.0, 100.0);
        }

        0.0
    }

    fn is_frame_anomaly(img: &RgbImage, _fill: f64) -> bool {
        let px_count = (img.data.len() / 3) as f64;
        if px_count <= 0.0 {
            return true;
        }

        // 逐通道計算空間標準差（避免對交錯 RGB 位元組算 std 導致純色非灰畫面被誤判成有紋理）
        let (mut sum_r, mut sum_g, mut sum_b, mut sum_luma) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut sumsq_r, mut sumsq_g, mut sumsq_b) = (0.0f64, 0.0f64, 0.0f64);
        for chunk in img.data.chunks_exact(3) {
            let r = chunk[0] as f64;
            let g = chunk[1] as f64;
            let b = chunk[2] as f64;
            sum_r += r;
            sum_g += g;
            sum_b += b;
            sumsq_r += r * r;
            sumsq_g += g * g;
            sumsq_b += b * b;
            sum_luma += 0.299 * r + 0.587 * g + 0.114 * b;
        }
        let mean_r = sum_r / px_count;
        let mean_g = sum_g / px_count;
        let mean_b = sum_b / px_count;
        let mean_luma = sum_luma / px_count;
        let var_r = (sumsq_r / px_count - mean_r * mean_r).max(0.0);
        let var_g = (sumsq_g / px_count - mean_g * mean_g).max(0.0);
        let var_b = (sumsq_b / px_count - mean_b * mean_b).max(0.0);
        let max_spatial_std = var_r.sqrt().max(var_g.sqrt()).max(var_b.sqrt());

        // 純黑畫面或完全無空間變化的純色遮擋畫面一律判為異常
        if mean_luma < 5.0 && max_spatial_std < 3.0 {
            return true;
        }
        if max_spatial_std < 1.5 {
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

    struct SeqCapture {
        items: Vec<Result<RgbImage, String>>,
        idx: usize,
    }

    impl ScreenCapture for SeqCapture {
        fn grab_rect(&mut self, _x: i32, _y: i32, w: i32, h: i32) -> Result<RgbImage, String> {
            let item = &self.items[self.idx.min(self.items.len() - 1)];
            self.idx += 1;
            match item {
                Ok(full) => {
                    let cw = (w as u32).min(full.width);
                    let ch = (h as u32).min(full.height);
                    Ok(full.crop(0, 0, cw, ch).unwrap())
                }
                Err(e) => Err(e.clone()),
            }
        }
    }

    fn textured_img(w: u32, h: u32, a: [u8; 3], b: [u8; 3]) -> RgbImage {
        let mut img = solid_img(w, h, a);
        for y in (0..h).step_by(2) {
            for x in 0..w {
                img.set_pixel(x, y, b);
            }
        }
        img
    }

    #[test]
    fn test_uniform_solid_color_occlusion_triggers_anomaly_for_any_hue() {
        let mut d_life = OrbDetector::new(OrbType::Life);
        d_life.set_rect(Some([0, 0, 120, 120]));
        let mut prof = vec![[170, 28, 28]; PROFILE_SAMPLES];
        for row in prof.iter_mut().take(9) {
            *row = [190, 185, 185];
        }
        d_life.set_profile_rgb(Some(prof));

        // 1. Flat non-gray solid dark blue [10, 15, 38]
        let mut cap_blue = FakeCapture {
            frames: vec![solid_img(120, 120, [10, 15, 38])],
            idx: 0,
        };
        for _ in 0..12 {
            let _ = d_life.read_fill_percent(&mut cap_blue);
        }
        assert!(
            d_life.anomaly_detected(),
            "flat solid non-gray [10,15,38] must trigger anomaly_detected"
        );

        // 2. Flat solid gray [180, 180, 180] with highlight rows in profile
        d_life.reset_state();
        let mut cap_gray = FakeCapture {
            frames: vec![solid_img(120, 120, [180, 180, 180])],
            idx: 0,
        };
        for _ in 0..12 {
            let _ = d_life.read_fill_percent(&mut cap_gray);
        }
        assert!(
            d_life.anomaly_detected(),
            "flat solid gray [180,180,180] must trigger anomaly_detected"
        );
    }

    #[test]
    fn test_dead_zero_orb_reports_zero_immediately_even_with_moving_average() {
        let full = textured_img(120, 120, [180, 28, 28], [168, 26, 26]);
        let dead = textured_img(120, 120, [22, 22, 24], [28, 28, 30]);
        let mut d = OrbDetector::new(OrbType::Life);
        d.set_rect(Some([0, 0, 120, 120]));
        d.set_moving_average_window(5);
        d.set_profile_rgb(Some(extract_vertical_profile(&full, OrbType::Life)));

        let mut cap = SeqCapture {
            items: vec![
                Ok(full.clone()),
                Ok(full.clone()),
                Ok(full.clone()),
                Ok(full.clone()),
                Ok(full),
                Ok(dead.clone()),
                Ok(dead.clone()),
                Ok(dead),
            ],
            idx: 0,
        };
        for _ in 0..5 {
            let v = d.read_fill_percent(&mut cap).unwrap();
            assert!(v > 90.0);
        }
        for frame in 1..=3 {
            let v = d.read_fill_percent(&mut cap).unwrap();
            assert!(
                v <= 0.0,
                "dead 0% orb on frame {frame} must immediately report 0.0% so potion does not fire, got {v:.2}%"
            );
        }
    }

    #[test]
    fn test_profile_diff_neutral_watermark_and_dark_ref_do_not_misclassify_liquid() {
        // Case A: Fixed neutral watermark on top 9 rows -> 40% HP must stay < 45%, 0% dead must be 0%
        let mut prof = vec![[175, 28, 28]; PROFILE_SAMPLES];
        for row in prof.iter_mut().take(9) {
            *row = [190, 190, 190];
        }
        let mut d_life = OrbDetector::new(OrbType::Life);
        d_life.set_profile_rgb(Some(prof));

        let mut orb_40 = solid_img(120, 120, [24, 24, 26]);
        for y in 0..32 {
            for x in 0..120 {
                orb_40.set_pixel(x, y, [190, 190, 190]);
            }
        }
        for y in 70..120 {
            for x in 0..120 {
                orb_40.set_pixel(x, y, [175, 28, 28]);
            }
        }
        let fill_40 = d_life.compute_fill(&orb_40);
        assert!(
            fill_40 > 25.0 && fill_40 < 45.0,
            "40% HP with neutral watermark should read ~40%, got {fill_40:.2}%"
        );

        let mut orb_0 = solid_img(120, 120, [24, 24, 26]);
        for y in 0..32 {
            for x in 0..120 {
                orb_0.set_pixel(x, y, [190, 190, 190]);
            }
        }
        assert!(
            d_life.compute_fill(&orb_0) <= 0.1,
            "0% dead orb with neutral watermark must read 0%"
        );

        // Case B: Dark empty reference rows (e.g. calibrated at 85% full) on completely empty dark orb
        let mut prof_dark = vec![[175, 28, 28]; PROFILE_SAMPLES];
        for row in prof_dark.iter_mut().take(8) {
            *row = [25, 25, 26];
        }
        d_life.set_profile_rgb(Some(prof_dark));
        let empty_dark = solid_img(120, 120, [25, 25, 26]);
        assert!(
            d_life.compute_fill(&empty_dark) <= 0.1,
            "empty dark orb against dark ref rows must read 0%"
        );

        // Case C: Mana orb with warm/pink overlay on top highlight over empty 0% orb
        let mut prof_mana = vec![[30, 80, 200]; PROFILE_SAMPLES];
        for row in prof_mana.iter_mut().take(6) {
            *row = [180, 185, 195];
        }
        let mut d_mana = OrbDetector::new(OrbType::Mana);
        d_mana.set_profile_rgb(Some(prof_mana));
        let mut empty_mana = solid_img(120, 120, [22, 22, 24]);
        for y in 0..24 {
            for x in 0..120 {
                empty_mana.set_pixel(x, y, [200, 160, 145]);
            }
        }
        assert!(
            d_mana.compute_fill(&empty_mana) <= 0.1,
            "0% mana orb with warm/pink top pixels must read 0%"
        );
    }

    #[test]
    fn test_top_artifact_above_empty_gap_does_not_inflate_low_hp() {
        let mut d = OrbDetector::new(OrbType::Life);
        d.set_profile_rgb(Some(vec![[175, 28, 28]; PROFILE_SAMPLES]));

        // 42% real HP at bottom + 6px red glare artifact near top separated by large empty gap
        let mut img = solid_img(120, 120, [24, 24, 26]);
        for y in 20..27 {
            for x in 0..120 {
                img.set_pixel(x, y, [175, 28, 28]);
            }
        }
        for y in 68..120 {
            for x in 0..120 {
                img.set_pixel(x, y, [175, 28, 28]);
            }
        }
        let fill = d.compute_fill(&img);
        assert!(
            fill > 30.0 && fill < 50.0,
            "top 6px red artifact above empty gap must not inflate 42% HP, got {fill:.2}%"
        );
    }

    #[test]
    fn test_fallback_rejects_brown_ui_and_dark_empty_shadows() {
        let d_life = OrbDetector::new(OrbType::Life);
        let d_mana = OrbDetector::new(OrbType::Mana);

        let brown_ui = textured_img(120, 120, [100, 75, 50], [104, 78, 52]);
        let dark_maroon = textured_img(120, 120, [42, 15, 15], [44, 16, 16]);
        let dark_blue = textured_img(120, 120, [10, 20, 42], [12, 22, 44]);

        assert!(
            d_life.compute_fill(&brown_ui) < 15.0,
            "fallback Life detector must reject brown/wooden UI"
        );
        assert!(
            d_life.compute_fill(&dark_maroon) < 15.0,
            "fallback Life detector must reject very dark empty shadow"
        );
        assert!(
            d_mana.compute_fill(&dark_blue) < 15.0,
            "fallback Mana detector must reject very dark empty shadow"
        );
    }

    #[test]
    fn union_screen_rect_covers_both_orbs() {
        let band = union_screen_rect([10, 20, 30, 40], [100, 18, 20, 44]);
        assert_eq!(band, [10, 18, 110, 44]);
    }

    #[test]
    fn shared_band_read_matches_direct_strip_capture() {
        let mut canvas = textured_img(360, 140, [20, 20, 22], [28, 22, 22]);
        for y in 70..140 {
            for x in 0..120 {
                canvas.set_pixel(x, y, [190, 32, 28]);
            }
            for x in 240..360 {
                canvas.set_pixel(x, y, [30, 80, 200]);
            }
        }

        let mut life_direct = OrbDetector::new(OrbType::Life);
        let mut mana_direct = OrbDetector::new(OrbType::Mana);
        life_direct.set_rect(Some([0, 0, 120, 120]));
        mana_direct.set_rect(Some([240, 0, 120, 120]));
        let life_strip = life_direct.strip_screen_rect().unwrap();
        let mana_strip = mana_direct.strip_screen_rect().unwrap();
        let mut life_cap = FakeCapture {
            frames: vec![canvas
                .crop(
                    life_strip[0] as u32,
                    life_strip[1] as u32,
                    life_strip[2] as u32,
                    life_strip[3] as u32,
                )
                .unwrap()],
            idx: 0,
        };
        let mut mana_cap = FakeCapture {
            frames: vec![canvas
                .crop(
                    mana_strip[0] as u32,
                    mana_strip[1] as u32,
                    mana_strip[2] as u32,
                    mana_strip[3] as u32,
                )
                .unwrap()],
            idx: 0,
        };
        let hp_direct = life_direct.read_fill_percent(&mut life_cap).unwrap();
        let mp_direct = mana_direct.read_fill_percent(&mut mana_cap).unwrap();

        let mut life_band = OrbDetector::new(OrbType::Life);
        let mut mana_band = OrbDetector::new(OrbType::Mana);
        life_band.set_rect(Some([0, 0, 120, 120]));
        mana_band.set_rect(Some([240, 0, 120, 120]));
        let hp_band = life_band.read_fill_from_band(&canvas, [0, 0, 360, 140]).unwrap();
        let mp_band = mana_band.read_fill_from_band(&canvas, [0, 0, 360, 140]).unwrap();
        assert!((hp_direct - hp_band).abs() < 1e-6, "hp {hp_direct} vs {hp_band}");
        assert!((mp_direct - mp_band).abs() < 1e-6, "mp {mp_direct} vs {mp_band}");
    }
}
