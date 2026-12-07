use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use image::imageops::{crop_imm, resize, FilterType};
use image::{Rgb, RgbImage};
use rten::Model;
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;
use serde::{Deserialize, Serialize};

use crate::catalog::metaforge::APP_USER_AGENT;
use crate::db::Database;

pub const DETECTION_MODEL_URL: &str =
    "https://huggingface.co/SWHL/RapidOCR/resolve/main/PP-OCRv4/ch_PP-OCRv4_det_infer.onnx";
pub const RECOGNITION_MODEL_URL: &str =
    "https://huggingface.co/breezedeus/cnocr-ppocr-en_PP-OCRv4/resolve/main/en_PP-OCRv4_rec_infer.onnx";
pub const DETECTION_FILENAME: &str = "ch_PP-OCRv4_det_infer.onnx";
pub const RECOGNITION_FILENAME: &str = "en_PP-OCRv4_rec_infer.onnx";
const MIN_VALID_MODEL_BYTES: u64 = 500_000;

/// Official PaddleOCR `en_dict.txt` (95 characters).
/// `en_PP-OCRv4_rec_infer.onnx` outputs 97 classes:
/// - index 0: CTC blank
/// - indices 1..=95: EN_DICT[idx - 1]
/// - index 96: trailing space (' ') from `use_space_char=True`
const EN_DICT: &[char] = &[
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ':', ';', '<', '=', '>', '?', '@', 'A', 'B',
    'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U',
    'V', 'W', 'X', 'Y', 'Z', '[', '\\', ']', '^', '_', '`', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h',
    'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z', '{',
    '|', '}', '~', '!', '"', '#', '$', '%', '&', '\'', '(', ')', '*', '+', ',', '-', '.', '/', ' ',
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrEngineMode {
    Windows,
    SceneText,
    Hybrid,
}

impl OcrEngineMode {
    pub fn from_str(raw: &str) -> Self {
        match raw.trim().to_lowercase().as_str() {
            "scene_text" | "scene-text" | "ppocr" | "ppocrv4" | "rapidocr" | "ocrs" | "neural" => {
                Self::SceneText
            }
            "hybrid" | "auto" => Self::Hybrid,
            _ => Self::Windows,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneOcrStatus {
    pub models_ready: bool,
    pub models_dir: String,
    pub detection_bytes: u64,
    pub recognition_bytes: u64,
    pub total_download_mb: f64,
    pub engine_loaded: bool,
    #[serde(default)]
    pub downloading: bool,
}

pub struct PpOcrEngine {
    det_model: Model,
    rec_model: Model,
}

impl PpOcrEngine {
    pub fn from_files(det_path: &Path, rec_path: &Path) -> Result<Self, String> {
        let det_model = Model::load_file(det_path)
            .map_err(|e| format!("Failed to load PP-OCRv4 det model: {e}"))?;
        let rec_model = Model::load_file(rec_path)
            .map_err(|e| format!("Failed to load PP-OCRv4 rec model: {e}"))?;
        Ok(Self {
            det_model,
            rec_model,
        })
    }

    pub fn recognize_single_line(&self, rgb: &RgbImage) -> Result<(String, f32), String> {
        recognize_crop_rgb(&self.rec_model, rgb)
    }

    pub fn detect_and_recognize(&self, rgb: &RgbImage) -> Result<String, String> {
        run_det_and_rec(self, rgb)
    }
}

static ENGINE_CACHE: OnceLock<Mutex<Option<PpOcrEngine>>> = OnceLock::new();
static DOWNLOADING: AtomicBool = AtomicBool::new(false);
static DOWNLOAD_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

fn engine_cache() -> &'static Mutex<Option<PpOcrEngine>> {
    ENGINE_CACHE.get_or_init(|| Mutex::new(None))
}

fn download_lock() -> &'static tokio::sync::Mutex<()> {
    DOWNLOAD_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

struct ResetDownloadingGuard;
impl Drop for ResetDownloadingGuard {
    fn drop(&mut self) {
        DOWNLOADING.store(false, Ordering::SeqCst);
    }
}

pub fn models_dir() -> PathBuf {
    let db_path = Database::default_db_path();
    db_path
        .parent()
        .map(|p| p.join("models"))
        .unwrap_or_else(|| PathBuf::from("models"))
}

fn file_size_if_exists(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

pub fn get_status() -> SceneOcrStatus {
    let dir = models_dir();
    let det_bytes = file_size_if_exists(&dir.join(DETECTION_FILENAME));
    let rec_bytes = file_size_if_exists(&dir.join(RECOGNITION_FILENAME));
    let models_ready = det_bytes >= MIN_VALID_MODEL_BYTES && rec_bytes >= MIN_VALID_MODEL_BYTES;
    let engine_loaded = engine_cache()
        .lock()
        .map(|guard| guard.is_some())
        .unwrap_or(false);

    SceneOcrStatus {
        models_ready,
        models_dir: dir.to_string_lossy().to_string(),
        detection_bytes: det_bytes,
        recognition_bytes: rec_bytes,
        total_download_mb: 11.8,
        engine_loaded,
        downloading: DOWNLOADING.load(Ordering::SeqCst),
    }
}

async fn download_model_atomic(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
) -> Result<(), String> {
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed downloading {url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Model server returned HTTP {} for {url}",
            resp.status()
        ));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Failed reading bytes from {url}: {e}"))?;
    if (bytes.len() as u64) < MIN_VALID_MODEL_BYTES {
        return Err(format!(
            "Downloaded model from {url} is unexpectedly small ({} bytes)",
            bytes.len()
        ));
    }

    let tmp = dest.with_extension("onnx.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("Failed writing temp model file: {e}"))?;
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&tmp, dest).map_err(|e| format!("Failed finalizing model file: {e}"))?;
    Ok(())
}

pub async fn download_models() -> Result<SceneOcrStatus, String> {
    let _guard = download_lock().lock().await;

    if get_status().models_ready {
        tokio::task::spawn_blocking(ensure_engine_loaded)
            .await
            .map_err(|e| format!("Model init task panicked: {e}"))??;
        return Ok(get_status());
    }

    DOWNLOADING.store(true, Ordering::SeqCst);
    let _reset = ResetDownloadingGuard;

    let dir = models_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed creating models directory {}: {e}", dir.display()))?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .user_agent(APP_USER_AGENT)
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let det_path = dir.join(DETECTION_FILENAME);
    let rec_path = dir.join(RECOGNITION_FILENAME);

    let (det_res, rec_res) = tokio::join!(
        download_model_atomic(&client, DETECTION_MODEL_URL, &det_path),
        download_model_atomic(&client, RECOGNITION_MODEL_URL, &rec_path),
    );
    det_res?;
    rec_res?;

    // Warm up the pure-Rust rten PP-OCRv4 engine immediately in memory
    tokio::task::spawn_blocking(ensure_engine_loaded)
        .await
        .map_err(|e| format!("Model init task panicked: {e}"))??;

    drop(_reset);
    Ok(get_status())
}

pub fn ensure_engine_loaded() -> Result<(), String> {
    {
        let guard = engine_cache().lock().map_err(|e| e.to_string())?;
        if guard.is_some() {
            return Ok(());
        }
    }

    let dir = models_dir();
    let det_path = dir.join(DETECTION_FILENAME);
    let rec_path = dir.join(RECOGNITION_FILENAME);
    if file_size_if_exists(&det_path) < MIN_VALID_MODEL_BYTES
        || file_size_if_exists(&rec_path) < MIN_VALID_MODEL_BYTES
    {
        return Err(
            "PP-OCRv4 neural models are not downloaded yet. Click 'Download PP-OCRv4 Models (11.8 MB)' in Settings or OCR Calibrator."
                .to_string(),
        );
    }

    let engine = PpOcrEngine::from_files(&det_path, &rec_path)?;
    let mut guard = engine_cache().lock().map_err(|e| e.to_string())?;
    *guard = Some(engine);
    Ok(())
}

// ── CTC Greedy Decoder ───────────────────────────────────────────────────────

pub fn ctc_decode_logits(steps: &[&[f32]]) -> (String, f32) {
    let mut out = String::new();
    let mut prev_cls: usize = 0;
    let mut score_sum = 0.0f32;
    let mut score_cnt = 0usize;

    for probs in steps {
        if probs.is_empty() {
            continue;
        }
        let mut best_cls = 0usize;
        let mut best_p = f32::NEG_INFINITY;
        for (idx, &p) in probs.iter().enumerate() {
            if p > best_p {
                best_p = p;
                best_cls = idx;
            }
        }
        if best_cls != 0 && best_cls != prev_cls {
            let ch = if best_cls <= EN_DICT.len() {
                EN_DICT[best_cls - 1]
            } else if best_cls == EN_DICT.len() + 1 {
                ' '
            } else {
                prev_cls = best_cls;
                continue;
            };
            out.push(ch);
            score_sum += best_p.clamp(0.0, 1.0);
            score_cnt += 1;
        }
        prev_cls = best_cls;
    }

    let mean_conf = if score_cnt > 0 {
        score_sum / (score_cnt as f32)
    } else {
        0.0
    };
    (out.trim().to_string(), mean_conf)
}

// ── Recognition (`en_PP-OCRv4_rec_infer.onnx`) ───────────────────────────────

fn recognize_crop_rgb(rec_model: &Model, rgb: &RgbImage) -> Result<(String, f32), String> {
    let (src_w, src_h) = rgb.dimensions();
    if src_w == 0 || src_h == 0 {
        return Ok((String::new(), 0.0));
    }

    let rec_h: u32 = 48;
    let aspect = (src_w as f32) / (src_h as f32);
    let rec_w = ((rec_h as f32 * aspect).round() as u32).clamp(32, 960);

    let resized = resize(rgb, rec_w, rec_h, FilterType::CatmullRom);
    let hw = (rec_h as usize) * (rec_w as usize);
    let mut data = vec![0.0f32; 3 * hw];

    // BGR channel order, normalized to [-1.0, 1.0] as expected by PaddleOCR rec models
    for y in 0..rec_h {
        let row = (y as usize) * (rec_w as usize);
        for x in 0..rec_w {
            let px = resized.get_pixel(x, y);
            let idx = row + (x as usize);
            data[idx] = (px[2] as f32 / 255.0 - 0.5) / 0.5; // B
            data[hw + idx] = (px[1] as f32 / 255.0 - 0.5) / 0.5; // G
            data[2 * hw + idx] = (px[0] as f32 / 255.0 - 0.5) / 0.5; // R
        }
    }

    let input = NdTensor::<f32, 4>::from_data([1, 3, rec_h as usize, rec_w as usize], data);
    let out = rec_model
        .run_one(input.into(), None)
        .map_err(|e| format!("PP-OCRv4 rec inference error: {e}"))?;
    let out_tensor: NdTensor<f32, 3> = out
        .try_into()
        .map_err(|e| format!("PP-OCRv4 rec output shape error: {e}"))?;

    let [_b, t_len, c_len] = out_tensor.shape();
    let flat = out_tensor.to_vec();
    let mut step_slices: Vec<&[f32]> = Vec::with_capacity(t_len);
    for t in 0..t_len {
        let start = t * c_len;
        step_slices.push(&flat[start..start + c_len]);
    }
    Ok(ctc_decode_logits(&step_slices))
}

// ── Detection (`ch_PP-OCRv4_det_infer.onnx`) ─────────────────────────────────

fn pad_rgb_edge(src: &RgbImage, pad: u32) -> RgbImage {
    let (sw, sh) = src.dimensions();
    let ow = sw + pad * 2;
    let oh = sh + pad * 2;
    let mut out = RgbImage::new(ow, oh);
    for oy in 0..oh {
        let sy = oy.saturating_sub(pad).min(sh - 1);
        for ox in 0..ow {
            let sx = ox.saturating_sub(pad).min(sw - 1);
            out.put_pixel(ox, oy, *src.get_pixel(sx, sy));
        }
    }
    out
}

fn round_up_32(v: u32) -> u32 {
    let rem = v % 32;
    if rem == 0 {
        v.max(32)
    } else {
        (v + (32 - rem)).max(32)
    }
}

fn detect_text_boxes(det_model: &Model, rgb: &RgbImage) -> Result<Vec<(u32, u32, u32, u32)>, String> {
    let (orig_w, orig_h) = rgb.dimensions();
    if orig_w == 0 || orig_h == 0 {
        return Ok(Vec::new());
    }

    // Upscale tiny HUD strips so DBNet++ has crisp glyph features
    let scale_factor: f32 = if orig_h < 64 {
        2.0
    } else if orig_w > 960 || orig_h > 960 {
        960.0 / (orig_w.max(orig_h) as f32)
    } else {
        1.0
    };

    let work_w = ((orig_w as f32 * scale_factor).round() as u32).max(1);
    let work_h = ((orig_h as f32 * scale_factor).round() as u32).max(1);
    let scaled = if (scale_factor - 1.0).abs() > 0.01 {
        resize(rgb, work_w, work_h, FilterType::CatmullRom)
    } else {
        rgb.clone()
    };

    let border: u32 = 16;
    let padded_work = pad_rgb_edge(&scaled, border);
    let (pw0, ph0) = padded_work.dimensions();
    let det_w = round_up_32(pw0).min(960);
    let det_h = round_up_32(ph0).min(960);
    let det_img = if det_w != pw0 || det_h != ph0 {
        resize(&padded_work, det_w, det_h, FilterType::Triangle)
    } else {
        padded_work
    };

    let hw = (det_h as usize) * (det_w as usize);
    let mut data = vec![0.0f32; 3 * hw];
    // PaddleOCR DBNet ImageNet normalization in BGR order
    const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
    const STD: [f32; 3] = [0.229, 0.224, 0.225];
    for y in 0..det_h {
        let row = (y as usize) * (det_w as usize);
        for x in 0..det_w {
            let px = det_img.get_pixel(x, y);
            let idx = row + (x as usize);
            data[idx] = (px[2] as f32 / 255.0 - MEAN[0]) / STD[0]; // B
            data[hw + idx] = (px[1] as f32 / 255.0 - MEAN[1]) / STD[1]; // G
            data[2 * hw + idx] = (px[0] as f32 / 255.0 - MEAN[2]) / STD[2]; // R
        }
    }

    let input = NdTensor::<f32, 4>::from_data([1, 3, det_h as usize, det_w as usize], data);
    let out = det_model
        .run_one(input.into(), None)
        .map_err(|e| format!("PP-OCRv4 det inference error: {e}"))?;
    let prob_tensor: NdTensor<f32, 4> = out
        .try_into()
        .map_err(|e| format!("PP-OCRv4 det output shape error: {e}"))?;

    let [_b, _c, map_h, map_w] = prob_tensor.shape();
    let probs = prob_tensor.to_vec();

    // 4-connected components on prob >= 0.30
    let mut visited = vec![false; map_h * map_w];
    let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
    let mut boxes: Vec<(u32, u32, u32, u32)> = Vec::new();

    let sx_to_pw = (pw0 as f32) / (map_w as f32);
    let sy_to_ph = (ph0 as f32) / (map_h as f32);

    for sy in 0..map_h {
        for sx in 0..map_w {
            let start_idx = sy * map_w + sx;
            if visited[start_idx] || probs[start_idx] < 0.30 {
                continue;
            }
            visited[start_idx] = true;
            queue.push_back((sx, sy));

            let mut min_x = sx;
            let mut max_x = sx;
            let mut min_y = sy;
            let mut max_y = sy;
            let mut area = 0usize;
            let mut prob_sum = 0.0f32;

            while let Some((cx, cy)) = queue.pop_front() {
                let cidx = cy * map_w + cx;
                area += 1;
                prob_sum += probs[cidx];
                if cx < min_x {
                    min_x = cx;
                }
                if cx > max_x {
                    max_x = cx;
                }
                if cy < min_y {
                    min_y = cy;
                }
                if cy > max_y {
                    max_y = cy;
                }

                const DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
                for (dx, dy) in DIRS {
                    let nx = cx as isize + dx;
                    let ny = cy as isize + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < map_w && (ny as usize) < map_h {
                        let ux = nx as usize;
                        let uy = ny as usize;
                        let nidx = uy * map_w + ux;
                        if !visited[nidx] && probs[nidx] >= 0.30 {
                            visited[nidx] = true;
                            queue.push_back((ux, uy));
                        }
                    }
                }
            }

            let mean_prob = prob_sum / (area.max(1) as f32);
            if area < 12 || mean_prob < 0.48 {
                continue;
            }

            // Map back from det map -> padded_work -> original rgb coordinates with DBNet unclip expansion
            let bw = ((max_x - min_x + 1) as f32) * sx_to_pw;
            let bh = ((max_y - min_y + 1) as f32) * sy_to_ph;
            let unclip_y = (bh * 0.28).max(3.5);
            let unclip_x = (bh * 0.24).max(4.5);

            let x0_pw = ((min_x as f32) * sx_to_pw - unclip_x).max(0.0);
            let y0_pw = ((min_y as f32) * sy_to_ph - unclip_y).max(0.0);
            let x1_pw = (((max_x + 1) as f32) * sx_to_pw + unclip_x).min(pw0 as f32);
            let y1_pw = (((max_y + 1) as f32) * sy_to_ph + unclip_y).min(ph0 as f32);

            let x0 = (((x0_pw - border as f32) / scale_factor).floor().max(0.0) as u32)
                .min(orig_w.saturating_sub(1));
            let y0 = (((y0_pw - border as f32) / scale_factor).floor().max(0.0) as u32)
                .min(orig_h.saturating_sub(1));
            let x1 = (((x1_pw - border as f32) / scale_factor).ceil().max(0.0) as u32)
                .min(orig_w);
            let y1 = (((y1_pw - border as f32) / scale_factor).ceil().max(0.0) as u32)
                .min(orig_h);

            if x1 > x0 + 2 && y1 > y0 + 2 && bw > 2.0 && bh > 2.0 {
                boxes.push((x0, y0, x1 - x0, y1 - y0));
            }
        }
    }

    Ok(boxes)
}

fn run_det_and_rec(engine: &PpOcrEngine, rgb: &RgbImage) -> Result<String, String> {
    let boxes = detect_text_boxes(&engine.det_model, rgb)?;
    if boxes.is_empty() {
        let (text, _conf) = recognize_crop_rgb(&engine.rec_model, rgb)?;
        return Ok(text);
    }

    // Group boxes into horizontal lines (boxes whose vertical centers are within 0.55 * min_h)
    struct BoxWord {
        x: u32,
        y: u32,
        h: u32,
        text: String,
    }

    let mut words: Vec<BoxWord> = Vec::with_capacity(boxes.len());
    for (x, y, w, h) in boxes {
        let crop = crop_imm(rgb, x, y, w, h).to_image();
        let (text, conf) = recognize_crop_rgb(&engine.rec_model, &crop)?;
        if !text.is_empty() && conf >= 0.25 {
            words.push(BoxWord { x, y, h, text });
        }
    }

    if words.is_empty() {
        let (text, _conf) = recognize_crop_rgb(&engine.rec_model, rgb)?;
        return Ok(text);
    }

    words.sort_by_key(|w| (w.y, w.x));
    let mut lines: Vec<Vec<BoxWord>> = Vec::new();
    for word in words {
        let w_cy = word.y as f32 + (word.h as f32) * 0.5;
        let target_idx = lines.iter().position(|line| {
            let ref_w = &line[0];
            let l_cy = ref_w.y as f32 + (ref_w.h as f32) * 0.5;
            let tol = (word.h.min(ref_w.h) as f32) * 0.65;
            (w_cy - l_cy).abs() <= tol.max(6.0)
        });
        if let Some(idx) = target_idx {
            lines[idx].push(word);
        } else {
            lines.push(vec![word]);
        }
    }

    let mut out_lines = Vec::with_capacity(lines.len());
    for mut line in lines {
        line.sort_by_key(|w| w.x);
        let joined = line
            .into_iter()
            .map(|w| w.text)
            .collect::<Vec<_>>()
            .join(" ");
        if !joined.trim().is_empty() {
            out_lines.push(joined);
        }
    }

    Ok(out_lines.join("\n"))
}

// ── Public Entrypoints ───────────────────────────────────────────────────────

fn rgba_to_rgb_image(rgba: &[u8], w: u32, h: u32) -> Result<RgbImage, String> {
    let required = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    if w == 0 || h == 0 || rgba.len() < required {
        return Err("Invalid RGBA buffer for PP-OCRv4".to_string());
    }
    let mut rgb = RgbImage::new(w, h);
    for y in 0..h {
        let row = (y as usize) * (w as usize);
        for x in 0..w {
            let idx = (row + (x as usize)) * 4;
            rgb.put_pixel(x, y, Rgb([rgba[idx], rgba[idx + 1], rgba[idx + 2]]));
        }
    }
    Ok(rgb)
}

fn bgra_to_rgb_image(bgra: &[u8], w: u32, h: u32) -> Result<RgbImage, String> {
    let required = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    if w == 0 || h == 0 || bgra.len() < required {
        return Err("Invalid BGRA buffer for PP-OCRv4".to_string());
    }
    let mut rgb = RgbImage::new(w, h);
    for y in 0..h {
        let row = (y as usize) * (w as usize);
        for x in 0..w {
            let idx = (row + (x as usize)) * 4;
            rgb.put_pixel(x, y, Rgb([bgra[idx + 2], bgra[idx + 1], bgra[idx]]));
        }
    }
    Ok(rgb)
}

/// Fast single-line direct recognition (`en_PP-OCRv4_rec_infer.onnx`) — skips text detection
/// for maximum accuracy & ~5–12ms latency on tight single-line HUD crops like `$15,481`.
pub fn run_scene_ocr_single_line_rgba(rgba: &[u8], w: u32, h: u32) -> Result<String, String> {
    ensure_engine_loaded()?;
    let rgb = rgba_to_rgb_image(rgba, w, h)?;
    let guard = engine_cache().lock().map_err(|e| e.to_string())?;
    let engine = guard
        .as_ref()
        .ok_or_else(|| "PP-OCRv4 engine unavailable".to_string())?;
    let (text, _conf) = engine.recognize_single_line(&rgb)?;
    Ok(text)
}

/// Full DBNet++ text detection (`ch_PP-OCRv4_det_infer.onnx`) + SVTR-LCNet recognition
/// (`en_PP-OCRv4_rec_infer.onnx`) for multi-line Balance Feed, Gear HUD, or looser boxes.
pub fn run_scene_ocr_rgba(rgba: &[u8], w: u32, h: u32) -> Result<String, String> {
    ensure_engine_loaded()?;
    let rgb = rgba_to_rgb_image(rgba, w, h)?;
    let guard = engine_cache().lock().map_err(|e| e.to_string())?;
    let engine = guard
        .as_ref()
        .ok_or_else(|| "PP-OCRv4 engine unavailable".to_string())?;
    engine.detect_and_recognize(&rgb)
}

pub fn run_scene_ocr_grayscale_bgra(bgra: &[u8], w: u32, h: u32) -> Result<String, String> {
    ensure_engine_loaded()?;
    let rgb = bgra_to_rgb_image(bgra, w, h)?;
    let guard = engine_cache().lock().map_err(|e| e.to_string())?;
    let engine = guard
        .as_ref()
        .ok_or_else(|| "PP-OCRv4 engine unavailable".to_string())?;
    if h <= 140 {
        let (text, _conf) = engine.recognize_single_line(&rgb)?;
        if !text.is_empty() {
            return Ok(text);
        }
    }
    engine.detect_and_recognize(&rgb)
}

/// Detect text bounding boxes + recognized strings inside an RGBA image using DBNet++ + PP-OCRv4.
/// Used by Auto-Calibrate to smart-snap HUD ROIs on ultrawide / non-16:9 displays.
pub fn detect_text_boxes_with_text_rgba(
    rgba: &[u8],
    w: u32,
    h: u32,
) -> Result<Vec<(u32, u32, u32, u32, String)>, String> {
    ensure_engine_loaded()?;
    let rgb = rgba_to_rgb_image(rgba, w, h)?;
    let guard = engine_cache().lock().map_err(|e| e.to_string())?;
    let engine = guard
        .as_ref()
        .ok_or_else(|| "PP-OCRv4 engine unavailable".to_string())?;
    let boxes = detect_text_boxes(&engine.det_model, &rgb)?;
    let mut results = Vec::with_capacity(boxes.len());
    for (bx, by, bw, bh) in boxes {
        let crop = crop_imm(&rgb, bx, by, bw, bh).to_image();
        if let Ok((text, conf)) = recognize_crop_rgb(&engine.rec_model, &crop) {
            if !text.trim().is_empty() && conf >= 0.25 {
                results.push((bx, by, bw, bh, text));
            }
        }
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ocr_engine_mode_parsing() {
        assert_eq!(OcrEngineMode::from_str("windows"), OcrEngineMode::Windows);
        assert_eq!(OcrEngineMode::from_str(""), OcrEngineMode::Windows);
        assert_eq!(OcrEngineMode::from_str("scene_text"), OcrEngineMode::SceneText);
        assert_eq!(OcrEngineMode::from_str("ppocrv4"), OcrEngineMode::SceneText);
        assert_eq!(OcrEngineMode::from_str("rapidocr"), OcrEngineMode::SceneText);
        assert_eq!(OcrEngineMode::from_str("hybrid"), OcrEngineMode::Hybrid);
    }

    #[test]
    fn test_ctc_decode_en_dict_dollar_amount() {
        let idx_of = |ch: char| -> usize {
            EN_DICT.iter().position(|&c| c == ch).unwrap() + 1
        };
        // Simulate "$15,481" with repeated frames and CTC blanks (0)
        let seq = [
            0,
            idx_of('$'),
            idx_of('$'),
            0,
            idx_of('1'),
            idx_of('5'),
            idx_of('5'),
            idx_of(','),
            0,
            idx_of('4'),
            idx_of('8'),
            idx_of('1'),
            0,
        ];
        let mut rows: Vec<Vec<f32>> = Vec::new();
        for &cls in &seq {
            let mut row = vec![0.01f32; 97];
            row[cls] = 0.98;
            rows.push(row);
        }
        let refs: Vec<&[f32]> = rows.iter().map(|r| r.as_slice()).collect();
        let (decoded, conf) = ctc_decode_logits(&refs);
        assert_eq!(decoded, "$15,481");
        assert!(conf > 0.95);
    }

    #[test]
    fn test_optional_ppocrv4_real_model_inference_on_wardogs_screenshot() {
        let det_path = Path::new(
            r"C:\Users\koref\.gemini\antigravity\brain\f6b921fe-e3f6-498f-af6b-d2d4c52fdfda\scratch\ch_PP-OCRv4_det_infer.onnx",
        );
        let rec_path = Path::new(
            r"C:\Users\koref\.gemini\antigravity\brain\f6b921fe-e3f6-498f-af6b-d2d4c52fdfda\scratch\en_PP-OCRv4_rec_infer.onnx",
        );
        let shot_path = Path::new(
            r"C:\Users\koref\.gemini\antigravity\brain\f6b921fe-e3f6-498f-af6b-d2d4c52fdfda\.user_uploaded\media_1796449434129_52638eeb.jpg",
        );
        if !det_path.exists() || !rec_path.exists() || !shot_path.exists() {
            return;
        }

        let engine = PpOcrEngine::from_files(det_path, rec_path)
            .expect("PP-OCRv4 models should load cleanly in rten");
        let img = image::open(shot_path).expect("screenshot should open").to_rgb8();
        let (w, h) = img.dimensions();

        // Crop top-right bankroll ($15,481) area in this 16:9 screenshot
        let bx = (w as f32 * 0.875).round() as u32;
        let by = (h as f32 * 0.012).round() as u32;
        let bw = (w as f32 * 0.068).round() as u32;
        let bh = (h as f32 * 0.042).round() as u32;
        let bankroll_crop = crop_imm(&img, bx, by, bw, bh).to_image();

        let t0 = std::time::Instant::now();
        let (rec_text, rec_conf) = engine
            .recognize_single_line(&bankroll_crop)
            .expect("direct rec should succeed");
        let rec_ms = t0.elapsed().as_millis();

        let t1 = std::time::Instant::now();
        let det_rec_text = engine
            .detect_and_recognize(&bankroll_crop)
            .expect("det+rec should succeed");
        let det_rec_ms = t1.elapsed().as_millis();

        println!(
            "[PP-OCRv4 live test] direct_rec='{rec_text}' (conf={rec_conf:.2}, {rec_ms}ms) | det+rec='{det_rec_text}' ({det_rec_ms}ms)"
        );

        let parsed_direct = crate::capture::parse_bankroll_strict(&rec_text);
        let parsed_det = crate::capture::parse_bankroll_strict(&det_rec_text);
        assert!(
            parsed_direct == Some(15481) || parsed_det == Some(15481),
            "Expected PP-OCRv4 to read $15,481, got direct='{rec_text}' det+rec='{det_rec_text}'"
        );
    }
}
