use std::collections::HashSet;
use std::io::Cursor;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use image::imageops::{crop_imm, resize, FilterType};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::db::{CatalogItem, RoiRect};

mod loadout_vision;
pub mod scene_ocr;

pub use scene_ocr::{OcrEngineMode, SceneOcrStatus};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorScreenshot {
    pub monitor: MonitorInfo,
    pub png_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameWindowInfo {
    pub running: bool,
    pub title: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedHudGear {
    pub mode: String, // "on_foot" | "in_vehicle" | "unknown"
    pub name: String,
    pub caliber: Option<String>,
    pub item_id: Option<String>,
    pub category: Option<String>,
    pub price: Option<i64>,
    pub raw_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CashFeedEntry {
    pub label: String,
    pub delta: i64,
    pub inferred_type: String,
    pub raw_line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrTestResult {
    pub raw_text: String,
    pub parsed_cash: Option<i64>,
    pub matched_items: Vec<CatalogItem>,
    pub detected_gear: Option<DetectedHudGear>,
    pub feed_entries: Vec<CashFeedEntry>,
    pub preview_png_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedLoadoutEntry {
    pub item: CatalogItem,
    pub quantity: i64,
    pub slot_label: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadoutScanResult {
    pub raw_text: String,
    pub matched_items: Vec<CatalogItem>,
    pub detected_entries: Vec<DetectedLoadoutEntry>,
    pub reported_total_value: Option<i64>,
    pub preview_png_base64: String,
}

fn encode_rgba_to_png_base64(rgba: Vec<u8>, width: u32, height: u32) -> Result<String, String> {
    let img = RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| "Failed to construct RGBA image buffer".to_string())?;
    let mut png_bytes = Vec::new();
    DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .map_err(|e| format!("Failed to encode PNG: {e}"))?;
    Ok(BASE64_STANDARD.encode(&png_bytes))
}

#[cfg(windows)]
mod platform {
    use super::{GameWindowInfo, MonitorInfo};
    use std::ffi::c_void;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, TRUE};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
        EnumDisplayMonitors, GetDC, GetDIBits, GetMonitorInfoW, ReleaseDC, SelectObject,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR,
        MONITORINFO, MONITORINFOEXW, SRCCOPY,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        IsWindowVisible,
    };

    const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;

    struct ScreenDcGuard(HDC);
    impl Drop for ScreenDcGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    ReleaseDC(HWND::default(), self.0);
                }
            }
        }
    }

    struct MemDcGuard(HDC);
    impl Drop for MemDcGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = DeleteDC(self.0);
                }
            }
        }
    }

    struct BitmapGuard(HBITMAP);
    impl Drop for BitmapGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(self.0 .0));
                }
            }
        }
    }

    struct SelectObjectGuard {
        dc: HDC,
        old: HGDIOBJ,
    }
    impl Drop for SelectObjectGuard {
        fn drop(&mut self) {
            if !self.dc.is_invalid() && !self.old.is_invalid() {
                unsafe {
                    SelectObject(self.dc, self.old);
                }
            }
        }
    }

    unsafe extern "system" fn enum_monitors_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let monitors = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;

        if GetMonitorInfoW(hmonitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool()
        {
            let rect = info.monitorInfo.rcMonitor;
            let name_len = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let raw_name = String::from_utf16_lossy(&info.szDevice[..name_len]);
            let index = monitors.len();
            let name = if raw_name.trim().is_empty() {
                format!("Display {}", index + 1)
            } else {
                raw_name
            };
            let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

            monitors.push(MonitorInfo {
                index,
                name,
                x: rect.left,
                y: rect.top,
                width: rect.right - rect.left,
                height: rect.bottom - rect.top,
                is_primary,
            });
        }

        TRUE
    }

    pub fn list_monitors() -> Vec<MonitorInfo> {
        let mut monitors: Vec<MonitorInfo> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(enum_monitors_proc),
                LPARAM(&mut monitors as *mut Vec<MonitorInfo> as isize),
            );
        }
        monitors
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return TRUE;
        }

        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return TRUE;
        }

        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied <= 0 {
            return TRUE;
        }

        let title = String::from_utf16_lossy(&buf[..copied as usize]);
        let lower = title.to_lowercase();

        if lower.contains("wardogs")
            && !lower.contains("economy tracker")
            && !lower.contains("live hud")
        {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;
                if width > 0 && height > 0 {
                    let result = &mut *(lparam.0 as *mut GameWindowInfo);
                    *result = GameWindowInfo {
                        running: true,
                        title: Some(title),
                        x: rect.left,
                        y: rect.top,
                        width,
                        height,
                    };
                    return BOOL(0);
                }
            }
        }

        TRUE
    }

    pub fn detect_wardogs_window() -> GameWindowInfo {
        let mut info = GameWindowInfo {
            running: false,
            title: None,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        unsafe {
            let _ = EnumWindows(
                Some(enum_windows_proc),
                LPARAM(&mut info as *mut GameWindowInfo as isize),
            );
        }
        info
    }

    pub fn is_wardogs_foreground() -> bool {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return false;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return false;
            }
            let mut buf = vec![0u16; (len as usize) + 1];
            let copied = GetWindowTextW(hwnd, &mut buf);
            if copied <= 0 {
                return false;
            }
            let title = String::from_utf16_lossy(&buf[..copied as usize]);
            let lower = title.to_lowercase();
            lower.contains("wardogs")
                && !lower.contains("economy tracker")
                && !lower.contains("live hud")
        }
    }

    pub fn capture_rect_rgba(x: i32, y: i32, width: u32, height: u32) -> Result<Vec<u8>, String> {
        if width == 0 || height == 0 {
            return Err("Capture dimensions must be greater than 0".to_string());
        }
        if width > 16384 || height > 16384 {
            return Err("Capture dimensions exceed maximum supported size".to_string());
        }

        unsafe {
            let screen_dc = GetDC(HWND::default());
            if screen_dc.is_invalid() {
                return Err("Win32 GetDC(NULL) failed".to_string());
            }
            let _screen_dc_guard = ScreenDcGuard(screen_dc);

            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_invalid() {
                return Err("Win32 CreateCompatibleDC failed".to_string());
            }
            let _mem_dc_guard = MemDcGuard(mem_dc);

            let bitmap = CreateCompatibleBitmap(screen_dc, width as i32, height as i32);
            if bitmap.is_invalid() {
                return Err("Win32 CreateCompatibleBitmap failed".to_string());
            }
            let _bitmap_guard = BitmapGuard(bitmap);

            let old_obj = SelectObject(mem_dc, HGDIOBJ(bitmap.0));
            if old_obj.is_invalid() {
                return Err("Win32 SelectObject failed".to_string());
            }
            let _select_guard = SelectObjectGuard {
                dc: mem_dc,
                old: old_obj,
            };

            BitBlt(
                mem_dc,
                0,
                0,
                width as i32,
                height as i32,
                screen_dc,
                x,
                y,
                SRCCOPY,
            )
            .map_err(|e| format!("Win32 BitBlt failed: {e}"))?;

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [Default::default(); 1],
            };

            let byte_len = (width as usize)
                .checked_mul(height as usize)
                .and_then(|px| px.checked_mul(4))
                .ok_or_else(|| "Capture buffer size overflow".to_string())?;
            let mut buf = vec![0u8; byte_len];

            let lines = GetDIBits(
                mem_dc,
                bitmap,
                0,
                height,
                Some(buf.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if lines == 0 {
                return Err("Win32 GetDIBits failed".to_string());
            }

            // Convert BGRA -> RGBA and force opaque alpha
            for px in buf.chunks_exact_mut(4) {
                px.swap(0, 2);
                px[3] = 255;
            }

            Ok(buf)
        }
    }

    pub fn run_windows_ocr(bgra: &[u8], w: u32, h: u32) -> Result<String, String> {
        if w == 0 || h == 0 {
            return Err("OCR image dimensions must be greater than 0".to_string());
        }
        let expected_len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| "OCR buffer size overflow".to_string())?;
        if bgra.len() < expected_len {
            return Err(format!(
                "OCR buffer too small: got {} bytes, expected at least {}",
                bgra.len(),
                expected_len
            ));
        }

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        let engine = OcrEngine::TryCreateFromUserProfileLanguages()
            .map_err(|e| format!("OcrEngine init failed: {e}"))?;
        let buffer = CryptographicBuffer::CreateFromByteArray(&bgra[..expected_len])
            .map_err(|e| format!("CryptographicBuffer creation failed: {e}"))?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            w as i32,
            h as i32,
        )
        .map_err(|e| format!("SoftwareBitmap creation failed: {e}"))?;

        let result = engine
            .RecognizeAsync(&bitmap)
            .map_err(|e| format!("OcrEngine::RecognizeAsync failed: {e}"))?
            .get()
            .map_err(|e| format!("OCR recognition await failed: {e}"))?;

        if let Ok(lines) = result.Lines() {
            if let Ok(size) = lines.Size() {
                if size > 0 {
                    let mut out_lines = Vec::with_capacity(size as usize);
                    for i in 0..size {
                        if let Ok(line) = lines.GetAt(i) {
                            if let Ok(t) = line.Text() {
                                let s = t.to_string();
                                if !s.trim().is_empty() {
                                    out_lines.push(s);
                                }
                            }
                        }
                    }
                    if !out_lines.is_empty() {
                        return Ok(out_lines.join("\n"));
                    }
                }
            }
        }

        let text = result
            .Text()
            .map_err(|e| format!("Failed to read OCR text: {e}"))?
            .to_string();
        Ok(text)
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{GameWindowInfo, MonitorInfo};

    pub fn list_monitors() -> Vec<MonitorInfo> {
        vec![MonitorInfo {
            index: 0,
            name: "Primary Display".to_string(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        }]
    }

    pub fn detect_wardogs_window() -> GameWindowInfo {
        GameWindowInfo {
            running: false,
            title: None,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }
    }

    pub fn is_wardogs_foreground() -> bool {
        true
    }

    pub fn capture_rect_rgba(_x: i32, _y: i32, _width: u32, _height: u32) -> Result<Vec<u8>, String> {
        Err("Screen capture is only supported on Windows".to_string())
    }

    pub fn run_windows_ocr(_bgra: &[u8], _w: u32, _h: u32) -> Result<String, String> {
        Err("Windows Media OCR is only supported on Windows".to_string())
    }
}

pub fn list_monitors() -> Vec<MonitorInfo> {
    platform::list_monitors()
}

pub fn detect_wardogs_window() -> GameWindowInfo {
    platform::detect_wardogs_window()
}

pub fn is_wardogs_foreground() -> bool {
    platform::is_wardogs_foreground()
}

pub fn capture_rect_rgba(x: i32, y: i32, width: u32, height: u32) -> Result<Vec<u8>, String> {
    platform::capture_rect_rgba(x, y, width, height)
}

pub fn capture_monitor_preview_base64(monitor_index: usize) -> Result<MonitorScreenshot, String> {
    let monitors = list_monitors();
    let monitor = monitors
        .into_iter()
        .nth(monitor_index)
        .ok_or_else(|| format!("Monitor index {monitor_index} not found"))?;

    if monitor.width <= 0 || monitor.height <= 0 {
        return Err(format!(
            "Monitor '{}' has invalid dimensions {}x{}",
            monitor.name, monitor.width, monitor.height
        ));
    }

    let w = monitor.width as u32;
    let h = monitor.height as u32;
    let rgba = capture_rect_rgba(monitor.x, monitor.y, w, h)?;
    let png_base64 = encode_rgba_to_png_base64(rgba, w, h)?;

    Ok(MonitorScreenshot {
        monitor,
        png_base64,
    })
}

fn adaptive_ocr_scale(w: u32, h: u32) -> u32 {
    if h <= 26 && w <= 420 {
        4
    } else if h <= 48 {
        3
    } else if h <= 96 {
        2
    } else {
        1
    }
}

fn extract_hud_value_plane(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::with_capacity((img.width() as usize) * (img.height() as usize));
    for px in img.pixels() {
        // HSV Value channel max(R, G, B) keeps bright red/green/amber/white HUD text equally vivid
        out.push(px[0].max(px[1]).max(px[2]));
    }
    out
}

fn unsharp_mask_3x3(plane: &[u8], w: usize, h: usize) -> Vec<u8> {
    if w < 3 || h < 3 || plane.len() < w * h {
        return plane.to_vec();
    }
    let mut out = plane.to_vec();
    for y in 1..(h - 1) {
        let row = y * w;
        let up = (y - 1) * w;
        let dn = (y + 1) * w;
        for x in 1..(w - 1) {
            let sum: u32 = plane[up + x - 1] as u32
                + plane[up + x] as u32
                + plane[up + x + 1] as u32
                + plane[row + x - 1] as u32
                + plane[row + x] as u32
                + plane[row + x + 1] as u32
                + plane[dn + x - 1] as u32
                + plane[dn + x] as u32
                + plane[dn + x + 1] as u32;
            let avg = sum as f32 / 9.0;
            let v = plane[row + x] as f32;
            let sharpened = (v + 0.65 * (v - avg)).round().clamp(0.0, 255.0) as u8;
            out[row + x] = sharpened;
        }
    }
    out
}

fn percentile_bounds(plane: &[u8]) -> (u8, u8) {
    if plane.is_empty() {
        return (0, 255);
    }
    let mut hist = [0u32; 256];
    for &v in plane {
        hist[v as usize] += 1;
    }
    let total = plane.len() as u32;
    let lo_target = (total / 50).max(1); // 2nd percentile
    let hi_target = total.saturating_sub((total / 50).max(1)); // 98th percentile

    let mut acc = 0u32;
    let mut lo = 0u8;
    for (idx, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= lo_target {
            lo = idx as u8;
            break;
        }
    }

    let mut acc = 0u32;
    let mut hi = 255u8;
    for (idx, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= hi_target {
            hi = idx as u8;
            break;
        }
    }

    if hi <= lo + 8 {
        let min_v = plane.iter().copied().min().unwrap_or(0);
        let max_v = plane.iter().copied().max().unwrap_or(255);
        (min_v, max_v)
    } else {
        (lo, hi)
    }
}

