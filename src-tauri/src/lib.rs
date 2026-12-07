pub mod analytics;
pub mod capture;
pub mod catalog;
pub mod db;
pub mod discord_rpc;
pub mod tracker;

use analytics::AnalyticsReport;
use capture::{
    GameWindowInfo, GearStabilityFilter, LoadoutScanResult, MonitorInfo, MonitorScreenshot,
    OcrTestResult, StabilityFilter,
};
use catalog::CatalogStatus;
use db::queries::{SessionDetail, SessionSummary};
use db::{
    AppSettings, CatalogItem, Database, KitItemEntry, KitPreset, OcrConfig, RewardRates, RoiRect,
    UnlockGoal,
};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tracker::{LiveStateSnapshot, TrackerEngine};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayState {
    pub visible: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppDataSummary {
    pub db_path: String,
    pub catalog_count: i64,
    pub preset_count: i64,
    pub session_count: i64,
    pub life_count: i64,
    pub event_count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HotkeyStatus {
    pub toggle_overlay_ok: bool,
    pub toggle_lock_ok: bool,
    pub respawn_ok: bool,
    pub toggle_overlay_error: Option<String>,
    pub toggle_lock_error: Option<String>,
    pub respawn_error: Option<String>,
}

pub struct AppState {
    pub db: Mutex<Database>,
    pub tracker: Mutex<TrackerEngine>,
    pub capture_stop: Mutex<Option<Arc<AtomicBool>>>,
    pub watcher_stop: Arc<AtomicBool>,
    pub steam_players_cache: Mutex<Option<(std::time::Instant, catalog::metaforge::SteamPlayersSnapshot)>>,
    pub discord_rpc: discord_rpc::DiscordRpcManager,
    pub hotkey_status: Mutex<HotkeyStatus>,
}

fn emit_live_state(app: &AppHandle, snap: &LiveStateSnapshot) {
    let _ = app.emit("economy:state", snap);
    if let Some(st) = app.try_state::<AppState>() {
        st.discord_rpc.update_from_snapshot(snap);
    }
}

// ── Catalog Commands ─────────────────────────────────────────────────────────

#[tauri::command]
async fn sync_catalog(force: bool, state: State<'_, AppState>) -> Result<CatalogStatus, String> {
    if !force {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let status = catalog::get_catalog_status(&db)?;
        if status.item_count > 0 && status.game_build.is_some() {
            // Still allow remote check only if forced; otherwise return cached immediately
            return Ok(status);
        }
    }

    let (game_build, items, reward_rates, mf_bundle) =
        catalog::sync_catalog_from_remote(force).await?;
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    db.save_reward_rates(&reward_rates)?;
    catalog::metaforge::store_metaforge_bundle(&db, &mf_bundle)?;
    catalog::store_synced_catalog(&mut db, &game_build, &items)
}

#[tauri::command]
fn get_metaforge_bundle(
    state: State<'_, AppState>,
) -> Result<catalog::metaforge::MetaForgeBundle, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    Ok(catalog::metaforge::load_metaforge_bundle(&db))
}

#[tauri::command]
async fn get_steam_players(
    state: State<'_, AppState>,
) -> Result<catalog::metaforge::SteamPlayersSnapshot, String> {
    let cached = {
        let guard = state.steam_players_cache.lock().map_err(|e| e.to_string())?;
        guard.clone()
    };

    if let Some((ts, snap)) = &cached {
        if ts.elapsed() < Duration::from_secs(300) {
            return Ok(snap.clone());
        }
    }

    match catalog::metaforge::fetch_steam_players().await {
        Ok(fresh) => {
            if let Ok(mut guard) = state.steam_players_cache.lock() {
                *guard = Some((std::time::Instant::now(), fresh.clone()));
            }
            Ok(fresh)
        }
        Err(err) => {
            if let Some((_, stale)) = cached {
                Ok(stale)
            } else {
                Err(err)
            }
        }
    }
}

#[tauri::command]
fn get_reward_rates(state: State<'_, AppState>) -> Result<RewardRates, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    Ok(db.get_reward_rates())
}

// ── Unlock Goal Commands ─────────────────────────────────────────────────────

#[tauri::command]
fn list_goals(state: State<'_, AppState>) -> Result<Vec<UnlockGoal>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    Ok(db.list_goals())
}

#[tauri::command]
fn save_goal(
    goal: UnlockGoal,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<UnlockGoal>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let goals = db.save_goal(goal)?;
    if let Ok(tracker) = state.tracker.lock() {
        let snap = tracker.snapshot(&db);
        emit_live_state(&app, &snap);
    }
    Ok(goals)
}

#[tauri::command]
fn delete_goal(
    id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<UnlockGoal>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let goals = db.delete_goal(&id)?;
    if let Ok(tracker) = state.tracker.lock() {
        let snap = tracker.snapshot(&db);
        emit_live_state(&app, &snap);
    }
    Ok(goals)
}

#[tauri::command]
fn set_active_goal(
    id: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<UnlockGoal>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let goals = db.set_active_goal(id.as_deref())?;
    if let Ok(tracker) = state.tracker.lock() {
        let snap = tracker.snapshot(&db);
        emit_live_state(&app, &snap);
    }
    Ok(goals)
}

#[tauri::command]
fn get_catalog_status(state: State<'_, AppState>) -> Result<CatalogStatus, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    catalog::get_catalog_status(&db)
}

#[tauri::command]
fn search_catalog_items(
    query: Option<String>,
    category: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<CatalogItem>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.search_catalog_items(query.as_deref(), category.as_deref(), limit.unwrap_or(150))
}

// ── Kit Preset Commands ──────────────────────────────────────────────────────

#[tauri::command]
fn list_kit_presets(state: State<'_, AppState>) -> Result<Vec<KitPreset>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_kit_presets()
}

#[tauri::command]
fn save_kit_preset(
    id: Option<String>,
    name: String,
    role: Option<String>,
    hotkey_slot: Option<i32>,
    items: Vec<KitItemEntry>,
    state: State<'_, AppState>,
) -> Result<KitPreset, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.save_kit_preset(id, name, role, hotkey_slot, items)
}

#[tauri::command]
fn delete_kit_preset(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_kit_preset(&id)
}

// ── Live Tracker Commands ────────────────────────────────────────────────────

