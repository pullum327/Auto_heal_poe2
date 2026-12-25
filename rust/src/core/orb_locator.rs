//! 一鍵自動定位 POE2 生命球與魔力球（利用左下/右下角投影峰值鎖定球體，自動排除鄰近藥水瓶干擾）。

use crate::config::{HsvColor, RelativeOrbRect, ScreenRect};
use crate::core::capture::{RgbImage, ScreenCapture, WinScreenCapture};
use crate::core::orb_detector::{
    extract_reference_hsv_from_image, extract_vertical_profile, rect_to_relative, OrbType,
};
use crate::core::window_focus::find_game_client_rect;

#[derive(Debug, Clone)]
pub struct LocatedOrb {
    pub rect: ScreenRect,
    pub rel: RelativeOrbRect,
    pub ref_hsv: Option<HsvColor>,
    pub profile_rgb: Vec<[u8; 3]>,
}

#[derive(Debug, Clone)]
pub struct AutoLocateReport {
    pub life: Option<LocatedOrb>,
    pub mana: Option<LocatedOrb>,
    pub message: String,
}

#[inline]
fn is_strong_orb_pixel(orb_type: OrbType, rgb: [u8; 3]) -> bool {
    let r = rgb[0] as f64;
    let g = rgb[1] as f64;
    let b = rgb[2] as f64;
    match orb_type {
        OrbType::Life => r > 65.0 && r > g * 1.45 && r > b * 1.45 && (r - g) > 32.0 && (r - b) > 32.0,
        OrbType::Mana => b > 65.0 && b > r * 1.45 && b >= g * 0.88 && (b - r) > 32.0,
    }
}

/// 在單一搜尋區域（例如視窗左下或右下 HUD 區塊）內找出面積最大的連續球體群集，排除鄰近窄小藥水瓶。
pub fn locate_orb_in_region(
    img: &RgbImage,
    region_left: i32,
    region_top: i32,
    orb_type: OrbType,
    client_rect: ScreenRect,
) -> Option<LocatedOrb> {
    let w = img.width as usize;
    let h = img.height as usize;
    if w < 24 || h < 24 {
        return None;
    }

    let mut col_counts = vec![0usize; w];
    for y in 0..h {
        for x in 0..w {
            if is_strong_orb_pixel(orb_type, img.pixel(x as u32, y as u32)) {
                col_counts[x] += 1;
            }
        }
    }

    let max_col = *col_counts.iter().max().unwrap_or(&0);
    if max_col < (h / 10).max(8) {
        return None;
    }

    // 找出水平方向面積最大的連續色帶（藥水瓶細長且隔著外框與護盾，會被面積比下去）
    let col_thresh = (max_col as f64 * 0.22).max(5.0) as usize;
    let (x0, x1) = best_contiguous_run(&col_counts, col_thresh)?;
    if x1 <= x0 + 10 {
        return None;
    }

    // 僅在鎖定出的球體水平區間內計算垂直投影
    let mut row_counts = vec![0usize; h];
    for y in 0..h {
        let mut cnt = 0usize;
        for x in x0..=x1 {
            if is_strong_orb_pixel(orb_type, img.pixel(x as u32, y as u32)) {
                cnt += 1;
            }
        }
        row_counts[y] = cnt;
    }

    let max_row = *row_counts.iter().max().unwrap_or(&0);
    if max_row < ((x1 - x0) / 4).max(6) {
        return None;
    }
    let row_thresh = (max_row as f64 * 0.22).max(4.0) as usize;
    let (y0, y1) = best_contiguous_run(&row_counts, row_thresh)?;
    if y1 <= y0 + 10 {
        return None;
    }

    // 取正方形外接框（略微外擴 4% 貼合球體玻璃邊界）
    // 若球體上方因高光或微幅扣血導致垂直投影偏短（span_h < span_w * 0.94），
    // 以球體底部 y1 為基準往上展開直徑，避免框體向下偏移而裁掉球頂並錄入底部黑背景。
    let span_w = (x1 - x0 + 1) as f64;
    let span_h = (y1 - y0 + 1) as f64;
    let diameter = (span_w.max(span_h) * 1.04).round() as i32;
    let cx = ((x0 + x1) as f64 * 0.5).round() as i32;
    let half = diameter / 2;

    let raw_local_y = if span_h < span_w * 0.94 {
        (y1 as f64 + diameter as f64 * 0.02 - diameter as f64).round() as i32
    } else {
        let cy = ((y0 + y1) as f64 * 0.5).round() as i32;
        cy - half
    };

    let local_x = (cx - half).clamp(0, (w as i32 - 10).max(0));
    let local_y = raw_local_y.clamp(0, (h as i32 - 10).max(0));
    let local_w = diameter.min(w as i32 - local_x).max(16);
    let local_h = diameter.min(h as i32 - local_y).max(16);

    let crop = img.crop(local_x as u32, local_y as u32, local_w as u32, local_h as u32)?;
    let abs_rect = [
        region_left + local_x,
        region_top + local_y,
        local_w,
        local_h,
    ];
    let rel = rect_to_relative(orb_type, abs_rect, client_rect)?;
    let ref_hsv = extract_reference_hsv_from_image(&crop);
    let profile_rgb = extract_vertical_profile(&crop, orb_type);

    Some(LocatedOrb {
        rect: abs_rect,
        rel,
        ref_hsv,
        profile_rgb,
    })
}