fn otsu_threshold(plane: &[u8]) -> u8 {
    if plane.is_empty() {
        return 140;
    }
    let mut hist = [0u64; 256];
    for &v in plane {
        hist[v as usize] += 1;
    }
    let total = plane.len() as f64;
    let mut sum_all = 0.0f64;
    for (i, &c) in hist.iter().enumerate() {
        sum_all += (i as f64) * (c as f64);
    }

    let mut sum_b = 0.0f64;
    let mut w_b = 0.0f64;
    let mut best_var = -1.0f64;
    let mut best_t = 140u8;

    for (t, &c) in hist.iter().enumerate() {
        w_b += c as f64;
        if w_b <= 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f <= 0.0 {
            break;
        }
        sum_b += (t as f64) * (c as f64);
        let m_b = sum_b / w_b;
        let m_f = (sum_all - sum_b) / w_f;
        let diff = m_b - m_f;
        let var_between = w_b * w_f * diff * diff;
        if var_between > best_var {
            best_var = var_between;
            best_t = t as u8;
        }
    }

    best_t.clamp(60, 215)
}

pub fn preprocess_for_ocr(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
) -> (Vec<u8>, u32, u32, String) {
    preprocess_for_ocr_scaled(rgba, w, h, invert_for_light_text, adaptive_ocr_scale(w, h))
}

fn preprocess_for_ocr_scaled(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
    scale: u32,
) -> (Vec<u8>, u32, u32, String) {
    preprocess_for_ocr_core(rgba, w, h, invert_for_light_text, scale, true)
}

fn preprocess_for_ocr_core(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
    scale: u32,
    include_preview: bool,
) -> (Vec<u8>, u32, u32, String) {
    let required_bytes = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    if w == 0 || h == 0 || rgba.len() < required_bytes {
        let fallback_w = 40u32;
        let fallback_h = 40u32;
        let bgra = vec![255u8; (fallback_w * fallback_h * 4) as usize];
        let preview = if include_preview {
            encode_rgba_to_png_base64(bgra.clone(), fallback_w, fallback_h).unwrap_or_default()
        } else {
            String::new()
        };
        return (bgra, fallback_w, fallback_h, preview);
    }

    let src = RgbaImage::from_raw(w, h, rgba[..required_bytes].to_vec())
        .unwrap_or_else(|| RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255])));

    let effective_scale = scale.max(1);
    let scaled_w = w.saturating_mul(effective_scale);
    let scaled_h = h.saturating_mul(effective_scale);
    let upscaled = if effective_scale == 1 {
        src
    } else {
        resize(&src, scaled_w, scaled_h, FilterType::CatmullRom)
    };

    let raw_plane = extract_hud_value_plane(&upscaled);
    let lums = unsharp_mask_3x3(&raw_plane, scaled_w as usize, scaled_h as usize);
    let (lo_lum, hi_lum) = percentile_bounds(&lums);
    let range = hi_lum.saturating_sub(lo_lum);

    let pad: u32 = 20;
    let out_w = scaled_w + pad * 2;
    let out_h = scaled_h + pad * 2;

    // Solid white background (B=255, G=255, R=255, A=255)
    let mut bgra = vec![255u8; (out_w as usize) * (out_h as usize) * 4];

    for y in 0..scaled_h {
        let src_row = (y as usize) * (scaled_w as usize);
        let dst_row = ((y + pad) as usize) * (out_w as usize);
        for x in 0..scaled_w {
            let raw_lum = lums[src_row + (x as usize)];
            let stretched = if range > 0 {
                let clamped = raw_lum.clamp(lo_lum, hi_lum);
                (((clamped - lo_lum) as f32 / range as f32) * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8
            } else {
                raw_lum
            };
            let v = if invert_for_light_text {
                255 - stretched
            } else {
                stretched
            };

            let dst_idx = (dst_row + (x + pad) as usize) * 4;
            bgra[dst_idx] = v;
            bgra[dst_idx + 1] = v;
            bgra[dst_idx + 2] = v;
            bgra[dst_idx + 3] = 255;
        }
    }

    // Because R == G == B for grayscale pixels, BGRA and RGBA bytes are identical.
    let preview_png_base64 = if include_preview {
        encode_rgba_to_png_base64(bgra.clone(), out_w, out_h).unwrap_or_default()
    } else {
        String::new()
    };

    (bgra, out_w, out_h, preview_png_base64)
}

fn preprocess_for_ocr_binarized(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
    scale: u32,
    threshold_bias: i16,
) -> (Vec<u8>, u32, u32) {
    let required_bytes = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    if w == 0 || h == 0 || rgba.len() < required_bytes {
        return (vec![255u8; 40 * 40 * 4], 40, 40);
    }

    let src = RgbaImage::from_raw(w, h, rgba[..required_bytes].to_vec())
        .unwrap_or_else(|| RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255])));

    let effective_scale = scale.max(1);
    let scaled_w = w.saturating_mul(effective_scale);
    let scaled_h = h.saturating_mul(effective_scale);
    let upscaled = if effective_scale == 1 {
        src
    } else {
        resize(&src, scaled_w, scaled_h, FilterType::CatmullRom)
    };

    let raw_plane = extract_hud_value_plane(&upscaled);
    let lums = unsharp_mask_3x3(&raw_plane, scaled_w as usize, scaled_h as usize);
    let otsu = otsu_threshold(&lums);
    let thresh = ((otsu as i16) + threshold_bias).clamp(45, 235) as u8;

    let pad: u32 = 20;
    let out_w = scaled_w + pad * 2;
    let out_h = scaled_h + pad * 2;
    let mut bgra = vec![255u8; (out_w as usize) * (out_h as usize) * 4];

    for y in 0..scaled_h {
        let src_row = (y as usize) * (scaled_w as usize);
        let dst_row = ((y + pad) as usize) * (out_w as usize);
        for x in 0..scaled_w {
            let val = lums[src_row + (x as usize)];
            let is_ink = if invert_for_light_text {
                val >= thresh
            } else {
                val <= thresh
            };
            let v = if is_ink { 0u8 } else { 255u8 };
            let dst_idx = (dst_row + (x + pad) as usize) * 4;
            bgra[dst_idx] = v;
            bgra[dst_idx + 1] = v;
            bgra[dst_idx + 2] = v;
            bgra[dst_idx + 3] = 255;
        }
    }

    (bgra, out_w, out_h)
}

/// Multi-pass consensus OCR for the Bankroll HUD:
/// Pass 1 (sharpened HSV-Value grayscale) + Pass 2 (Otsu binarized) + optional Pass 3 (high-threshold binarized).
pub fn ocr_bankroll_consensus(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
) -> (Option<i64>, String) {
    let scale = adaptive_ocr_scale(w, h);

    let (bgra1, pw1, ph1, _) =
        preprocess_for_ocr_core(rgba, w, h, invert_for_light_text, scale, false);
    let raw1 = run_windows_ocr(&bgra1, pw1, ph1).unwrap_or_default();
    let v1 = parse_bankroll_strict(&raw1);

    let (bgra2, pw2, ph2) =
        preprocess_for_ocr_binarized(rgba, w, h, invert_for_light_text, scale, 0);
    let raw2 = run_windows_ocr(&bgra2, pw2, ph2).unwrap_or_default();
    let v2 = parse_bankroll_strict(&raw2);

    if v1.is_some() && v1 == v2 {
        return (v1, raw1);
    }

    let (bgra3, pw3, ph3) =
        preprocess_for_ocr_binarized(rgba, w, h, invert_for_light_text, scale, 22);
    let raw3 = run_windows_ocr(&bgra3, pw3, ph3).unwrap_or_default();
    let v3 = parse_bankroll_strict(&raw3);

    // 2-of-3 majority vote
    if v1.is_some() && (v1 == v2 || v1 == v3) {
        return (v1, raw1);
    }
    if v2.is_some() && v2 == v3 {
        return (v2, raw2);
    }

    // If exactly one pass parsed a `$` value and the other two returned None, accept it;
    // if passes produced conflicting values with no majority, reject the garbled frame.
    let some_passes: Vec<(i64, &str)> = [(v1, raw1.as_str()), (v2, raw2.as_str()), (v3, raw3.as_str())]
        .into_iter()
        .filter_map(|(v, r)| v.map(|val| (val, r)))
        .collect();
    if some_passes.len() == 1 {
        return (Some(some_passes[0].0), some_passes[0].1.to_string());
    }

    (None, raw1)
}

/// Multi-pass OCR for the Balance Change Feed (HSV-Value sharpened grayscale + Otsu binarized fallback).
pub fn ocr_cash_feed_best(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
) -> (Vec<CashFeedEntry>, String) {
    let scale = adaptive_ocr_scale(w, h);
    let (bgra1, pw1, ph1, _) =
        preprocess_for_ocr_core(rgba, w, h, invert_for_light_text, scale, false);
    let raw1 = run_windows_ocr(&bgra1, pw1, ph1).unwrap_or_default();
    let entries1 = parse_cash_feed(&raw1);
    if !entries1.is_empty() {
        return (entries1, raw1);
    }

    let (bgra2, pw2, ph2) =
        preprocess_for_ocr_binarized(rgba, w, h, invert_for_light_text, scale, 0);
    let raw2 = run_windows_ocr(&bgra2, pw2, ph2).unwrap_or_default();
    let entries2 = parse_cash_feed(&raw2);
    if !entries2.is_empty() {
        (entries2, raw2)
    } else {
        (entries1, raw1)
    }
}

/// Multi-pass OCR for the Active Weapon/Vehicle HUD (sharpened grayscale + Otsu binarized fallback).
pub fn ocr_hud_gear_best(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
    catalog: &[CatalogItem],
) -> (Option<DetectedHudGear>, String) {
    let scale = adaptive_ocr_scale(w, h);
    let (bgra1, pw1, ph1, _) =
        preprocess_for_ocr_core(rgba, w, h, invert_for_light_text, scale, false);
    let raw1 = run_windows_ocr(&bgra1, pw1, ph1).unwrap_or_default();
    let g1 = parse_hud_gear(&raw1, catalog);
    if g1.is_some() {
        return (g1, raw1);
    }

    let (bgra2, pw2, ph2) =
        preprocess_for_ocr_binarized(rgba, w, h, invert_for_light_text, scale, 0);
    let raw2 = run_windows_ocr(&bgra2, pw2, ph2).unwrap_or_default();
    let g2 = parse_hud_gear(&raw2, catalog);
    if g2.is_some() {
        (g2, raw2)
    } else {
        (None, raw1)
    }
}

pub fn run_windows_ocr(bgra: &[u8], w: u32, h: u32) -> Result<String, String> {
    platform::run_windows_ocr(bgra, w, h)
}

fn ocr_bankroll_scene_text(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
) -> Result<(Option<i64>, String), String> {
    // Pass 1: Fast direct single-line PP-OCRv4 recognition (~5-12ms on tight bankroll box)
    let raw_direct = scene_ocr::run_scene_ocr_single_line_rgba(rgba, w, h)?;
    let v_direct = parse_bankroll_strict(&raw_direct);
    if v_direct.is_some() {
        return Ok((v_direct, raw_direct));
    }

    // Pass 2: Full DBNet++ text detection + PP-OCRv4 recognition (handles looser boxes)
    let raw_det = scene_ocr::run_scene_ocr_rgba(rgba, w, h)?;
    let v_det = parse_bankroll_strict(&raw_det);
    if v_det.is_some() {
        return Ok((v_det, raw_det));
    }

    // Pass 3: Sharpened HSV-Value grayscale fallback
    let scale = adaptive_ocr_scale(w, h);
    let (bgra, pw, ph, _) =
        preprocess_for_ocr_core(rgba, w, h, invert_for_light_text, scale, false);
    let raw_gray = scene_ocr::run_scene_ocr_grayscale_bgra(&bgra, pw, ph)?;
    let v_gray = parse_bankroll_strict(&raw_gray);
    if v_gray.is_some() {
        Ok((v_gray, raw_gray))
    } else {
        Ok((
            None,
            if !raw_direct.trim().is_empty() {
                raw_direct
            } else if !raw_det.trim().is_empty() {
                raw_det
            } else {
                raw_gray
            },
        ))
    }
}

pub fn ocr_bankroll_with_engine(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
    engine: OcrEngineMode,
) -> (Option<i64>, String) {
    match engine {
        OcrEngineMode::Windows => ocr_bankroll_consensus(rgba, w, h, invert_for_light_text),
        OcrEngineMode::SceneText => match ocr_bankroll_scene_text(rgba, w, h, invert_for_light_text)
        {
            Ok(res) => res,
            Err(_) => ocr_bankroll_consensus(rgba, w, h, invert_for_light_text),
        },
        OcrEngineMode::Hybrid => {
            let (win_val, win_raw) = ocr_bankroll_consensus(rgba, w, h, invert_for_light_text);
            if win_val.is_some() {
                return (win_val, win_raw);
            }
            if let Ok((st_val, st_raw)) =
                ocr_bankroll_scene_text(rgba, w, h, invert_for_light_text)
            {
                if st_val.is_some() {
                    return (st_val, st_raw);
                }
            }
            (None, win_raw)
        }
    }
}

fn ocr_cash_feed_scene_text(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
) -> Result<(Vec<CashFeedEntry>, String), String> {
    let raw_color = scene_ocr::run_scene_ocr_rgba(rgba, w, h)?;
    let entries_color = parse_cash_feed(&raw_color);
    if !entries_color.is_empty() {
        return Ok((entries_color, raw_color));
    }

    let scale = adaptive_ocr_scale(w, h);
    let (bgra, pw, ph, _) =
        preprocess_for_ocr_core(rgba, w, h, invert_for_light_text, scale, false);
    let raw_gray = scene_ocr::run_scene_ocr_grayscale_bgra(&bgra, pw, ph)?;
    let entries_gray = parse_cash_feed(&raw_gray);
    if !entries_gray.is_empty() {
        Ok((entries_gray, raw_gray))
    } else {
        Ok((entries_color, raw_color))
    }
}