#[tauri::command]
fn get_live_state(state: State<'_, AppState>) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    Ok(tracker.snapshot(&db))
}

#[tauri::command]
fn start_session(
    initial_bankroll: Option<i64>,
    map_name: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.start_session(&db, initial_bankroll, map_name)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn end_session(app: AppHandle, state: State<'_, AppState>) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.end_session(&db)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn start_new_match(
    map_name: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.start_new_match(&db, map_name)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn start_new_life(
    kit_preset_id: Option<String>,
    deduct_kit_cost: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.start_new_life(&db, kit_preset_id, deduct_kit_cost)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn end_current_life(
    died: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.end_current_life(&db, died)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn record_manual_delta(
    delta: i64,
    event_type: String,
    note: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.record_manual_delta(&db, delta, &event_type, note)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn select_kit_preset(
    preset_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.select_kit_preset(&db, &preset_id)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn increment_life_stat(
    stat: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.increment_life_stat(&db, &stat)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

// ── Capture & OCR Commands ───────────────────────────────────────────────────

#[tauri::command]
fn list_monitors() -> Vec<MonitorInfo> {
    capture::list_monitors()
}

#[tauri::command]
fn detect_game_window(state: State<'_, AppState>) -> GameWindowInfo {
    let info = capture::detect_wardogs_window();
    if let Ok(mut tracker) = state.tracker.lock() {
        tracker.wardogs_detected = info.running;
    }
    info
}

#[tauri::command]
fn capture_monitor_screenshot(monitor_index: usize) -> Result<MonitorScreenshot, String> {
    capture::capture_monitor_preview_base64(monitor_index)
}

#[tauri::command]
fn get_scene_ocr_status() -> capture::SceneOcrStatus {
    capture::scene_ocr::get_status()
}

#[tauri::command]
async fn download_scene_ocr_models(app: AppHandle) -> Result<capture::SceneOcrStatus, String> {
    let mut pending = capture::scene_ocr::get_status();
    if !pending.models_ready {
        pending.downloading = true;
        let _ = app.emit("scene-ocr:status", &pending);
    }
    let res = capture::scene_ocr::download_models().await;
    let latest = capture::scene_ocr::get_status();
    let _ = app.emit("scene-ocr:status", &latest);
    res
}

fn spawn_scene_ocr_auto_download(app: AppHandle) {
    if capture::scene_ocr::get_status().models_ready {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut pending = capture::scene_ocr::get_status();
        if !pending.models_ready {
            pending.downloading = true;
            let _ = app.emit("scene-ocr:status", &pending);
        }
        let _ = capture::scene_ocr::download_models().await;
        let latest = capture::scene_ocr::get_status();
        let _ = app.emit("scene-ocr:status", &latest);
    });
}

#[tauri::command]
async fn auto_calibrate_hud(
    monitor_index: Option<usize>,
    png_base64: Option<String>,
    invert_for_light_text: bool,
    ocr_engine: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<capture::AutoCalibrateResult, String> {
    let (catalog, saved_engine, saved_monitor_index) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let cfg = db.get_ocr_config();
        (
            db.list_all_catalog_items().unwrap_or_default(),
            cfg.ocr_engine,
            cfg.monitor_index,
        )
    };

    let mode = capture::OcrEngineMode::from_str(
        ocr_engine.as_deref().unwrap_or(&saved_engine),
    );
    let mut models_auto_downloaded = false;
    if matches!(mode, capture::OcrEngineMode::SceneText | capture::OcrEngineMode::Hybrid)
        && !capture::scene_ocr::get_status().models_ready
    {
        let mut pending = capture::scene_ocr::get_status();
        pending.downloading = true;
        let _ = app.emit("scene-ocr:status", &pending);
        if capture::scene_ocr::download_models().await.is_ok() {
            models_auto_downloaded = true;
        }
        let latest = capture::scene_ocr::get_status();
        let _ = app.emit("scene-ocr:status", &latest);
    }

    let req_mon = monitor_index.unwrap_or(saved_monitor_index);
    tokio::task::spawn_blocking(move || {
        if let Some(b64) = png_base64.filter(|s| !s.trim().is_empty()) {
            capture::auto_calibrate_png_base64(
                &b64,
                req_mon,
                invert_for_light_text,
                &catalog,
                mode,
                models_auto_downloaded,
            )
        } else {
            capture::auto_calibrate_monitor(
                monitor_index.or(Some(saved_monitor_index)),
                invert_for_light_text,
                &catalog,
                mode,
                models_auto_downloaded,
            )
        }
    })
    .await
    .map_err(|e| format!("Auto-calibration task failed: {e}"))?
}

#[tauri::command]
fn test_ocr_roi(
    roi: RoiRect,
    invert_for_light_text: bool,
    ocr_engine: Option<String>,
    state: State<'_, AppState>,
) -> Result<OcrTestResult, String> {
    let (catalog, saved_engine) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        (
            db.list_all_catalog_items().unwrap_or_default(),
            db.get_ocr_config().ocr_engine,
        )
    };
    let mode = capture::OcrEngineMode::from_str(
        ocr_engine.as_deref().unwrap_or(&saved_engine),
    );
    capture::test_ocr_on_roi_with_engine(&roi, invert_for_light_text, &catalog, mode)
}

#[tauri::command]
fn test_ocr_image_roi(
    png_base64: String,
    roi: RoiRect,
    invert_for_light_text: bool,
    ocr_engine: Option<String>,
    state: State<'_, AppState>,
) -> Result<OcrTestResult, String> {
    let (catalog, saved_engine) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        (
            db.list_all_catalog_items().unwrap_or_default(),
            db.get_ocr_config().ocr_engine,
        )
    };
    let mode = capture::OcrEngineMode::from_str(
        ocr_engine.as_deref().unwrap_or(&saved_engine),
    );
    capture::test_ocr_on_png_base64_with_engine(
        &png_base64,
        &roi,
        invert_for_light_text,
        &catalog,
        mode,
    )
}

#[tauri::command]
fn scan_loadout_screen(state: State<'_, AppState>) -> Result<LoadoutScanResult, String> {
    let (cfg, catalog) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        (
            db.get_ocr_config(),
            db.list_all_catalog_items().unwrap_or_default(),
        )
    };
    capture::scan_loadout_roi(
        cfg.loadout_roi.as_ref(),
        cfg.monitor_index,
        cfg.invert_for_light_text,
        &catalog,
    )
}

#[tauri::command]
fn scan_loadout_image(
    image_base64: String,
    state: State<'_, AppState>,
) -> Result<LoadoutScanResult, String> {
    let (cfg, catalog) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        (
            db.get_ocr_config(),
            db.list_all_catalog_items().unwrap_or_default(),
        )
    };
    capture::scan_loadout_image_base64(&image_base64, cfg.invert_for_light_text, &catalog)
}

#[tauri::command]
fn save_ocr_config(
    config: OcrConfig,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let has_any_roi = config.cash_roi.is_some()
        || config.cash_feed_roi.is_some()
        || config.gear_hud_roi.is_some();
    let mode = capture::OcrEngineMode::from_str(&config.ocr_engine);
    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.save_ocr_config(&config)?;
    }

    if matches!(mode, capture::OcrEngineMode::SceneText | capture::OcrEngineMode::Hybrid)
        && !capture::scene_ocr::get_status().models_ready
    {
        spawn_scene_ocr_auto_download(app.clone());
    }

    let was_running = state
        .tracker
        .lock()
        .map(|t| t.capture_running)
        .unwrap_or(false);
    if was_running {
        if has_any_roi {
            let _ = start_live_capture_inner(&app);
        } else {
            let _ = stop_live_capture_inner(&app);
        }
    }
    Ok(())
}

#[tauri::command]
fn get_ocr_config(state: State<'_, AppState>) -> Result<OcrConfig, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    Ok(db.get_ocr_config())
}

fn start_live_capture_inner(app: &AppHandle) -> Result<LiveStateSnapshot, String> {
    let state = app.state::<AppState>();
    let (cfg, catalog_items, initial_pause_when_unfocused) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        (
            db.get_ocr_config(),
            db.list_all_catalog_items().unwrap_or_default(),
            db.get_app_settings().pause_ocr_when_unfocused,
        )
    };

    let cash_roi = cfg.cash_roi.clone();
    let cash_feed_roi = cfg.cash_feed_roi.clone();
    let gear_hud_roi = cfg.gear_hud_roi.clone();
    if cash_roi.is_none() && cash_feed_roi.is_none() && gear_hud_roi.is_none() {
        return Err(
            "Please calibrate the Cash HUD, Balance Feed, or Active Gear HUD region in the Calibrator tab first."
                .to_string(),
        );
    }

    // Stop any previous worker
    if let Ok(mut guard) = state.capture_stop.lock() {
        if let Some(prev) = guard.take() {
            prev.store(true, Ordering::SeqCst);
        }
        let stop_flag = Arc::new(AtomicBool::new(false));
        *guard = Some(stop_flag.clone());

        let app_clone = app.clone();
        let poll_ms = cfg.poll_interval_ms.clamp(200, 5000);
        let invert = cfg.invert_for_light_text;
        let stability_ticks = cfg.stability_ticks.max(1);
        let engine_mode = capture::OcrEngineMode::from_str(&cfg.ocr_engine);

        std::thread::spawn(move || {
            let mut cash_filter = StabilityFilter::new(stability_ticks);
            let mut gear_filter = GearStabilityFilter::new(stability_ticks);
            let mut feed_diff = capture::FeedDiffTracker::new();
            let mut tick_count: u64 = 0;
            let mut wardogs_running = false;
            let mut pause_when_unfocused = initial_pause_when_unfocused;

            while !stop_flag.load(Ordering::SeqCst) {
                tick_count += 1;

                // Periodically check if WARDOGS window is running (~every 4 ticks)
                if tick_count == 1 || tick_count % 4 == 0 {
                    let gw = capture::detect_wardogs_window();
                    wardogs_running = gw.running;
                    if let Some(st) = app_clone.try_state::<AppState>() {
                        if let Ok(db) = st.db.lock() {
                            pause_when_unfocused = db.get_app_settings().pause_ocr_when_unfocused;
                            if let Ok(mut tr) = st.tracker.lock() {
                                if tr.wardogs_detected != gw.running {
                                    tr.wardogs_detected = gw.running;
                                    let snap = tr.snapshot(&db);
                                    emit_live_state(&app_clone, &snap);
                                }
                            }
                        }
                    }
                }

                // Pause OCR cleanly when WARDOGS is running in the background (Alt-Tab)
                if pause_when_unfocused && wardogs_running && !capture::is_wardogs_foreground() {
                    cash_filter.reset();
                    gear_filter.reset();
                    std::thread::sleep(Duration::from_millis(poll_ms));
                    continue;
                }

                // 1. Active gear HUD (weapon / vehicle)
                if let Some(ref roi) = gear_hud_roi {
                    if let Ok(rgba) =
                        capture::capture_rect_rgba(roi.x, roi.y, roi.width, roi.height)
                    {
                        let (parsed_gear, _) = capture::ocr_hud_gear_with_engine(
                            &rgba,
                            roi.width,
                            roi.height,
                            invert,
                            &catalog_items,
                            engine_mode,
                        );
                        if let Some(confirmed_gear) = gear_filter.push(parsed_gear) {
                            if let Some(st) = app_clone.try_state::<AppState>() {
                                if let (Ok(db), Ok(mut tr)) = (st.db.lock(), st.tracker.lock()) {
                                    if let Ok(Some(snap)) = tr.apply_ocr_gear(&db, confirmed_gear) {
                                        emit_live_state(&app_clone, &snap);
                                    }
                                }
                            }
                        }
                    }
                }

                // 2. Balance change feed (e.g. VEHICLE REFUELLING -$20, REVIVE +$200)
                if let Some(ref roi) = cash_feed_roi {
                    if let Ok(rgba) =
                        capture::capture_rect_rgba(roi.x, roi.y, roi.width, roi.height)
                    {
                        let (entries, _) = capture::ocr_cash_feed_with_engine(
                            &rgba,
                            roi.width,
                            roi.height,
                            invert,
                            engine_mode,
                        );
                        let new_entries = feed_diff.diff(&entries);
                        if let Some(st) = app_clone.try_state::<AppState>() {
                            if let (Ok(db), Ok(mut tr)) = (st.db.lock(), st.tracker.lock()) {
                                if let Ok(Some(snap)) =
                                    tr.ingest_ocr_feed(&db, new_entries, entries)
                                {
                                    emit_live_state(&app_clone, &snap);
                                }
                            }
                        }
                    }
                }

                // 3. Bankroll HUD — consensus / scene-text / hybrid (fuses with pending feed + gear)
                if let Some(ref roi) = cash_roi {
                    if let Ok(rgba) =
                        capture::capture_rect_rgba(roi.x, roi.y, roi.width, roi.height)
                    {
                        let (parsed, raw_text) = capture::ocr_bankroll_with_engine(
                            &rgba,
                            roi.width,
                            roi.height,
                            invert,
                            engine_mode,
                        );
                        if let Some(confirmed_cash) = cash_filter.push(parsed) {
                            if let Some(st) = app_clone.try_state::<AppState>() {
                                if let (Ok(db), Ok(mut tr)) = (st.db.lock(), st.tracker.lock()) {
                                    if let Ok(Some(snap)) = tr.apply_ocr_bankroll(
                                        &db,
                                        confirmed_cash,
                                        raw_text.clone(),
                                    ) {
                                        emit_live_state(&app_clone, &snap);
                                    }
                                }
                            }
                        }
                    }
                }

                std::thread::sleep(Duration::from_millis(poll_ms));
            }
        });
    }

    let snap = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
        tracker.capture_running = true;
        tracker.snapshot(&db)
    };
    emit_live_state(app, &snap);
    Ok(snap)
}

