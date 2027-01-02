//! 高效能螢幕擷取（Windows 原生 GDI BitBlt + 複用 DIB Section，減少每幀配置開銷）。

use std::ptr;

#[derive(Debug, Clone, Default)]
pub struct RgbImage {
    pub width: u32,
    pub height: u32,
    /// RGB888 緊密排列（每像素 3 bytes）。
    pub data: Vec<u8>,
}

impl RgbImage {
    #[inline]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let idx = ((y * self.width + x) * 3) as usize;
        [self.data[idx], self.data[idx + 1], self.data[idx + 2]]
    }

    #[cfg(test)]
    pub fn set_pixel(&mut self, x: u32, y: u32, rgb: [u8; 3]) {
        let idx = ((y * self.width + x) * 3) as usize;
        self.data[idx] = rgb[0];
        self.data[idx + 1] = rgb[1];
        self.data[idx + 2] = rgb[2];
    }

    /// 裁切相對子矩形（用於校正前乾淨底圖取色）。
    pub fn crop(&self, x0: u32, y0: u32, w: u32, h: u32) -> Option<RgbImage> {
        if w == 0 || h == 0 || x0 >= self.width || y0 >= self.height {
            return None;
        }
        let cw = w.min(self.width - x0);
        let ch = h.min(self.height - y0);
        let mut out = Vec::with_capacity((cw * ch * 3) as usize);
        for row in y0..(y0 + ch) {
            let start = ((row * self.width + x0) * 3) as usize;
            let end = start + (cw * 3) as usize;
            out.extend_from_slice(&self.data[start..end]);
        }
        Some(RgbImage {
            width: cw,
            height: ch,
            data: out,
        })
    }

    /// 裁切到既有緩衝，避免熱路徑每幀重新配置。
    #[cfg(test)]
    pub fn crop_into(&self, x0: u32, y0: u32, w: u32, h: u32, out: &mut RgbImage) -> bool {
        if w == 0 || h == 0 || x0 >= self.width || y0 >= self.height {
            return false;
        }
        let cw = w.min(self.width - x0);
        let ch = h.min(self.height - y0);
        out.width = cw;
        out.height = ch;
        out.data.clear();
        out.data.reserve((cw * ch * 3) as usize);
        for row in y0..(y0 + ch) {
            let start = ((row * self.width + x0) * 3) as usize;
            let end = start + (cw * 3) as usize;
            out.data.extend_from_slice(&self.data[start..end]);
        }
        true
    }
}

pub trait ScreenCapture {
    fn grab_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> Result<RgbImage, String>;

    /// 把擷取結果寫進既有緩衝，避免每幀重新配置。預設實作仍走 `grab_rect`。
    fn grab_rect_into(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        out: &mut RgbImage,
    ) -> Result<(), String> {
        *out = self.grab_rect(x, y, w, h)?;
        Ok(())
    }
}

#[inline]
fn bgra_to_rgb(bgra: &[u8], rgb: &mut Vec<u8>) {
    let pixel_count = bgra.len() / 4;
    rgb.resize(pixel_count * 3, 0);
    for (src, dst) in bgra.chunks_exact(4).zip(rgb.chunks_exact_mut(3)) {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
    }
}

