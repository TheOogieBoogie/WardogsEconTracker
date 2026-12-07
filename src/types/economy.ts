export interface CatalogItem {
  id: string;
  name: string;
  category: string; // weapon, attachment, armor, ammo, medical, throwable, utility, vehicle
  slot: string;
  subtitle: string | null;
  price: number;
  unlock_role: string | null;
  unlock_level: number | null;
  unlock_cost: number | null;
  icon_path?: string | null;
  tags: string[];
  stats: Record<string, unknown>;
}

export interface CatalogStatus {
  game_build: string | null;
  synced_at: string | null;
  item_count: number;
}

export interface KitItemEntry {
  item_id: string;
  name: string;
  category: string;
  slot: string;
  price: number;
  quantity: number;
}

export interface KitPreset {
  id: string;
  name: string;
  role: string | null;
  hotkey_slot: number | null;
  total_cost: number;
  items: KitItemEntry[];
  created_at: string;
  updated_at: string;
}

export interface SessionRecord {
  id: string;
  started_at: string;
  ended_at: string | null;
  start_bankroll: number | null;
  current_bankroll: number | null;
  is_demo: boolean;
  notes: string | null;
}

export interface MatchRecord {
  id: string;
  session_id: string;
  map_name: string;
  outcome: string | null;
  started_at: string;
  ended_at: string | null;
  start_bankroll: number | null;
  end_bankroll: number | null;
}

export interface LifeRecord {
  id: string;
  match_id: string;
  session_id: string;
  kit_preset_id: string | null;
  kit_name: string;
  kit_items: KitItemEntry[];
  started_at: string;
  ended_at: string | null;
  duration_sec: number;
  upfront_cost: number;
  resupply_cost: number;
  vehicle_cost: number;
  gross_earnings: number;
  kills: number;
  assists: number;
  revives: number;
  deaths: number;
  is_active: boolean;
}

export interface CashEventRecord {
  id: string;
  session_id: string;
  match_id: string;
  life_id: string | null;
  timestamp: string;
  delta: number;
  bankroll_after: number;
  event_type: "kit_buy" | "resupply" | "vehicle" | "earning" | "adjustment" | string;
  source: "ocr" | "hotkey" | "manual" | "demo" | string;
  note: string | null;
}

export interface BankrollPoint {
  timestamp: string;
  bankroll: number;
  delta: number;
  event_type: string;
}

export interface DetectedHudGear {
  mode: "on_foot" | "in_vehicle" | "unknown" | string;
  name: string;
  caliber: string | null;
  item_id: string | null;
  category: string | null;
  price: number | null;
  raw_text: string;
}

export interface CashFeedEntry {
  label: string;
  delta: number;
  inferred_type: string;
  raw_line: string;
}

export interface RewardRates {
  kill_base: number;
  kill_cz: number;
  kill_hz: number;
  revive_base: number;
  revive_cz: number;
  revive_hz: number;
  cz_tick: number;
  hz_tick: number;
  transport_drop: number;
}

export interface UnlockGoal {
  id: string;
  name: string;
  item_id: string | null;
  category: string;
  slot: string | null;
  target_cost: number;
  unlock_role: string | null;
  unlock_level: number | null;
  is_active: boolean;
  created_at: string;
}

export interface DetectedLoadoutEntry {
  item: CatalogItem;
  quantity: number;
  slot_label: string;
  confidence: number;
}

export interface LoadoutScanResult {
  raw_text: string;
  matched_items: CatalogItem[];
  detected_entries?: DetectedLoadoutEntry[];
  reported_total_value?: number | null;
  preview_png_base64: string;
}

export interface LiveStateSnapshot {
  session: SessionRecord | null;
  current_match: MatchRecord | null;
  current_life: LifeRecord | null;
  active_kit: KitPreset | null;
  last_bankroll: number | null;
  session_net_profit: number;
  session_profit_per_hour: number;
  recent_events: CashEventRecord[];
  bankroll_series: BankrollPoint[];
  capture_running: boolean;
  wardogs_detected: boolean;
  last_ocr_raw: string | null;
  hud_mode: "on_foot" | "in_vehicle" | "unknown" | string;
  active_weapon: DetectedHudGear | null;
  active_vehicle: DetectedHudGear | null;
  recent_feed_entries: CashFeedEntry[];
  last_delta_label: string | null;
  active_goal: UnlockGoal | null;
  overlay_visible: boolean;
  overlay_locked: boolean;
  last_delta: number | null;
}