fn stop_live_capture_inner(app: &AppHandle) -> Result<LiveStateSnapshot, String> {
    let state = app.state::<AppState>();
    if let Ok(mut guard) = state.capture_stop.lock() {
        if let Some(flag) = guard.take() {
            flag.store(true, Ordering::SeqCst);
        }
    }
    let snap = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
        tracker.capture_running = false;
        tracker.snapshot(&db)
    };
    emit_live_state(app, &snap);
    Ok(snap)
}

#[tauri::command]
fn start_live_capture(app: AppHandle) -> Result<LiveStateSnapshot, String> {
    start_live_capture_inner(&app)
}

#[tauri::command]
fn stop_live_capture(app: AppHandle) -> Result<LiveStateSnapshot, String> {
    stop_live_capture_inner(&app)
}

// ── Overlay Window Commands ──────────────────────────────────────────────────

fn apply_overlay_visibility(app: &AppHandle, visible: bool, locked: bool) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("overlay") {
        let _ = win.set_ignore_cursor_events(locked);
        if visible {
            win.show().map_err(|e| e.to_string())?;
        } else {
            win.hide().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn do_toggle_overlay(app: &AppHandle) -> Result<OverlayState, String> {
    let state = app.state::<AppState>();
    let (visible, locked, snap) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
        tracker.overlay_visible = !tracker.overlay_visible;
        (tracker.overlay_visible, tracker.overlay_locked, tracker.snapshot(&db))
    };
    apply_overlay_visibility(app, visible, locked)?;
    emit_live_state(app, &snap);
    Ok(OverlayState { visible, locked })
}

fn do_set_overlay_locked(app: &AppHandle, locked: bool) -> Result<OverlayState, String> {
    let state = app.state::<AppState>();
    let (visible, snap) = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
        tracker.overlay_locked = locked;
        (tracker.overlay_visible, tracker.snapshot(&db))
    };
    if let Some(win) = app.get_webview_window("overlay") {
        let _ = win.set_ignore_cursor_events(locked);
    }
    emit_live_state(app, &snap);
    Ok(OverlayState { visible, locked })
}

