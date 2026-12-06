use std::collections::HashMap;
use std::sync::OnceLock;

use image::imageops::{crop_imm, resize, FilterType};
use image::{Rgba, RgbaImage};

use crate::db::CatalogItem;

use super::{
    match_loadout_items, parse_bankroll_strict, parse_cash_value, parse_hud_gear,
    preprocess_for_ocr_scaled, run_windows_ocr, DetectedLoadoutEntry, LoadoutScanResult,
};

static ICON_ATLAS_BYTES: &[u8] = include_bytes!("icon_atlas.bin");
static ICON_ATLAS: OnceLock<HashMap<String, AtlasIcon>> = OnceLock::new();

const SLOT_BG: [u8; 3] = [28, 28, 28];

#[derive(Debug, Clone)]
struct AtlasIcon {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn load_icon_atlas() -> &'static HashMap<String, AtlasIcon> {
    ICON_ATLAS.get_or_init(|| {
        let mut map = HashMap::new();
        let bytes = ICON_ATLAS_BYTES;
        if bytes.len() < 6 || &bytes[0..4] != b"WIA1" {
            return map;
        }
        let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
        let mut pos = 6usize;
        for _ in 0..count {
            if pos + 2 > bytes.len() {
                break;
            }
            let path_len = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]) as usize;
            pos += 2;
            if pos + path_len + 2 > bytes.len() {
                break;
            }
            let path = String::from_utf8_lossy(&bytes[pos..pos + path_len]).to_string();
            pos += path_len;
            let w = bytes[pos] as u32;
            let h = bytes[pos + 1] as u32;
            pos += 2;
            let px_len = (w as usize) * (h as usize) * 4;
            if pos + px_len > bytes.len() {
                break;
            }
            let rgba = bytes[pos..pos + px_len].to_vec();
            pos += px_len;
            map.insert(
                path,
                AtlasIcon {
                    width: w,
                    height: h,
                    rgba,
                },
            );
        }
        map
    })
}