fn best_contiguous_run(counts: &[usize], thresh: usize) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize, usize)> = None; // (start, end, area)
    let mut cur_start: Option<usize> = None;
    let mut cur_area = 0usize;

    for (i, &c) in counts.iter().enumerate() {
        if c >= thresh {
            if cur_start.is_none() {
                cur_start = Some(i);
                cur_area = 0;
            }
            cur_area += c;
        } else if let Some(s) = cur_start.take() {
            let e = i - 1;
            if best.map_or(true, |b| cur_area > b.2) {
                best = Some((s, e, cur_area));
            }
        }
    }
    if let Some(s) = cur_start {
        let e = counts.len() - 1;
        if best.map_or(true, |b| cur_area > b.2) {
            best = Some((s, e, cur_area));
        }
    }

    best.map(|(s, e, _)| (s, e))
}

/// 自動尋找 POE2 遊戲視窗並一鍵定位生命球與魔力球（建議於滿血滿魔時執行）。
pub fn auto_locate_game_orbs() -> AutoLocateReport {
    let Some(client) = find_game_client_rect() else {
        return AutoLocateReport {
            life: None,
            mana: None,
            message: "找不到執行中的 POE2 視窗（請確認遊戲未最小化）".to_string(),
        };
    };

    let [cl, ct, cw, ch] = client;
    let region_w = ((ch as f64) * 0.28).round().min(cw as f64 * 0.45) as i32;
    let region_h = ((ch as f64) * 0.28).round().min(ch as f64 * 0.50) as i32;
    let region_y = ct + ch - region_h;

    let mut cap = WinScreenCapture::new();

    let life = cap
        .grab_rect(cl, region_y, region_w, region_h)
        .ok()
        .and_then(|img| locate_orb_in_region(&img, cl, region_y, OrbType::Life, client));

    let mana_x = cl + cw - region_w;
    let mana = cap
        .grab_rect(mana_x, region_y, region_w, region_h)
        .ok()
        .and_then(|img| locate_orb_in_region(&img, mana_x, region_y, OrbType::Mana, client));

    let message = match (&life, &mana) {
        (Some(_), Some(_)) => "已自動定位生命球與魔力球，並記錄滿球色彩曲線".to_string(),
        (Some(_), None) => "已定位生命球，未偵測到魔力球（請確認魔力未耗盡或手動校正）".to_string(),
        (None, Some(_)) => "已定位魔力球，未偵測到生命球（請確認生命未耗盡或手動校正）".to_string(),
        (None, None) => "未在 POE2 視窗下方偵測到球體（請進入遊戲畫面後再試）".to_string(),
    };

    AutoLocateReport {
        life,
        mana,
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auto_locator_picks_life_orb_and_ignores_adjacent_red_flask() {
        // 模擬 300x300 左下 HUD 區塊：
        // 球體在 (20..180, 110..270)，旁邊 1 號紅水瓶在 (205..230, 175..255)
        let w = 300u32;
        let h = 300u32;
        let mut data = vec![20u8; (w * h * 3) as usize];
        let mut img = RgbImage { width: w, height: h, data: std::mem::take(&mut data) };

        // 畫生命球圓形
        let cx = 100.0f64;
        let cy = 190.0f64;
        let r = 76.0f64;
        for y in 0..h {
            for x in 0..w {
                let dx = x as f64 - cx;
                let dy = y as f64 - cy;
                if dx * dx + dy * dy <= r * r {
                    img.set_pixel(x, y, [175, 28, 25]);
                }
            }
        }
        // 畫緊鄰右側的 1 號紅水瓶（細長矩形）
        for y in 175..255 {
            for x in 205..228 {
                img.set_pixel(x, y, [195, 25, 25]);
            }
        }

        let client = [0, 0, 1920, 1080];
        let located = locate_orb_in_region(&img, 0, 780, OrbType::Life, client).unwrap();
        let found_cx = located.rect[0] + located.rect[2] / 2;
        let found_cy = located.rect[1] + located.rect[3] / 2;
        assert!((found_cx - 100).abs() <= 6, "found_cx={found_cx}");
        assert!((found_cy - (780 + 190)).abs() <= 6, "found_cy={found_cy}");
        assert!(located.rect[2] >= 140 && located.rect[2] <= 175);
        assert_eq!(located.profile_rgb.len(), 48);
    }

    #[test]
    fn test_auto_locator_stays_centered_with_top_specular_glare() {
        let w = 300u32;
        let h = 300u32;
        let mut img = RgbImage {
            width: w,
            height: h,
            data: vec![20u8; (w * h * 3) as usize],
        };
        let cx = 100.0f64;
        let cy = 190.0f64;
        let r = 76.0f64;
        for y in 0..h {
            for x in 0..w {
                let dx = x as f64 - cx;
                let dy = y as f64 - cy;
                if dx * dx + dy * dy <= r * r {
                    let rgb = if (y as f64) < cy - r * 0.40 {
                        [205, 145, 145]
                    } else {
                        [175, 28, 25]
                    };
                    img.set_pixel(x, y, rgb);
                }
            }
        }

        let client = [0, 0, 1920, 1080];
        let located = locate_orb_in_region(&img, 0, 780, OrbType::Life, client).unwrap();
        let found_cy = located.rect[1] + located.rect[3] / 2;
        let bg_samples = located
            .profile_rgb
            .iter()
            .filter(|&&p| p == [20, 20, 20])
            .count();

        assert!(
            (found_cy - (780 + 190)).abs() <= 6,
            "orb center shifted too far: found_cy={found_cy}, expected={}",
            780 + 190
        );
        assert_eq!(
            bg_samples, 0,
            "profile_rgb captured {bg_samples}/48 dark background samples"
        );
    }
}