#[tauri::command]
fn toggle_overlay(app: AppHandle) -> Result<OverlayState, String> {
    do_toggle_overlay(&app)
}

#[tauri::command]
fn set_overlay_locked(locked: bool, app: AppHandle) -> Result<OverlayState, String> {
    do_set_overlay_locked(&app, locked)
}

#[tauri::command]
fn get_overlay_state(state: State<'_, AppState>) -> Result<OverlayState, String> {
    let tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    Ok(OverlayState {
        visible: tracker.overlay_visible,
        locked: tracker.overlay_locked,
    })
}

#[tauri::command]
async fn open_in_app_browser(
    app: AppHandle,
    url: String,
    title: Option<String>,
) -> Result<(), String> {
    let parsed = tauri::Url::parse(&url).map_err(|e| format!("Invalid URL: {e}"))?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("Only http:// and https:// URLs are supported".to_string());
    }

    let window_title = title
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .map(|t| format!("WARDOGS Browser — {t}"))
        .unwrap_or_else(|| {
            format!(
                "WARDOGS Browser — {}",
                parsed.host_str().unwrap_or("Web")
            )
        });

    if let Some(win) = app.get_webview_window("inapp-browser") {
        let _ = win.navigate(parsed);
        let _ = win.set_title(&window_title);
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    tauri::WebviewWindowBuilder::new(
        &app,
        "inapp-browser",
        tauri::WebviewUrl::External(parsed),
    )
    .title(&window_title)
    .inner_size(1200.0, 820.0)
    .min_inner_size(640.0, 480.0)
    .background_color(tauri::window::Color(9, 13, 26, 255))
    .focused(true)
    .center()
    .build()
    .map_err(|e| format!("Failed to open in-app browser: {e}"))?;

    Ok(())
}

// ── Analytics & History Commands ─────────────────────────────────────────────

#[tauri::command]
fn get_analytics(
    include_demo: bool,
    days: Option<i64>,
    state: State<'_, AppState>,
) -> Result<AnalyticsReport, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    analytics::compute_analytics(&db, include_demo, days)
}

#[tauri::command]
fn get_session_history(
    include_demo: bool,
    state: State<'_, AppState>,
) -> Result<Vec<SessionSummary>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.list_session_summaries(include_demo)
}

#[tauri::command]
fn get_session_detail(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<SessionDetail, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_session_detail(&session_id)
}

#[tauri::command]
fn reclassify_cash_event(
    event_id: String,
    new_type: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.reclassify_cash_event(&event_id, &new_type)?;
    if let Ok(tracker) = state.tracker.lock() {
        let snap = tracker.snapshot(&db);
        emit_live_state(&app, &snap);
    }
    Ok(())
}