#[derive(Debug, Clone, Copy)]
pub struct UiFrame {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

pub fn compute_ui_frame(w: u32, h: u32) -> Option<UiFrame> {
    if w < 640 || h < 360 {
        return None;
    }
    let aspect = w as f32 / h as f32;
    if !(1.55..=2.40).contains(&aspect) {
        return None;
    }
    if aspect > 1.82 {
        let ui_w = ((h as f32) * 16.0 / 9.0).round() as u32;
        let ui_w = ui_w.min(w);
        let ui_x = (w - ui_w) / 2;
        Some(UiFrame {
            x: ui_x,
            y: 0,
            w: ui_w,
            h,
        })
    } else {
        Some(UiFrame { x: 0, y: 0, w, h })
    }
}

fn crop_norm(img: &RgbaImage, frame: &UiFrame, x0: f32, y0: f32, x1: f32, y1: f32) -> RgbaImage {
    let img_w = img.width();
    let img_h = img.height();
    let px0 = (frame.x as f32 + x0 * frame.w as f32).round().clamp(0.0, (img_w - 1) as f32) as u32;
    let py0 = (frame.y as f32 + y0 * frame.h as f32).round().clamp(0.0, (img_h - 1) as f32) as u32;
    let px1 = (frame.x as f32 + x1 * frame.w as f32).round().clamp((px0 + 1) as f32, img_w as f32) as u32;
    let py1 = (frame.y as f32 + y1 * frame.h as f32).round().clamp((py0 + 1) as f32, img_h as f32) as u32;
    crop_imm(img, px0, py0, px1 - px0, py1 - py0).to_image()
}

fn crop_std_dev(crop: &RgbaImage, mask_br: bool) -> f32 {
    let w = crop.width();
    let h = crop.height();
    if w < 6 || h < 6 {
        return 0.0;
    }
    let px0 = (w / 10).max(1);
    let py0 = (h / 10).max(1);
    let px1 = w.saturating_sub((w / 10).max(1));
    let py1 = h.saturating_sub((h / 10).max(1));
    let br_x = (w * 56) / 100;
    let br_y = (h * 70) / 100;

    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut n = 0usize;
    for y in py0..py1 {
        for x in px0..px1 {
            if mask_br && x >= br_x && y >= br_y {
                continue;
            }
            let Rgba([r, g, b, _]) = *crop.get_pixel(x, y);
            let lum = (r as f64 + g as f64 + b as f64) / 3.0;
            sum += lum;
            sum_sq += lum * lum;
            n += 1;
        }
    }
    if n < 8 {
        return 0.0;
    }
    let mean = sum / n as f64;
    let var = (sum_sq / n as f64 - mean * mean).max(0.0);
    var.sqrt() as f32
}

fn rotate_icon(icon: &AtlasIcon, rot_deg: u16) -> RgbaImage {
    let src = RgbaImage::from_raw(icon.width, icon.height, icon.rgba.clone())
        .unwrap_or_else(|| RgbaImage::new(icon.width.max(1), icon.height.max(1)));
    match rot_deg {
        90 => image::imageops::rotate270(&src), // 90 deg CCW (matches Pillow rotate(90))
        270 => image::imageops::rotate90(&src), // 270 deg CCW (matches Pillow rotate(270))
        _ => src,
    }
}

fn render_letterboxed(
    icon: &AtlasIcon,
    target_w: u32,
    target_h: u32,
    rot_deg: u16,
    fill_frac: f32,
    dx: i32,
    dy: i32,
) -> Vec<[u8; 3]> {
    let rotated = rotate_icon(icon, rot_deg);
    let iw = rotated.width().max(1) as f32;
    let ih = rotated.height().max(1) as f32;
    let max_w = (target_w as f32) * fill_frac;
    let max_h = (target_h as f32) * fill_frac;
    let scale = (max_w / iw).min(max_h / ih);
    let nw = (iw * scale).round().max(1.0) as u32;
    let nh = (ih * scale).round().max(1.0) as u32;
    let resized = resize(&rotated, nw, nh, FilterType::Triangle);

    let mut out = vec![SLOT_BG; (target_w as usize) * (target_h as usize)];
    let ox = ((target_w as i32 - nw as i32) / 2) + dx;
    let oy = ((target_h as i32 - nh as i32) / 2) + dy;

    for y in 0..nh {
        let dest_y = oy + y as i32;
        if dest_y < 0 || dest_y >= target_h as i32 {
            continue;
        }
        for x in 0..nw {
            let dest_x = ox + x as i32;
            if dest_x < 0 || dest_x >= target_w as i32 {
                continue;
            }
            let Rgba([r, g, b, a]) = *resized.get_pixel(x, y);
            let alpha = (a as f32) / 255.0;
            let inv = 1.0 - alpha;
            let cr = (r as f32 * alpha + SLOT_BG[0] as f32 * inv).round() as u8;
            let cg = (g as f32 * alpha + SLOT_BG[1] as f32 * inv).round() as u8;
            let cb = (b as f32 * alpha + SLOT_BG[2] as f32 * inv).round() as u8;
            out[(dest_y as u32 * target_w + dest_x as u32) as usize] = [cr, cg, cb];
        }
    }
    out
}

fn masked_ncc_rgb(
    crop_rgb: &[[u8; 3]],
    tmpl_rgb: &[[u8; 3]],
    tw: u32,
    th: u32,
    mask_br: bool,
) -> f32 {
    let br_x = (tw * 56) / 100;
    let br_y = (th * 70) / 100;

    let mut sa = [0.0f64; 3];
    let mut sb = [0.0f64; 3];
    let mut n = 0usize;

    for y in 0..th {
        for x in 0..tw {
            if mask_br && x >= br_x && y >= br_y {
                continue;
            }
            let idx = (y * tw + x) as usize;
            let ca = crop_rgb[idx];
            let cb = tmpl_rgb[idx];
            sa[0] += ca[0] as f64;
            sa[1] += ca[1] as f64;
            sa[2] += ca[2] as f64;
            sb[0] += cb[0] as f64;
            sb[1] += cb[1] as f64;
            sb[2] += cb[2] as f64;
            n += 1;
        }
    }
    if n < 16 {
        return -1.0;
    }
    let nf = n as f64;
    let ma = [sa[0] / nf, sa[1] / nf, sa[2] / nf];
    let mb = [sb[0] / nf, sb[1] / nf, sb[2] / nf];

    let mut num = 0.0f64;
    let mut da = 0.0f64;
    let mut db = 0.0f64;
    let mut chroma_err = 0.0f64;

    for y in 0..th {
        for x in 0..tw {
            if mask_br && x >= br_x && y >= br_y {
                continue;
            }
            let idx = (y * tw + x) as usize;
            let ca = crop_rgb[idx];
            let cb = tmpl_rgb[idx];
            let dr1 = ca[0] as f64 - ma[0];
            let dg1 = ca[1] as f64 - ma[1];
            let db1 = ca[2] as f64 - ma[2];
            let dr2 = cb[0] as f64 - mb[0];
            let dg2 = cb[1] as f64 - mb[1];
            let db2 = cb[2] as f64 - mb[2];
            num += dr1 * dr2 + dg1 * dg2 + db1 * db2;
            da += dr1 * dr1 + dg1 * dg1 + db1 * db1;
            db += dr2 * dr2 + dg2 * dg2 + db2 * db2;

            let rg1 = ca[0] as f64 - ca[1] as f64;
            let gb1 = ca[1] as f64 - ca[2] as f64;
            let rg2 = cb[0] as f64 - cb[1] as f64;
            let gb2 = cb[1] as f64 - cb[2] as f64;
            chroma_err += (rg1 - rg2).abs() + (gb1 - gb2).abs();
        }
    }

    if da < 1e-3 || db < 1e-3 {
        return -1.0;
    }
    let ncc = num / (da * db).sqrt();
    let pen = 0.15 * (chroma_err / nf / 255.0);
    (ncc - pen) as f32
}

fn match_crop_visual<'a>(
    crop: &RgbaImage,
    candidates: &[&'a CatalogItem],
    mask_br: bool,
    allow_rot: bool,
    min_std: f32,
    min_score: f32,
) -> Option<(&'a CatalogItem, f32)> {
    if candidates.is_empty() || crop_std_dev(crop, mask_br) < min_std {
        return None;
    }
    let atlas = load_icon_atlas();
    if atlas.is_empty() {
        return None;
    }

    // Trim 6% off each edge so crisp 1px slot borders don't pollute NCC mean/variance
    let raw_w = crop.width().max(1);
    let raw_h = crop.height().max(1);
    let pad_x = (raw_w * 6) / 100;
    let pad_y = (raw_h * 6) / 100;
    let inner = if raw_w > pad_x * 2 + 8 && raw_h > pad_y * 2 + 8 {
        crop_imm(crop, pad_x, pad_y, raw_w - pad_x * 2, raw_h - pad_y * 2).to_image()
    } else {
        crop.clone()
    };

    let cw = inner.width().max(1);
    let ch = inner.height().max(1);
    let (tw, th) = if cw >= ch {
        (30u32, ((30.0 * ch as f32 / cw as f32).round() as u32).clamp(12, 30))
    } else {
        (((30.0 * cw as f32 / ch as f32).round() as u32).clamp(12, 30), 30u32)
    };
    let resized_crop = resize(&inner, tw, th, FilterType::Triangle);
    let crop_rgb: Vec<[u8; 3]> = resized_crop
        .pixels()
        .map(|Rgba([r, g, b, _])| [*r, *g, *b])
        .collect();

    let rots: &[u16] = if allow_rot { &[0, 90, 270] } else { &[0] };
    let fills: [f32; 3] = [0.68, 0.80, 0.94];
    let shifts: [(i32, i32); 5] = [(0, 0), (-2, 0), (2, 0), (0, -2), (0, 2)];

    let mut best: Option<(&CatalogItem, f32, f32)> = None; // (item, raw_score, adjusted_score)
    let mut icon_score_cache: HashMap<&str, f32> = HashMap::new();

    for &item in candidates {
        let Some(icon_path) = item.icon_path.as_deref() else {
            continue;
        };
        let raw_score = if let Some(&cached) = icon_score_cache.get(icon_path) {
            cached
        } else {
            let Some(atlas_icon) = atlas.get(icon_path) else {
                continue;
            };
            let mut best_icon = -1.0f32;
            for &rot in rots {
                for &ff in &fills {
                    for &(dx, dy) in &shifts {
                        let tmpl_rgb = render_letterboxed(atlas_icon, tw, th, rot, ff, dx, dy);
                        let sc = masked_ncc_rgb(&crop_rgb, &tmpl_rgb, tw, th, mask_br);
                        if sc > best_icon {
                            best_icon = sc;
                        }
                    }
                }
            }
            icon_score_cache.insert(icon_path, best_icon);
            best_icon
        };

        if raw_score < min_score {
            continue;
        }

        // Mild preference for purchasable & wiki-verified items when two items share an identical icon
        let mut adj = raw_score;
        if item.price > 0 {
            adj += 0.015;
        }
        if item
            .stats
            .get("wikiVerified")
            .and_then(|v| v.as_bool())
            == Some(true)
        {
            adj += 0.010;
        }

        if best.is_none_or(|(_, _, best_adj)| adj > best_adj) {
            best = Some((item, raw_score, adj));
        }
    }

    best.map(|(item, raw_score, _)| (item, raw_score))
}

/// Detect occupied atomic item card rectangles inside the Storage / Backpack grid.
pub fn detect_storage_tiles(img: &RgbaImage, frame: &UiFrame) -> Vec<(u32, u32, u32, u32)> {
    let sx0 = (frame.x as f32 + 0.676 * frame.w as f32).round() as u32;
    let sy0 = (frame.y as f32 + 0.315 * frame.h as f32).round() as u32;
    let sx1 = ((frame.x as f32 + 0.968 * frame.w as f32).round() as u32).min(img.width());
    let sy1 = ((frame.y as f32 + 0.780 * frame.h as f32).round() as u32).min(img.height());
    if sx1 <= sx0 + 20 || sy1 <= sy0 + 20 {
        return Vec::new();
    }
    let sw = (sx1 - sx0) as usize;
    let sh = (sy1 - sy0) as usize;

    let mut lum = vec![0i16; sw * sh];
    let mut is_gray = vec![false; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let Rgba([r, g, b, _]) = *img.get_pixel(sx0 + x as u32, sy0 + y as u32);
            let idx = y * sw + x;
            lum[idx] = (r as i16 + g as i16 + b as i16) / 3;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            is_gray[idx] = (max_c - min_c) <= 18;
        }
    }