pub fn ocr_cash_feed_with_engine(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
    engine: OcrEngineMode,
) -> (Vec<CashFeedEntry>, String) {
    match engine {
        OcrEngineMode::Windows => ocr_cash_feed_best(rgba, w, h, invert_for_light_text),
        OcrEngineMode::SceneText => {
            match ocr_cash_feed_scene_text(rgba, w, h, invert_for_light_text) {
                Ok(res) => res,
                Err(_) => ocr_cash_feed_best(rgba, w, h, invert_for_light_text),
            }
        }
        OcrEngineMode::Hybrid => {
            let (win_entries, win_raw) = ocr_cash_feed_best(rgba, w, h, invert_for_light_text);
            if !win_entries.is_empty() {
                return (win_entries, win_raw);
            }
            if let Ok((st_entries, st_raw)) =
                ocr_cash_feed_scene_text(rgba, w, h, invert_for_light_text)
            {
                if !st_entries.is_empty() {
                    return (st_entries, st_raw);
                }
            }
            (win_entries, win_raw)
        }
    }
}

fn ocr_hud_gear_scene_text(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
    catalog: &[CatalogItem],
) -> Result<(Option<DetectedHudGear>, String), String> {
    let raw_color = scene_ocr::run_scene_ocr_rgba(rgba, w, h)?;
    let g_color = parse_hud_gear(&raw_color, catalog);
    if g_color.is_some() {
        return Ok((g_color, raw_color));
    }

    let scale = adaptive_ocr_scale(w, h);
    let (bgra, pw, ph, _) =
        preprocess_for_ocr_core(rgba, w, h, invert_for_light_text, scale, false);
    let raw_gray = scene_ocr::run_scene_ocr_grayscale_bgra(&bgra, pw, ph)?;
    let g_gray = parse_hud_gear(&raw_gray, catalog);
    if g_gray.is_some() {
        Ok((g_gray, raw_gray))
    } else {
        Ok((None, if !raw_color.trim().is_empty() { raw_color } else { raw_gray }))
    }
}

pub fn ocr_hud_gear_with_engine(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert_for_light_text: bool,
    catalog: &[CatalogItem],
    engine: OcrEngineMode,
) -> (Option<DetectedHudGear>, String) {
    match engine {
        OcrEngineMode::Windows => ocr_hud_gear_best(rgba, w, h, invert_for_light_text, catalog),
        OcrEngineMode::SceneText => {
            match ocr_hud_gear_scene_text(rgba, w, h, invert_for_light_text, catalog) {
                Ok(res) => res,
                Err(_) => ocr_hud_gear_best(rgba, w, h, invert_for_light_text, catalog),
            }
        }
        OcrEngineMode::Hybrid => {
            let (win_gear, win_raw) =
                ocr_hud_gear_best(rgba, w, h, invert_for_light_text, catalog);
            if win_gear.is_some() {
                return (win_gear, win_raw);
            }
            if let Ok((st_gear, st_raw)) =
                ocr_hud_gear_scene_text(rgba, w, h, invert_for_light_text, catalog)
            {
                if st_gear.is_some() {
                    return (st_gear, st_raw);
                }
            }
            (None, win_raw)
        }
    }
}

fn test_ocr_on_rgba_with_engine(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert: bool,
    catalog: &[CatalogItem],
    engine: OcrEngineMode,
) -> Result<OcrTestResult, String> {
    if engine == OcrEngineMode::SceneText {
        scene_ocr::ensure_engine_loaded()?;
    }

    let (bgra, out_w, out_h, preview_png_base64) = preprocess_for_ocr(rgba, w, h, invert);
    let base_raw = match engine {
        OcrEngineMode::SceneText => scene_ocr::run_scene_ocr_rgba(rgba, w, h)?,
        OcrEngineMode::Windows => run_windows_ocr(&bgra, out_w, out_h)?,
        OcrEngineMode::Hybrid => {
            let w_txt = run_windows_ocr(&bgra, out_w, out_h).unwrap_or_default();
            if !w_txt.trim().is_empty() {
                w_txt
            } else {
                scene_ocr::run_scene_ocr_rgba(rgba, w, h).unwrap_or(w_txt)
            }
        }
    };

    let (parsed_cash, cash_raw) = ocr_bankroll_with_engine(rgba, w, h, invert, engine);
    let (feed_entries, feed_raw) = ocr_cash_feed_with_engine(rgba, w, h, invert, engine);
    let (detected_gear, gear_raw) = ocr_hud_gear_with_engine(rgba, w, h, invert, catalog, engine);

    let raw_text = if !base_raw.trim().is_empty() {
        base_raw
    } else if !cash_raw.trim().is_empty() {
        cash_raw
    } else if !feed_raw.trim().is_empty() {
        feed_raw
    } else {
        gear_raw
    };
    let matched_items = match_loadout_items(&raw_text, catalog);

    Ok(OcrTestResult {
        raw_text,
        parsed_cash,
        matched_items,
        detected_gear,
        feed_entries,
        preview_png_base64,
    })
}

pub fn test_ocr_on_roi(
    roi: &RoiRect,
    invert: bool,
    catalog: &[CatalogItem],
) -> Result<OcrTestResult, String> {
    test_ocr_on_roi_with_engine(roi, invert, catalog, OcrEngineMode::Windows)
}

pub fn test_ocr_on_roi_with_engine(
    roi: &RoiRect,
    invert: bool,
    catalog: &[CatalogItem],
    engine: OcrEngineMode,
) -> Result<OcrTestResult, String> {
    let rgba = capture_rect_rgba(roi.x, roi.y, roi.width, roi.height)?;
    test_ocr_on_rgba_with_engine(&rgba, roi.width, roi.height, invert, catalog, engine)
}

pub fn test_ocr_on_png_base64(
    png_b64: &str,
    roi: &RoiRect,
    invert: bool,
    catalog: &[CatalogItem],
) -> Result<OcrTestResult, String> {
    test_ocr_on_png_base64_with_engine(png_b64, roi, invert, catalog, OcrEngineMode::Windows)
}

