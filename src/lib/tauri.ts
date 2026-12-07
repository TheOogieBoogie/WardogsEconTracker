import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AnalyticsReport,
  AppDataSummary,
  AppSettings,
  AutoCalibrateResult,
  CatalogItem,
  CatalogStatus,
  GameWindowInfo,
  HotkeyStatus,
  KitItemEntry,
  KitPreset,
  LiveStateSnapshot,
  LoadoutScanResult,
  MetaForgeBundle,
  MonitorInfo,
  MonitorScreenshot,
  OcrConfig,
  OcrTestResult,
  OverlayState,
  RewardRates,
  RoiRect,
  SceneOcrStatus,
  SessionDetail,
  SessionSummary,
  SteamPlayersSnapshot,
  UnlockGoal,
} from "../types/economy";

export const api = {
  // Catalog & MetaForge
  syncCatalog: (force = false) => invoke<CatalogStatus>("sync_catalog", { force }),
  getCatalogStatus: () => invoke<CatalogStatus>("get_catalog_status"),
  getMetaForgeBundle: () => invoke<MetaForgeBundle>("get_metaforge_bundle"),
  getSteamPlayers: () => invoke<SteamPlayersSnapshot>("get_steam_players"),
  searchCatalogItems: (query?: string, category?: string, limit = 150) =>
    invoke<CatalogItem[]>("search_catalog_items", {
      query: query ?? null,
      category: category ?? null,
      limit,
    }),

  // Kit Presets
  listKitPresets: () => invoke<KitPreset[]>("list_kit_presets"),
  saveKitPreset: (payload: {
    id?: string | null;
    name: string;
    role?: string | null;
    hotkeySlot?: number | null;
    items: KitItemEntry[];
  }) =>
    invoke<KitPreset>("save_kit_preset", {
      id: payload.id ?? null,
      name: payload.name,
      role: payload.role ?? null,
      hotkeySlot: payload.hotkeySlot ?? null,
      items: payload.items,
    }),
  deleteKitPreset: (id: string) => invoke<void>("delete_kit_preset", { id }),

  // Live Tracker
  getLiveState: () => invoke<LiveStateSnapshot>("get_live_state"),
  startSession: (initialBankroll?: number | null, mapName?: string | null) =>
    invoke<LiveStateSnapshot>("start_session", {
      initialBankroll: initialBankroll ?? null,
      mapName: mapName ?? null,
    }),
  endSession: () => invoke<LiveStateSnapshot>("end_session"),
  startNewMatch: (mapName: string) =>
    invoke<LiveStateSnapshot>("start_new_match", { mapName }),
  startNewLife: (kitPresetId?: string | null, deductKitCost = true) =>
    invoke<LiveStateSnapshot>("start_new_life", {
      kitPresetId: kitPresetId ?? null,
      deductKitCost,
    }),
  endCurrentLife: (died = true) =>
    invoke<LiveStateSnapshot>("end_current_life", { died }),
  respawn: () => invoke<LiveStateSnapshot>("respawn"),
  recordManualDelta: (delta: number, eventType: string, note?: string | null) =>
    invoke<LiveStateSnapshot>("record_manual_delta", {
      delta,
      eventType,
      note: note ?? null,
    }),
  selectKitPreset: (presetId: string) =>
    invoke<LiveStateSnapshot>("select_kit_preset", { presetId }),
  incrementLifeStat: (stat: "kills" | "assists" | "revives") =>
    invoke<LiveStateSnapshot>("increment_life_stat", { stat }),

  // Capture & OCR
  listMonitors: () => invoke<MonitorInfo[]>("list_monitors"),
  detectGameWindow: () => invoke<GameWindowInfo>("detect_game_window"),
  captureMonitorScreenshot: (monitorIndex: number) =>
    invoke<MonitorScreenshot>("capture_monitor_screenshot", { monitorIndex }),
  testOcrRoi: (roi: RoiRect, invertForLightText: boolean, ocrEngine?: string) =>
    invoke<OcrTestResult>("test_ocr_roi", {
      roi,
      invertForLightText,
      ocrEngine: ocrEngine ?? null,
    }),
  testOcrImageRoi: (
    pngBase64: string,
    roi: RoiRect,
    invertForLightText: boolean,
    ocrEngine?: string
  ) =>
    invoke<OcrTestResult>("test_ocr_image_roi", {
      pngBase64,
      roi,
      invertForLightText,
      ocrEngine: ocrEngine ?? null,
    }),
  getSceneOcrStatus: () => invoke<SceneOcrStatus>("get_scene_ocr_status"),
  downloadSceneOcrModels: () => invoke<SceneOcrStatus>("download_scene_ocr_models"),
  autoCalibrateHud: (params: {
    monitorIndex?: number | null;
    pngBase64?: string | null;
    invertForLightText: boolean;
    ocrEngine?: string | null;
  }) =>
    invoke<AutoCalibrateResult>("auto_calibrate_hud", {
      monitorIndex: params.monitorIndex ?? null,
      pngBase64: params.pngBase64 ?? null,
      invertForLightText: params.invertForLightText,
      ocrEngine: params.ocrEngine ?? null,
    }),
  saveOcrConfig: (config: OcrConfig) => invoke<void>("save_ocr_config", { config }),
  getOcrConfig: () => invoke<OcrConfig>("get_ocr_config"),
  startLiveCapture: () => invoke<LiveStateSnapshot>("start_live_capture"),
  stopLiveCapture: () => invoke<LiveStateSnapshot>("stop_live_capture"),

  // Overlay & In-App Browser
  toggleOverlay: () => invoke<OverlayState>("toggle_overlay"),
  setOverlayLocked: (locked: boolean) => invoke<OverlayState>("set_overlay_locked", { locked }),
  getOverlayState: () => invoke<OverlayState>("get_overlay_state"),
  openInAppBrowser: (url: string, title?: string | null) =>
    invoke<void>("open_in_app_browser", { url, title: title ?? null }),

  // Analytics & History
  getAnalytics: (includeDemo: boolean, days?: number | null) =>
    invoke<AnalyticsReport>("get_analytics", {
      includeDemo,
      days: days ?? null,
    }),
  getSessionHistory: (includeDemo: boolean) =>
    invoke<SessionSummary[]>("get_session_history", { includeDemo }),
  getSessionDetail: (sessionId: string) =>
    invoke<SessionDetail>("get_session_detail", { sessionId }),
  reclassifyCashEvent: (eventId: string, newType: string) =>
    invoke<void>("reclassify_cash_event", { eventId, newType }),
  deleteCashEvent: (eventId: string) =>
    invoke<LiveStateSnapshot>("delete_cash_event", { eventId }),
  deleteLife: (lifeId: string) => invoke<void>("delete_life", { lifeId }),
  seedDemoData: () => invoke<void>("seed_demo_data"),
  clearDemoData: () => invoke<void>("clear_demo_data"),
  hasDemoData: () => invoke<boolean>("has_demo_data"),

  // Rewards, Goals & Loadout Scanner
  getRewardRates: () => invoke<RewardRates>("get_reward_rates"),
  listGoals: () => invoke<UnlockGoal[]>("list_goals"),
  saveGoal: (goal: UnlockGoal) => invoke<UnlockGoal[]>("save_goal", { goal }),
  deleteGoal: (id: string) => invoke<UnlockGoal[]>("delete_goal", { id }),
  setActiveGoal: (id: string | null) => invoke<UnlockGoal[]>("set_active_goal", { id }),
  scanLoadoutScreen: () => invoke<LoadoutScanResult>("scan_loadout_screen"),
  scanLoadoutImage: (imageBase64: string) =>
    invoke<LoadoutScanResult>("scan_loadout_image", { imageBase64 }),

  // Settings & Data Export
  getAppSettings: () => invoke<AppSettings>("get_app_settings"),
  saveAppSettings: (settings: AppSettings) =>
    invoke<AppSettings>("save_app_settings", { settings }),
  getHotkeyStatus: () => invoke<HotkeyStatus>("get_hotkey_status"),
  resetOverlayPosition: () => invoke<AppSettings>("reset_overlay_position"),
  getAppDataSummary: () => invoke<AppDataSummary>("get_app_data_summary"),
  exportDataJson: () => invoke<string>("export_data_json"),
  exportLivesCsv: (includeDemo: boolean) =>
    invoke<string>("export_lives_csv", { includeDemo }),
  wipeAllTrackingData: () =>
    invoke<LiveStateSnapshot>("wipe_all_tracking_data"),

  // Events
  onLiveState: (cb: (state: LiveStateSnapshot) => void): Promise<UnlistenFn> =>
    listen<LiveStateSnapshot>("economy:state", (ev) => cb(ev.payload)),
  onSettingsUpdated: (cb: (settings: AppSettings) => void): Promise<UnlistenFn> =>
    listen<AppSettings>("settings:updated", (ev) => cb(ev.payload)),
  onSceneOcrStatus: (cb: (status: SceneOcrStatus) => void): Promise<UnlistenFn> =>
    listen<SceneOcrStatus>("scene-ocr:status", (ev) => cb(ev.payload)),
  onHotkeyStatus: (cb: (status: HotkeyStatus) => void): Promise<UnlistenFn> =>
    listen<HotkeyStatus>("hotkeys:status", (ev) => cb(ev.payload)),
};

export function formatCash(amount: number, showSign = false): string {
  const abs = Math.abs(Math.round(amount));
  const formatted = abs.toLocaleString("en-US");
  if (amount < 0) return `-$${formatted}`;
  if (showSign && amount > 0) return `+$${formatted}`;
  return `$${formatted}`;
}

export function formatDuration(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const mins = Math.floor(s / 60);
  const rem = s % 60;
  return `${mins}:${rem.toString().padStart(2, "0")}`;
}