    let min_h_len = ((0.024 * frame.w as f32) as usize).max(16);
    let min_v_len = ((0.042 * frame.h as f32) as usize).max(16);

    // Find horizontal border segments: (y, x_start, x_end)
    let mut h_raw: Vec<(usize, usize, usize)> = Vec::new();
    for y in 2..sh.saturating_sub(2) {
        let mut x = 0usize;
        while x < sw {
            let ok = |xx: usize| -> bool {
                let idx = y * sw + xx;
                if !is_gray[idx] || lum[idx] < 44 {
                    return false;
                }
                let up = lum[(y - 1) * sw + xx].min(lum[(y - 2) * sw + xx]);
                let dn = lum[(y + 1) * sw + xx].min(lum[(y + 2) * sw + xx]);
                (lum[idx] - up >= 8) || (lum[idx] - dn >= 8)
            };
            if ok(x) {
                let xs = x;
                let mut gaps = 0usize;
                while x < sw {
                    if ok(x) {
                        gaps = 0;
                        x += 1;
                    } else if gaps < 2 {
                        gaps += 1;
                        x += 1;
                    } else {
                        break;
                    }
                }
                let xe = x.saturating_sub(gaps + 1);
                if xe >= xs + min_h_len {
                    h_raw.push((y, xs, xe));
                }
            } else {
                x += 1;
            }
        }
    }

    // Find vertical border segments: (x, y_start, y_end)
    let mut v_raw: Vec<(usize, usize, usize)> = Vec::new();
    for x in 2..sw.saturating_sub(2) {
        let mut y = 0usize;
        while y < sh {
            let ok = |yy: usize| -> bool {
                let idx = yy * sw + x;
                if !is_gray[idx] || lum[idx] < 44 {
                    return false;
                }
                let lt = lum[yy * sw + (x - 1)].min(lum[yy * sw + (x - 2)]);
                let rt = lum[yy * sw + (x + 1)].min(lum[yy * sw + (x + 2)]);
                (lum[idx] - lt >= 8) || (lum[idx] - rt >= 8)
            };
            if ok(y) {
                let ys = y;
                let mut gaps = 0usize;
                while y < sh {
                    if ok(y) {
                        gaps = 0;
                        y += 1;
                    } else if gaps < 2 {
                        gaps += 1;
                        y += 1;
                    } else {
                        break;
                    }
                }
                let ye = y.saturating_sub(gaps + 1);
                if ye >= ys + min_v_len {
                    v_raw.push((x, ys, ye));
                }
            } else {
                y += 1;
            }
        }
    }

