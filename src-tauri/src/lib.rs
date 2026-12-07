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

pub struct AppState {
    pub db: Mutex<Database>,
    pub tracker: Mutex<TrackerEngine>,
    pub capture_stop: Mutex<Option<Arc<AtomicBool>>>,
    pub steam_players_cache: Mutex<Option<(std::time::Instant, catalog::metaforge::SteamPlayersSnapshot)>>,
    pub discord_rpc: discord_rpc::DiscordRpcManager,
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
async fn download_scene_ocr_models() -> Result<capture::SceneOcrStatus, String> {
    capture::scene_ocr::download_models().await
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
fn save_ocr_config(config: OcrConfig, state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.save_ocr_config(&config)
}

#[tauri::command]
fn get_ocr_config(state: State<'_, AppState>) -> Result<OcrConfig, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    Ok(db.get_ocr_config())
}

#[tauri::command]
fn start_live_capture(app: AppHandle, state: State<'_, AppState>) -> Result<LiveStateSnapshot, String> {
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
    emit_live_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn stop_live_capture(app: AppHandle, state: State<'_, AppState>) -> Result<LiveStateSnapshot, String> {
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
    emit_live_state(&app, &snap);
    Ok(snap)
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
fn save_app_settings(
    mut settings: AppSettings,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    settings.overlay_opacity = settings.overlay_opacity.clamp(0.5, 1.0);
    {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        db.save_app_settings(&settings)?;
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

fn register_global_hotkeys(app: &AppHandle) {
    let mods = Modifiers::CONTROL | Modifiers::SHIFT;

    let shortcuts: Vec<(Shortcut, &'static str)> = vec![
        (Shortcut::new(Some(mods), Code::KeyO), "toggle_overlay"),
        (Shortcut::new(Some(mods), Code::KeyL), "toggle_lock"),
        (Shortcut::new(Some(mods), Code::KeyN), "respawn"),
    ];

    for (sc, action) in shortcuts {
        let action_name = action;
        let _ = app.global_shortcut().on_shortcut(sc, move |app_handle, _shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            match action_name {
                "toggle_overlay" => {
                    let _ = do_toggle_overlay(app_handle);
                }
                "toggle_lock" => {
                    let st = app_handle.state::<AppState>();
                    let next_locked = st
                        .tracker
                        .lock()
                        .map(|t| !t.overlay_locked)
                        .unwrap_or(true);
                    let _ = do_set_overlay_locked(app_handle, next_locked);
                }
                "respawn" => {
                    let st = app_handle.state::<AppState>();
                    if let (Ok(db), Ok(mut tr)) = (st.db.lock(), st.tracker.lock()) {
                        if let Ok(snap) = tr.respawn(&db) {
                            emit_live_state(app_handle, &snap);
                        }
                    };
                }
                _ => {}
            }
        });
    }
}

// ── Entrypoint ───────────────────────────────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let database = Database::open_default().expect("Failed to initialize SQLite database");
    let initial_discord_rpc = database.get_app_settings().discord_rpc_enabled;
    let app_state = AppState {
        db: Mutex::new(database),
        tracker: Mutex::new(TrackerEngine::new()),
        capture_stop: Mutex::new(None),
        steam_players_cache: Mutex::new(None),
        discord_rpc: discord_rpc::DiscordRpcManager::start(initial_discord_rpc),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(app_state)
        .setup(|app| {
            let settings = app
                .state::<AppState>()
                .db
                .lock()
                .map(|db| db.get_app_settings())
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

            register_global_hotkeys(app.handle());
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
            reset_overlay_position,
            get_app_data_summary,
            export_data_json,
            export_lives_csv,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WARDOGS Economy Tracker");
}