#[tauri::command]
fn delete_cash_event(
    event_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.delete_cash_event(&db, &event_id)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn delete_life(life_id: String, state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_life(&life_id)
}

#[tauri::command]
fn seed_demo_data(state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.seed_demo_data()
}

#[tauri::command]
fn clear_demo_data(state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.clear_demo_data()
}

#[tauri::command]
fn respawn(app: AppHandle, state: State<'_, AppState>) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.respawn(&db)?;
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn wipe_all_tracking_data(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveStateSnapshot, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.wipe_all_tracking_data()?;
    let mut tracker = state.tracker.lock().map_err(|e| e.to_string())?;
    let snap = tracker.reset_after_wipe(&db);
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn has_demo_data(state: State<'_, AppState>) -> Result<bool, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.has_demo_data()
}

// ── Settings & Data Export Commands ──────────────────────────────────────────

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

#[tauri::command]
fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    Ok(db.get_app_settings())
}

#[tauri::command]
fn get_hotkey_status(state: State<'_, AppState>) -> Result<HotkeyStatus, String> {
    let guard = state.hotkey_status.lock().map_err(|e| e.to_string())?;
    Ok(guard.clone())
}

#[tauri::command]
fn save_app_settings(
    mut settings: AppSettings,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    settings.overlay_opacity = settings.overlay_opacity.clamp(0.5, 1.0);
    if settings.hotkey_toggle_overlay.trim().is_empty() {
        settings.hotkey_toggle_overlay = AppSettings::default().hotkey_toggle_overlay;
    }
    if settings.hotkey_toggle_lock.trim().is_empty() {
        settings.hotkey_toggle_lock = AppSettings::default().hotkey_toggle_lock;
    }
    if settings.hotkey_respawn.trim().is_empty() {
        settings.hotkey_respawn = AppSettings::default().hotkey_respawn;
    }

    let (sc_ov, norm_ov) = parse_shortcut_str(&settings.hotkey_toggle_overlay)?;
    let (sc_lk, norm_lk) = parse_shortcut_str(&settings.hotkey_toggle_lock)?;
    let (sc_rs, norm_rs) = parse_shortcut_str(&settings.hotkey_respawn)?;
    if sc_ov == sc_lk || sc_ov == sc_rs || sc_lk == sc_rs {
        return Err("Global hotkeys must be unique — two actions cannot share the same shortcut.".to_string());
    }
    settings.hotkey_toggle_overlay = norm_ov;
    settings.hotkey_toggle_lock = norm_lk;
    settings.hotkey_respawn = norm_rs;

    let hotkeys_changed = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let prev = db.get_app_settings();
        let changed = prev.hotkey_toggle_overlay != settings.hotkey_toggle_overlay
            || prev.hotkey_toggle_lock != settings.hotkey_toggle_lock
            || prev.hotkey_respawn != settings.hotkey_respawn;
        db.save_app_settings(&settings)?;
        changed
    };

    let needs_reregister = hotkeys_changed
        || state
            .hotkey_status
            .lock()
            .map(|s| !s.toggle_overlay_ok || !s.toggle_lock_ok || !s.respawn_ok)
            .unwrap_or(true);
    if needs_reregister {
        let _ = register_global_hotkeys_from_settings(&app, &settings);
    }

    state.discord_rpc.set_enabled(settings.discord_rpc_enabled);
    let _ = app.emit("settings:updated", &settings);
    Ok(settings)
}

#[tauri::command]
fn reset_overlay_position(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    if let Some(win) = app.get_webview_window("overlay") {
        let _ = win.set_position(tauri::PhysicalPosition::new(24, 24));
    }
    let settings = {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        let mut s = db.get_app_settings();
        s.overlay_x = None;
        s.overlay_y = None;
        db.save_app_settings(&s)?;
        s
    };
    let _ = app.emit("settings:updated", &settings);
    Ok(settings)
}

#[tauri::command]
fn get_app_data_summary(state: State<'_, AppState>) -> Result<AppDataSummary, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let catalog_count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM catalog_items", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let preset_count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM kit_presets", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let session_count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let life_count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM lives", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let event_count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM cash_events", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;

    Ok(AppDataSummary {
        db_path: Database::default_db_path().to_string_lossy().to_string(),
        catalog_count,
        preset_count,
        session_count,
        life_count,
        event_count,
    })
}

#[tauri::command]
fn export_data_json(state: State<'_, AppState>) -> Result<String, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let app_settings = db.get_app_settings();
    let goals = db.list_goals();
    let kit_presets = db.list_kit_presets()?;
    let session_summaries = db.list_session_summaries(true)?;
    let sessions: Vec<_> = session_summaries.into_iter().map(|s| s.session).collect();
    let lives = db.list_lives(true, None)?;
    let mut events = Vec::new();
    for s in &sessions {
        let mut sess_events = db.list_events_for_session(&s.id)?;
        events.append(&mut sess_events);
    }

    let payload = serde_json::json!({
        "exported_at": chrono::Utc::now().to_rfc3339(),
        "app_settings": app_settings,
        "goals": goals,
        "kit_presets": kit_presets,
        "sessions": sessions,
        "lives": lives,
        "events": events,
    });

    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

#[tauri::command]
fn export_lives_csv(include_demo: bool, state: State<'_, AppState>) -> Result<String, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let lives = db.list_lives(include_demo, None)?;

    let mut out = String::from(
        "started_at,ended_at,kit_name,duration_sec,upfront_cost,resupply_cost,vehicle_cost,total_cost,gross_earnings,net_profit,kills,assists,revives,deaths\r\n",
    );
    for life in lives {
        let ended = life.ended_at.as_deref().unwrap_or("");
        let row = format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
            csv_escape(&life.started_at),
            csv_escape(ended),
            csv_escape(&life.kit_name),
            life.duration_sec,
            life.upfront_cost,
            life.resupply_cost,
            life.vehicle_cost,
            life.total_cost(),
            life.gross_earnings,
            life.net_profit(),
            life.kills,
            life.assists,
            life.revives,
            life.deaths,
        );
        out.push_str(&row);
    }
    Ok(out)
}

// ── Global Hotkeys Setup ─────────────────────────────────────────────────────

pub fn parse_shortcut_str(raw: &str) -> Result<(Shortcut, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Hotkey cannot be empty.".to_string());
    }

    let mut mods = Modifiers::empty();
    let mut key_token: Option<&str> = None;

    for part in trimmed.split('+') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmdorctrl" | "commandorcontrol" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            "alt" | "option" => mods |= Modifiers::ALT,
            "super" | "win" | "meta" | "cmd" | "command" => mods |= Modifiers::SUPER,
            _ => {
                if key_token.is_some() {
                    return Err(format!("Multiple keys in shortcut '{raw}'"));
                }
                key_token = Some(p);
            }
        }
    }

    let raw_key = key_token.ok_or_else(|| format!("Shortcut '{raw}' is missing a main key."))?;
    let upper = raw_key.to_ascii_uppercase();
    let (code, canonical_key, allow_bare): (Code, String, bool) = match upper.as_str() {
        "A" | "KEYA" => (Code::KeyA, "A".into(), false),
        "B" | "KEYB" => (Code::KeyB, "B".into(), false),
        "C" | "KEYC" => (Code::KeyC, "C".into(), false),
        "D" | "KEYD" => (Code::KeyD, "D".into(), false),
        "E" | "KEYE" => (Code::KeyE, "E".into(), false),
        "F" | "KEYF" => (Code::KeyF, "F".into(), false),
        "G" | "KEYG" => (Code::KeyG, "G".into(), false),
        "H" | "KEYH" => (Code::KeyH, "H".into(), false),
        "I" | "KEYI" => (Code::KeyI, "I".into(), false),
        "J" | "KEYJ" => (Code::KeyJ, "J".into(), false),
        "K" | "KEYK" => (Code::KeyK, "K".into(), false),
        "L" | "KEYL" => (Code::KeyL, "L".into(), false),
        "M" | "KEYM" => (Code::KeyM, "M".into(), false),
        "N" | "KEYN" => (Code::KeyN, "N".into(), false),
        "O" | "KEYO" => (Code::KeyO, "O".into(), false),
        "P" | "KEYP" => (Code::KeyP, "P".into(), false),
        "Q" | "KEYQ" => (Code::KeyQ, "Q".into(), false),
        "R" | "KEYR" => (Code::KeyR, "R".into(), false),
        "S" | "KEYS" => (Code::KeyS, "S".into(), false),
        "T" | "KEYT" => (Code::KeyT, "T".into(), false),
        "U" | "KEYU" => (Code::KeyU, "U".into(), false),
        "V" | "KEYV" => (Code::KeyV, "V".into(), false),
        "W" | "KEYW" => (Code::KeyW, "W".into(), false),
        "X" | "KEYX" => (Code::KeyX, "X".into(), false),
        "Y" | "KEYY" => (Code::KeyY, "Y".into(), false),
        "Z" | "KEYZ" => (Code::KeyZ, "Z".into(), false),
        "0" | "DIGIT0" => (Code::Digit0, "0".into(), false),
        "1" | "DIGIT1" => (Code::Digit1, "1".into(), false),
        "2" | "DIGIT2" => (Code::Digit2, "2".into(), false),
        "3" | "DIGIT3" => (Code::Digit3, "3".into(), false),
        "4" | "DIGIT4" => (Code::Digit4, "4".into(), false),
        "5" | "DIGIT5" => (Code::Digit5, "5".into(), false),
        "6" | "DIGIT6" => (Code::Digit6, "6".into(), false),
        "7" | "DIGIT7" => (Code::Digit7, "7".into(), false),
        "8" | "DIGIT8" => (Code::Digit8, "8".into(), false),
        "9" | "DIGIT9" => (Code::Digit9, "9".into(), false),
        "F1" => (Code::F1, "F1".into(), true),
        "F2" => (Code::F2, "F2".into(), true),
        "F3" => (Code::F3, "F3".into(), true),
        "F4" => (Code::F4, "F4".into(), true),
        "F5" => (Code::F5, "F5".into(), true),
        "F6" => (Code::F6, "F6".into(), true),
        "F7" => (Code::F7, "F7".into(), true),
        "F8" => (Code::F8, "F8".into(), true),
        "F9" => (Code::F9, "F9".into(), true),
        "F10" => (Code::F10, "F10".into(), true),
        "F11" => (Code::F11, "F11".into(), true),
        "F12" => (Code::F12, "F12".into(), true),
        "NUMPAD0" => (Code::Numpad0, "Numpad0".into(), true),
        "NUMPAD1" => (Code::Numpad1, "Numpad1".into(), true),
        "NUMPAD2" => (Code::Numpad2, "Numpad2".into(), true),
        "NUMPAD3" => (Code::Numpad3, "Numpad3".into(), true),
        "NUMPAD4" => (Code::Numpad4, "Numpad4".into(), true),
        "NUMPAD5" => (Code::Numpad5, "Numpad5".into(), true),
        "NUMPAD6" => (Code::Numpad6, "Numpad6".into(), true),
        "NUMPAD7" => (Code::Numpad7, "Numpad7".into(), true),
        "NUMPAD8" => (Code::Numpad8, "Numpad8".into(), true),
        "NUMPAD9" => (Code::Numpad9, "Numpad9".into(), true),
        "INSERT" | "INS" => (Code::Insert, "Insert".into(), true),
        "DELETE" | "DEL" => (Code::Delete, "Delete".into(), true),
        "HOME" => (Code::Home, "Home".into(), true),
        "END" => (Code::End, "End".into(), true),
        "PAGEUP" | "PGUP" => (Code::PageUp, "PageUp".into(), true),
        "PAGEDOWN" | "PGDN" => (Code::PageDown, "PageDown".into(), true),
        "PAUSE" => (Code::Pause, "Pause".into(), true),
        "BACKQUOTE" | "`" => (Code::Backquote, "Backquote".into(), false),
        "MINUS" | "-" => (Code::Minus, "Minus".into(), false),
        "EQUAL" | "=" => (Code::Equal, "Equal".into(), false),
        "BRACKETLEFT" | "[" => (Code::BracketLeft, "BracketLeft".into(), false),
        "BRACKETRIGHT" | "]" => (Code::BracketRight, "BracketRight".into(), false),
        "BACKSLASH" | "\\" => (Code::Backslash, "Backslash".into(), false),
        "SEMICOLON" | ";" => (Code::Semicolon, "Semicolon".into(), false),
        "QUOTE" | "'" => (Code::Quote, "Quote".into(), false),
        "COMMA" | "," => (Code::Comma, "Comma".into(), false),
        "PERIOD" | "." => (Code::Period, "Period".into(), false),
        "SLASH" | "/" => (Code::Slash, "Slash".into(), false),
        "SPACE" => (Code::Space, "Space".into(), false),
        "TAB" => (Code::Tab, "Tab".into(), false),
        _ => return Err(format!("Unsupported hotkey '{raw_key}'.")),
    };

    if mods.is_empty() && !allow_bare {
        return Err(format!(
            "Add a modifier (Ctrl, Alt, or Shift) with '{canonical_key}', or use an F1–F12 / Numpad / Navigation key."
        ));
    }

    let mut parts: Vec<&str> = Vec::new();
    if mods.contains(Modifiers::CONTROL) {
        parts.push("Ctrl");
    }
    if mods.contains(Modifiers::ALT) {
        parts.push("Alt");
    }
    if mods.contains(Modifiers::SHIFT) {
        parts.push("Shift");
    }
    if mods.contains(Modifiers::SUPER) {
        parts.push("Super");
    }
    parts.push(&canonical_key);
    let canonical = parts.join("+");

    let opt_mods = if mods.is_empty() { None } else { Some(mods) };
    Ok((Shortcut::new(opt_mods, code), canonical))
}