pub fn test_ocr_on_png_base64_with_engine(
    png_b64: &str,
    roi: &RoiRect,
    invert: bool,
    catalog: &[CatalogItem],
    engine: OcrEngineMode,
) -> Result<OcrTestResult, String> {
    let trimmed = png_b64.trim();
    let payload = if let Some(rest) = trimmed.strip_prefix("data:") {
        rest.split_once(',')
            .map(|(_, b64)| b64.trim())
            .unwrap_or(trimmed)
    } else {
        trimmed
    };

    let img_bytes = BASE64_STANDARD
        .decode(payload)
        .map_err(|e| format!("Invalid base64 image data: {e}"))?;
    let img = image::load_from_memory(&img_bytes)
        .map_err(|e| format!("Failed to decode image: {e}"))?
        .to_rgba8();

    let img_w = img.width();
    let img_h = img.height();
    let rx = roi.x.max(0) as u32;
    let ry = roi.y.max(0) as u32;
    if rx >= img_w || ry >= img_h {
        return Err("ROI origin is outside image bounds".to_string());
    }

    let rw = roi.width.min(img_w - rx);
    let rh = roi.height.min(img_h - ry);
    if rw == 0 || rh == 0 {
        return Err("ROI width and height must be greater than 0".to_string());
    }

    let cropped = crop_imm(&img, rx, ry, rw, rh).to_image();
    test_ocr_on_rgba_with_engine(cropped.as_raw(), rw, rh, invert, catalog, engine)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoCalibrateResult {
    pub monitor: Option<MonitorInfo>,
    pub monitor_index: usize,
    pub screenshot_png_base64: Option<String>,
    pub image_width: u32,
    pub image_height: u32,
    pub cash_roi: RoiRect,
    pub cash_feed_roi: RoiRect,
    pub gear_hud_roi: RoiRect,
    pub cash_test: OcrTestResult,
    pub feed_test: OcrTestResult,
    pub gear_test: OcrTestResult,
    pub snapped_cash: bool,
    pub snapped_gear: bool,
    pub models_auto_downloaded: bool,
    pub used_engine: String,
}

fn crop_rgba_region(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Option<(Vec<u8>, u32, u32)> {
    if src_w == 0 || src_h == 0 || x >= src_w || y >= src_h {
        return None;
    }
    let cw = w.min(src_w - x);
    let ch = h.min(src_h - y);
    if cw == 0 || ch == 0 {
        return None;
    }
    let mut out = vec![0u8; (cw as usize) * (ch as usize) * 4];
    let src_stride = (src_w as usize) * 4;
    let dst_stride = (cw as usize) * 4;
    for row in 0..(ch as usize) {
        let s_off = ((y as usize + row) * src_stride) + (x as usize * 4);
        let d_off = row * dst_stride;
        if s_off + dst_stride <= src.len() {
            out[d_off..d_off + dst_stride].copy_from_slice(&src[s_off..s_off + dst_stride]);
        }
    }
    Some((out, cw, ch))
}

fn clamp_frame_rect(
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    frame_w: u32,
    frame_h: u32,
) -> (u32, u32, u32, u32) {
    let cx = x.clamp(0, frame_w.saturating_sub(1) as i32) as u32;
    let cy = y.clamp(0, frame_h.saturating_sub(1) as i32) as u32;
    let cw = w.max(8).min(frame_w.saturating_sub(cx)).max(1);
    let ch = h.max(8).min(frame_h.saturating_sub(cy)).max(1);
    (cx, cy, cw, ch)
}

fn run_test_on_frame_rect(
    rgba: &[u8],
    frame_w: u32,
    frame_h: u32,
    rect: (u32, u32, u32, u32),
    invert: bool,
    catalog: &[CatalogItem],
    engine: OcrEngineMode,
) -> Result<OcrTestResult, String> {
    let (crop, cw, ch) = crop_rgba_region(rgba, frame_w, frame_h, rect.0, rect.1, rect.2, rect.3)
        .ok_or_else(|| "Auto-calibrate crop out of frame bounds".to_string())?;
    let effective = if engine == OcrEngineMode::SceneText && !scene_ocr::get_status().models_ready {
        OcrEngineMode::Windows
    } else {
        engine
    };
    test_ocr_on_rgba_with_engine(&crop, cw, ch, invert, catalog, effective)
}

#[allow(clippy::too_many_arguments)]
pub fn auto_calibrate_frame(
    rgba: &[u8],
    frame_w: u32,
    frame_h: u32,
    offset_x: i32,
    offset_y: i32,
    game_rect_rel: Option<(u32, u32, u32, u32)>,
    invert: bool,
    catalog: &[CatalogItem],
    engine: OcrEngineMode,
    monitor: Option<MonitorInfo>,
    monitor_index: usize,
    screenshot_png_base64: Option<String>,
    models_auto_downloaded: bool,
) -> Result<AutoCalibrateResult, String> {
    if frame_w < 64 || frame_h < 64 {
        return Err("Captured frame is too small to auto-calibrate.".to_string());
    }

    let (bx, by, bw, bh) = match game_rect_rel {
        Some((gx, gy, gw, gh)) if gw >= 640 && gh >= 360 && gx + gw <= frame_w && gy + gh <= frame_h => {
            (gx, gy, gw, gh)
        }
        _ => (0, 0, frame_w, frame_h),
    };

    let effective_engine =
        if engine == OcrEngineMode::SceneText && !scene_ocr::get_status().models_ready {
            OcrEngineMode::Windows
        } else {
            engine
        };

    // Initial 16:9 / game-window aligned defaults
    let mut cash_rect = clamp_frame_rect(
        bx as i32 + (bw as f32 * 0.93).round() as i32,
        by as i32 + (bh as f32 * 0.01).round() as i32,
        (bw as f32 * 0.068).round() as u32,
        (bh as f32 * 0.045).round() as u32,
        frame_w,
        frame_h,
    );
    let mut feed_rect = clamp_frame_rect(
        bx as i32 + (bw as f32 * 0.865).round() as i32,
        by as i32 + (bh as f32 * 0.048).round() as i32,
        (bw as f32 * 0.13).round() as u32,
        (bh as f32 * 0.145).round() as u32,
        frame_w,
        frame_h,
    );
    let mut gear_rect = clamp_frame_rect(
        bx as i32 + (bw as f32 * 0.855).round() as i32,
        by as i32 + (bh as f32 * 0.82).round() as i32,
        (bw as f32 * 0.14).round() as u32,
        (bh as f32 * 0.075).round() as u32,
        frame_w,
        frame_h,
    );

    let mut cash_test = run_test_on_frame_rect(
        rgba,
        frame_w,
        frame_h,
        cash_rect,
        invert,
        catalog,
        effective_engine,
    )?;
    let mut snapped_cash = false;

    // Smart Ultrawide / aspect-ratio snapping: if default 16:9 Cash box missed "$",
    // scan the top-right HUD strip with DBNet++ + PP-OCRv4 and snap Cash + Feed directly onto it.
    if cash_test.parsed_cash.is_none() && scene_ocr::get_status().models_ready {
        let sx = (frame_w as f32 * 0.68).round() as u32;
        let sy = 0u32;
        let sw = frame_w.saturating_sub(sx);
        let sh = (frame_h as f32 * 0.14).round().max(48.0) as u32;
        if let Some((zone_rgba, zw, zh)) = crop_rgba_region(rgba, frame_w, frame_h, sx, sy, sw, sh) {
            // Upscale compact HUD strip so DBNet++ cleanly resolves small corner bankroll digits
            let up_scale: u32 = if zh < 200 && zw <= 640 { 2 } else { 1 };
            let (det_rgba, det_w, det_h) = if up_scale > 1 {
                if let Some(src_img) = RgbaImage::from_raw(zw, zh, zone_rgba.clone()) {
                    let up = resize(
                        &src_img,
                        zw * up_scale,
                        zh * up_scale,
                        FilterType::CatmullRom,
                    );
                    (up.into_raw(), zw * up_scale, zh * up_scale)
                } else {
                    (zone_rgba, zw, zh)
                }
            } else {
                (zone_rgba, zw, zh)
            };

            if let Ok(boxes) = scene_ocr::detect_text_boxes_with_text_rgba(&det_rgba, det_w, det_h)
            {
                let mut candidates: Vec<(u32, u32, u32, u32)> = Vec::new();
                for (tx_u, ty_u, tw_u, th_u, txt) in boxes {
                    let trimmed = txt.trim();
                    // Ignore signed cash-feed deltas or negative loadout costs like "+$250" / "-$10,600"
                    if trimmed.starts_with('+')
                        || trimmed.starts_with('-')
                        || trimmed.contains("-$")
                        || trimmed.contains("+$")
                    {
                        continue;
                    }
                    if parse_bankroll_strict(trimmed).is_some() {
                        let tx = tx_u / up_scale;
                        let ty = ty_u / up_scale;
                        let tw = (tw_u + up_scale - 1) / up_scale;
                        let th = (th_u + up_scale - 1) / up_scale;
                        candidates.push((tx, ty, tw, th));
                    }
                }
                // Sort by top row band first (tolerating vertical bbox jitter on the same HUD row),
                // then rightmost first so bankroll beats any adjacent loadout cost to its left.
                candidates.sort_by(|a, b| (a.1 / 28).cmp(&(b.1 / 28)).then_with(|| b.0.cmp(&a.0)));

                for (tx, ty, tw, th) in candidates {
                    let fx = (sx + tx) as i32;
                    let fy = (sy + ty) as i32;
                    let pad_left = (th as f32 * 0.7).max(12.0).round() as i32;
                    let pad_right = (th as f32 * 0.4).max(8.0).round() as i32;
                    let pad_y = (th as f32 * 0.45).max(8.0).round() as i32;
                    let new_cash = clamp_frame_rect(
                        fx - pad_left,
                        fy - pad_y,
                        tw + (pad_left + pad_right) as u32,
                        th + (pad_y * 2) as u32,
                        frame_w,
                        frame_h,
                    );
                    let feed_w = ((new_cash.2 as f32 * 2.4).max(bw as f32 * 0.13))
                        .min(frame_w as f32 * 0.28)
                        .round() as u32;
                    let feed_x = (new_cash.0 + new_cash.2).saturating_sub(feed_w) as i32;
                    let feed_y = (new_cash.1 + new_cash.3 + 2) as i32;
                    let feed_h = (bh as f32 * 0.145).round() as u32;
                    let new_feed =
                        clamp_frame_rect(feed_x, feed_y, feed_w, feed_h, frame_w, frame_h);

                    if let Ok(retested) = run_test_on_frame_rect(
                        rgba,
                        frame_w,
                        frame_h,
                        new_cash,
                        invert,
                        catalog,
                        effective_engine,
                    ) {
                        let raw_trim = retested.raw_text.trim();
                        let is_signed = raw_trim.starts_with('-')
                            || raw_trim.starts_with('+')
                            || raw_trim.contains("-$")
                            || raw_trim.contains("+$");
                        if retested.parsed_cash.is_some() && !is_signed {
                            cash_rect = new_cash;
                            feed_rect = new_feed;
                            cash_test = retested;
                            snapped_cash = true;
                            break;
                        }
                    }
                }
            }
        }
    }

    let feed_test = run_test_on_frame_rect(
        rgba,
        frame_w,
        frame_h,
        feed_rect,
        invert,
        catalog,
        effective_engine,
    )?;

    let mut gear_test = run_test_on_frame_rect(
        rgba,
        frame_w,
        frame_h,
        gear_rect,
        invert,
        catalog,
        effective_engine,
    )?;
    let mut snapped_gear = false;

    if gear_test.detected_gear.is_none() && scene_ocr::get_status().models_ready {
        let sx = (frame_w as f32 * 0.68).round() as u32;
        let sy = (frame_h as f32 * 0.72).round() as u32;
        let sw = frame_w.saturating_sub(sx);
        let sh = (frame_h as f32 * 0.25).round().max(64.0) as u32;
        if let Some((zone_rgba, zw, zh)) = crop_rgba_region(rgba, frame_w, frame_h, sx, sy, sw, sh) {
            if let Ok(boxes) = scene_ocr::detect_text_boxes_with_text_rgba(&zone_rgba, zw, zh) {
                if let Some((tx, ty, tw, th, _)) = boxes
                    .into_iter()
                    .find(|(_, _, _, _, txt)| parse_hud_gear(txt, catalog).is_some())
                {
                    let fx = (sx + tx) as i32;
                    let fy = (sy + ty) as i32;
                    let pad_bottom = (th * 2).max(36);
                    let new_gear = clamp_frame_rect(
                        fx - 32,
                        fy - 12,
                        tw + 64,
                        th + 12 + pad_bottom,
                        frame_w,
                        frame_h,
                    );
                    if let Ok(retested) = run_test_on_frame_rect(
                        rgba,
                        frame_w,
                        frame_h,
                        new_gear,
                        invert,
                        catalog,
                        effective_engine,
                    ) {
                        gear_rect = new_gear;
                        gear_test = retested;
                        snapped_gear = true;
                    }
                }
            }
        }
    }

    let used_engine = match effective_engine {
        OcrEngineMode::SceneText => "scene_text",
        OcrEngineMode::Hybrid => "hybrid",
        OcrEngineMode::Windows => "windows",
    }
    .to_string();

    Ok(AutoCalibrateResult {
        monitor,
        monitor_index,
        screenshot_png_base64,
        image_width: frame_w,
        image_height: frame_h,
        cash_roi: RoiRect {
            x: offset_x + cash_rect.0 as i32,
            y: offset_y + cash_rect.1 as i32,
            width: cash_rect.2,
            height: cash_rect.3,
        },
        cash_feed_roi: RoiRect {
            x: offset_x + feed_rect.0 as i32,
            y: offset_y + feed_rect.1 as i32,
            width: feed_rect.2,
            height: feed_rect.3,
        },
        gear_hud_roi: RoiRect {
            x: offset_x + gear_rect.0 as i32,
            y: offset_y + gear_rect.1 as i32,
            width: gear_rect.2,
            height: gear_rect.3,
        },
        cash_test,
        feed_test,
        gear_test,
        snapped_cash,
        snapped_gear,
        models_auto_downloaded,
        used_engine,
    })
}

pub fn auto_calibrate_monitor(
    requested_monitor_index: Option<usize>,
    invert: bool,
    catalog: &[CatalogItem],
    engine: OcrEngineMode,
    models_auto_downloaded: bool,
) -> Result<AutoCalibrateResult, String> {
    let monitors = list_monitors();
    if monitors.is_empty() {
        return Err("No monitors detected.".to_string());
    }

    let gw = detect_wardogs_window();
    // Auto-pick the monitor containing WARDOGS's window center when WARDOGS is running
    let chosen_idx = if gw.running && gw.width >= 320 && gw.height >= 240 {
        let cx = gw.x + gw.width / 2;
        let cy = gw.y + gw.height / 2;
        monitors
            .iter()
            .position(|m| cx >= m.x && cx < m.x + m.width && cy >= m.y && cy < m.y + m.height)
            .or(requested_monitor_index)
            .unwrap_or(0)
    } else {
        requested_monitor_index.unwrap_or(0)
    };

    let monitor = monitors
        .get(chosen_idx)
        .or_else(|| monitors.first())
        .cloned()
        .ok_or_else(|| "Selected monitor not found.".to_string())?;

    if monitor.width <= 0 || monitor.height <= 0 {
        return Err(format!(
            "Monitor '{}' has invalid dimensions {}x{}",
            monitor.name, monitor.width, monitor.height
        ));
    }

    let mw = monitor.width as u32;
    let mh = monitor.height as u32;
    let rgba = capture_rect_rgba(monitor.x, monitor.y, mw, mh)?;
    let png_base64 = encode_rgba_to_png_base64(rgba.clone(), mw, mh)?;

    let game_rect_rel = if gw.running && gw.width >= 640 && gw.height >= 360 {
        let rx = (gw.x - monitor.x).max(0) as u32;
        let ry = (gw.y - monitor.y).max(0) as u32;
        let rw = (gw.width as u32).min(mw.saturating_sub(rx));
        let rh = (gw.height as u32).min(mh.saturating_sub(ry));
        if rw >= 640 && rh >= 360 {
            Some((rx, ry, rw, rh))
        } else {
            None
        }
    } else {
        None
    };

    auto_calibrate_frame(
        &rgba,
        mw,
        mh,
        monitor.x,
        monitor.y,
        game_rect_rel,
        invert,
        catalog,
        engine,
        Some(monitor.clone()),
        monitor.index,
        Some(png_base64),
        models_auto_downloaded,
    )
}

pub fn auto_calibrate_png_base64(
    png_b64: &str,
    monitor_index: usize,
    invert: bool,
    catalog: &[CatalogItem],
    engine: OcrEngineMode,
    models_auto_downloaded: bool,
) -> Result<AutoCalibrateResult, String> {
    let trimmed = png_b64.trim();
    let payload = if let Some(rest) = trimmed.strip_prefix("data:") {
        rest.split_once(',')
            .map(|(_, b64)| b64.trim())
            .unwrap_or(trimmed)
    } else {
        trimmed
    };

    let img_bytes = BASE64_STANDARD
        .decode(payload)
        .map_err(|e| format!("Invalid base64 image data: {e}"))?;
    let img = image::load_from_memory(&img_bytes)
        .map_err(|e| format!("Failed to decode image: {e}"))?
        .to_rgba8();

    let w = img.width();
    let h = img.height();

    auto_calibrate_frame(
        img.as_raw(),
        w,
        h,
        0,
        0,
        None,
        invert,
        catalog,
        engine,
        None,
        monitor_index,
        None,
        models_auto_downloaded,
    )
}

pub fn scan_loadout_roi(
    roi: Option<&RoiRect>,
    monitor_index: usize,
    invert: bool,
    catalog: &[CatalogItem],
) -> Result<LoadoutScanResult, String> {
    let (rgba, w, h) = if let Some(r) = roi {
        let buf = capture_rect_rgba(r.x, r.y, r.width, r.height)?;
        (buf, r.width, r.height)
    } else {
        let monitors = list_monitors();
        let monitor = monitors
            .get(monitor_index)
            .or_else(|| monitors.first())
            .ok_or_else(|| "No monitors available for loadout scan".to_string())?;
        if monitor.width <= 0 || monitor.height <= 0 {
            return Err(format!(
                "Monitor '{}' has invalid dimensions {}x{}",
                monitor.name, monitor.width, monitor.height
            ));
        }
        let mw = monitor.width as u32;
        let mh = monitor.height as u32;
        let buf = capture_rect_rgba(monitor.x, monitor.y, mw, mh)?;
        (buf, mw, mh)
    };

    loadout_vision::scan_loadout_rgba(&rgba, w, h, invert, catalog)
}

pub fn scan_loadout_image_base64(
    img_b64: &str,
    invert: bool,
    catalog: &[CatalogItem],
) -> Result<LoadoutScanResult, String> {
    let trimmed = img_b64.trim();
    let payload = if let Some(rest) = trimmed.strip_prefix("data:") {
        rest.split_once(',')
            .map(|(_, b64)| b64.trim())
            .unwrap_or(trimmed)
    } else {
        trimmed
    };

    let img_bytes = BASE64_STANDARD
        .decode(payload)
        .map_err(|e| format!("Invalid base64 image data: {e}"))?;
    let img = image::load_from_memory(&img_bytes)
        .map_err(|e| format!("Failed to decode image: {e}"))?
        .to_rgba8();

    let w = img.width();
    let h = img.height();
    if w == 0 || h == 0 {
        return Err("Image dimensions must be greater than 0".to_string());
    }

    loadout_vision::scan_loadout_rgba(img.as_raw(), w, h, invert, catalog)
}

fn is_ocr_digit_like(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, 'O' | 'o' | 'l' | 'I' | '|' | 'S' | 's' | 'B')
}

/// Stitch thousands groups accidentally split by Windows OCR whitespace after a comma
/// (e.g. `["$15,", "481"]` -> `["$15,481"]`, `["$1,", "234,", "567"]` -> `["$1,234,567"]`).
fn stitch_comma_split_tokens(tokens: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let mut cur = tokens[i].to_string();
        i += 1;
        while i < tokens.len() {
            let next = tokens[i];
            let cur_has_digit = cur.chars().any(is_ocr_digit_like);
            let next_trimmed = next.trim_end_matches([',', '.']);
            let next_is_three_digits =
                next_trimmed.len() == 3 && next_trimmed.chars().all(is_ocr_digit_like);

            if cur_has_digit && cur.ends_with(',') && next_is_three_digits {
                cur.push_str(next);
                i += 1;
            } else if cur_has_digit
                && next.starts_with(',')
                && next[1..].trim_end_matches([',', '.']).len() == 3
                && next[1..]
                    .trim_end_matches([',', '.'])
                    .chars()
                    .all(is_ocr_digit_like)
            {
                cur.push_str(next);
                i += 1;
            } else {
                break;
            }
        }
        out.push(cur);
    }
    out
}

pub fn parse_cash_value(raw_text: &str) -> Option<i64> {
    if raw_text.trim().is_empty() {
        return None;
    }

    // (priority_tier, position_index, value)
    // Tier 3: unsigned '$'-prefixed (prefer rightmost)
    // Tier 2: signed '$'-prefixed (prefer rightmost)
    // Tier 1: unsigned non-'$' (prefer largest value)
    // Tier 0: signed non-'$' (prefer largest value)
    let mut best: Option<(u8, usize, i64)> = None;
    let mut pos: usize = 0;

    for line in raw_text.lines() {
        let split_tokens: Vec<&str> = line.split_whitespace().collect();
        let stitched = stitch_comma_split_tokens(&split_tokens);
        let raw_tokens: Vec<&str> = stitched.iter().map(String::as_str).collect();
        let mut i = 0;

        while i < raw_tokens.len() {
            let mut merged = String::new();
            let mut forced_dollar = false;
            let mut forced_signed = false;
            let tok = raw_tokens[i];

            if matches!(tok, "-" | "+" | "−" | "–") && i + 1 < raw_tokens.len() {
                forced_signed = true;
                if raw_tokens[i + 1] == "$" && i + 2 < raw_tokens.len() {
                    forced_dollar = true;
                    merged.push_str(raw_tokens[i + 2]);
                    i += 3;
                } else {
                    merged.push_str(raw_tokens[i + 1]);
                    i += 2;
                }
            } else if matches!(tok, "-$" | "+$" | "−$" | "–$") && i + 1 < raw_tokens.len() {
                forced_signed = true;
                forced_dollar = true;
                merged.push_str(raw_tokens[i + 1]);
                i += 2;
            } else if tok == "$" && i + 1 < raw_tokens.len() {
                forced_dollar = true;
                merged.push_str(raw_tokens[i + 1]);
                i += 2;
            } else {
                merged.push_str(tok);
                i += 1;
            }

            let cur_pos = pos;
            pos += 1;

            if let Some((has_dollar, is_signed, value)) =
                parse_cash_token(&merged, forced_dollar, forced_signed)
            {
                let tier = match (has_dollar, is_signed) {
                    (true, false) => 3,
                    (true, true) => 2,
                    (false, false) => 1,
                    (false, true) => 0,
                };
                let is_better = match best {
                    None => true,
                    Some((best_tier, best_pos, best_val)) => {
                        if tier != best_tier {
                            tier > best_tier
                        } else if has_dollar {
                            cur_pos >= best_pos
                        } else {
                            value > best_val
                        }
                    }
                };
                if is_better {
                    best = Some((tier, cur_pos, value));
                }
            }
        }
    }

    best.map(|(_, _, val)| val)
}