    fn merge_segs(mut segs: Vec<(usize, usize, usize)>) -> Vec<(usize, usize, usize)> {
        segs.sort();
        let mut merged: Vec<(usize, usize, usize)> = Vec::new();
        for (c, s, e) in segs {
            let mut hit = false;
            for item in &mut merged {
                if c.abs_diff(item.0) <= 2 && !(e + 3 < item.1 || s > item.2 + 3) {
                    item.1 = item.1.min(s);
                    item.2 = item.2.max(e);
                    hit = true;
                    break;
                }
            }
            if !hit {
                merged.push((c, s, e));
            }
        }
        merged
    }

    let h_segs = merge_segs(h_raw);
    let v_segs = merge_segs(v_raw);

    let max_rect_w = (0.20 * frame.w as f32) as usize;
    let max_rect_h = (0.32 * frame.h as f32) as usize;
    let tol = 5usize;

    let mut rects: Vec<(u32, u32, u32, u32)> = Vec::new();
    for &(y1, hx1a, hx1b) in &h_segs {
        for &(y2, hx2a, hx2b) in &h_segs {
            if y2 <= y1 || (y2 - y1) < min_v_len || (y2 - y1) > max_rect_h {
                continue;
            }
            let ov_l = hx1a.max(hx2a).saturating_sub(tol);
            let ov_r = hx1b.min(hx2b) + tol;
            if ov_r <= ov_l || (ov_r - ov_l) < min_h_len {
                continue;
            }
            let mut cand_v: Vec<usize> = v_segs
                .iter()
                .filter(|&&(vx, vys, vye)| {
                    vx >= ov_l && vx <= ov_r && vys <= y1 + tol && vye + tol >= y2
                })
                .map(|&(vx, _, _)| vx)
                .collect();
            cand_v.sort_unstable();
            cand_v.dedup();
            for a in 0..cand_v.len() {
                for b in (a + 1)..cand_v.len() {
                    let x1 = cand_v[a];
                    let x2 = cand_v[b];
                    if (x2 - x1) < min_h_len || (x2 - x1) > max_rect_w {
                        continue;
                    }
                    rects.push((
                        sx0 + x1 as u32,
                        sy0 + y1 as u32,
                        sx0 + x2 as u32,
                        sy0 + y2 as u32,
                    ));
                }
            }
        }
    }

    // Keep atomic rectangles: smallest first, discard any rect containing a smaller rect or >50% overlap
    rects.sort_by_key(|&(x0, y0, x1, y1)| (x1 - x0) * (y1 - y0));
    let mut atomic: Vec<(u32, u32, u32, u32)> = Vec::new();
    for r in rects {
        let contains_smaller = atomic.iter().any(|&ar| {
            ar.0 + 3 >= r.0 && ar.1 + 3 >= r.1 && ar.2 <= r.2 + 3 && ar.3 <= r.3 + 3
        });
        if contains_smaller {
            continue;
        }
        let area_r = (r.2 - r.0) * (r.3 - r.1);
        let dup = atomic.iter().any(|&ar| {
            let ix0 = r.0.max(ar.0);
            let iy0 = r.1.max(ar.1);
            let ix1 = r.2.min(ar.2);
            let iy1 = r.3.min(ar.3);
            if ix1 > ix0 && iy1 > iy0 {
                let inter = (ix1 - ix0) * (iy1 - iy0);
                let area_a = (ar.2 - ar.0) * (ar.3 - ar.1);
                inter * 2 > area_r.min(area_a)
            } else {
                false
            }
        });
        if dup {
            continue;
        }
        let tile = crop_imm(img, r.0, r.1, r.2 - r.0, r.3 - r.1).to_image();
        if crop_std_dev(&tile, false) < 10.0 {
            continue;
        }
        atomic.push(r);
    }

    atomic.sort_by_key(|&(x0, y0, _, _)| (x0 / 35, y0));
    atomic
}

fn ocr_crop_text(crop: &RgbaImage, invert: bool, scale: u32) -> String {
    let (bgra, ow, oh, _) =
        preprocess_for_ocr_scaled(crop.as_raw(), crop.width(), crop.height(), invert, scale);
    run_windows_ocr(&bgra, ow, oh).unwrap_or_default()
}

/// Isolate dark digits printed on a bright white pill (stack count badges & hotbar counts),
/// upscale 6x with white padding, and run Windows OCR.
fn ocr_white_pill_digits(crop: &RgbaImage) -> String {
    let w = crop.width().max(1);
    let h = crop.height().max(1);
    let scaled_w = w * 6;
    let scaled_h = h * 6;
    let pad = 14u32;
    let out_w = scaled_w + pad * 2;
    let out_h = scaled_h + pad * 2;

    // Find bounding box of bright white pill pixels (lum >= 120) inside crop so dark surrounding icon doesn't bleed in
    let mut px0 = w;
    let mut py0 = h;
    let mut px1 = 0u32;
    let mut py1 = 0u32;
    for y in 0..h {
        for x in 0..w {
            let Rgba([r, g, b, _]) = *crop.get_pixel(x, y);
            let lum = (r as u16 + g as u16 + b as u16) / 3;
            if lum >= 125 {
                px0 = px0.min(x);
                py0 = py0.min(y);
                px1 = px1.max(x + 1);
                py1 = py1.max(y + 1);
            }
        }
    }

    let pill = if px1 > px0 + 2 && py1 > py0 + 2 {
        crop_imm(crop, px0, py0, px1 - px0, py1 - py0).to_image()
    } else {
        crop.clone()
    };

    let pw = pill.width().max(1);
    let ph = pill.height().max(1);
    let sw = pw * 6;
    let sh = ph * 6;
    let ow = sw + pad * 2;
    let oh = sh + pad * 2;
    let up = resize(&pill, sw, sh, FilterType::Triangle);

    let mut bgra = vec![255u8; (ow as usize) * (oh as usize) * 4];
    for y in 0..sh {
        for x in 0..sw {
            let Rgba([r, g, b, _]) = *up.get_pixel(x, y);
            let lum = (r as u16 + g as u16 + b as u16) / 3;
            let v = if lum >= 135 { 255u8 } else { 0u8 };
            let idx = (((y + pad) * ow + (x + pad)) as usize) * 4;
            bgra[idx] = v;
            bgra[idx + 1] = v;
            bgra[idx + 2] = v;
            bgra[idx + 3] = 255;
        }
    }
    let _ = (out_w, out_h);
    run_windows_ocr(&bgra, ow, oh).unwrap_or_default()
}