fn register_global_hotkeys_from_settings(
    app: &AppHandle,
    settings: &AppSettings,
) -> HotkeyStatus {
    let defaults = AppSettings::default();
    let sc_ov = parse_shortcut_str(&settings.hotkey_toggle_overlay)
        .or_else(|_| parse_shortcut_str(&defaults.hotkey_toggle_overlay))
        .ok()
        .map(|(s, _)| s);
    let sc_lk = parse_shortcut_str(&settings.hotkey_toggle_lock)
        .or_else(|_| parse_shortcut_str(&defaults.hotkey_toggle_lock))
        .ok()
        .map(|(s, _)| s);
    let sc_rs = parse_shortcut_str(&settings.hotkey_respawn)
        .or_else(|_| parse_shortcut_str(&defaults.hotkey_respawn))
        .ok()
        .map(|(s, _)| s);

    let _ = app.global_shortcut().unregister_all();

    let mut status = HotkeyStatus::default();
    let entries: [(&'static str, Option<Shortcut>); 3] = [
        ("toggle_overlay", sc_ov),
        ("toggle_lock", sc_lk),
        ("respawn", sc_rs),
    ];

    for (action, sc_opt) in entries {
        let Some(sc) = sc_opt else {
            let msg = Some("Invalid shortcut format".to_string());
            match action {
                "toggle_overlay" => status.toggle_overlay_error = msg,
                "toggle_lock" => status.toggle_lock_error = msg,
                "respawn" => status.respawn_error = msg,
                _ => {}
            }
            continue;
        };

        let action_name = action;
        let reg_res = app
            .global_shortcut()
            .on_shortcut(sc, move |app_handle, _shortcut, event| {
                if event.state != ShortcutState::Pressed {
                    return;
                }
                match action_name {
                    "toggle_overlay" => {
                        let _ = do_toggle_overlay(app_handle);
                    }
                    "toggle_lock" => {
                        let next_locked = {
                            let st = app_handle.state::<AppState>();
                            st.tracker
                                .lock()
                                .map(|t| !t.overlay_locked)
                                .unwrap_or(true)
                        };
                        let _ = do_set_overlay_locked(app_handle, next_locked);
                    }
                    "respawn" => {
                        let snap_opt = {
                            let st = app_handle.state::<AppState>();
                            let res = if let (Ok(db), Ok(mut tr)) = (st.db.lock(), st.tracker.lock())
                            {
                                tr.respawn(&db).ok()
                            } else {
                                None
                            };
                            res
                        };
                        if let Some(snap) = snap_opt {
                            emit_live_state(app_handle, &snap);
                        }
                    }
                    _ => {}
                }
            });

        match reg_res {
            Ok(()) => match action {
                "toggle_overlay" => status.toggle_overlay_ok = true,
                "toggle_lock" => status.toggle_lock_ok = true,
                "respawn" => status.respawn_ok = true,
                _ => {}
            },
            Err(e) => {
                let msg = Some(format!("In use by another app or unavailable ({e})"));
                match action {
                    "toggle_overlay" => status.toggle_overlay_error = msg,
                    "toggle_lock" => status.toggle_lock_error = msg,
                    "respawn" => status.respawn_error = msg,
                    _ => {}
                }
            }
        }
    }

    if let Some(st) = app.try_state::<AppState>() {
        if let Ok(mut guard) = st.hotkey_status.lock() {
            *guard = status.clone();
        }
    }
    let _ = app.emit("hotkeys:status", &status);
    status
}

// ── Entrypoint ───────────────────────────────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let database = Database::open_default().expect("Failed to initialize SQLite database");
    let initial_discord_rpc = database.get_app_settings().discord_rpc_enabled;
    let watcher_stop = Arc::new(AtomicBool::new(false));
    let app_state = AppState {
        db: Mutex::new(database),
        tracker: Mutex::new(TrackerEngine::new()),
        capture_stop: Mutex::new(None),
        watcher_stop: watcher_stop.clone(),
        steam_players_cache: Mutex::new(None),
        discord_rpc: discord_rpc::DiscordRpcManager::start(initial_discord_rpc),
        hotkey_status: Mutex::new(HotkeyStatus::default()),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(app_state)
        .setup(|app| {
            let (settings, ocr_cfg) = app
                .state::<AppState>()
                .db
                .lock()
                .map(|db| (db.get_app_settings(), db.get_ocr_config()))
                .unwrap_or_default();

            // Ensure overlay starts click-through and restores saved position
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.set_ignore_cursor_events(true);
                if let (Some(x), Some(y)) = (settings.overlay_x, settings.overlay_y) {
                    let _ = overlay.set_position(tauri::PhysicalPosition::new(x, y));
                }

                let overlay_app_handle = app.handle().clone();
                overlay.on_window_event(move |event| {
                    if let WindowEvent::Moved(pos) = event {
                        let st = overlay_app_handle.state::<AppState>();
                        let unlocked = st
                            .tracker
                            .lock()
                            .map(|t| !t.overlay_locked)
                            .unwrap_or(false);
                        if !unlocked {
                            return;
                        }
                        if let Ok(db) = st.db.lock() {
                            let mut current = db.get_app_settings();
                            let changed_enough = match (current.overlay_x, current.overlay_y) {
                                (Some(ox), Some(oy)) => {
                                    (pos.x - ox).abs() >= 4 || (pos.y - oy).abs() >= 4
                                }
                                _ => true,
                            };
                            if changed_enough {
                                current.overlay_x = Some(pos.x);
                                current.overlay_y = Some(pos.y);
                                let _ = db.save_app_settings(&current);
                            }
                        };
                    }
                });
            }

            // Destroy all secondary windows & exit cleanly when main window closes
            let app_handle = app.handle().clone();
            if let Some(main_win) = app.get_webview_window("main") {
                main_win.on_window_event(move |event| {
                    if matches!(
                        event,
                        WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed
                    ) {
                        let st = app_handle.state::<AppState>();
                        st.watcher_stop.store(true, Ordering::SeqCst);
                        st.discord_rpc.shutdown();
                        if let Ok(mut stop_guard) = st.capture_stop.lock() {
                            if let Some(flag) = stop_guard.take() {
                                flag.store(true, Ordering::SeqCst);
                            }
                        }
                        for (label, win) in app_handle.webview_windows() {
                            if label != "main" {
                                let _ = win.destroy();
                            }
                        }
                        app_handle.exit(0);
                    }
                });
            }

            let _ = register_global_hotkeys_from_settings(app.handle(), &settings);

            // Auto-download PP-OCRv4 models in background on first launch when selected
            let initial_engine = capture::OcrEngineMode::from_str(&ocr_cfg.ocr_engine);
            if matches!(
                initial_engine,
                capture::OcrEngineMode::SceneText | capture::OcrEngineMode::Hybrid
            ) && !capture::scene_ocr::get_status().models_ready
            {
                spawn_scene_ocr_auto_download(app.handle().clone());
            }

            // Background WARDOGS process watcher: keeps sidebar LIVE badge accurate
            // and honors `auto_start_with_game` when WARDOGS launches/exits.
            let watcher_handle = app.handle().clone();
            let watcher_stop_flag = app.state::<AppState>().watcher_stop.clone();
            std::thread::spawn(move || {
                let mut was_running = false;
                let mut first_tick = true;
                let mut auto_started_by_watcher = false;

                while !watcher_stop_flag.load(Ordering::SeqCst) {
                    let gw = capture::detect_wardogs_window();
                    let running_now = gw.running;

                    let mut should_auto_start = false;
                    let mut should_auto_stop = false;

                    if let Some(st) = watcher_handle.try_state::<AppState>() {
                        if let (Ok(db), Ok(mut tr)) = (st.db.lock(), st.tracker.lock()) {
                            if tr.wardogs_detected != running_now {
                                tr.wardogs_detected = running_now;
                                let snap = tr.snapshot(&db);
                                drop(tr);
                                drop(db);
                                emit_live_state(&watcher_handle, &snap);
                            }
                        }
                        if let (Ok(db), Ok(tr)) = (st.db.lock(), st.tracker.lock()) {
                            let cfg = db.get_ocr_config();
                            let has_roi = cfg.cash_roi.is_some()
                                || cfg.cash_feed_roi.is_some()
                                || cfg.gear_hud_roi.is_some();
                            if running_now && (!was_running || first_tick) {
                                if cfg.auto_start_with_game && !tr.capture_running && has_roi {
                                    should_auto_start = true;
                                }
                            } else if !running_now && was_running {
                                if auto_started_by_watcher && tr.capture_running {
                                    should_auto_stop = true;
                                }
                            }
                        }
                    }

                    if should_auto_start {
                        if start_live_capture_inner(&watcher_handle).is_ok() {
                            auto_started_by_watcher = true;
                        }
                    } else if should_auto_stop {
                        let _ = stop_live_capture_inner(&watcher_handle);
                        auto_started_by_watcher = false;
                    }

                    was_running = running_now;
                    first_tick = false;

                    for _ in 0..30 {
                        if watcher_stop_flag.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sync_catalog,
            get_catalog_status,
            get_metaforge_bundle,
            get_steam_players,
            get_reward_rates,
            list_goals,
            save_goal,
            delete_goal,
            set_active_goal,
            search_catalog_items,
            list_kit_presets,
            save_kit_preset,
            delete_kit_preset,
            get_live_state,
            start_session,
            end_session,
            start_new_match,
            start_new_life,
            end_current_life,
            respawn,
            record_manual_delta,
            select_kit_preset,
            increment_life_stat,
            list_monitors,
            detect_game_window,
            capture_monitor_screenshot,
            test_ocr_roi,
            test_ocr_image_roi,
            get_scene_ocr_status,
            download_scene_ocr_models,
            auto_calibrate_hud,
            scan_loadout_screen,
            scan_loadout_image,
            save_ocr_config,
            get_ocr_config,
            start_live_capture,
            stop_live_capture,
            toggle_overlay,
            set_overlay_locked,
            get_overlay_state,
            open_in_app_browser,
            get_analytics,
            get_session_history,
            get_session_detail,
            reclassify_cash_event,
            delete_cash_event,
            delete_life,
            seed_demo_data,
            clear_demo_data,
            has_demo_data,
            wipe_all_tracking_data,
            get_app_settings,
            save_app_settings,
            get_hotkey_status,
            reset_overlay_position,
            get_app_data_summary,
            export_data_json,
            export_lives_csv,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WARDOGS Economy Tracker");
}

#[cfg(test)]
mod hotkey_tests {
    use super::*;

    #[test]
    fn test_parse_shortcut_str_valid_and_invalid() {
        let (sc1, norm1) = parse_shortcut_str("ctrl+shift+o").unwrap();
        assert_eq!(norm1, "Ctrl+Shift+O");
        let (sc2, norm2) = parse_shortcut_str("Shift+Control+KeyO").unwrap();
        assert_eq!(norm2, "Ctrl+Shift+O");
        assert_eq!(sc1, sc2);

        let (_sc3, norm3) = parse_shortcut_str("f9").unwrap();
        assert_eq!(norm3, "F9");

        let (_sc4, norm4) = parse_shortcut_str("Alt+F8").unwrap();
        assert_eq!(norm4, "Alt+F8");

        // Bare letter without modifier must be rejected so typing in-game isn't hijacked
        assert!(parse_shortcut_str("W").is_err());
        assert!(parse_shortcut_str("1").is_err());
        assert!(parse_shortcut_str("").is_err());
    }
}