fn is_non_currency_unit_token(tok: &str) -> bool {
    let cleaned = tok
        .trim_matches(|c: char| matches!(c, ',' | '.' | ':' | ';' | '(' | ')' | '[' | ']' | '{' | '}'))
        .to_ascii_uppercase();
    matches!(
        cleaned.as_str(),
        "FPS" | "MS" | "PING" | "KG" | "KM/H" | "KMH" | "%" | "MB" | "GB"
    ) || cleaned.starts_with('%')
}

fn has_attached_non_currency_unit(tok: &str) -> bool {
    let cleaned = tok
        .trim_matches(|c: char| matches!(c, ',' | '.' | ':' | ';' | '(' | ')' | '[' | ']' | '{' | '}'))
        .to_ascii_uppercase();
    const UNITS: &[&str] = &["KM/H", "PING", "FPS", "KMH", "MS", "KG", "MB", "GB", "%"];
    UNITS.iter().any(|unit| cleaned.ends_with(unit))
}

pub fn parse_bankroll_strict(raw_text: &str) -> Option<i64> {
    if raw_text.trim().is_empty() {
        return None;
    }

    let mut best: Option<i64> = None;

    for line in raw_text.lines() {
        let split_tokens: Vec<&str> = line.split_whitespace().collect();
        let stitched = stitch_comma_split_tokens(&split_tokens);
        let raw_tokens: Vec<&str> = stitched.iter().map(String::as_str).collect();
        let mut i = 0;

        while i < raw_tokens.len() {
            let mut merged = String::new();
            let mut forced_dollar = false;
            let mut forced_signed = false;
            let tok = raw_tokens[i];

            if matches!(tok, "-" | "+" | "−" | "–") && i + 1 < raw_tokens.len() {
                forced_signed = true;
                if raw_tokens[i + 1] == "$" && i + 2 < raw_tokens.len() {
                    forced_dollar = true;
                    merged.push_str(raw_tokens[i + 2]);
                    i += 3;
                } else {
                    merged.push_str(raw_tokens[i + 1]);
                    i += 2;
                }
            } else if matches!(tok, "-$" | "+$" | "−$" | "–$") && i + 1 < raw_tokens.len() {
                forced_signed = true;
                forced_dollar = true;
                merged.push_str(raw_tokens[i + 1]);
                i += 2;
            } else if tok == "$" && i + 1 < raw_tokens.len() {
                forced_dollar = true;
                merged.push_str(raw_tokens[i + 1]);
                i += 2;
            } else {
                merged.push_str(tok);
                i += 1;
            }

            if has_attached_non_currency_unit(&merged) {
                continue;
            }
            if i < raw_tokens.len() && is_non_currency_unit_token(raw_tokens[i]) {
                continue;
            }

            if let Some((has_dollar, is_signed, value)) =
                parse_cash_token(&merged, forced_dollar, forced_signed)
            {
                if has_dollar && !is_signed {
                    best = Some(value);
                }
            }
        }
    }

    best
}

fn parse_cash_token(
    token: &str,
    forced_dollar: bool,
    forced_signed: bool,
) -> Option<(bool, bool, i64)> {
    let outer = token.trim_matches(|c: char| matches!(c, ':' | ';' | '(' | ')' | '[' | ']' | '{' | '}'));
    if outer.is_empty() {
        return None;
    }

    let mut is_signed = forced_signed;
    let trimmed = if outer.starts_with(['-', '+', '−', '–']) {
        is_signed = true;
        outer.trim_start_matches(['-', '+', '−', '–'])
    } else {
        outer
    };
    let trimmed = trimmed.trim_end_matches(['-', '+', '−', '–']);
    if trimmed.is_empty() {
        return None;
    }

    let mut has_dollar = forced_dollar;
    let body = if let Some(rest) = trimmed.strip_prefix('$') {
        has_dollar = true;
        rest
    } else if !forced_dollar && (trimmed.starts_with('S') || trimmed.starts_with('s')) {
        let rest = &trimmed[1..];
        let next_is_digit_like = rest.chars().next().is_some_and(|c| {
            c.is_ascii_digit() || matches!(c, 'O' | 'o' | 'l' | 'I' | '|' | 'B')
        });
        if next_is_digit_like && (rest.contains(',') || rest.len() >= 2) {
            has_dollar = true;
            rest
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let body = body.trim_matches(|c: char| matches!(c, ',' | '.'));
    if body.is_empty() {
        return None;
    }

    let mut normalized = String::with_capacity(body.len());
    let mut real_digit_count = 0usize;

    for ch in body.chars() {
        match ch {
            '0'..='9' => {
                real_digit_count += 1;
                normalized.push(ch);
            }
            ',' | '.' => normalized.push(ch),
            'O' | 'o' => normalized.push('0'),
            'l' | 'I' | '|' => normalized.push('1'),
            'S' | 's' => normalized.push('5'),
            'B' => normalized.push('8'),
            _ => return None,
        }
    }

    if real_digit_count == 0 {
        return None;
    }

    // Handle decimal points vs OCR-misread thousands separators
    let integer_part = if let Some((left, right)) = normalized.rsplit_once('.') {
        if right.len() <= 2 && right.chars().all(|c| c.is_ascii_digit()) {
            left.to_string()
        } else {
            normalized.replace('.', "")
        }
    } else {
        normalized
    };

    let digits_only: String = integer_part.chars().filter(|&c| c != ',').collect();
    if digits_only.is_empty() || digits_only.len() > 10 {
        return None;
    }

    let value = digits_only.parse::<i64>().ok()?;
    if !(0..=999_999_999).contains(&value) {
        return None;
    }

    Some((has_dollar, is_signed, value))
}

#[derive(Debug, Clone)]
pub struct StabilityFilter {
    required_ticks: usize,
    candidate: Option<i64>,
    count: usize,
    last_confirmed: Option<i64>,
}

impl StabilityFilter {
    pub fn new(required_ticks: usize) -> Self {
        Self {
            required_ticks: required_ticks.max(1),
            candidate: None,
            count: 0,
            last_confirmed: None,
        }
    }

    pub fn reset(&mut self) {
        self.candidate = None;
        self.count = 0;
        self.last_confirmed = None;
    }

    pub fn push(&mut self, reading: Option<i64>) -> Option<i64> {
        let Some(val) = reading else {
            self.candidate = None;
            self.count = 0;
            return None;
        };

        if self.candidate == Some(val) {
            self.count += 1;
        } else {
            self.candidate = Some(val);
            self.count = 1;
        }

        if self.count >= self.required_ticks && self.last_confirmed != Some(val) {
            self.last_confirmed = Some(val);
            return Some(val);
        }

        None
    }
}

fn normalize_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn normalize_delimiters(s: &str) -> String {
    s.replace("||", "//")
        .replace("|/", "//")
        .replace("/|", "//")
        .replace("/ /", "//")
}

fn normalize_vehicle_brackets(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '(' | '{' => '[',
            ')' | '}' => ']',
            other => other,
        })
        .collect()
}

fn collapse_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let n = a_chars.len();
    let m = b_chars.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }

    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];

    for i in 1..=n {
        curr[0] = i;
        for j in 1..=m {
            let cost = usize::from(a_chars[i - 1] != b_chars[j - 1]);
            curr[j] = (prev[j] + 1)
                .min(curr[j - 1] + 1)
                .min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[m]
}

fn contains_word_bounded(haystack_lower: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() || haystack_lower.len() < needle_lower.len() {
        return false;
    }
    let bytes = haystack_lower.as_bytes();
    let mut search_from = 0;
    while let Some(rel) = haystack_lower[search_from..].find(needle_lower) {
        let start = search_from + rel;
        let end = start + needle_lower.len();
        let left_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        search_from = start + 1;
    }
    false
}

fn match_vehicle_catalog<'a>(
    raw_text: &str,
    vehicles: &[&'a CatalogItem],
) -> Option<&'a CatalogItem> {
    if vehicles.is_empty() {
        return None;
    }

    let bracket_norm = normalize_vehicle_brackets(raw_text);
    let collapsed_lower = collapse_whitespace(&bracket_norm).to_lowercase();
    let lines_lower: Vec<String> = bracket_norm
        .lines()
        .map(|l| collapse_whitespace(l).to_lowercase())
        .filter(|l| !l.is_empty())
        .collect();

    // Pass 1a: exact full-string / full-line case-insensitive match
    let mut full_exact: Vec<&CatalogItem> = vehicles
        .iter()
        .copied()
        .filter(|item| {
            let nl = item.name.trim().to_lowercase();
            !nl.is_empty() && (collapsed_lower == nl || lines_lower.iter().any(|l| l == &nl))
        })
        .collect();
    if !full_exact.is_empty() {
        full_exact.sort_by(|a, b| b.name.len().cmp(&a.name.len()));
        return full_exact.into_iter().next();
    }

    // Pass 1b: full-line alphanumeric match or small Levenshtein distance (<= 2 for len >= 5)
    // Checked BEFORE short substring match so "KODIAK (P1CKUP)" matches "Kodiak [Pickup]" instead of "Kodiak".
    let mut candidate_alnums: Vec<String> = raw_text
        .lines()
        .map(normalize_alnum)
        .filter(|s| !s.is_empty())
        .collect();
    let full_alnum = normalize_alnum(raw_text);
    if !full_alnum.is_empty() && !candidate_alnums.contains(&full_alnum) {
        candidate_alnums.push(full_alnum);
    }

    let mut best_fuzzy: Option<(usize, usize, &CatalogItem)> = None;
    for &item in vehicles {
        let item_alnum = normalize_alnum(&item.name);
        if item_alnum.is_empty() {
            continue;
        }
        for cand in &candidate_alnums {
            let maybe_dist = if cand == &item_alnum {
                Some(0)
            } else if item_alnum.len() >= 5 && cand.len() >= 4 {
                let d = levenshtein(cand, &item_alnum);
                if d <= 2 {
                    Some(d)
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(d) = maybe_dist {
                let replace = match best_fuzzy {
                    None => true,
                    Some((bd, blen, _)) => d < bd || (d == bd && item.name.len() > blen),
                };
                if replace {
                    best_fuzzy = Some((d, item.name.len(), item));
                }
            }
        }
    }
    if let Some((_, _, item)) = best_fuzzy {
        return Some(item);
    }

    // Pass 1c: word-bounded substring case-insensitive match (prefer longest name)
    let mut exact_matches: Vec<&CatalogItem> = vehicles
        .iter()
        .copied()
        .filter(|item| {
            let name = item.name.trim();
            !name.is_empty() && contains_word_bounded(&collapsed_lower, &name.to_lowercase())
        })
        .collect();
    if !exact_matches.is_empty() {
        exact_matches.sort_by(|a, b| {
            b.name
                .len()
                .cmp(&a.name.len())
                .then_with(|| a.name.cmp(&b.name))
        });
        return exact_matches.into_iter().next();
    }

    None
}

fn is_holdable_category(category: &str) -> bool {
    matches!(
        category.to_ascii_lowercase().as_str(),
        "weapon" | "medical" | "throwable" | "utility"
    )
}

fn normalize_ocr_code(s: &str) -> String {
    normalize_alnum(s)
        .chars()
        .map(|c| match c {
            'o' => '0',
            'i' | 'l' => '1',
            's' => '5',
            'b' => '8',
            other => other,
        })
        .collect()
}

fn match_weapon_or_equip_token<'a>(
    token: &str,
    catalog: &'a [CatalogItem],
) -> Option<&'a CatalogItem> {
    let left_trimmed = token.trim();
    if left_trimmed.is_empty() {
        return None;
    }
    let left_alnum = normalize_alnum(left_trimmed);
    let left_ocr = normalize_ocr_code(left_trimmed);

    let holdables: Vec<&CatalogItem> = catalog
        .iter()
        .filter(|item| is_holdable_category(&item.category))
        .collect();

    // 1. Exact case-insensitive match (prefer weapon category)
    if let Some(item) = holdables
        .iter()
        .copied()
        .filter(|i| i.name.trim().eq_ignore_ascii_case(left_trimmed))
        .min_by_key(|i| usize::from(!i.category.eq_ignore_ascii_case("weapon")))
    {
        return Some(item);
    }

    if left_alnum.is_empty() {
        return None;
    }

    // 2. Exact alphanumeric-normalized match (prefer weapon category)
    if let Some(item) = holdables
        .iter()
        .copied()
        .filter(|i| normalize_alnum(&i.name) == left_alnum)
        .min_by_key(|i| usize::from(!i.category.eq_ignore_ascii_case("weapon")))
    {
        return Some(item);
    }

    // 2b. OCR digit/letter confusion-normalized match (e.g. "M5OO" / "MS00" -> "M500")
    if left_ocr.len() >= 2 {
        if let Some(item) = holdables
            .iter()
            .copied()
            .filter(|i| {
                let code = normalize_ocr_code(&i.name);
                code.len() >= 2 && code == left_ocr
            })
            .min_by_key(|i| usize::from(!i.category.eq_ignore_ascii_case("weapon")))
        {
            return Some(item);
        }
    }

    // 3. Small Levenshtein distance: <= 1 for len <= 5, <= 2 for len > 5
    if left_alnum.len() < 2 {
        return None;
    }
    let max_dist = if left_alnum.len() <= 5 { 1 } else { 2 };

    let mut best: Option<(usize, usize, usize, &CatalogItem)> = None;
    for item in holdables {
        let item_alnum = normalize_alnum(&item.name);
        if item_alnum.len() < 2 {
            continue;
        }
        let dist = levenshtein(&left_alnum, &item_alnum)
            .min(levenshtein(&left_ocr, &normalize_ocr_code(&item.name)));
        if dist <= max_dist {
            let cat_rank = usize::from(!item.category.eq_ignore_ascii_case("weapon"));
            let len_diff = left_alnum.len().abs_diff(item_alnum.len());
            let is_better = match best {
                None => true,
                Some((bd, bc, bl, _)) => (dist, cat_rank, len_diff) < (bd, bc, bl),
            };
            if is_better {
                best = Some((dist, cat_rank, len_diff, item));
            }
        }
    }

    best.map(|(_, _, _, item)| item)
}