pub fn parse_stack_badge_count(raw: &str, max_stack: i64) -> Option<i64> {
    let normalized: String = raw
        .chars()
        .map(|c| match c {
            'O' | 'o' => '0',
            'I' | 'l' | '|' => '1',
            'S' | 's' => '5',
            'B' => '8',
            other => other,
        })
        .collect();

    let cap = max_stack.max(1);

    // Prefer `N/M` pattern
    for tok in normalized.split_whitespace() {
        if let Some((left, _right)) = tok.split_once('/') {
            let digits: String = left.chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<i64>() {
                if n > 0 {
                    return Some(n.min(cap));
                }
            }
        }
    }

    // Fallback: standalone integer token
    for tok in normalized.split_whitespace() {
        let digits: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() && digits.len() <= 3 {
            if let Ok(n) = digits.parse::<i64>() {
                if n > 0 && n <= cap + 2 {
                    return Some(n.min(cap));
                }
            }
        }
    }

    None
}

fn compute_vendor_packs(item: &CatalogItem, badge_raw: &str, is_storage_tile: bool) -> i64 {
    let max_stack = item
        .stats
        .get("maxStack")
        .and_then(|v| v.as_i64())
        .unwrap_or(1)
        .max(1);
    let vendor_amount = item
        .stats
        .get("vendorAmount")
        .and_then(|v| v.as_i64())
        .unwrap_or(1)
        .max(1);

    if let Some(count) = parse_stack_badge_count(badge_raw, max_stack) {
        ((count + vendor_amount - 1) / vendor_amount).max(1)
    } else if is_storage_tile && item.category.eq_ignore_ascii_case("ammo") && max_stack > 1 {
        // Default a full ammo box in storage to its full-box pack count if tiny badge OCR missed
        ((max_stack + vendor_amount - 1) / vendor_amount).max(1)
    } else {
        1
    }
}

fn is_helmet_item(item: &CatalogItem) -> bool {
    let nl = item.name.to_lowercase();
    let idl = item.id.to_lowercase();
    nl.contains("helmet") || nl.contains("headwear") || idl.contains("helmet")
}

fn is_tac_vest_item(item: &CatalogItem) -> bool {
    let nl = item.name.to_lowercase();
    let ic = item.icon_path.as_deref().unwrap_or("").to_lowercase();
    nl.contains("tac vest") || ic.contains("webbing")
}

fn is_body_armor_item(item: &CatalogItem) -> bool {
    item.category.eq_ignore_ascii_case("armor") && !is_helmet_item(item) && !is_tac_vest_item(item)
}

fn is_backpack_item(item: &CatalogItem) -> bool {
    let nl = item.name.to_lowercase();
    let idl = item.id.to_lowercase();
    nl.contains("backpack") || idl.contains("bpak")
}

fn is_traversal_item(item: &CatalogItem) -> bool {
    let nl = item.name.to_lowercase();
    nl.contains("parachute") || nl.contains("wingsuit") || nl.contains("grapple")
}

fn is_sight_item(item: &CatalogItem) -> bool {
    let nl = item.name.to_lowercase();
    item.category.eq_ignore_ascii_case("attachment")
        && (item.slot.eq_ignore_ascii_case("Sight")
            || nl.contains("sight")
            || nl.contains("optic")
            || nl.contains("scope")
            || nl.contains("reflex")
            || nl.contains("red dot"))
}

fn is_underbarrel_item(item: &CatalogItem) -> bool {
    let nl = item.name.to_lowercase();
    item.category.eq_ignore_ascii_case("attachment")
        && (item.slot.eq_ignore_ascii_case("Underbarrel")
            || item.slot.eq_ignore_ascii_case("Attachment")
            || nl.contains("grip")
            || nl.contains("bipod")
            || nl.contains("laser")
            || nl.contains("flashlight"))
}

fn is_muzzle_item(item: &CatalogItem) -> bool {
    let nl = item.name.to_lowercase();
    item.category.eq_ignore_ascii_case("attachment")
        && (item.slot.eq_ignore_ascii_case("Muzzle")
            || item.slot.eq_ignore_ascii_case("Barrel")
            || nl.contains("choke")
            || nl.contains("suppressor")
            || nl.contains("brake")
            || nl.contains("comp")
            || nl.contains("flash"))
}

fn is_ammo_or_mag_item(item: &CatalogItem) -> bool {
    item.category.eq_ignore_ascii_case("ammo")
        || (item.category.eq_ignore_ascii_case("attachment")
            && (item.slot.eq_ignore_ascii_case("Magazine")
                || item.name.to_lowercase().contains("mag")))
}

fn is_storage_bag_item(item: &CatalogItem) -> bool {
    if item.price <= 0 {
        return false;
    }
    if is_helmet_item(item)
        || is_body_armor_item(item)
        || is_tac_vest_item(item)
        || is_backpack_item(item)
        || is_traversal_item(item)
    {
        return false;
    }
    if matches!(
        item.category.to_ascii_lowercase().as_str(),
        "ammo" | "medical" | "throwable" | "utility"
    ) {
        return true;
    }
    // Include quick-slot / utility gadgets (e.g. IED, C4, Mines, Claymores, Tools) even if
    // `Vendor.Category.Weapon.Specialist` classified them under `weapon`.
    let has_utility_tag = item.tags.iter().any(|t| {
        let tl = t.to_ascii_lowercase();
        tl.contains("utilityitem") || tl.contains("quickslot")
    });
    let is_primary_gun = item.tags.iter().any(|t| {
        let tl = t.to_ascii_lowercase();
        tl.contains("inventory.slot.primary") || tl.contains("item.archetype.")
    });
    has_utility_tag && !is_primary_gun
}