fn copy_bgra_subrect_to_rgb(
    bgra: &[u8],
    band_w: i32,
    band_h: i32,
    local_x: i32,
    local_y: i32,
    sw: i32,
    sh: i32,
    out: &mut RgbImage,
) -> Result<(), String> {
    if sw <= 0 || sh <= 0 || local_x < 0 || local_y < 0 {
        return Err("取樣帶座標無效".to_string());
    }
    if local_x + sw > band_w || local_y + sh > band_h {
        return Err("取樣帶超出共用擷取範圍".to_string());
    }
    out.width = sw as u32;
    out.height = sh as u32;
    out.data.resize((sw as usize) * (sh as usize) * 3, 0);
    for row in 0..sh {
        let src_row = (((local_y + row) * band_w + local_x) as usize) * 4;
        let dst_row = (row as usize) * (sw as usize) * 3;
        for col in 0..sw as usize {
            let src = src_row + col * 4;
            let dst = dst_row + col * 3;
            out.data[dst] = bgra[src + 2];
            out.data[dst + 1] = bgra[src + 1];
            out.data[dst + 2] = bgra[src];
        }
    }
    Ok(())
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::c_void;
    use std::mem;
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
        HGDIOBJ, SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    /// 執行緒獨佔的 Win32 擷取器（複用 CompatibleDC 與 DIB Section，零跨執行緒 GDI 共用）。
    pub struct WinScreenCapture {
        screen_dc: HDC,
        mem_dc: HDC,
        dib: HBITMAP,
        old_obj: HGDIOBJ,
        bits: *const u8,
        cached_w: i32,
        cached_h: i32,
        rgb_buf: Vec<u8>,
    }

    impl WinScreenCapture {
        pub fn new() -> Self {
            Self {
                screen_dc: ptr::null_mut(),
                mem_dc: ptr::null_mut(),
                dib: ptr::null_mut(),
                old_obj: ptr::null_mut(),
                bits: ptr::null(),
                cached_w: 0,
                cached_h: 0,
                rgb_buf: Vec::new(),
            }
        }

        fn ensure_screen_dc(&mut self) -> Result<HDC, String> {
            if self.screen_dc.is_null() {
                unsafe {
                    self.screen_dc = GetDC(ptr::null_mut());
                }
            }
            if self.screen_dc.is_null() {
                Err("GetDC(NULL) 失敗".to_string())
            } else {
                Ok(self.screen_dc)
            }
        }

        fn release_screen_dc(&mut self) {
            if !self.screen_dc.is_null() {
                unsafe {
                    ReleaseDC(ptr::null_mut(), self.screen_dc);
                }
                self.screen_dc = ptr::null_mut();
            }
        }

        fn release_dib(&mut self) {
            unsafe {
                if !self.mem_dc.is_null() && !self.old_obj.is_null() {
                    SelectObject(self.mem_dc, self.old_obj);
                    self.old_obj = ptr::null_mut();
                }
                if !self.dib.is_null() {
                    DeleteObject(self.dib as HGDIOBJ);
                    self.dib = ptr::null_mut();
                }
                if !self.mem_dc.is_null() {
                    DeleteDC(self.mem_dc);
                    self.mem_dc = ptr::null_mut();
                }
            }
            self.bits = ptr::null();
            self.cached_w = 0;
            self.cached_h = 0;
        }

        fn ensure_dib(&mut self, screen_dc: HDC, w: i32, h: i32) -> Result<(), String> {
            if !self.mem_dc.is_null()
                && !self.dib.is_null()
                && self.cached_w == w
                && self.cached_h == h
            {
                return Ok(());
            }

            self.release_dib();

            unsafe {
                let mem_dc = CreateCompatibleDC(screen_dc);
                if mem_dc.is_null() {
                    return Err("CreateCompatibleDC 失敗".to_string());
                }

                let mut bmi: BITMAPINFO = mem::zeroed();
                bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = w;
                bmi.bmiHeader.biHeight = -h; // top-down DIB
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = BI_RGB;

                let mut bits_ptr: *mut c_void = ptr::null_mut();
                let dib = CreateDIBSection(
                    mem_dc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits_ptr,
                    ptr::null_mut(),
                    0,
                );
                if dib.is_null() || bits_ptr.is_null() {
                    DeleteDC(mem_dc);
                    return Err("CreateDIBSection 失敗".to_string());
                }

                let old_obj = SelectObject(mem_dc, dib as HGDIOBJ);
                self.mem_dc = mem_dc;
                self.dib = dib;
                self.old_obj = old_obj;
                self.bits = bits_ptr as *const u8;
                self.cached_w = w;
                self.cached_h = h;
            }
            Ok(())
        }

        fn blit_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
            if w <= 0 || h <= 0 {
                return Err("擷取區域寬高無效".to_string());
            }
            let screen_dc = self.ensure_screen_dc()?;
            let blit_ok = unsafe {
                self.ensure_dib(screen_dc, w, h)?;
                BitBlt(self.mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY) != 0
            };
            if !blit_ok {
                self.release_screen_dc();
                let screen_dc = self.ensure_screen_dc()?;
                unsafe {
                    self.ensure_dib(screen_dc, w, h)?;
                    if BitBlt(self.mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY) == 0 {
                        return Err("BitBlt 失敗".to_string());
                    }
                }
            }
            Ok(())
        }

        /// 一次 BitBlt 覆蓋生命與魔力取樣帶，只把兩條窄帶轉成 RGB。
        pub fn grab_band_into_strips(
            &mut self,
            band: [i32; 4],
            life_strip: [i32; 4],
            life_out: &mut RgbImage,
            mana_strip: [i32; 4],
            mana_out: &mut RgbImage,
        ) -> Result<(), String> {
            let [bx, by, bw, bh] = band;
            self.blit_rect(bx, by, bw, bh)?;
            let pixel_count = (bw as usize) * (bh as usize);
            let bgra = unsafe { std::slice::from_raw_parts(self.bits, pixel_count * 4) };
            copy_bgra_subrect_to_rgb(
                bgra,
                bw,
                bh,
                life_strip[0] - bx,
                life_strip[1] - by,
                life_strip[2],
                life_strip[3],
                life_out,
            )?;
            copy_bgra_subrect_to_rgb(
                bgra,
                bw,
                bh,
                mana_strip[0] - bx,
                mana_strip[1] - by,
                mana_strip[2],
                mana_strip[3],
                mana_out,
            )
        }

        /// 擷取完整多螢幕虛擬桌面，回傳 `(RgbImage, offset_x, offset_y)`。
        pub fn grab_virtual_screen(&mut self) -> Result<(RgbImage, i32, i32), String> {
            unsafe {
                let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
                let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
                let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
                let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
                let img = self.grab_rect(left, top, w, h)?;
                Ok((img, left, top))
            }
        }
    }

    impl ScreenCapture for WinScreenCapture {
        fn grab_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> Result<RgbImage, String> {
            let mut img = RgbImage::default();
            self.grab_rect_into(x, y, w, h, &mut img)?;
            Ok(img)
        }

        fn grab_rect_into(
            &mut self,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            out: &mut RgbImage,
        ) -> Result<(), String> {
            self.blit_rect(x, y, w, h)?;
            let pixel_count = (w as usize) * (h as usize);
            let bgra = unsafe { std::slice::from_raw_parts(self.bits, pixel_count * 4) };
            bgra_to_rgb(bgra, &mut self.rgb_buf);
            out.width = w as u32;
            out.height = h as u32;
            std::mem::swap(&mut out.data, &mut self.rgb_buf);
            Ok(())
        }
    }

    impl Drop for WinScreenCapture {
        fn drop(&mut self) {
            self.release_dib();
            self.release_screen_dc();
        }
    }
}