pub fn parse_hud_gear(raw_text: &str, catalog: &[CatalogItem]) -> Option<DetectedHudGear> {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return None;
    }

    let delim_norm = normalize_delimiters(trimmed);

    // Pass 1: Vehicle match
    let vehicles: Vec<&CatalogItem> = catalog
        .iter()
        .filter(|item| item.category.eq_ignore_ascii_case("vehicle"))
        .collect();
    if let Some(veh) = match_vehicle_catalog(trimmed, &vehicles) {
        return Some(DetectedHudGear {
            mode: "in_vehicle".to_string(),
            name: veh.name.clone(),
            caliber: None,
            item_id: Some(veh.id.clone()),
            category: Some(veh.category.clone()),
            price: Some(veh.price),
            raw_text: trimmed.to_string(),
        });
    }

    // Pass 2: On-foot weapon/equipment with `//` or `/` (e.g. `M500 // 12G // SN 28YRH9J` or `M500 / 12G / SN ...`)
    // Check ALL lines containing a delimiter, and try both full `left` and its trailing word if HUD noise precedes it.
    if delim_norm.contains("//") || delim_norm.contains('/') {
        for line in delim_norm.lines() {
            let sep = if line.contains("//") {
                "//"
            } else if line.contains('/') {
                "/"
            } else {
                continue;
            };
            let parts: Vec<&str> = line.split(sep).collect();
            let left = collapse_whitespace(parts.first().copied().unwrap_or_default());
            let caliber = parts
                .get(1)
                .map(|p| collapse_whitespace(p))
                .filter(|s| !s.is_empty() && !s.to_ascii_uppercase().starts_with("SN"));

            let matched = match_weapon_or_equip_token(&left, catalog).or_else(|| {
                left.split_whitespace()
                    .last()
                    .filter(|tok| tok.chars().any(|c| c.is_ascii_alphabetic()))
                    .and_then(|tok| match_weapon_or_equip_token(tok, catalog))
            });

            if let Some(item) = matched {
                return Some(DetectedHudGear {
                    mode: "on_foot".to_string(),
                    name: item.name.clone(),
                    caliber,
                    item_id: Some(item.id.clone()),
                    category: Some(item.category.clone()),
                    price: Some(item.price),
                    raw_text: trimmed.to_string(),
                });
            }
        }
    }

    // Pass 3a: Weapon token match even if OCR dropped `//` (e.g. `M5OO 12G SN 28YRH9J` or `| M500 12G`)
    let weapons_only: Vec<CatalogItem> = catalog
        .iter()
        .filter(|i| i.category.eq_ignore_ascii_case("weapon"))
        .cloned()
        .collect();
    if !weapons_only.is_empty() {
        for line in trimmed.lines() {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            for (idx, &tok) in tokens.iter().enumerate() {
                // Skip pure numeric tokens (like ammo counts "05", "024", "100") so they can't fuzzy-match short weapons
                let cleaned_tok = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                if cleaned_tok.len() < 2 || !cleaned_tok.chars().any(|c| c.is_ascii_alphabetic()) {
                    continue;
                }
                if let Some(w) = match_weapon_or_equip_token(cleaned_tok, &weapons_only) {
                    let caliber = tokens
                        .get(idx + 1)
                        .copied()
                        .filter(|t| {
                            let u = t.to_ascii_uppercase();
                            u.ends_with('G') || u.contains("MM") || u.contains("556") || u.contains("762")
                        })
                        .map(str::to_string);
                    return Some(DetectedHudGear {
                        mode: "on_foot".to_string(),
                        name: w.name.clone(),
                        caliber,
                        item_id: Some(w.id.clone()),
                        category: Some(w.category.clone()),
                        price: Some(w.price),
                        raw_text: trimmed.to_string(),
                    });
                }
            }
        }
    }

    // Pass 3b: On-foot holdable equipment without `//` (word-bounded catalog match only; excludes ammo/attachments/armor)
    let raw_lower = collapse_whitespace(trimmed).to_lowercase();
    let mut non_veh_matches: Vec<&CatalogItem> = catalog
        .iter()
        .filter(|item| {
            is_holdable_category(&item.category)
                && item.name.trim().len() >= 3
                && contains_word_bounded(&raw_lower, &item.name.trim().to_lowercase())
        })
        .collect();
    if !non_veh_matches.is_empty() {
        non_veh_matches.sort_by(|a, b| {
            b.name
                .len()
                .cmp(&a.name.len())
                .then_with(|| {
                    usize::from(!a.category.eq_ignore_ascii_case("weapon"))
                        .cmp(&usize::from(!b.category.eq_ignore_ascii_case("weapon")))
                })
                .then_with(|| a.name.cmp(&b.name))
        });
        let item = non_veh_matches[0];
        return Some(DetectedHudGear {
            mode: "on_foot".to_string(),
            name: item.name.clone(),
            caliber: None,
            item_id: Some(item.id.clone()),
            category: Some(item.category.clone()),
            price: Some(item.price),
            raw_text: trimmed.to_string(),
        });
    }

    None
}

#[derive(Debug, Clone)]
pub struct GearStabilityFilter {
    required_ticks: usize,
    candidate: Option<(String, String)>,
    count: usize,
    last_confirmed: Option<(String, String)>,
}

impl GearStabilityFilter {
    pub fn new(required_ticks: usize) -> Self {
        Self {
            required_ticks: required_ticks.max(1),
            candidate: None,
            count: 0,
            last_confirmed: None,
        }
    }

    pub fn reset(&mut self) {
        self.candidate = None;
        self.count = 0;
        self.last_confirmed = None;
    }

    pub fn push(&mut self, reading: Option<DetectedHudGear>) -> Option<DetectedHudGear> {
        let Some(gear) = reading else {
            self.candidate = None;
            self.count = 0;
            return None;
        };

        let key = (gear.mode.clone(), gear.name.clone());
        if self.candidate.as_ref() == Some(&key) {
            self.count += 1;
        } else {
            self.candidate = Some(key.clone());
            self.count = 1;
        }

        if self.count >= self.required_ticks && self.last_confirmed.as_ref() != Some(&key) {
            self.last_confirmed = Some(key);
            return Some(gear);
        }

        None
    }
}

pub fn classify_feed_label(label: &str, delta: i64) -> String {
    if delta > 0 {
        return "earning".to_string();
    }
    if delta < 0 {
        let upper = label.to_uppercase();
        if [
            "REFUEL", "REPAIR", "VEHICLE", "FUEL", "HELI", "TANK", "CHOPPER", "AIRCRAFT",
        ]
        .iter()
        .any(|kw| upper.contains(kw))
        {
            return "vehicle".to_string();
        }
        if [
            "AMMO", "RESUPPL", "SUPPLY", "MED", "BANDAGE", "MAG", "REARM", "GRENADE",
        ]
        .iter()
        .any(|kw| upper.contains(kw))
        {
            return "resupply".to_string();
        }
        if [
            "LOADOUT", "KIT", "WEAPON", "ARMOR", "GEAR", "BUY", "PURCHASE", "UNLOCK",
        ]
        .iter()
        .any(|kw| upper.contains(kw))
        {
            return if delta.abs() >= 5000 {
                "vehicle".to_string()
            } else {
                "kit_buy".to_string()
            };
        }
        return if delta.abs() >= 5000 {
            "vehicle".to_string()
        } else {
            "resupply".to_string()
        };
    }
    "adjustment".to_string()
}

pub const CANONICAL_EVENT_LABELS: &[&str] = &[
    "Control Zone Entered",
    "Control Zone Presence",
    "Control Zone Captured",
    "Control Zone Defended",
    "Control Zone Neutralized",
    "Hot Zone Entered",
    "Hot Zone Presence",
    "Hot Zone Captured",
    "Hot Zone Defended",
    "Hot Zone Neutralized",
    "Supplies Deposited",
    "Supplies Delivered",
    "Supplies Loaded",
    "Supplies Unloaded",
    "Supply Drop",
    "Supply Run",
    "Vehicle Refuelling",
    "Vehicle Repairing",
    "Vehicle Transport",
    "Vehicle Spawn",
    "Vehicle Destroyed",
    "Vehicle Damaged",
    "Vehicle Assist",
    "Vehicle Resupply",
    "Kill",
    "Enemy Killed",
    "Headshot Kill",
    "Longshot Kill",
    "Assist",
    "Kill Assist",
    "Revive",
    "Teammate Revived",
    "Squad Revive",
    "Heal",
    "Teammate Healed",
    "Resupply",
    "Teammate Resupplied",
    "Ammo Resupply",
    "Spot Assist",
    "Driver Assist",
    "Passenger Assist",
    "Transport Drop",
    "Base Captured",
    "Objective Captured",
    "Objective Defended",
    "Match Bonus",
    "Victory Bonus",
    "Placement Bonus",
];

/// OCR-resilient fingerprint for event labels: strips spaces/punctuation, lowercases,
/// and folds classic OCR letter/digit confusions (0→o, 1/|/l/i→i, 5→s, 3→e, 8→b).
pub fn event_label_skeleton(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '|')
        .map(|c| match c.to_ascii_lowercase() {
            '0' => 'o',
            '1' | '|' | 'l' | 'i' => 'i',
            '5' => 's',
            '3' => 'e',
            '8' => 'b',
            other => other,
        })
        .collect()
}

pub fn is_known_canonical_event_label(label: &str, extra_canonicals: &[String]) -> bool {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return false;
    }
    CANONICAL_EVENT_LABELS
        .iter()
        .any(|c| c.eq_ignore_ascii_case(trimmed))
        || extra_canonicals
            .iter()
            .any(|c| c.trim().eq_ignore_ascii_case(trimmed))
}

fn fix_in_word_ocr_digits(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (idx, &ch) in chars.iter().enumerate() {
        let prev_alpha = idx > 0 && chars[idx - 1].is_ascii_alphabetic();
        let next_alpha = idx + 1 < chars.len() && chars[idx + 1].is_ascii_alphabetic();
        if ch == '0' && prev_alpha && next_alpha {
            out.push('o');
        } else {
            out.push(ch);
        }
    }
    out
}

/// Canonicalize a raw HUD cash-feed event label against built-in WARDOGS event names
/// and optional MetaForge economy action labels. Fixes missing spaces ("Suppliesdelivered",
/// "Control Zonepresence"), OCR character substitutions ("Control Z0ne Entered"), and
/// minor single/double-character insertions or drops ("Control Zone Entereed").
pub fn canonicalize_event_label(raw: &str, extra_canonicals: &[String]) -> String {
    let cleaned = collapse_whitespace(raw.trim());
    if cleaned.is_empty() {
        return String::new();
    }

    let skel = event_label_skeleton(&cleaned);
    if skel.is_empty() {
        return to_title_case(&cleaned);
    }

    // Pass 1: Exact skeleton match (handles missing/extra spaces, casing, 0/o, 1/l/i, 5/s)
    for &canon in CANONICAL_EVENT_LABELS {
        if event_label_skeleton(canon) == skel {
            return canon.to_string();
        }
    }
    for canon in extra_canonicals {
        let ct = canon.trim();
        if ct.len() >= 3 && event_label_skeleton(ct) == skel {
            return ct.to_string();
        }
    }

    // Pass 2: Fuzzy Levenshtein on skeleton against canonical labels
    if skel.len() >= 6 {
        let mut best: Option<(usize, usize, bool, String)> = None;
        let eval_candidate = |cand: &str,
                              is_builtin: bool,
                              best: &mut Option<(usize, usize, bool, String)>| {
            let c_skel = event_label_skeleton(cand);
            let clen = c_skel.len();
            if clen < 6 {
                return;
            }
            let max_dist = if clen <= 10 {
                1
            } else if clen <= 17 {
                2
            } else if skel.len() >= 4 && c_skel.len() >= 4 && skel[..4] == c_skel[..4] {
                3
            } else {
                2
            };
            let len_diff = skel.len().abs_diff(clen);
            if len_diff > max_dist {
                return;
            }
            let d = levenshtein(&skel, &c_skel);
            if d <= max_dist {
                let replace = match best {
                    None => true,
                    Some((bd, bdiff, b_builtin, _)) => {
                        d < *bd
                            || (d == *bd && len_diff < *bdiff)
                            || (d == *bd && len_diff == *bdiff && is_builtin && !*b_builtin)
                    }
                };
                if replace {
                    *best = Some((d, len_diff, is_builtin, cand.to_string()));
                }
            }
        };

        for &canon in CANONICAL_EVENT_LABELS {
            eval_candidate(canon, true, &mut best);
        }
        for canon in extra_canonicals {
            let ct = canon.trim();
            if ct.len() >= 6 {
                eval_candidate(ct, false, &mut best);
            }
        }

        if let Some((_, _, _, matched)) = best {
            return matched;
        }
    }

    // Pass 3: Clean fallback for novel/future event names
    to_title_case(&fix_in_word_ocr_digits(&cleaned))
}

