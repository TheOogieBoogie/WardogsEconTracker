pub mod queries;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const SCHEMA_VERSION: i32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    pub id: String,
    pub name: String,
    pub category: String, // weapon, attachment, armor, ammo, medical, throwable, utility, vehicle
    pub slot: String,     // Primary, Sight, Magazine, Barrel, Armor, Ammo, Vehicle, Utility, etc.
    pub subtitle: Option<String>,
    pub price: i64,
    pub unlock_role: Option<String>,
    pub unlock_level: Option<i64>,
    pub unlock_cost: Option<i64>,
    #[serde(default)]
    pub icon_path: Option<String>,
    pub tags: Vec<String>,
    pub stats: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitItemEntry {
    pub item_id: String,
    pub name: String,
    pub category: String,
    pub slot: String,
    pub price: i64,
    pub quantity: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitPreset {
    pub id: String,
    pub name: String,
    pub role: Option<String>,
    pub hotkey_slot: Option<i32>, // 1..=5
    pub total_cost: i64,
    pub items: Vec<KitItemEntry>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub start_bankroll: Option<i64>,
    pub current_bankroll: Option<i64>,
    pub is_demo: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchRecord {
    pub id: String,
    pub session_id: String,
    pub map_name: String,
    pub outcome: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub start_bankroll: Option<i64>,
    pub end_bankroll: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifeRecord {
    pub id: String,
    pub match_id: String,
    pub session_id: String,
    pub kit_preset_id: Option<String>,
    pub kit_name: String,
    pub kit_items: Vec<KitItemEntry>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_sec: i64,
    pub upfront_cost: i64,
    pub resupply_cost: i64,
    pub vehicle_cost: i64,
    pub gross_earnings: i64,
    pub kills: i64,
    pub assists: i64,
    pub revives: i64,
    pub deaths: i64,
    pub is_active: bool,
}

impl LifeRecord {
    pub fn total_cost(&self) -> i64 {
        self.upfront_cost + self.resupply_cost + self.vehicle_cost
    }

    pub fn net_profit(&self) -> i64 {
        self.gross_earnings - self.total_cost()
    }

    pub fn broke_even(&self) -> bool {
        let cost = self.total_cost();
        if cost <= 0 {
            self.gross_earnings >= 0
        } else {
            self.gross_earnings >= cost
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashEventRecord {
    pub id: String,
    pub session_id: String,
    pub match_id: String,
    pub life_id: Option<String>,
    pub timestamp: String,
    pub delta: i64,
    pub bankroll_after: i64,
    pub event_type: String, // kit_buy, resupply, vehicle, earning, adjustment
    pub source: String,     // ocr, hotkey, manual, demo
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoiRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrConfig {
    pub monitor_index: usize,
    pub cash_roi: Option<RoiRect>,
    #[serde(default)]
    pub cash_feed_roi: Option<RoiRect>,
    #[serde(default)]
    pub gear_hud_roi: Option<RoiRect>,
    pub loadout_roi: Option<RoiRect>,
    pub invert_for_light_text: bool,
    pub poll_interval_ms: u64,
    pub stability_ticks: usize,
    pub auto_start_with_game: bool,
    #[serde(default = "default_ocr_engine")]
    pub ocr_engine: String, // "windows" | "scene_text" | "hybrid"
}

fn default_ocr_engine() -> String {
    "scene_text".to_string()
}

impl Default for OcrConfig {
    fn default() -> Self {
        Self {
            monitor_index: 0,
            cash_roi: None,
            cash_feed_roi: None,
            gear_hud_roi: None,
            loadout_roi: None,
            invert_for_light_text: true,
            poll_interval_ms: 500,
            stability_ticks: 2,
            auto_start_with_game: false,
            ocr_engine: default_ocr_engine(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewardRates {
    pub kill_base: i64,
    pub kill_cz: i64,
    pub kill_hz: i64,
    pub revive_base: i64,
    pub revive_cz: i64,
    pub revive_hz: i64,
    pub cz_tick: i64,
    pub hz_tick: i64,
    pub transport_drop: i64,
}

impl Default for RewardRates {
    fn default() -> Self {
        Self {
            kill_base: 250,
            kill_cz: 1000,
            kill_hz: 2000,
            revive_base: 1000,
            revive_cz: 1200,
            revive_hz: 1500,
            cz_tick: 150,
            hz_tick: 600,
            transport_drop: 250,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockGoal {
    pub id: String,
    pub name: String,
    pub item_id: Option<String>,
    pub category: String,
    pub slot: Option<String>,
    pub target_cost: i64,
    pub unlock_role: Option<String>,
    pub unlock_level: Option<i64>,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_overlay_opacity")]
    pub overlay_opacity: f64,
    #[serde(default)]
    pub overlay_compact: bool,
    #[serde(default = "default_true")]
    pub overlay_show_gear: bool,
    #[serde(default = "default_true")]
    pub overlay_show_break_even: bool,
    #[serde(default = "default_true")]
    pub overlay_show_goal: bool,
    #[serde(default = "default_true")]
    pub overlay_show_last_delta: bool,
    #[serde(default)]
    pub overlay_x: Option<i32>,
    #[serde(default)]
    pub overlay_y: Option<i32>,
    #[serde(default = "default_true")]
    pub pause_ocr_when_unfocused: bool,
    #[serde(default)]
    pub default_include_demo: bool,
    #[serde(default = "default_true")]
    pub discord_rpc_enabled: bool,
    #[serde(default = "default_hotkey_overlay")]
    pub hotkey_toggle_overlay: String,
    #[serde(default = "default_hotkey_lock")]
    pub hotkey_toggle_lock: String,
    #[serde(default = "default_hotkey_respawn")]
    pub hotkey_respawn: String,
}

fn default_overlay_opacity() -> f64 {
    0.90
}

fn default_true() -> bool {
    true
}

fn default_hotkey_overlay() -> String {
    "Ctrl+Shift+O".to_string()
}

fn default_hotkey_lock() -> String {
    "Ctrl+Shift+L".to_string()
}

fn default_hotkey_respawn() -> String {
    "Ctrl+Shift+N".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            overlay_opacity: 0.90,
            overlay_compact: false,
            overlay_show_gear: true,
            overlay_show_break_even: true,
            overlay_show_goal: true,
            overlay_show_last_delta: true,
            overlay_x: None,
            overlay_y: None,
            pause_ocr_when_unfocused: true,
            default_include_demo: false,
            discord_rpc_enabled: true,
            hotkey_toggle_overlay: default_hotkey_overlay(),
            hotkey_toggle_lock: default_hotkey_lock(),
            hotkey_respawn: default_hotkey_respawn(),
        }
    }
}

pub struct Database {
    pub conn: Connection,
}

impl Database {
    pub fn default_db_path() -> PathBuf {
        let base = std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        base.join("WardogsEconTracker").join("tracker.db")
    }

    pub fn open_default() -> Result<Self, String> {
        let db_path = Self::default_db_path();
        if let Some(dir) = db_path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create data dir: {e}"))?;
        }
        Self::open_path(db_path)
    }

    pub fn open_path(path: PathBuf) -> Result<Self, String> {
        let conn = Connection::open(&path).map_err(|e| format!("Failed to open SQLite DB: {e}"))?;
        let db = Self { conn };
        db.init_pragmas_and_migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn =
            Connection::open_in_memory().map_err(|e| format!("Failed to open memory DB: {e}"))?;
        let db = Self { conn };
        db.init_pragmas_and_migrate()?;
        Ok(db)
    }

    fn init_pragmas_and_migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA journal_mode = WAL;
                PRAGMA foreign_keys = ON;
                PRAGMA busy_timeout = 5000;

                CREATE TABLE IF NOT EXISTS app_meta (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS catalog_items (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    category TEXT NOT NULL,
                    slot TEXT NOT NULL,
                    subtitle TEXT,
                    price INTEGER NOT NULL DEFAULT 0,
                    unlock_role TEXT,
                    unlock_level INTEGER,
                    unlock_cost INTEGER,
                    icon_path TEXT,
                    tags_json TEXT NOT NULL DEFAULT '[]',
                    stats_json TEXT NOT NULL DEFAULT '{}'
                );

                CREATE INDEX IF NOT EXISTS idx_catalog_category ON catalog_items(category);
                CREATE INDEX IF NOT EXISTS idx_catalog_name ON catalog_items(name);

                CREATE TABLE IF NOT EXISTS kit_presets (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    role TEXT,
                    hotkey_slot INTEGER,
                    total_cost INTEGER NOT NULL DEFAULT 0,
                    items_json TEXT NOT NULL DEFAULT '[]',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS sessions (
                    id TEXT PRIMARY KEY,
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    start_bankroll INTEGER,
                    current_bankroll INTEGER,
                    is_demo INTEGER NOT NULL DEFAULT 0,
                    notes TEXT
                );

                CREATE TABLE IF NOT EXISTS matches (
                    id TEXT PRIMARY KEY,
                    session_id TEXT NOT NULL,
                    map_name TEXT NOT NULL DEFAULT 'Unknown Zone',
                    outcome TEXT,
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    start_bankroll INTEGER,
                    end_bankroll INTEGER,
                    FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS lives (
                    id TEXT PRIMARY KEY,
                    match_id TEXT NOT NULL,
                    session_id TEXT NOT NULL,
                    kit_preset_id TEXT,
                    kit_name TEXT NOT NULL,
                    kit_items_json TEXT NOT NULL DEFAULT '[]',
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    duration_sec INTEGER NOT NULL DEFAULT 0,
                    upfront_cost INTEGER NOT NULL DEFAULT 0,
                    resupply_cost INTEGER NOT NULL DEFAULT 0,
                    vehicle_cost INTEGER NOT NULL DEFAULT 0,
                    gross_earnings INTEGER NOT NULL DEFAULT 0,
                    kills INTEGER NOT NULL DEFAULT 0,
                    assists INTEGER NOT NULL DEFAULT 0,
                    revives INTEGER NOT NULL DEFAULT 0,
                    deaths INTEGER NOT NULL DEFAULT 0,
                    is_active INTEGER NOT NULL DEFAULT 1,
                    FOREIGN KEY (match_id) REFERENCES matches(id) ON DELETE CASCADE,
                    FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE
                );

                CREATE INDEX IF NOT EXISTS idx_lives_session ON lives(session_id);
                CREATE INDEX IF NOT EXISTS idx_lives_match ON lives(match_id);
                CREATE INDEX IF NOT EXISTS idx_lives_kit ON lives(kit_name);

                CREATE TABLE IF NOT EXISTS cash_events (
                    id TEXT PRIMARY KEY,
                    session_id TEXT NOT NULL,
                    match_id TEXT NOT NULL,
                    life_id TEXT,
                    timestamp TEXT NOT NULL,
                    delta INTEGER NOT NULL,
                    bankroll_after INTEGER NOT NULL,
                    event_type TEXT NOT NULL,
                    source TEXT NOT NULL,
                    note TEXT,
                    FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE,
                    FOREIGN KEY (match_id) REFERENCES matches(id) ON DELETE CASCADE
                );

                CREATE INDEX IF NOT EXISTS idx_events_session ON cash_events(session_id);
                CREATE INDEX IF NOT EXISTS idx_events_life ON cash_events(life_id);
                ",
            )
            .map_err(|e| format!("Schema migration failed: {e}"))?;

        // Safe v2 migration for existing databases
        let _ = self
            .conn
            .execute("ALTER TABLE catalog_items ADD COLUMN icon_path TEXT", []);

        self.set_meta("schema_version", &SCHEMA_VERSION.to_string())?;
        Ok(())
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT value FROM app_meta WHERE key = ?1")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt.query([key]).map_err(|e| e.to_string())?;
        if let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let val: String = row.get(0).map_err(|e| e.to_string())?;
            Ok(Some(val))
        } else {
            Ok(None)
        }
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [key, value],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_ocr_config(&self) -> OcrConfig {
        self.get_meta("ocr_config_json")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_ocr_config(&self, cfg: &OcrConfig) -> Result<(), String> {
        let json = serde_json::to_string(cfg).map_err(|e| e.to_string())?;
        self.set_meta("ocr_config_json", &json)
    }

    pub fn get_reward_rates(&self) -> RewardRates {
        self.get_meta("reward_rates_json")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_reward_rates(&self, rates: &RewardRates) -> Result<(), String> {
        let json = serde_json::to_string(rates).map_err(|e| e.to_string())?;
        self.set_meta("reward_rates_json", &json)
    }

    pub fn list_goals(&self) -> Vec<UnlockGoal> {
        self.get_meta("unlock_goals_json")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_goal(&self, mut goal: UnlockGoal) -> Result<Vec<UnlockGoal>, String> {
        let mut goals = self.list_goals();
        if goal.id.trim().is_empty() {
            goal.id = uuid::Uuid::new_v4().to_string();
        }
        if goal.created_at.trim().is_empty() {
            goal.created_at = chrono::Utc::now().to_rfc3339();
        }
        if goal.is_active {
            for g in &mut goals {
                g.is_active = false;
            }
        }
        if let Some(existing) = goals.iter_mut().find(|g| g.id == goal.id) {
            *existing = goal;
        } else {
            goals.insert(0, goal);
        }
        let json = serde_json::to_string(&goals).map_err(|e| e.to_string())?;
        self.set_meta("unlock_goals_json", &json)?;
        Ok(goals)
    }

    pub fn delete_goal(&self, id: &str) -> Result<Vec<UnlockGoal>, String> {
        let mut goals = self.list_goals();
        goals.retain(|g| g.id != id);
        let json = serde_json::to_string(&goals).map_err(|e| e.to_string())?;
        self.set_meta("unlock_goals_json", &json)?;
        Ok(goals)
    }

    pub fn set_active_goal(&self, id: Option<&str>) -> Result<Vec<UnlockGoal>, String> {
        let mut goals = self.list_goals();
        for g in &mut goals {
            g.is_active = id.is_some_and(|target| g.id == target);
        }
        let json = serde_json::to_string(&goals).map_err(|e| e.to_string())?;
        self.set_meta("unlock_goals_json", &json)?;
        Ok(goals)
    }

    pub fn get_app_settings(&self) -> AppSettings {
        self.get_meta("app_settings_json")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_app_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        self.set_meta("app_settings_json", &json)
    }
}
