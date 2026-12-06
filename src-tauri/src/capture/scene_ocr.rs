use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use image::imageops::{resize, FilterType};
use image::{Rgba, RgbaImage};
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;
use serde::{Deserialize, Serialize};

use crate::catalog::metaforge::APP_USER_AGENT;
use crate::db::Database;

pub const DETECTION_MODEL_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx";
pub const RECOGNITION_MODEL_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx";
pub const DETECTION_FILENAME: &str = "text-detection.onnx";
pub const RECOGNITION_FILENAME: &str = "text-recognition.onnx";
const MIN_VALID_MODEL_BYTES: u64 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrEngineMode {
    Windows,
    SceneText,
    Hybrid,
}

impl OcrEngineMode {
    pub fn from_str(raw: &str) -> Self {
        match raw.trim().to_lowercase().as_str() {
            "scene_text" | "scene-text" | "ocrs" | "neural" => Self::SceneText,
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
}

static ENGINE_CACHE: OnceLock<Mutex<Option<OcrEngine>>> = OnceLock::new();

fn engine_cache() -> &'static Mutex<Option<OcrEngine>> {
    ENGINE_CACHE.get_or_init(|| Mutex::new(None))
}

pub fn models_dir() -> PathBuf {
    let db_path = Database::default_db_path();
    db_path
        .parent()
        .map(|p| p.join("models"))
        .unwrap_or_else(|| PathBuf::from("models"))
}

fn file_size_if_exists(path: &PathBuf) -> u64 {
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
        total_download_mb: 12.2,
        engine_loaded,
    }
}

async fn download_model_atomic(
    client: &reqwest::Client,
    url: &str,
    dest: &PathBuf,
) -> Result<(), String> {
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed downloading {url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Model server returned HTTP {} for {url}", resp.status()));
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

    // Warm up the pure-Rust rten/ocrs engine immediately in memory
    tokio::task::spawn_blocking(ensure_engine_loaded)
        .await
        .map_err(|e| format!("Model init task panicked: {e}"))??;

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
            "Embedded Scene-Text OCR models are not downloaded yet. Click 'Download Neural Models (12.2 MB)' in Settings or OCR Calibrator."
                .to_string(),
        );
    }

    let det_model = Model::load_file(&det_path)
        .map_err(|e| format!("Failed to load text-detection.onnx: {e}"))?;
    let rec_model = Model::load_file(&rec_path)
        .map_err(|e| format!("Failed to load text-recognition.onnx: {e}"))?;

    let params = OcrEngineParams {
        detection_model: Some(det_model),
        recognition_model: Some(rec_model),
        ..Default::default()
    };
    let engine = OcrEngine::new(params)
        .map_err(|e| format!("Failed to initialize Scene-Text OCR engine: {e}"))?;

    let mut guard = engine_cache().lock().map_err(|e| e.to_string())?;
    *guard = Some(engine);
    Ok(())
}

/// Prepare a color-preserving RGB crop for neural scene-text OCR:
/// - Upscales tiny HUD strips (h < 48) by 2x using Catmull-Rom bicubic filtering
/// - Adds a 16px edge-replicated border so text detection never clips leading `$` or trailing digits
pub fn prepare_color_rgb_crop(rgba: &[u8], w: u32, h: u32) -> Option<(Vec<u8>, u32, u32)> {
    let required = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    if w == 0 || h == 0 || rgba.len() < required {
        return None;
    }

    let src = RgbaImage::from_raw(w, h, rgba[..required].to_vec())
        .unwrap_or_else(|| RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 255])));

    let scale: u32 = if h < 48 { 2 } else { 1 };
    let sw = w.saturating_mul(scale);
    let sh = h.saturating_mul(scale);
    let upscaled = if scale > 1 {
        resize(&src, sw, sh, FilterType::CatmullRom)
    } else {
        src
    };

    let pad: u32 = 16;
    let out_w = sw + pad * 2;
    let out_h = sh + pad * 2;
    let mut rgb = vec![0u8; (out_w as usize) * (out_h as usize) * 3];

    for oy in 0..out_h {
        let sy = oy.saturating_sub(pad).min(sh - 1);
        for ox in 0..out_w {
            let sx = ox.saturating_sub(pad).min(sw - 1);
            let px = upscaled.get_pixel(sx, sy);
            let idx = ((oy as usize) * (out_w as usize) + (ox as usize)) * 3;
            rgb[idx] = px[0];
            rgb[idx + 1] = px[1];
            rgb[idx + 2] = px[2];
        }
    }

    Some((rgb, out_w, out_h))
}

fn run_engine_on_rgb(rgb: &[u8], w: u32, h: u32) -> Result<String, String> {
    ensure_engine_loaded()?;
    let guard = engine_cache().lock().map_err(|e| e.to_string())?;
    let engine = guard
        .as_ref()
        .ok_or_else(|| "Scene-Text OCR engine unavailable".to_string())?;

    let img_source = ImageSource::from_bytes(rgb, (w, h))
        .map_err(|e| format!("Scene-Text image source error: {e}"))?;
    let ocr_input = engine
        .prepare_input(img_source)
        .map_err(|e| format!("Scene-Text input prepare error: {e}"))?;
    let text = engine
        .get_text(&ocr_input)
        .map_err(|e| format!("Scene-Text inference error: {e}"))?;
    Ok(text)
}

pub fn run_scene_ocr_rgba(rgba: &[u8], w: u32, h: u32) -> Result<String, String> {
    let (rgb, out_w, out_h) = prepare_color_rgb_crop(rgba, w, h)
        .ok_or_else(|| "Invalid RGBA buffer for Scene-Text OCR".to_string())?;
    run_engine_on_rgb(&rgb, out_w, out_h)
}

pub fn run_scene_ocr_grayscale_bgra(bgra: &[u8], w: u32, h: u32) -> Result<String, String> {
    let required = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    if w == 0 || h == 0 || bgra.len() < required {
        return Err("Invalid BGRA buffer for Scene-Text OCR".to_string());
    }
    let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
    for px in bgra[..required].chunks_exact(4) {
        rgb.push(px[2]);
        rgb.push(px[1]);
        rgb.push(px[0]);
    }
    run_engine_on_rgb(&rgb, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ocr_engine_mode_parsing() {
        assert_eq!(OcrEngineMode::from_str("windows"), OcrEngineMode::Windows);
        assert_eq!(OcrEngineMode::from_str(""), OcrEngineMode::Windows);
        assert_eq!(OcrEngineMode::from_str("scene_text"), OcrEngineMode::SceneText);
        assert_eq!(OcrEngineMode::from_str("ocrs"), OcrEngineMode::SceneText);
        assert_eq!(OcrEngineMode::from_str("hybrid"), OcrEngineMode::Hybrid);
    }

    #[test]
    fn test_prepare_color_rgb_crop_upscales_and_pads_small_hud_box() {
        let w = 100u32;
        let h = 24u32;
        let rgba = vec![180u8; (w * h * 4) as usize];
        let (rgb, out_w, out_h) = prepare_color_rgb_crop(&rgba, w, h).expect("should prepare");
        // h=24 < 48 => 2x upscale (200x48) + 16px border on each side => 232x80
        assert_eq!(out_w, 232);
        assert_eq!(out_h, 80);
        assert_eq!(rgb.len(), (232 * 80 * 3) as usize);
        assert_eq!(rgb[0], 180);
    }
}