export interface RoiRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type OcrEngineMode = "windows" | "scene_text" | "hybrid";

export interface OcrConfig {
  monitor_index: number;
  cash_roi: RoiRect | null;
  cash_feed_roi: RoiRect | null;
  gear_hud_roi: RoiRect | null;
  loadout_roi: RoiRect | null;
  invert_for_light_text: boolean;
  poll_interval_ms: number;
  stability_ticks: number;
  auto_start_with_game: boolean;
  ocr_engine?: OcrEngineMode;
}

export interface SceneOcrStatus {
  models_ready: boolean;
  models_dir: string;
  detection_bytes: number;
  recognition_bytes: number;
  total_download_mb: number;
  engine_loaded: boolean;
  downloading?: boolean;
}

export interface MonitorInfo {
  index: number;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  is_primary: boolean;
}

export interface MonitorScreenshot {
  monitor: MonitorInfo;
  png_base64: string;
}

export interface GameWindowInfo {
  running: boolean;
  title: string | null;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface OcrTestResult {
  raw_text: string;
  parsed_cash: number | null;
  matched_items: CatalogItem[];
  detected_gear: DetectedHudGear | null;
  feed_entries: CashFeedEntry[];
  preview_png_base64: string;
}

export interface AutoCalibrateResult {
  monitor: MonitorInfo | null;
  monitor_index: number;
  screenshot_png_base64: string | null;
  image_width: number;
  image_height: number;
  cash_roi: RoiRect;
  cash_feed_roi: RoiRect;
  gear_hud_roi: RoiRect;
  cash_test: OcrTestResult;
  feed_test: OcrTestResult;
  gear_test: OcrTestResult;
  snapped_cash: boolean;
  snapped_gear: boolean;
  models_auto_downloaded: boolean;
  used_engine: OcrEngineMode | string;
}

export interface OverlayState {
  visible: boolean;
  locked: boolean;
}

export interface OverviewStats {
  total_sessions: number;
  total_matches: number;
  total_lives: number;
  total_cost: number;
  total_earnings: number;
  net_profit: number;
  overall_roi_pct: number;
  break_even_rate_pct: number;
  profit_per_hour: number;
  best_kit_name: string | null;
  best_kit_net: number;
  worst_kit_name: string | null;
  worst_kit_net: number;
}

export interface KitProfitability {
  kit_name: string;
  lives: number;
  total_cost: number;
  upfront_cost_avg: number;
  resupply_cost_avg: number;
  vehicle_cost_avg: number;
  total_earnings: number;
  net_profit: number;
  avg_profit_per_life: number;
  profit_per_min: number;
  roi_pct: number;
  break_even_rate_pct: number;
  avg_survival_sec: number;
  kills_per_life: number;
  deaths: number;
  kd_ratio: number;
  confidence: "low" | "medium" | "high" | string;
  verdict: "Printer" | "Solid" | "Break-Even" | "Trap" | "Money Pit" | "Low Sample" | string;
}

export interface ItemProfitability {
  item_id: string;
  name: string;
  category: string;
  slot: string;
  price: number;
  lives: number;
  total_cost: number;
  total_earnings: number;
  net_profit: number;
  avg_profit_per_life: number;
  roi_pct: number;
  break_even_rate_pct: number;
  avg_survival_sec: number;
  confidence: "low" | "medium" | "high" | string;
}

export interface MarginalGearImpact {
  item_id: string;
  name: string;
  category: string;
  slot: string;
  lives_with: number;
  lives_without: number;
  delta_cost_per_life: number;
  delta_survival_sec: number;
  delta_net_profit_per_life: number;
  delta_break_even_pct: number;
  recommendation: "Keep" | "Situational" | "Cut / Downgrade" | string;
  explanation: string;
}

export interface MoneyPitAlert {
  id: string;
  severity: "high" | "medium" | "info" | string;
  kind: "money_pit" | "trap_kit" | "resupply_bleed" | "vehicle_sink" | string;
  title: string;
  detail: string;
  cash_impact: number;
}

export interface KdProfitPoint {
  kit_name: string;
  kd_ratio: number;
  avg_profit_per_life: number;
  lives: number;
  verdict: string;
}

export interface ReasonBreakdown {
  reason: string;
  event_type: string;
  count: number;
  total_amount: number;
}

export interface VehicleSortieStats {
  vehicle_name: string;
  item_id: string | null;
  sorties: number;
  purchase_cost: number;
  refuel_cost: number;
  repair_cost: number;
  total_cost: number;
  transport_earnings: number;
  combat_earnings: number;
  total_earnings: number;
  net_profit: number;
  avg_profit_per_sortie: number;
  roi_pct: number;
  upkeep_burn_per_min: number;
  break_even_rate_pct: number;
  verdict: string;
}

export interface AnalyticsReport {
  overview: OverviewStats;
  kit_rankings: KitProfitability[];
  item_breakdown: ItemProfitability[];
  marginal_impacts: MarginalGearImpact[];
  money_pits: MoneyPitAlert[];
  kd_vs_profit: KdProfitPoint[];
  top_income_sources: ReasonBreakdown[];
  top_expense_reasons: ReasonBreakdown[];
  vehicle_sorties: VehicleSortieStats[];
}

export interface SessionSummary {
  session: SessionRecord;
  match_count: number;
  life_count: number;
  total_cost: number;
  total_earnings: number;
  net_profit: number;
  total_kills: number;
  total_deaths: number;
}

export interface SessionDetail {
  session: SessionRecord;
  matches: MatchRecord[];
  lives: LifeRecord[];
  events: CashEventRecord[];
}

export interface AppSettings {
  overlay_opacity: number;
  overlay_compact: boolean;
  overlay_show_gear: boolean;
  overlay_show_break_even: boolean;
  overlay_show_goal: boolean;
  overlay_show_last_delta: boolean;
  overlay_x: number | null;
  overlay_y: number | null;
  pause_ocr_when_unfocused: boolean;
  default_include_demo: boolean;
  discord_rpc_enabled?: boolean;
  hotkey_toggle_overlay?: string;
  hotkey_toggle_lock?: string;
  hotkey_respawn?: string;
}

export interface HotkeyStatus {
  toggle_overlay_ok: boolean;
  toggle_lock_ok: boolean;
  respawn_ok: boolean;
  toggle_overlay_error: string | null;
  toggle_lock_error: string | null;
  respawn_error: string | null;
}

export interface AppDataSummary {
  db_path: string;
  catalog_count: number;
  preset_count: number;
  session_count: number;
  life_count: number;
  event_count: number;
}

// ── MetaForge WARDOGS API Types ──────────────────────────────────────────────

export interface BallisticsHitLocation {
  key: string;
  label: string;
}

export interface BallisticsRound {
  key: string;
  label: string;
}

export interface BallisticsArmour {
  id: string;
  name: string;
  slug: string;
  icon?: string;
  slot: "armor" | "helmet" | string;
  tier: string;
  reduction: number;
  durability: number;
  covers: string[];
}

export interface BallisticsCombatEntry {
  bare: number;
  penScalar: number;
  vsTier: Record<string, number>;
  plateArmor?: number;
  plateHelmet?: number;
}

export interface BallisticsCalibre {
  key: string;
  label: string;
  baseDamage: number;
  mass?: number;
  diameter?: number;
  dragModel?: string;
  dragCoefficient?: number;
  armourClass?: string;
  loads?: string[];
  combat?: Record<string, BallisticsCombatEntry>;
}

export interface BallisticsWeapon {
  id: string;
  slug: string;
  name: string;
  subcategory: string;
  weaponClass?: string;
  calibre: string;
  supportedCalibres?: string[];
  roundsPerMinute?: number;
  fireModes?: string[];
  muzzleVelocity?: number;
  effectiveRange?: number;
  accuracyMoa?: number;
  falloff?: number[][];
  recoilPattern?: { x: number; y: number }[];
  magSize?: number;
  randomDeviation?: number;
  focusRecoilReduction?: number;
  recoilResetTime?: number;
  recoilPitchMax?: number;
  viewKickMultiplier?: number;
  hipSpread?: {
    standing?: number[];
    crouch?: number[];
    prone?: number[];
  };
}

export interface StanceRecoilEntry {
  v: number;
  h: number;
}

export interface BallisticsData {
  generatedAt?: string;
  assumedHealth: number;
  hitLocations: BallisticsHitLocation[];
  hitboxes: Record<string, Record<string, number>>;
  rounds: BallisticsRound[];
  armour: BallisticsArmour[];
  calibres: Record<string, BallisticsCalibre>;
  stanceRecoil?: Record<
    string,
    {
      standing?: StanceRecoilEntry;
      crouch?: StanceRecoilEntry;
      prone?: StanceRecoilEntry;
    }
  >;
  weapons: BallisticsWeapon[];
}

export interface EconomyActionSummary {
  tag: string;
  group: string;
  family: string;
  player_label: string;
  slug: string | null;
  base_cash: number | null;
  cz_cash: number | null;
  hz_cash: number | null;
  base_xp: number | null;
  cz_xp: number | null;
  hz_xp: number | null;
  bonuses: string[];
  diminish_note: string | null;
}

export interface EconomyPlacement {
  xpFactors?: { first?: number; second?: number; third?: number };
  cashFactors?: { first?: number; second?: number; third?: number };
  flatCash?: { first?: number; second?: number; third?: number };
}

export interface EconomyData {
  generated_at: string | null;
  actions: EconomyActionSummary[];
  placement: EconomyPlacement | null;
}

export interface ProgressionLevel {
  level: number;
  total_xp: number;
  xp_from_previous: number;
}

export interface ProgressionRoleSummary {
  id: string;
  name: string;
  max_level: number;
  total_xp_to_max: number;
  levels: ProgressionLevel[];
}

export interface ProgressionUnlockEntry {
  id: string;
  slug: string | null;
  name: string;
  tab: string;
  subcategory: string | null;
  role: string;
  level: number;
  total_xp: number;
  cash: number;
  in_database: boolean;
  other_tracks: { role: string; level: number }[];
}

export interface ProgressionData {
  generated_at: string | null;
  roles: ProgressionRoleSummary[];
  unlocks: ProgressionUnlockEntry[];
}

export interface ChangelogBuildSummary {
  build: string;
  slug: string;
  date: string;
  title: string;
  previous?: string;
  previousDate?: string;
  added: number;
  removed: number;
  changed: number;
}

export interface ChangelogItemDiff {
  id: string;
  name: string;
  tab?: string;
  slug?: string;
  subcategory?: string;
  changes?: {
    source?: string;
    path: string;
    from: unknown;
    to: unknown;
  }[];
}

export interface ChangelogData {
  builds?: ChangelogBuildSummary[];
  current?: {
    build?: string;
    slug?: string;
    date?: string;
    title?: string;
    previous?: string;
    added?: ChangelogItemDiff[];
    removed?: ChangelogItemDiff[];
    changed?: ChangelogItemDiff[];
  };
}

export interface PatchNoteEntry {
  slug?: string;
  kind?: string;
  title: string;
  url: string;
  postedAt?: string;
}

export interface PatchNotesData {
  notes?: PatchNoteEntry[];
  posts?: PatchNoteEntry[];
}

export interface MetaForgeBundle {
  synced_at: string | null;
  build_title: string | null;
  ballistics: BallisticsData | null;
  economy: EconomyData | null;
  progression: ProgressionData | null;
  changelog: ChangelogData | null;
  patch_notes: PatchNotesData | null;
  vehicles: Record<string, unknown> | null;
}

export interface SteamPlayersSnapshot {
  now: number;
  peak_24h: number;
  all_time_peak: number;
  all_time_day: string | null;
  points: { ts: number; players: number }[];
  fetched_at: number;
}