#[cfg(windows)]
pub use win_impl::WinScreenCapture;

#[cfg(not(windows))]
pub struct WinScreenCapture;

#[cfg(not(windows))]
impl WinScreenCapture {
    pub fn new() -> Self {
        Self
    }

    pub fn grab_virtual_screen(&mut self) -> Result<(RgbImage, i32, i32), String> {
        Err("僅支援 Windows 螢幕擷取".to_string())
    }

    pub fn grab_band_into_strips(
        &mut self,
        _band: [i32; 4],
        _life_strip: [i32; 4],
        _life_out: &mut RgbImage,
        _mana_strip: [i32; 4],
        _mana_out: &mut RgbImage,
    ) -> Result<(), String> {
        Err("僅支援 Windows 螢幕擷取".to_string())
    }
}

#[cfg(not(windows))]
impl ScreenCapture for WinScreenCapture {
    fn grab_rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) -> Result<RgbImage, String> {
        Err("僅支援 Windows 螢幕擷取".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_into_matches_crop() {
        let mut img = RgbImage {
            width: 4,
            height: 3,
            data: (0..36).collect(),
        };
        let cropped = img.crop(1, 1, 2, 2).unwrap();
        let mut into = RgbImage::default();
        assert!(img.crop_into(1, 1, 2, 2, &mut into));
        assert_eq!(into.width, cropped.width);
        assert_eq!(into.height, cropped.height);
        assert_eq!(into.data, cropped.data);
        let _ = &mut img;
    }

    #[test]
    fn bgra_subrect_extracts_only_requested_strip() {
        // 3x2 BGRA band: each pixel is [B, G, R, A]
        let bgra = vec![
            1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, //
            10, 11, 12, 255, 13, 14, 15, 255, 16, 17, 18, 255,
        ];
        let mut out = RgbImage::default();
        copy_bgra_subrect_to_rgb(&bgra, 3, 2, 1, 0, 2, 2, &mut out).unwrap();
        assert_eq!(out.width, 2);
        assert_eq!(out.height, 2);
        assert_eq!(out.data, vec![6, 5, 4, 9, 8, 7, 15, 14, 13, 18, 17, 16]);
    }
}