fn is_placeholder_slot_text(s: &str) -> bool {
    let u = s.trim().to_ascii_uppercase();
    u.is_empty()
        || matches!(
            u.as_str(),
            "SIDEARM"
                | "PRIMARY"
                | "SECONDARY"
                | "SPECIALIST"
                | "EQUIPMENT"
                | "GEAR"
                | "STORAGE"
                | "TRAVERSAL"
        )
}

fn push_or_merge(
    entries: &mut Vec<DetectedLoadoutEntry>,
    item: &CatalogItem,
    quantity: i64,
    slot_label: &str,
    confidence: f32,
) {
    let qty = quantity.max(1);
    if let Some(existing) = entries.iter_mut().find(|e| e.item.id == item.id) {
        existing.quantity += qty;
        if confidence > existing.confidence {
            existing.confidence = confidence;
        }
    } else {
        entries.push(DetectedLoadoutEntry {
            item: item.clone(),
            quantity: qty,
            slot_label: slot_label.to_string(),
            confidence,
        });
    }
}

pub fn scan_loadout_rgba(
    rgba: &[u8],
    w: u32,
    h: u32,
    invert: bool,
    catalog: &[CatalogItem],
) -> Result<LoadoutScanResult, String> {
    let img = RgbaImage::from_raw(w, h, rgba.to_vec())
        .ok_or_else(|| "Failed to construct RGBA image buffer for loadout scan".to_string())?;

    // Full-image OCR (use 2x upscale when <= 1280px wide so small weapon labels stay legible)
    let scale = if w > 1280 || h > 760 { 1 } else { 2 };
    let (bgra, out_w, out_h, preview_png_base64) =
        preprocess_for_ocr_scaled(rgba, w, h, invert, scale);
    let full_raw_text = run_windows_ocr(&bgra, out_w, out_h).unwrap_or_default();

    let mut entries: Vec<DetectedLoadoutEntry> = Vec::new();
    let mut reported_total_value: Option<i64> = None;

    if let Some(frame) = compute_ui_frame(w, h) {
        // 1. Read top-left VALUE box ($10,600) with fallback to top-right cost badge (-$10,600)
        let val_crop = crop_norm(&img, &frame, 0.220, 0.140, 0.340, 0.205);
        let val_txt = ocr_crop_text(&val_crop, invert, 3);
        reported_total_value = parse_bankroll_strict(&val_txt);
        if reported_total_value.is_none() {
            let top_right_crop = crop_norm(&img, &frame, 0.805, 0.004, 0.885, 0.058);
            let tr_txt = ocr_crop_text(&top_right_crop, invert, 3);
            reported_total_value = parse_cash_value(&tr_txt);
        }

        // Candidate pools
        let holdables: Vec<CatalogItem> = catalog
            .iter()
            .filter(|i| {
                matches!(
                    i.category.to_ascii_lowercase().as_str(),
                    "weapon" | "medical" | "utility"
                )
            })
            .cloned()
            .collect();
        let holdable_refs: Vec<&CatalogItem> = holdables.iter().collect();
        let ammo_mag_refs: Vec<&CatalogItem> =
            catalog.iter().filter(|i| is_ammo_or_mag_item(i)).collect();
        let sight_refs: Vec<&CatalogItem> = catalog.iter().filter(|i| is_sight_item(i)).collect();
        let grip_refs: Vec<&CatalogItem> =
            catalog.iter().filter(|i| is_underbarrel_item(i)).collect();
        let muzzle_refs: Vec<&CatalogItem> = catalog.iter().filter(|i| is_muzzle_item(i)).collect();
        let helmet_refs: Vec<&CatalogItem> = catalog.iter().filter(|i| is_helmet_item(i)).collect();
        let armor_refs: Vec<&CatalogItem> =
            catalog.iter().filter(|i| is_body_armor_item(i)).collect();
        let vest_refs: Vec<&CatalogItem> =
            catalog.iter().filter(|i| is_tac_vest_item(i)).collect();
        let backpack_refs: Vec<&CatalogItem> =
            catalog.iter().filter(|i| is_backpack_item(i)).collect();
        let traversal_refs: Vec<&CatalogItem> =
            catalog.iter().filter(|i| is_traversal_item(i)).collect();
        let bag_refs: Vec<&CatalogItem> =
            catalog.iter().filter(|i| is_storage_bag_item(i)).collect();

        // 2. Equipment Slots [1], [2], [3] (Tight bottom-left label OCR + HUD token matcher + Visual fallback)
        // First collect any holdable items clearly named in full-screen OCR so visual fallback
        // never misclassifies a long gun (e.g. M500) as a different silhouette.
        let full_ocr_holdables = match_loadout_items(&full_raw_text, &holdables);
        let equip_slots: [(&str, (f32, f32, f32, f32), (f32, f32, f32, f32)); 3] = [
            (
                "Primary",
                (0.042, 0.338, 0.165, 0.372),
                (0.045, 0.225, 0.238, 0.340),
            ),
            (
                "Secondary",
                (0.042, 0.511, 0.165, 0.545),
                (0.045, 0.398, 0.238, 0.512),
            ),
            (
                "Specialist",
                (0.042, 0.684, 0.165, 0.718),
                (0.045, 0.572, 0.238, 0.695),
            ),
        ];

        for (slot_name, lbl_box, body_box) in equip_slots {
            let lbl_crop = crop_norm(&img, &frame, lbl_box.0, lbl_box.1, lbl_box.2, lbl_box.3);
            let mut lbl_txt = ocr_crop_text(&lbl_crop, invert, 3);
            if lbl_txt.trim().is_empty() {
                lbl_txt = ocr_crop_text(&lbl_crop, !invert, 3);
            }
            let mut found = false;
            if !is_placeholder_slot_text(&lbl_txt) {
                let matched = match_loadout_items(&lbl_txt, &holdables);
                if let Some(first) = matched.first() {
                    push_or_merge(&mut entries, first, 1, slot_name, 1.0);
                    found = true;
                } else if let Some(gear) = parse_hud_gear(&lbl_txt, &holdables) {
                    if let Some(id) = gear.item_id.as_deref() {
                        if let Some(item) = holdables.iter().find(|i| i.id == id) {
                            push_or_merge(&mut entries, item, 1, slot_name, 0.95);
                            found = true;
                        }
                    }
                }
            }
            if !found && slot_name == "Primary" {
                // Prefer full-screen OCR weapon match (e.g. M500) over silhouette guess
                if let Some(wep) = full_ocr_holdables
                    .iter()
                    .find(|i| i.category.eq_ignore_ascii_case("weapon") && !entries.iter().any(|e| e.item.id == i.id))
                {
                    push_or_merge(&mut entries, wep, 1, slot_name, 0.98);
                    found = true;
                }
            }
            if !found {
                let body_crop =
                    crop_norm(&img, &frame, body_box.0, body_box.1, body_box.2, body_box.3);
                if let Some((item, score)) =
                    match_crop_visual(&body_crop, &holdable_refs, false, false, 14.0, 0.68)
                {
                    push_or_merge(&mut entries, item, 1, slot_name, score);
                }
            }
        }

        // 3. Equipment [1], [2], [3] 2x2 Attachment Grids
        let attach_rows: [(&str, f32, f32, f32, f32); 3] = [
            ("Primary", 0.220, 0.292, 0.295, 0.367),
            ("Secondary", 0.394, 0.466, 0.469, 0.541),
            ("Specialist", 0.568, 0.640, 0.643, 0.715),
        ];
        for (prefix, y_top0, y_top1, y_bot0, y_bot1) in attach_rows {
            // Top-Left: Loaded Ammo / Magazine
            let c_tl = crop_norm(&img, &frame, 0.252, y_top0, 0.292, y_top1);
            if let Some((item, score)) =
                match_crop_visual(&c_tl, &ammo_mag_refs, true, false, 10.0, 0.52)
            {
                if item.price > 0 {
                    push_or_merge(&mut entries, item, 1, &format!("{prefix} Mag/Ammo"), score);
                }
            }
            // Top-Right: Optic / Sight
            let c_tr = crop_norm(&img, &frame, 0.294, y_top0, 0.334, y_top1);
            if let Some((item, score)) =
                match_crop_visual(&c_tr, &sight_refs, false, false, 9.0, 0.50)
            {
                push_or_merge(&mut entries, item, 1, &format!("{prefix} Optic"), score);
            }
            // Bottom-Left: Underbarrel / Grip / Laser
            let c_bl = crop_norm(&img, &frame, 0.252, y_bot0, 0.292, y_bot1);
            if let Some((item, score)) =
                match_crop_visual(&c_bl, &grip_refs, false, false, 8.0, 0.48)
            {
                push_or_merge(&mut entries, item, 1, &format!("{prefix} Underbarrel"), score);
            }
            // Bottom-Right: Muzzle / Choke / Suppressor
            let c_br = crop_norm(&img, &frame, 0.294, y_bot0, 0.334, y_bot1);
            if let Some((item, score)) =
                match_crop_visual(&c_br, &muzzle_refs, false, false, 9.0, 0.50)
            {
                push_or_merge(&mut entries, item, 1, &format!("{prefix} Muzzle"), score);
            }
        }

        // 4. GEAR Row (Helmet, Body Armor, Tactical Vest) — trim left durability bar
        let c_helm = crop_norm(&img, &frame, 0.044, 0.742, 0.116, 0.880);
        if let Some((item, score)) =
            match_crop_visual(&c_helm, &helmet_refs, false, false, 10.0, 0.50)
        {
            push_or_merge(&mut entries, item, 1, "Helmet", score);
        }
        let c_armor = crop_norm(&img, &frame, 0.148, 0.742, 0.222, 0.880);
        if let Some((item, score)) =
            match_crop_visual(&c_armor, &armor_refs, false, false, 10.0, 0.48)
        {
            push_or_merge(&mut entries, item, 1, "Body Armor", score);
        }
        let c_vest = crop_norm(&img, &frame, 0.250, 0.742, 0.328, 0.880);
        if let Some((item, score)) =
            match_crop_visual(&c_vest, &vest_refs, false, false, 8.0, 0.42)
        {
            push_or_merge(&mut entries, item, 1, "Tac Vest", score);
        }

        // 5. STORAGE Top Row (Backpack, Traversal)
        let c_bp = crop_norm(&img, &frame, 0.675, 0.165, 0.753, 0.303);
        if let Some((item, score)) =
            match_crop_visual(&c_bp, &backpack_refs, false, false, 10.0, 0.50)
        {
            push_or_merge(&mut entries, item, 1, "Backpack", score);
        }
        let c_trav = crop_norm(&img, &frame, 0.770, 0.165, 0.848, 0.303);
        if let Some((item, score)) =
            match_crop_visual(&c_trav, &traversal_refs, false, false, 18.0, 0.62)
        {
            push_or_merge(&mut entries, item, 1, "Traversal", score);
        }

        // 6. Dynamic Storage / Backpack Grid Tiles
        let tiles = detect_storage_tiles(&img, &frame);
        for (tx0, ty0, tx1, ty1) in tiles {
            let tw = tx1 - tx0;
            let th = ty1 - ty0;
            let tile_crop = crop_imm(&img, tx0, ty0, tw, th).to_image();
            let aspect = (tw as f32) / (th.max(1) as f32);
            let allow_rot = !(0.74..=1.35).contains(&aspect);
            let tile_min_score = if allow_rot { 0.44 } else { 0.50 };

            if let Some((item, score)) =
                match_crop_visual(&tile_crop, &bag_refs, true, allow_rot, 9.0, tile_min_score)
            {
                // Read bottom-right stack count badge (dark text on bright white pill)
                let bx0 = tx0 + (tw * 46) / 100;
                let by0 = ty0 + (th * 66) / 100;
                let bw = tx1.saturating_sub(bx0).max(1);
                let bh = ty1.saturating_sub(by0).max(1);
                let badge_crop = crop_imm(&img, bx0, by0, bw, bh).to_image();
                let mut badge_txt = ocr_white_pill_digits(&badge_crop);
                if parse_stack_badge_count(&badge_txt, 99).is_none() {
                    badge_txt = ocr_crop_text(&badge_crop, false, 5);
                }
                let qty = compute_vendor_packs(item, &badge_txt, true);
                push_or_merge(&mut entries, item, qty, "Storage", score);
            }
        }

        // 7. Hotbar [4]..[0] cross-check for exact consumable stack totals (never double-counts)
        for k in 0..7usize {
            let hx0 = 0.675 + (k as f32) * 0.0405;
            let hx1 = hx0 + 0.0385;
            let hy0 = 0.793;
            let hy1 = 0.865;
            let h_crop = crop_norm(&img, &frame, hx0, hy0, hx1, hy1);
            if let Some((item, _score)) =
                match_crop_visual(&h_crop, &bag_refs, true, false, 10.0, 0.52)
            {
                let max_stack = item
                    .stats
                    .get("maxStack")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1)
                    .max(1);
                let vendor_amount = item
                    .stats
                    .get("vendorAmount")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1)
                    .max(1);
                let pill_crop = crop_norm(
                    &img,
                    &frame,
                    hx0 + 0.022,
                    hy0 + 0.045,
                    (hx1 + 0.005).min(0.995),
                    (hy1 + 0.005).min(0.995),
                );
                let pill_txt = ocr_white_pill_digits(&pill_crop);
                if let Some(total_units) = parse_stack_badge_count(&pill_txt, max_stack * 4) {
                    let packs = ((total_units + vendor_amount - 1) / vendor_amount).max(1);
                    if let Some(existing) = entries.iter_mut().find(|e| e.item.id == item.id) {
                        if packs > existing.quantity {
                            existing.quantity = packs;
                        }
                    }
                }
            }
        }

        // 8. Full-screen text OCR sweep for Equipment [1..3] named weapons/specialist gear
        for item in match_loadout_items(&full_raw_text, &holdables) {
            if !entries.iter().any(|e| e.item.id == item.id) {
                push_or_merge(&mut entries, &item, 1, "Equipment", 1.0);
            }
        }
    }

    // Safety fallback: if visual+slot scan found nothing (e.g., cropped custom Loadout ROI),
    // fall back to full-image OCR matching.
    if entries.is_empty() {
        for item in match_loadout_items(&full_raw_text, catalog) {
            push_or_merge(&mut entries, &item, 1, "OCR", 1.0);
        }
    }

    let matched_items: Vec<CatalogItem> = entries.iter().map(|e| e.item.clone()).collect();

    Ok(LoadoutScanResult {
        raw_text: full_raw_text,
        matched_items,
        detected_entries: entries,
        reported_total_value,
        preview_png_base64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icon_atlas_loads_all_icons() {
        let atlas = load_icon_atlas();
        assert!(
            atlas.len() >= 300,
            "Expected >= 300 icons in embedded atlas, got {}",
            atlas.len()
        );
        let choke = atlas
            .get("UI/Shared/Icons/Vendor/Muzzles/T_UI_Vendor_MUZL_044.png")
            .expect("Expected Improved Cylinder Choke icon in atlas");
        assert!(choke.width > 0 && choke.height > 0);
        assert_eq!(
            choke.rgba.len(),
            (choke.width as usize) * (choke.height as usize) * 4
        );
    }

    #[test]
    fn test_parse_stack_badge_count() {
        assert_eq!(parse_stack_badge_count("24/24", 24), Some(24));
        assert_eq!(parse_stack_badge_count("5/6", 24), Some(5));
        assert_eq!(parse_stack_badge_count("6/6", 5), Some(5)); // clamped to maxStack=5
        assert_eq!(parse_stack_badge_count("2/2", 2), Some(2));
        assert_eq!(parse_stack_badge_count("l/l", 1), Some(1));
        assert_eq!(parse_stack_badge_count("", 5), None);
    }

    #[tokio::test]
    async fn test_optional_real_inventory_screenshot_scan() {
        let Ok(path) = std::env::var("WARDOGS_TEST_INVENTORY_IMG") else {
            return;
        };
        let bytes = std::fs::read(&path).expect("failed reading test inventory image");
        let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
        let (_, catalog, _, _) = crate::catalog::sync_catalog_from_remote(true)
            .await
            .expect("catalog sync failed");
        let res = crate::capture::scan_loadout_image_base64(&b64, true, &catalog)
            .expect("scan_loadout_image_base64 failed");
        let total: i64 = res
            .detected_entries
            .iter()
            .map(|e| e.item.price * e.quantity)
            .sum();
        println!(
            "REPORTED VALUE: {:?} | DETECTED TOTAL: ${} | ENTRIES: {}",
            res.reported_total_value,
            total,
            res.detected_entries.len()
        );
        for e in &res.detected_entries {
            println!(
                "  [{:14}] {:32} x{:<2} @ ${:<5} = ${:<5} (conf {:.3})",
                e.slot_label,
                e.item.name,
                e.quantity,
                e.item.price,
                e.item.price * e.quantity,
                e.confidence
            );
        }
        assert!(res.detected_entries.len() >= 10, "Expected >=10 items detected");
        assert_eq!(res.reported_total_value, Some(10600));
    }
}