fn to_title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    let mut out = String::new();
                    for c in first.to_uppercase() {
                        out.push(c);
                    }
                    for c in chars {
                        for lc in c.to_lowercase() {
                            out.push(lc);
                        }
                    }
                    out
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_feed_amount_suffix(after_sign: &str) -> Option<i64> {
    let trimmed = after_sign
        .trim()
        .trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | ':' | ')' | ']' | '}'));
    if trimmed.is_empty() {
        return None;
    }

    let body = if let Some(rest) = trimmed.strip_prefix('$') {
        rest.trim_start()
    } else if let Some(rest) = trimmed.strip_prefix('S').or_else(|| trimmed.strip_prefix('s')) {
        rest.trim_start()
    } else {
        trimmed
    };

    let body = body.trim_matches(|c: char| matches!(c, ',' | '.'));
    if body.is_empty() {
        return None;
    }

    let mut normalized = String::with_capacity(body.len());
    let mut digit_count = 0usize;

    for ch in body.chars() {
        match ch {
            '0'..='9' => {
                digit_count += 1;
                normalized.push(ch);
            }
            ',' | '.' => normalized.push(ch),
            'O' | 'o' => {
                digit_count += 1;
                normalized.push('0');
            }
            'l' | 'I' | '|' => {
                digit_count += 1;
                normalized.push('1');
            }
            'B' => {
                digit_count += 1;
                normalized.push('8');
            }
            _ => return None,
        }
    }

    if digit_count == 0 {
        return None;
    }

    let integer_part = if let Some((left, right)) = normalized.rsplit_once('.') {
        if right.len() <= 2 && right.chars().all(|c| c.is_ascii_digit()) {
            left.to_string()
        } else {
            normalized.replace('.', "")
        }
    } else {
        normalized
    };

    let digits_only: String = integer_part.chars().filter(|&c| c != ',').collect();
    if digits_only.is_empty() || digits_only.len() > 10 {
        return None;
    }

    let abs_val = digits_only.parse::<i64>().ok()?;
    if abs_val <= 0 || abs_val > 999_999_999 {
        return None;
    }

    Some(abs_val)
}

pub fn parse_cash_feed(raw_text: &str) -> Vec<CashFeedEntry> {
    let mut entries = Vec::new();

    for line in raw_text.lines() {
        let trimmed_line = line.trim();
        if trimmed_line.is_empty() {
            continue;
        }

        // Split lines that contain multiple inline signed amounts (e.g. "Control Zone Entered +$250 Control Zone Presence +$200")
        let split_tokens: Vec<&str> = trimmed_line.split_whitespace().collect();
        let stitched = stitch_comma_split_tokens(&split_tokens);
        let tokens: Vec<&str> = stitched.iter().map(String::as_str).collect();
        let mut label_buf: Vec<&str> = Vec::new();
        let mut i = 0;

        while i < tokens.len() {
            let tok = tokens[i];
            let mut parsed_amount: Option<(char, i64, usize)> = None;

            if matches!(tok, "+" | "-" | "−" | "–") && i + 1 < tokens.len() {
                let sign = if tok == "+" { '+' } else { '-' };
                if let Some(abs_val) = parse_feed_amount_suffix(tokens[i + 1]) {
                    parsed_amount = Some((sign, abs_val, 2));
                } else if matches!(tokens[i + 1], "$" | "S" | "s") && i + 2 < tokens.len() {
                    if let Some(abs_val) = parse_feed_amount_suffix(tokens[i + 2]) {
                        parsed_amount = Some((sign, abs_val, 3));
                    }
                }
            } else if let Some(first_ch) = tok.chars().next() {
                if matches!(first_ch, '+' | '-' | '−' | '–') {
                    let sign = if first_ch == '+' { '+' } else { '-' };
                    let rest = &tok[first_ch.len_utf8()..];
                    if let Some(abs_val) = parse_feed_amount_suffix(rest) {
                        parsed_amount = Some((sign, abs_val, 1));
                    } else if matches!(rest, "$" | "S" | "s") && i + 1 < tokens.len() {
                        if let Some(abs_val) = parse_feed_amount_suffix(tokens[i + 1]) {
                            parsed_amount = Some((sign, abs_val, 2));
                        }
                    }
                }
            }

            if let Some((sign, abs_val, consumed)) = parsed_amount {
                let before_sign = label_buf.join(" ");
                let cleaned = collapse_whitespace(
                    before_sign.trim_matches(|c: char| !c.is_alphanumeric()),
                );
                let alpha_count = cleaned.chars().filter(|c| c.is_alphabetic()).count();
                if alpha_count >= 3 {
                    let label = canonicalize_event_label(&cleaned, &[]);
                    let delta = if sign == '+' { abs_val } else { -abs_val };
                    let inferred_type = classify_feed_label(&label, delta);
                    entries.push(CashFeedEntry {
                        label,
                        delta,
                        inferred_type,
                        raw_line: trimmed_line.to_string(),
                    });
                }
                label_buf.clear();
                i += consumed;
            } else {
                label_buf.push(tok);
                i += 1;
            }
        }
    }

    entries
}

#[derive(Debug, Clone, Default)]
pub struct FeedDiffTracker {
    prev: Vec<(String, i64)>,
}

impl FeedDiffTracker {
    pub fn new() -> Self {
        Self { prev: Vec::new() }
    }

    pub fn reset(&mut self) {
        self.prev.clear();
    }

    pub fn diff(&mut self, current: &[CashFeedEntry]) -> Vec<CashFeedEntry> {
        if current.is_empty() {
            self.prev.clear();
            return Vec::new();
        }

        let curr_keys: Vec<(String, i64)> = current
            .iter()
            .map(|e| (event_label_skeleton(&e.label), e.delta))
            .collect();

        if self.prev == curr_keys {
            return Vec::new();
        }

        if self.prev.is_empty() {
            self.prev = curr_keys;
            return current.to_vec();
        }

        let max_overlap = self.prev.len().min(curr_keys.len());

        // Longest overlap where suffix of prev == prefix of curr_keys (bottom-appended)
        let mut k_bottom = 0usize;
        for k in (1..=max_overlap).rev() {
            if self.prev[self.prev.len() - k..] == curr_keys[..k] {
                k_bottom = k;
                break;
            }
        }

        // Longest overlap where prefix of prev == suffix of curr_keys (top-prepended)
        let mut k_top = 0usize;
        for k in (1..=max_overlap).rev() {
            if self.prev[..k] == curr_keys[curr_keys.len() - k..] {
                k_top = k;
                break;
            }
        }

        let added = if k_bottom >= k_top {
            current[k_bottom..].to_vec()
        } else {
            current[..curr_keys.len() - k_top].to_vec()
        };

        self.prev = curr_keys;
        added
    }
}

fn loadout_category_rank(category: &str) -> u8 {
    match category.to_ascii_lowercase().as_str() {
        "weapon" => 0,
        "armor" => 1,
        "attachment" => 2,
        "medical" => 3,
        "throwable" => 4,
        "utility" => 5,
        _ => 6,
    }
}

pub fn match_loadout_items(raw_text: &str, catalog: &[CatalogItem]) -> Vec<CatalogItem> {
    let raw_lower = raw_text.to_lowercase();
    if raw_lower.trim().is_empty() {
        return Vec::new();
    }

    let mut matches: Vec<CatalogItem> = catalog
        .iter()
        .filter(|item| {
            let cat_lower = item.category.to_ascii_lowercase();
            if cat_lower == "vehicle" || cat_lower == "ammo" {
                return false;
            }
            let name_trimmed = item.name.trim();
            name_trimmed.len() >= 3
                && contains_word_bounded(&raw_lower, &name_trimmed.to_lowercase())
        })
        .cloned()
        .collect();

    matches.sort_by(|a, b| {
        loadout_category_rank(&a.category)
            .cmp(&loadout_category_rank(&b.category))
            .then_with(|| b.name.len().cmp(&a.name.len()))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut seen_ids = HashSet::new();
    matches.retain(|item| seen_ids.insert(item.id.clone()));
    matches
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_item(id: &str, name: &str, price: i64) -> CatalogItem {
        CatalogItem {
            id: id.to_string(),
            name: name.to_string(),
            category: "weapon".to_string(),
            slot: "Primary".to_string(),
            subtitle: None,
            price,
            unlock_role: None,
            unlock_level: None,
            unlock_cost: None,
            icon_path: None,
            tags: vec![],
            stats: json!({}),
        }
    }

    #[test]
    fn test_comma_space_stitching_in_bankroll_and_feed() {
        assert_eq!(parse_bankroll_strict("$15, 481"), Some(15_481));
        assert_eq!(parse_bankroll_strict("$ 1, 234, 567"), Some(1_234_567));
        assert_eq!(parse_bankroll_strict("$15 ,481"), Some(15_481));
        assert_eq!(parse_cash_value("BANK $15, 481"), Some(15_481));

        let feed = parse_cash_feed("KILL +$1, 200\nVEHICLE REFUELLING -$1, 050");
        assert_eq!(feed.len(), 2);
        assert_eq!(feed[0].delta, 1_200);
        assert_eq!(feed[1].delta, -1_050);
    }

    #[test]
    fn test_otsu_and_hsv_value_red_text_preservation() {
        // 40x20 dark HUD plate (30,30,30) with bright red text band (240,50,50)
        let w = 40u32;
        let h = 20u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                let is_text = (6..14).contains(&y) && (10..30).contains(&x);
                if is_text {
                    rgba[idx] = 240;
                    rgba[idx + 1] = 50;
                    rgba[idx + 2] = 50;
                    rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = 30;
                    rgba[idx + 1] = 30;
                    rgba[idx + 2] = 30;
                    rgba[idx + 3] = 255;
                }
            }
        }
        let (bgra, ow, oh) = preprocess_for_ocr_binarized(&rgba, w, h, true, 2, 0);
        // Center pixel (inside red text band) must be pure black ink (0); corner must be pure white (255)
        let center_idx = (((oh / 2) * ow + (ow / 2)) * 4) as usize;
        assert_eq!(bgra[center_idx], 0, "Red HUD text should binarize to black ink");
        assert_eq!(bgra[0], 255, "Padding/background should be pure white");
    }

    #[test]
    fn test_parse_cash_value() {
        assert_eq!(parse_cash_value("$12,450"), Some(12_450));
        assert_eq!(parse_cash_value("$ 8,900"), Some(8_900));
        assert_eq!(parse_cash_value("S10,200"), Some(10_200));
        assert_eq!(parse_cash_value("$1O,2O0"), Some(10_200));
        assert_eq!(parse_cash_value("$l,B50"), Some(1_850));
        assert_eq!(parse_cash_value("$5,S00"), Some(5_500));
        assert_eq!(
            parse_cash_value("AMMO 30/120\nBANK $14,750\nHP 100"),
            Some(14_750)
        );
        assert_eq!(parse_cash_value(""), None);
        assert_eq!(parse_cash_value("   \n\t  "), None);
        assert_eq!(parse_cash_value("BOSS SOLID"), None);
        assert_eq!(parse_cash_value("$9,999,999,999"), None);
    }

    #[test]
    fn test_stability_filter() {
        let mut filter = StabilityFilter::new(2);

        // First reading needs 2 consecutive ticks
        assert_eq!(filter.push(Some(10_000)), None);
        assert_eq!(filter.push(Some(10_000)), Some(10_000));
        // Duplicate confirmed reading should not re-emit
        assert_eq!(filter.push(Some(10_000)), None);

        // Single-frame OCR spike should be ignored
        assert_eq!(filter.push(Some(99_999)), None);
        assert_eq!(filter.push(Some(10_000)), None);
        assert_eq!(filter.push(Some(10_000)), None);

        // Real change commits after 2 consecutive identical readings
        assert_eq!(filter.push(Some(12_300)), None);
        assert_eq!(filter.push(Some(12_300)), Some(12_300));

        // Reset clears state
        filter.reset();
        assert_eq!(filter.push(Some(12_300)), None);
        assert_eq!(filter.push(Some(12_300)), Some(12_300));
    }

    #[test]
    fn test_match_loadout_items() {
        let catalog = vec![
            sample_item("w1", "M4", 2000), // len < 3, ignored
            sample_item("w2", "M4A1", 3200),
            sample_item("w3", "M4A1 Tactical", 4500),
            sample_item("w3", "M4A1 Tactical", 4500), // duplicate id
            sample_item("a1", "Heavy Plate Carrier", 1800),
            sample_item("u1", "Frag Grenade", 400),
        ];

        let raw = "PRIMARY: M4A1 Tactical\nARMOR: heavy plate carrier\nSECONDARY: P226";
        let matched = match_loadout_items(raw, &catalog);
        let ids: Vec<&str> = matched.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["a1", "w3", "w2"]);
    }

    fn sample_item_with_cat(id: &str, name: &str, category: &str, price: i64) -> CatalogItem {
        CatalogItem {
            id: id.to_string(),
            name: name.to_string(),
            category: category.to_string(),
            slot: if category == "vehicle" {
                "Vehicle".to_string()
            } else {
                "Primary".to_string()
            },
            subtitle: None,
            price,
            unlock_role: None,
            unlock_level: None,
            unlock_cost: None,
            icon_path: None,
            tags: vec![],
            stats: json!({}),
        }
    }

    #[test]
    fn test_parse_cash_value_ignores_signed_delta() {
        // WARDOGS top-right HUD: signed delta immediately left of unsigned bankroll
        assert_eq!(parse_cash_value("-$1,200 $20,360"), Some(20_360));
        assert_eq!(parse_cash_value("+$450 $8,900"), Some(8_900));
        assert_eq!(parse_cash_value("- $1,200 $20,360"), Some(20_360));
        assert_eq!(parse_cash_value("-$ 25,000 $1,200"), Some(1_200));
        // Multiple unsigned $ values: prefer rightmost
        assert_eq!(parse_cash_value("$500 $20,360"), Some(20_360));
        assert_eq!(parse_cash_value("$25,000 $1,200"), Some(1_200));
    }

    #[test]
    fn test_parse_bankroll_strict_rejects_bare_numbers_and_inventory_noise() {
        assert_eq!(parse_bankroll_strict("65"), None);
        assert_eq!(parse_bankroll_strict("65 FPS"), None);
        assert_eq!(parse_bankroll_strict("65 KG"), None);
        assert_eq!(parse_bankroll_strict("100%"), None);
        assert_eq!(parse_bankroll_strict("$65 FPS"), None);
        assert_eq!(parse_bankroll_strict("$65 KG"), None);
        assert_eq!(parse_bankroll_strict("-$1,200"), None);
        assert_eq!(parse_bankroll_strict("+$450"), None);
        assert_eq!(parse_bankroll_strict("-$1,200 $29,784"), Some(29_784));
        assert_eq!(parse_bankroll_strict("$29,784"), Some(29_784));
        assert_eq!(parse_bankroll_strict("S29,784"), Some(29_784));
    }

    #[test]
    fn test_parse_hud_gear_weapon_and_vehicle() {
        let catalog = vec![
            sample_item_with_cat("w.m500", "M500", "weapon", 950),
            sample_item_with_cat("w.m4a1", "M4A1", "weapon", 3200),
            sample_item_with_cat("u.medkit", "Field Medkit", "medical", 300),
            sample_item_with_cat("v.kodiak", "Kodiak", "vehicle", 2500),
            sample_item_with_cat("v.kodiak_pickup", "Kodiak [Pickup]", "vehicle", 4000),
            sample_item_with_cat("v.humvee_m249", "Humvee [M249]", "vehicle", 6500),
            sample_item_with_cat("v.ah6r", "AH-6R [Rockets]", "vehicle", 14000),
            sample_item_with_cat("v.havoc", "Havoc", "vehicle", 18000),
        ];

        // On-foot weapon with `//`
        let g = parse_hud_gear("M500 // 12G // SN 28YRH9J", &catalog).unwrap();
        assert_eq!(g.mode, "on_foot");
        assert_eq!(g.name, "M500");
        assert_eq!(g.caliber.as_deref(), Some("12G"));
        assert_eq!(g.item_id.as_deref(), Some("w.m500"));
        assert_eq!(g.price, Some(950));

        // Delimiter OCR confusion `||` and `/ /`
        let g = parse_hud_gear("M4A1 || 5.56 / / SN 99AB12", &catalog).unwrap();
        assert_eq!(g.mode, "on_foot");
        assert_eq!(g.name, "M4A1");
        assert_eq!(g.caliber.as_deref(), Some("5.56"));
        assert_eq!(g.item_id.as_deref(), Some("w.m4a1"));

        // Vehicle exact match prefers longest ("Kodiak [Pickup]" over "Kodiak")
        let v = parse_hud_gear("KODIAK [PICKUP]", &catalog).unwrap();
        assert_eq!(v.mode, "in_vehicle");
        assert_eq!(v.name, "Kodiak [Pickup]");
        assert_eq!(v.item_id.as_deref(), Some("v.kodiak_pickup"));
        assert_eq!(v.price, Some(4000));

        // Vehicle OCR confusion with parentheses and 1 for I
        let v_fuzzy = parse_hud_gear("KODIAK (P1CKUP)", &catalog).unwrap();
        assert_eq!(v_fuzzy.mode, "in_vehicle");
        assert_eq!(v_fuzzy.name, "Kodiak [Pickup]");
        assert_eq!(v_fuzzy.item_id.as_deref(), Some("v.kodiak_pickup"));

        // Single-word vehicle
        let v_havoc = parse_hud_gear("HAVOC", &catalog).unwrap();
        assert_eq!(v_havoc.mode, "in_vehicle");
        assert_eq!(v_havoc.name, "Havoc");

        // Non-database text (teammate names, clan tags, empty catalog) must be excluded
        assert_eq!(parse_hud_gear("KODIAK [PICKUP]", &[]), None);
        assert_eq!(
            parse_hud_gear(
                "Bilbo Fraggins 14 m NeonRotorLZ 26 m [UNC]xMyFaultOGx 35m SAM31SameOldDude",
                &catalog
            ),
            None
        );
        assert_eq!(parse_hud_gear("[IGY6] OogieBoogie440", &catalog), None);
        assert_eq!(parse_hud_gear("UnknownClanTag // 12m", &catalog), None);

        // On-foot equipment without `//`
        let eq = parse_hud_gear("FIELD MEDKIT", &catalog).unwrap();
        assert_eq!(eq.mode, "on_foot");
        assert_eq!(eq.name, "Field Medkit");
        assert_eq!(eq.item_id.as_deref(), Some("u.medkit"));
    }

    #[test]
    fn test_gear_stability_filter() {
        let mut filter = GearStabilityFilter::new(2);
        let m500 = DetectedHudGear {
            mode: "on_foot".into(),
            name: "M500".into(),
            caliber: Some("12G".into()),
            item_id: Some("w.m500".into()),
            category: Some("weapon".into()),
            price: Some(950),
            raw_text: "M500 // 12G // SN 28YRH9J".into(),
        };
        let kodiak = DetectedHudGear {
            mode: "in_vehicle".into(),
            name: "Kodiak [Pickup]".into(),
            caliber: None,
            item_id: Some("v.kodiak_pickup".into()),
            category: Some("vehicle".into()),
            price: Some(4000),
            raw_text: "KODIAK [PICKUP]".into(),
        };

        // Needs 2 consecutive ticks
        assert_eq!(filter.push(Some(m500.clone())), None);
        assert_eq!(filter.push(Some(m500.clone())), Some(m500.clone()));
        // Duplicate confirmed reading should not re-emit
        assert_eq!(filter.push(Some(m500.clone())), None);

        // Single-frame glitch ignored
        assert_eq!(filter.push(Some(kodiak.clone())), None);
        assert_eq!(filter.push(Some(m500.clone())), None);
        assert_eq!(filter.push(Some(m500.clone())), None);

        // Genuine vehicle transition commits after 2 ticks
        assert_eq!(filter.push(Some(kodiak.clone())), None);
        assert_eq!(filter.push(Some(kodiak.clone())), Some(kodiak.clone()));

        // Reset allows re-emitting
        filter.reset();
        assert_eq!(filter.push(Some(kodiak.clone())), None);
        assert_eq!(filter.push(Some(kodiak.clone())), Some(kodiak));
    }

    #[test]
    fn test_parse_cash_feed_refuel_repair_and_gains() {
        let raw = "\
VEHICLE REFUELLING -$20
VEHICLE REPAIRING -$1
REVIVE +$200
PLAYER KILL + $350
AMMO RESUPPLY -S45
LOADOUT BUY -$1,2O0
NOISE LINE WITHOUT AMOUNT
AB -$10
";
        let entries = parse_cash_feed(raw);
        assert_eq!(entries.len(), 6);

        assert_eq!(entries[0].label, "Vehicle Refuelling");
        assert_eq!(entries[0].delta, -20);
        assert_eq!(entries[0].inferred_type, "vehicle");

        assert_eq!(entries[1].label, "Vehicle Repairing");
        assert_eq!(entries[1].delta, -1);
        assert_eq!(entries[1].inferred_type, "vehicle");

        assert_eq!(entries[2].label, "Revive");
        assert_eq!(entries[2].delta, 200);
        assert_eq!(entries[2].inferred_type, "earning");

        assert_eq!(entries[3].label, "Player Kill");
        assert_eq!(entries[3].delta, 350);
        assert_eq!(entries[3].inferred_type, "earning");

        assert_eq!(entries[4].label, "Ammo Resupply");
        assert_eq!(entries[4].delta, -45);
        assert_eq!(entries[4].inferred_type, "resupply");

        assert_eq!(entries[5].label, "Loadout Buy");
        assert_eq!(entries[5].delta, -1200);
        assert_eq!(entries[5].inferred_type, "kit_buy");
    }

    #[test]
    fn test_feed_diff_tracker_handles_repeated_lines() {
        let mut tracker = FeedDiffTracker::new();
        let refuel = CashFeedEntry {
            label: "Vehicle Refuelling".into(),
            delta: -20,
            inferred_type: "vehicle".into(),
            raw_line: "VEHICLE REFUELLING -$20".into(),
        };
        let repair = CashFeedEntry {
            label: "Vehicle Repairing".into(),
            delta: -1,
            inferred_type: "vehicle".into(),
            raw_line: "VEHICLE REPAIRING -$1".into(),
        };
        let kill = CashFeedEntry {
            label: "Kill".into(),
            delta: 350,
            inferred_type: "earning".into(),
            raw_line: "KILL +$350".into(),
        };

        // First appearance emits the entry
        assert_eq!(tracker.diff(&[refuel.clone()]), vec![refuel.clone()]);
        // Unchanged frame emits nothing (zero double-counting)
        assert!(tracker.diff(&[refuel.clone()]).is_empty());

        // Repeated identical line appended at bottom emits only the new line
        assert_eq!(
            tracker.diff(&[refuel.clone(), refuel.clone()]),
            vec![refuel.clone()]
        );

        // New line appended at bottom
        assert_eq!(
            tracker.diff(&[refuel.clone(), refuel.clone(), repair.clone()]),
            vec![repair.clone()]
        );

        // Oldest line scrolls off top while new line appends at bottom
        assert_eq!(
            tracker.diff(&[refuel.clone(), repair.clone(), kill.clone()]),
            vec![kill.clone()]
        );

        // Blank frame clears prev so next appearance counts cleanly
        assert!(tracker.diff(&[]).is_empty());
        assert_eq!(tracker.diff(&[refuel.clone()]), vec![refuel]);
    }

    #[test]
    fn test_m500_never_falls_back_to_12g_ammo() {
        let catalog = vec![
            sample_item_with_cat("w.m500", "M500", "weapon", 950),
            sample_item_with_cat("a.12g", "12g", "ammo", 45),
            sample_item_with_cat("u.bandage", "Bandage", "medical", 30),
        ];

        // OCR letter/digit confusion on M500 with //
        let g1 = parse_hud_gear("M5OO // 12G // SN 28YRH9J", &catalog).unwrap();
        assert_eq!(g1.name, "M500");
        assert_eq!(g1.caliber.as_deref(), Some("12G"));

        // Single slash delimiter
        let g2 = parse_hud_gear("M500 / 12G / SN 28YRH9J", &catalog).unwrap();
        assert_eq!(g2.name, "M500");

        // Dropped delimiter + OCR confusion
        let g3 = parse_hud_gear("M5OO 12G SN 28YRH9J", &catalog).unwrap();
        assert_eq!(g3.name, "M500");

        // Leading HUD noise & multi-line ammo counts before M500
        let g4 = parse_hud_gear("05\n100M M500 // 12G // SN 28YRH9J", &catalog).unwrap();
        assert_eq!(g4.name, "M500");
        let g5 = parse_hud_gear("| M500 12G", &catalog).unwrap();
        assert_eq!(g5.name, "M500");

        // Bare ammo caliber must NEVER register as a held weapon/item
        assert_eq!(parse_hud_gear("12G", &catalog), None);
        assert_eq!(parse_hud_gear("12g // SN 28YRH9J", &catalog), None);
    }

    #[test]
    fn test_parse_cash_feed_splits_inline_merged_entries() {
        let entries = parse_cash_feed("Control Zone Entered +$250 Control Zone Presence +$200");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].label, "Control Zone Entered");
        assert_eq!(entries[0].delta, 250);
        assert_eq!(entries[1].label, "Control Zone Presence");
        assert_eq!(entries[1].delta, 200);
    }

    #[cfg(windows)]
    #[test]
    fn test_windows_ocr_engine_initializes() {
        let w = 64u32;
        let h = 32u32;
        let white_bgra = vec![255u8; (w * h * 4) as usize];
        let res = run_windows_ocr(&white_bgra, w, h);
        assert!(res.is_ok(), "Windows OCR failed: {:?}", res.err());
    }

    #[test]
    fn test_auto_calibrate_snaps_bankroll_on_wardogs_screenshot() {
        let shot_path = std::path::Path::new(
            r"C:\Users\koref\.gemini\antigravity\brain\f6b921fe-e3f6-498f-af6b-d2d4c52fdfda\.user_uploaded\media_1796449434129_52638eeb.jpg",
        );
        if !shot_path.exists() || !scene_ocr::get_status().models_ready {
            return;
        }
        let img = image::open(shot_path).expect("screenshot should open").to_rgba8();
        let (w, h) = img.dimensions();
        let res = auto_calibrate_frame(
            img.as_raw(),
            w,
            h,
            0,
            0,
            None,
            true,
            &[],
            OcrEngineMode::SceneText,
            None,
            0,
            None,
            false,
        )
        .expect("auto_calibrate_frame should succeed");

        assert_eq!(
            res.cash_test.parsed_cash,
            Some(15481),
            "Expected auto-calibrate to read/snap $15,481, got raw={:?}",
            res.cash_test.raw_text
        );
    }

    #[test]
    fn test_canonicalize_event_label_merges_ocr_typos_and_missing_spaces() {
        // Exact user-reported OCR variants
        assert_eq!(canonicalize_event_label("Suppliesdelivered", &[]), "Supplies Delivered");
        assert_eq!(canonicalize_event_label("Control Z0ne Entered", &[]), "Control Zone Entered");
        assert_eq!(canonicalize_event_label("Control Zonepresence", &[]), "Control Zone Presence");
        // Extra/dropped characters & lookalikes
        assert_eq!(canonicalize_event_label("Control Zone Entereed", &[]), "Control Zone Entered");
        assert_eq!(canonicalize_event_label("Supplies Deposlted", &[]), "Supplies Deposited");
        assert_eq!(canonicalize_event_label("Vehicle Refueling", &[]), "Vehicle Refuelling");
        // Distinct events must stay distinct
        assert_eq!(canonicalize_event_label("Supplies Deposited", &[]), "Supplies Deposited");
        assert_eq!(canonicalize_event_label("Supplies Delivered", &[]), "Supplies Delivered");

        // FeedDiffTracker treats OCR-jittered labels as the same event across frames
        let mut tracker = FeedDiffTracker::new();
        let frame1 = parse_cash_feed("Control Z0ne Entered +$250");
        assert_eq!(frame1[0].label, "Control Zone Entered");
        assert_eq!(tracker.diff(&frame1).len(), 1);
        let frame2 = parse_cash_feed("Control Zone Entered +$250");
        assert_eq!(tracker.diff(&frame2).len(), 0);
    }
}
