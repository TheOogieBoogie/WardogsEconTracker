use super::{
    CashEventRecord, CatalogItem, Database, KitItemEntry, KitPreset, LifeRecord, MatchRecord,
    SessionRecord,
};
use chrono::{Duration, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub session: SessionRecord,
    pub match_count: i64,
    pub life_count: i64,
    pub total_cost: i64,
    pub total_earnings: i64,
    pub net_profit: i64,
    pub total_kills: i64,
    pub total_deaths: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDetail {
    pub session: SessionRecord,
    pub matches: Vec<MatchRecord>,
    pub lives: Vec<LifeRecord>,
    pub events: Vec<CashEventRecord>,
}

impl Database {
    // ── Catalog ──────────────────────────────────────────────────────────────

    pub fn replace_catalog_items(&mut self, items: &[CatalogItem]) -> Result<usize, String> {
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM catalog_items", [])
            .map_err(|e| e.to_string())?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO catalog_items
                     (id, name, category, slot, subtitle, price, unlock_role, unlock_level, unlock_cost, icon_path, tags_json, stats_json)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .map_err(|e| e.to_string())?;
            for item in items {
                let tags_json = serde_json::to_string(&item.tags).unwrap_or_else(|_| "[]".into());
                let stats_json =
                    serde_json::to_string(&item.stats).unwrap_or_else(|_| "{}".into());
                stmt.execute(params![
                    item.id,
                    item.name,
                    item.category,
                    item.slot,
                    item.subtitle,
                    item.price,
                    item.unlock_role,
                    item.unlock_level,
                    item.unlock_cost,
                    item.icon_path,
                    tags_json,
                    stats_json
                ])
                .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(items.len())
    }

    pub fn count_catalog_items(&self) -> Result<i64, String> {
        self.conn
            .query_row("SELECT COUNT(*) FROM catalog_items", [], |r| r.get(0))
            .map_err(|e| e.to_string())
    }

    pub fn search_catalog_items(
        &self,
        query: Option<&str>,
        category: Option<&str>,
        limit: usize,
    ) -> Result<Vec<CatalogItem>, String> {
        let q = query.unwrap_or("").trim().to_lowercase();
        let cat = category.unwrap_or("").trim().to_lowercase();
        let pattern = format!("%{}%", q);
        let limit_i64 = limit.min(2000) as i64;

        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, category, slot, subtitle, price, unlock_role, unlock_level, unlock_cost, icon_path, tags_json, stats_json
                 FROM catalog_items
                 WHERE (?1 = '' OR LOWER(name) LIKE ?2 OR LOWER(COALESCE(subtitle, '')) LIKE ?2)
                   AND (?3 = '' OR LOWER(category) = ?3)
                 ORDER BY CASE WHEN price > 0 THEN 0 ELSE 1 END, price ASC, name ASC
                 LIMIT ?4",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![q, pattern, cat, limit_i64], |row| {
                let tags_str: String = row.get(10)?;
                let stats_str: String = row.get(11)?;
                Ok(CatalogItem {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    category: row.get(2)?,
                    slot: row.get(3)?,
                    subtitle: row.get(4)?,
                    price: row.get(5)?,
                    unlock_role: row.get(6)?,
                    unlock_level: row.get(7)?,
                    unlock_cost: row.get(8)?,
                    icon_path: row.get(9)?,
                    tags: serde_json::from_str(&tags_str).unwrap_or_default(),
                    stats: serde_json::from_str(&stats_str).unwrap_or_else(|_| serde_json::json!({})),
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn list_all_catalog_items(&self) -> Result<Vec<CatalogItem>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, category, slot, subtitle, price, unlock_role, unlock_level, unlock_cost, icon_path, tags_json, stats_json
                 FROM catalog_items
                 ORDER BY category ASC, name ASC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                let tags_str: String = row.get(10)?;
                let stats_str: String = row.get(11)?;
                Ok(CatalogItem {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    category: row.get(2)?,
                    slot: row.get(3)?,
                    subtitle: row.get(4)?,
                    price: row.get(5)?,
                    unlock_role: row.get(6)?,
                    unlock_level: row.get(7)?,
                    unlock_cost: row.get(8)?,
                    icon_path: row.get(9)?,
                    tags: serde_json::from_str(&tags_str).unwrap_or_default(),
                    stats: serde_json::from_str(&stats_str).unwrap_or_else(|_| serde_json::json!({})),
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    // ── Kit Presets ──────────────────────────────────────────────────────────

    pub fn list_kit_presets(&self) -> Result<Vec<KitPreset>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, role, hotkey_slot, total_cost, items_json, created_at, updated_at
                 FROM kit_presets
                 ORDER BY CASE WHEN hotkey_slot IS NULL THEN 99 ELSE hotkey_slot END ASC, updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let items_str: String = row.get(5)?;
                Ok(KitPreset {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    role: row.get(2)?,
                    hotkey_slot: row.get(3)?,
                    total_cost: row.get(4)?,
                    items: serde_json::from_str(&items_str).unwrap_or_default(),
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn get_kit_preset(&self, id: &str) -> Result<Option<KitPreset>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, role, hotkey_slot, total_cost, items_json, created_at, updated_at
                 FROM kit_presets WHERE id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map([id], |row| {
                let items_str: String = row.get(5)?;
                Ok(KitPreset {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    role: row.get(2)?,
                    hotkey_slot: row.get(3)?,
                    total_cost: row.get(4)?,
                    items: serde_json::from_str(&items_str).unwrap_or_default(),
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;

        if let Some(r) = rows.next() {
            Ok(Some(r.map_err(|e| e.to_string())?))
        } else {
            Ok(None)
        }
    }

    pub fn get_kit_preset_by_hotkey(&self, slot: i32) -> Result<Option<KitPreset>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, role, hotkey_slot, total_cost, items_json, created_at, updated_at
                 FROM kit_presets WHERE hotkey_slot = ?1 LIMIT 1",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map([slot], |row| {
                let items_str: String = row.get(5)?;
                Ok(KitPreset {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    role: row.get(2)?,
                    hotkey_slot: row.get(3)?,
                    total_cost: row.get(4)?,
                    items: serde_json::from_str(&items_str).unwrap_or_default(),
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;

        if let Some(r) = rows.next() {
            Ok(Some(r.map_err(|e| e.to_string())?))
        } else {
            Ok(None)
        }
    }

    pub fn save_kit_preset(
        &self,
        id: Option<String>,
        name: String,
        role: Option<String>,
        hotkey_slot: Option<i32>,
        items: Vec<KitItemEntry>,
    ) -> Result<KitPreset, String> {
        let now = Utc::now().to_rfc3339();
        let preset_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let total_cost: i64 = items.iter().map(|i| i.price * i.quantity.max(1)).sum();
        let items_json = serde_json::to_string(&items).map_err(|e| e.to_string())?;

        // Free up hotkey slot if assigned to another preset
        if let Some(slot) = hotkey_slot {
            self.conn
                .execute(
                    "UPDATE kit_presets SET hotkey_slot = NULL WHERE hotkey_slot = ?1 AND id != ?2",
                    params![slot, preset_id],
                )
                .map_err(|e| e.to_string())?;
        }

        let created_at = self
            .get_kit_preset(&preset_id)?
            .map(|p| p.created_at)
            .unwrap_or_else(|| now.clone());

        self.conn
            .execute(
                "INSERT INTO kit_presets (id, name, role, hotkey_slot, total_cost, items_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   role = excluded.role,
                   hotkey_slot = excluded.hotkey_slot,
                   total_cost = excluded.total_cost,
                   items_json = excluded.items_json,
                   updated_at = excluded.updated_at",
                params![
                    preset_id,
                    name,
                    role,
                    hotkey_slot,
                    total_cost,
                    items_json,
                    created_at,
                    now
                ],
            )
            .map_err(|e| e.to_string())?;

        Ok(KitPreset {
            id: preset_id,
            name,
            role,
            hotkey_slot,
            total_cost,
            items,
            created_at,
            updated_at: now,
        })
    }

    pub fn delete_kit_preset(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM kit_presets WHERE id = ?1", [id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ── Sessions, Matches, Lives, Events ─────────────────────────────────────

    pub fn create_session(
        &self,
        start_bankroll: Option<i64>,
        is_demo: bool,
        notes: Option<String>,
    ) -> Result<SessionRecord, String> {
        let id = Uuid::new_v4().to_string();
        let started_at = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO sessions (id, started_at, start_bankroll, current_bankroll, is_demo, notes)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    started_at,
                    start_bankroll,
                    start_bankroll,
                    if is_demo { 1 } else { 0 },
                    notes
                ],
            )
            .map_err(|e| e.to_string())?;

        Ok(SessionRecord {
            id,
            started_at,
            ended_at: None,
            start_bankroll,
            current_bankroll: start_bankroll,
            is_demo,
            notes,
        })
    }

    pub fn update_session_bankroll(&self, session_id: &str, bankroll: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE sessions
                 SET current_bankroll = ?1,
                     start_bankroll = COALESCE(start_bankroll, ?1)
                 WHERE id = ?2",
                params![bankroll, session_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn end_session(&self, session_id: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE sessions SET ended_at = ?1 WHERE id = ?2",
                params![now, session_id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE matches SET ended_at = COALESCE(ended_at, ?1) WHERE session_id = ?2",
                params![now, session_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn create_match(
        &self,
        session_id: &str,
        map_name: &str,
        start_bankroll: Option<i64>,
    ) -> Result<MatchRecord, String> {
        let id = Uuid::new_v4().to_string();
        let started_at = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO matches (id, session_id, map_name, started_at, start_bankroll, end_bankroll)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![id, session_id, map_name, started_at, start_bankroll],
            )
            .map_err(|e| e.to_string())?;

        Ok(MatchRecord {
            id,
            session_id: session_id.to_string(),
            map_name: map_name.to_string(),
            outcome: None,
            started_at,
            ended_at: None,
            start_bankroll,
            end_bankroll: start_bankroll,
        })
    }

    pub fn end_match(
        &self,
        match_id: &str,
        outcome: Option<&str>,
        end_bankroll: Option<i64>,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "UPDATE matches SET ended_at = ?1, outcome = COALESCE(?2, outcome), end_bankroll = COALESCE(?3, end_bankroll)
                 WHERE id = ?4",
                params![now, outcome, end_bankroll, match_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn create_life(
        &self,
        session_id: &str,
        match_id: &str,
        kit_preset_id: Option<&str>,
        kit_name: &str,
        kit_items: &[KitItemEntry],
        upfront_cost: i64,
    ) -> Result<LifeRecord, String> {
        let id = Uuid::new_v4().to_string();
        let started_at = Utc::now().to_rfc3339();
        let items_json = serde_json::to_string(kit_items).map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "INSERT INTO lives (id, match_id, session_id, kit_preset_id, kit_name, kit_items_json, started_at, upfront_cost, is_active)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1)",
                params![
                    id,
                    match_id,
                    session_id,
                    kit_preset_id,
                    kit_name,
                    items_json,
                    started_at,
                    upfront_cost
                ],
            )
            .map_err(|e| e.to_string())?;

        Ok(LifeRecord {
            id,
            match_id: match_id.to_string(),
            session_id: session_id.to_string(),
            kit_preset_id: kit_preset_id.map(str::to_string),
            kit_name: kit_name.to_string(),
            kit_items: kit_items.to_vec(),
            started_at,
            ended_at: None,
            duration_sec: 0,
            upfront_cost,
            resupply_cost: 0,
            vehicle_cost: 0,
            gross_earnings: 0,
            kills: 0,
            assists: 0,
            revives: 0,
            deaths: 0,
            is_active: true,
        })
    }

    pub fn get_life(&self, life_id: &str) -> Result<Option<LifeRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, match_id, session_id, kit_preset_id, kit_name, kit_items_json,
                        started_at, ended_at, duration_sec, upfront_cost, resupply_cost,
                        vehicle_cost, gross_earnings, kills, assists, revives, deaths, is_active
                 FROM lives WHERE id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map([life_id], |row| {
                let items_str: String = row.get(5)?;
                Ok(LifeRecord {
                    id: row.get(0)?,
                    match_id: row.get(1)?,
                    session_id: row.get(2)?,
                    kit_preset_id: row.get(3)?,
                    kit_name: row.get(4)?,
                    kit_items: serde_json::from_str(&items_str).unwrap_or_default(),
                    started_at: row.get(6)?,
                    ended_at: row.get(7)?,
                    duration_sec: row.get(8)?,
                    upfront_cost: row.get(9)?,
                    resupply_cost: row.get(10)?,
                    vehicle_cost: row.get(11)?,
                    gross_earnings: row.get(12)?,
                    kills: row.get(13)?,
                    assists: row.get(14)?,
                    revives: row.get(15)?,
                    deaths: row.get(16)?,
                    is_active: row.get::<_, i64>(17)? != 0,
                })
            })
            .map_err(|e| e.to_string())?;

        if let Some(r) = rows.next() {
            Ok(Some(r.map_err(|e| e.to_string())?))
        } else {
            Ok(None)
        }
    }

    pub fn update_life(&self, life: &LifeRecord) -> Result<(), String> {
        let items_json = serde_json::to_string(&life.kit_items).map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE lives SET
                    kit_preset_id = ?1,
                    kit_name = ?2,
                    kit_items_json = ?3,
                    ended_at = ?4,
                    duration_sec = ?5,
                    upfront_cost = ?6,
                    resupply_cost = ?7,
                    vehicle_cost = ?8,
                    gross_earnings = ?9,
                    kills = ?10,
                    assists = ?11,
                    revives = ?12,
                    deaths = ?13,
                    is_active = ?14
                 WHERE id = ?15",
                params![
                    life.kit_preset_id,
                    life.kit_name,
                    items_json,
                    life.ended_at,
                    life.duration_sec,
                    life.upfront_cost,
                    life.resupply_cost,
                    life.vehicle_cost,
                    life.gross_earnings,
                    life.kills,
                    life.assists,
                    life.revives,
                    life.deaths,
                    if life.is_active { 1 } else { 0 },
                    life.id
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn insert_cash_event(
        &self,
        session_id: &str,
        match_id: &str,
        life_id: Option<&str>,
        delta: i64,
        bankroll_after: i64,
        event_type: &str,
        source: &str,
        note: Option<&str>,
    ) -> Result<CashEventRecord, String> {
        let id = Uuid::new_v4().to_string();
        let timestamp = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO cash_events (id, session_id, match_id, life_id, timestamp, delta, bankroll_after, event_type, source, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    session_id,
                    match_id,
                    life_id,
                    timestamp,
                    delta,
                    bankroll_after,
                    event_type,
                    source,
                    note
                ],
            )
            .map_err(|e| e.to_string())?;

        Ok(CashEventRecord {
            id,
            session_id: session_id.to_string(),
            match_id: match_id.to_string(),
            life_id: life_id.map(str::to_string),
            timestamp,
            delta,
            bankroll_after,
            event_type: event_type.to_string(),
            source: source.to_string(),
            note: note.map(str::to_string),
        })
    }

    pub fn list_events_for_session(&self, session_id: &str) -> Result<Vec<CashEventRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, session_id, match_id, life_id, timestamp, delta, bankroll_after, event_type, source, note
                 FROM cash_events
                 WHERE session_id = ?1
                 ORDER BY timestamp ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([session_id], |row| {
                Ok(CashEventRecord {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    match_id: row.get(2)?,
                    life_id: row.get(3)?,
                    timestamp: row.get(4)?,
                    delta: row.get(5)?,
                    bankroll_after: row.get(6)?,
                    event_type: row.get(7)?,
                    source: row.get(8)?,
                    note: row.get(9)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn list_lives(&self, include_demo: bool, since_iso: Option<&str>) -> Result<Vec<LifeRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT l.id, l.match_id, l.session_id, l.kit_preset_id, l.kit_name, l.kit_items_json,
                        l.started_at, l.ended_at, l.duration_sec, l.upfront_cost, l.resupply_cost,
                        l.vehicle_cost, l.gross_earnings, l.kills, l.assists, l.revives, l.deaths, l.is_active
                 FROM lives l
                 JOIN sessions s ON s.id = l.session_id
                 WHERE (?1 = 1 OR s.is_demo = 0)
                   AND (?2 IS NULL OR l.started_at >= ?2)
                 ORDER BY l.started_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let inc = if include_demo { 1 } else { 0 };
        let rows = stmt
            .query_map(params![inc, since_iso], |row| {
                let items_str: String = row.get(5)?;
                Ok(LifeRecord {
                    id: row.get(0)?,
                    match_id: row.get(1)?,
                    session_id: row.get(2)?,
                    kit_preset_id: row.get(3)?,
                    kit_name: row.get(4)?,
                    kit_items: serde_json::from_str(&items_str).unwrap_or_default(),
                    started_at: row.get(6)?,
                    ended_at: row.get(7)?,
                    duration_sec: row.get(8)?,
                    upfront_cost: row.get(9)?,
                    resupply_cost: row.get(10)?,
                    vehicle_cost: row.get(11)?,
                    gross_earnings: row.get(12)?,
                    kills: row.get(13)?,
                    assists: row.get(14)?,
                    revives: row.get(15)?,
                    deaths: row.get(16)?,
                    is_active: row.get::<_, i64>(17)? != 0,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn list_session_summaries(&self, include_demo: bool) -> Result<Vec<SessionSummary>, String> {
        let inc = if include_demo { 1 } else { 0 };
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.id, s.started_at, s.ended_at, s.start_bankroll, s.current_bankroll, s.is_demo, s.notes,
                        (SELECT COUNT(*) FROM matches m WHERE m.session_id = s.id),
                        COUNT(l.id),
                        COALESCE(SUM(l.upfront_cost + l.resupply_cost + l.vehicle_cost), 0),
                        COALESCE(SUM(l.gross_earnings), 0),
                        COALESCE(SUM(l.kills), 0),
                        COALESCE(SUM(l.deaths), 0)
                 FROM sessions s
                 LEFT JOIN lives l ON l.session_id = s.id
                 WHERE (?1 = 1 OR s.is_demo = 0)
                 GROUP BY s.id
                 ORDER BY s.started_at DESC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([inc], |row| {
                let total_cost: i64 = row.get(9)?;
                let total_earnings: i64 = row.get(10)?;
                Ok(SessionSummary {
                    session: SessionRecord {
                        id: row.get(0)?,
                        started_at: row.get(1)?,
                        ended_at: row.get(2)?,
                        start_bankroll: row.get(3)?,
                        current_bankroll: row.get(4)?,
                        is_demo: row.get::<_, i64>(5)? != 0,
                        notes: row.get(6)?,
                    },
                    match_count: row.get(7)?,
                    life_count: row.get(8)?,
                    total_cost,
                    total_earnings,
                    net_profit: total_earnings - total_cost,
                    total_kills: row.get(11)?,
                    total_deaths: row.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn get_session_detail(&self, session_id: &str) -> Result<SessionDetail, String> {
        let session = self
            .conn
            .query_row(
                "SELECT id, started_at, ended_at, start_bankroll, current_bankroll, is_demo, notes
                 FROM sessions WHERE id = ?1",
                [session_id],
                |row| {
                    Ok(SessionRecord {
                        id: row.get(0)?,
                        started_at: row.get(1)?,
                        ended_at: row.get(2)?,
                        start_bankroll: row.get(3)?,
                        current_bankroll: row.get(4)?,
                        is_demo: row.get::<_, i64>(5)? != 0,
                        notes: row.get(6)?,
                    })
                },
            )
            .map_err(|e| format!("Session not found: {e}"))?;

        let mut m_stmt = self
            .conn
            .prepare(
                "SELECT id, session_id, map_name, outcome, started_at, ended_at, start_bankroll, end_bankroll
                 FROM matches WHERE session_id = ?1 ORDER BY started_at ASC",
            )
            .map_err(|e| e.to_string())?;
        let matches = m_stmt
            .query_map([session_id], |row| {
                Ok(MatchRecord {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    map_name: row.get(2)?,
                    outcome: row.get(3)?,
                    started_at: row.get(4)?,
                    ended_at: row.get(5)?,
                    start_bankroll: row.get(6)?,
                    end_bankroll: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let mut l_stmt = self
            .conn
            .prepare(
                "SELECT id, match_id, session_id, kit_preset_id, kit_name, kit_items_json,
                        started_at, ended_at, duration_sec, upfront_cost, resupply_cost,
                        vehicle_cost, gross_earnings, kills, assists, revives, deaths, is_active
                 FROM lives WHERE session_id = ?1 ORDER BY started_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let lives = l_stmt
            .query_map([session_id], |row| {
                let items_str: String = row.get(5)?;
                Ok(LifeRecord {
                    id: row.get(0)?,
                    match_id: row.get(1)?,
                    session_id: row.get(2)?,
                    kit_preset_id: row.get(3)?,
                    kit_name: row.get(4)?,
                    kit_items: serde_json::from_str(&items_str).unwrap_or_default(),
                    started_at: row.get(6)?,
                    ended_at: row.get(7)?,
                    duration_sec: row.get(8)?,
                    upfront_cost: row.get(9)?,
                    resupply_cost: row.get(10)?,
                    vehicle_cost: row.get(11)?,
                    gross_earnings: row.get(12)?,
                    kills: row.get(13)?,
                    assists: row.get(14)?,
                    revives: row.get(15)?,
                    deaths: row.get(16)?,
                    is_active: row.get::<_, i64>(17)? != 0,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let events = self.list_events_for_session(session_id)?;

        Ok(SessionDetail {
            session,
            matches,
            lives,
            events,
        })
    }

    pub fn reclassify_cash_event(&self, event_id: &str, new_type: &str) -> Result<(), String> {
        let life_id: Option<String> = self
            .conn
            .query_row(
                "SELECT life_id FROM cash_events WHERE id = ?1",
                [event_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("Event not found: {e}"))?;

        self.conn
            .execute(
                "UPDATE cash_events SET event_type = ?1 WHERE id = ?2",
                params![new_type, event_id],
            )
            .map_err(|e| e.to_string())?;

        if let Some(lid) = life_id {
            self.recalculate_life_totals_from_events(&lid)?;
        }
        Ok(())
    }

    pub fn delete_cash_event(&self, event_id: &str) -> Result<Option<String>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT life_id FROM cash_events WHERE id = ?1")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map([event_id], |r| r.get::<_, Option<String>>(0))
            .map_err(|e| e.to_string())?;
        let life_id = if let Some(row) = rows.next() {
            row.map_err(|e| e.to_string())?
        } else {
            None
        };
        drop(rows);
        drop(stmt);

        self.conn
            .execute("DELETE FROM cash_events WHERE id = ?1", [event_id])
            .map_err(|e| e.to_string())?;

        if let Some(ref lid) = life_id {
            self.recalculate_life_totals_from_events(lid)?;
        }
        Ok(life_id)
    }

    pub fn recalculate_life_totals_from_events(&self, life_id: &str) -> Result<(), String> {
        let mut stmt = self
            .conn
            .prepare("SELECT delta, event_type FROM cash_events WHERE life_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([life_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;

        let mut upfront = 0i64;
        let mut resupply = 0i64;
        let mut vehicle = 0i64;
        let mut earnings = 0i64;

        for r in rows {
            let (delta, etype) = r.map_err(|e| e.to_string())?;
            match etype.as_str() {
                "kit_buy" => upfront += delta.abs(),
                "resupply" => resupply += delta.abs(),
                "vehicle" => vehicle += delta.abs(),
                "earning" => earnings += delta.max(0),
                _ => {
                    if delta > 0 {
                        earnings += delta;
                    }
                }
            }
        }

        self.conn
            .execute(
                "UPDATE lives SET upfront_cost = ?1, resupply_cost = ?2, vehicle_cost = ?3, gross_earnings = ?4 WHERE id = ?5",
                params![upfront, resupply, vehicle, earnings, life_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_life(&self, life_id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM cash_events WHERE life_id = ?1", [life_id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM lives WHERE id = ?1", [life_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn has_demo_data(&self) -> Result<bool, String> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sessions WHERE is_demo = 1", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        Ok(count > 0)
    }

    pub fn clear_demo_data(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM sessions WHERE is_demo = 1", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn wipe_all_tracking_data(&self) -> Result<(), String> {
        for sql in [
            "DELETE FROM cash_events",
            "DELETE FROM lives",
            "DELETE FROM matches",
            "DELETE FROM sessions",
            "DELETE FROM kit_presets",
        ] {
            self.conn.execute(sql, []).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Seeds realistic WARDOGS sample data (marked `is_demo = 1`) so users can
    /// immediately explore Kit Profitability, Money Pits, and Marginal Gear Impact.
    pub fn seed_demo_data(&self) -> Result<(), String> {
        if self.has_demo_data()? {
            return Ok(());
        }

        let kit_budget = vec![
            KitItemEntry { item_id: "demo.m4a1".into(), name: "M4A1 Carbine".into(), category: "weapon".into(), slot: "Primary".into(), price: 1100, quantity: 1 },
            KitItemEntry { item_id: "demo.reddot".into(), name: "Holo Red Dot".into(), category: "attachment".into(), slot: "Sight".into(), price: 250, quantity: 1 },
            KitItemEntry { item_id: "demo.armor_t2".into(), name: "Medium Plate Carrier".into(), category: "armor".into(), slot: "Armor".into(), price: 450, quantity: 1 },
            KitItemEntry { item_id: "demo.ammo_556".into(), name: "5.56mm Mags".into(), category: "ammo".into(), slot: "Ammo".into(), price: 120, quantity: 2 },
            KitItemEntry { item_id: "demo.medkit".into(), name: "Trauma Kit".into(), category: "medical".into(), slot: "Medical".into(), price: 150, quantity: 1 },
        ];
        let kit_medic = vec![
            KitItemEntry { item_id: "demo.mp5".into(), name: "MP5A3".into(), category: "weapon".into(), slot: "Primary".into(), price: 800, quantity: 1 },
            KitItemEntry { item_id: "demo.reddot".into(), name: "Holo Red Dot".into(), category: "attachment".into(), slot: "Sight".into(), price: 250, quantity: 1 },
            KitItemEntry { item_id: "demo.armor_t2".into(), name: "Medium Plate Carrier".into(), category: "armor".into(), slot: "Armor".into(), price: 450, quantity: 1 },
            KitItemEntry { item_id: "demo.defib".into(), name: "Field Defibrillator".into(), category: "medical".into(), slot: "Medical".into(), price: 200, quantity: 1 },
            KitItemEntry { item_id: "demo.smoke".into(), name: "Smoke Grenade".into(), category: "throwable".into(), slot: "Throwable".into(), price: 90, quantity: 2 },
        ];
        let kit_heavy_trap = vec![
            KitItemEntry { item_id: "demo.m4a1".into(), name: "M4A1 Carbine".into(), category: "weapon".into(), slot: "Primary".into(), price: 1100, quantity: 1 },
            KitItemEntry { item_id: "demo.acog4x".into(), name: "4x Hybrid Scope".into(), category: "attachment".into(), slot: "Sight".into(), price: 780, quantity: 1 },
            KitItemEntry { item_id: "demo.armor_t3".into(), name: "Heavy Juggernaut Rig".into(), category: "armor".into(), slot: "Armor".into(), price: 1850, quantity: 1 },
            KitItemEntry { item_id: "demo.suppressor".into(), name: "Tactical Suppressor".into(), category: "attachment".into(), slot: "Muzzle".into(), price: 620, quantity: 1 },
            KitItemEntry { item_id: "demo.frag".into(), name: "Frag Grenade".into(), category: "throwable".into(), slot: "Throwable".into(), price: 220, quantity: 2 },
        ];
        let kit_recon_pit = vec![
            KitItemEntry { item_id: "demo.sniper".into(), name: "M24 Marksman".into(), category: "weapon".into(), slot: "Primary".into(), price: 2400, quantity: 1 },
            KitItemEntry { item_id: "demo.scope10x".into(), name: "6-10x Scope MOA".into(), category: "attachment".into(), slot: "Sight".into(), price: 1050, quantity: 1 },
            KitItemEntry { item_id: "demo.ghillie".into(), name: "Ghillie Suit".into(), category: "armor".into(), slot: "Armor".into(), price: 950, quantity: 1 },
        ];

        // Also seed presets if user has none yet
        if self.list_kit_presets()?.is_empty() {
            self.save_kit_preset(None, "Budget Rifleman".into(), Some("Assault".into()), Some(1), kit_budget.clone())?;
            self.save_kit_preset(None, "Squad Medic".into(), Some("Medic".into()), Some(2), kit_medic.clone())?;
            self.save_kit_preset(None, "Heavy Assault (T3)".into(), Some("Assault".into()), Some(3), kit_heavy_trap.clone())?;
            self.save_kit_preset(None, "Long-Range Recon".into(), Some("Recon".into()), Some(4), kit_recon_pit.clone())?;
        }

        let base_time = Utc::now() - Duration::hours(3);
        let session_id = Uuid::new_v4().to_string();
        let mut bankroll = 24_000i64;

        self.conn
            .execute(
                "INSERT INTO sessions (id, started_at, ended_at, start_bankroll, current_bankroll, is_demo, notes)
                 VALUES (?1, ?2, ?3, ?4, ?4, 1, 'Sample demo session — clear anytime')",
                params![
                    session_id,
                    base_time.to_rfc3339(),
                    (base_time + Duration::minutes(145)).to_rfc3339(),
                    bankroll
                ],
            )
            .map_err(|e| e.to_string())?;

        let match_id = Uuid::new_v4().to_string();
        self.conn
            .execute(
                "INSERT INTO matches (id, session_id, map_name, outcome, started_at, ended_at, start_bankroll, end_bankroll)
                 VALUES (?1, ?2, 'Kavkazi Control Zone', 'Victory', ?3, ?4, ?5, ?5)",
                params![
                    match_id,
                    session_id,
                    base_time.to_rfc3339(),
                    (base_time + Duration::minutes(140)).to_rfc3339(),
                    bankroll
                ],
            )
            .map_err(|e| e.to_string())?;

        // (kit_name, items, upfront, resupply, vehicle, earnings, duration_sec, kills, assists, revives, died)
        let runs: Vec<(&str, &Vec<KitItemEntry>, i64, i64, i64, i64, i64, i64, i64, i64, i64)> = vec![
            // Budget Rifleman (7 lives — reliable Printer)
            ("Budget Rifleman", &kit_budget, 2190, 240, 0, 4100, 310, 4, 2, 1, 1),
            ("Budget Rifleman", &kit_budget, 2190, 360, 0, 5200, 420, 5, 1, 0, 1),
            ("Budget Rifleman", &kit_budget, 2190, 120, 0, 1800, 145, 1, 1, 0, 1),
            ("Budget Rifleman", &kit_budget, 2190, 240, 0, 3600, 290, 3, 2, 1, 1),
            ("Budget Rifleman", &kit_budget, 2190, 120, 0, 4500, 340, 4, 0, 2, 1),
            ("Budget Rifleman", &kit_budget, 2190, 240, 0, 3950, 305, 3, 1, 0, 1),
            ("Budget Rifleman", &kit_budget, 2190, 120, 0, 2900, 260, 2, 2, 1, 1),
            // Squad Medic (6 lives — high ROI Printer)
            ("Squad Medic", &kit_medic, 1880, 180, 0, 4800, 390, 2, 3, 7, 1),
            ("Squad Medic", &kit_medic, 1880, 90, 0, 3900, 320, 1, 2, 6, 1),
            ("Squad Medic", &kit_medic, 1880, 180, 0, 5400, 440, 2, 4, 9, 1),
            ("Squad Medic", &kit_medic, 1880, 90, 0, 2450, 210, 1, 1, 4, 1),
            ("Squad Medic", &kit_medic, 1880, 180, 0, 4200, 360, 2, 2, 6, 1),
            ("Squad Medic", &kit_medic, 1880, 0, 0, 1600, 130, 0, 1, 2, 1),
            // Heavy Assault T3 (6 lives — Trap Kit: good K/D, negative cash!)
            ("Heavy Assault (T3)", &kit_heavy_trap, 4790, 620, 0, 4100, 325, 4, 1, 0, 1),
            ("Heavy Assault (T3)", &kit_heavy_trap, 4790, 480, 0, 3200, 260, 3, 2, 0, 1),
            ("Heavy Assault (T3)", &kit_heavy_trap, 4790, 520, 0, 5600, 380, 5, 1, 0, 1),
            ("Heavy Assault (T3)", &kit_heavy_trap, 4790, 350, 0, 2100, 175, 2, 0, 0, 1),
            ("Heavy Assault (T3)", &kit_heavy_trap, 4790, 480, 0, 3850, 310, 4, 1, 0, 1),
            ("Heavy Assault (T3)", &kit_heavy_trap, 4790, 350, 0, 2900, 240, 3, 1, 0, 1),
            // Long-Range Recon (5 lives — Money Pit + one bad vehicle pull)
            ("Long-Range Recon", &kit_recon_pit, 4400, 220, 0, 1950, 380, 2, 1, 0, 1),
            ("Long-Range Recon", &kit_recon_pit, 4400, 180, 0, 2600, 410, 3, 0, 0, 1),
            ("Long-Range Recon", &kit_recon_pit, 4400, 0, 0, 900, 160, 1, 0, 0, 1),
            ("Long-Range Recon", &kit_recon_pit, 4400, 220, 8500, 3100, 290, 2, 1, 0, 1),
            ("Long-Range Recon", &kit_recon_pit, 4400, 180, 0, 1800, 340, 1, 1, 0, 1),
        ];

        let mut cursor = base_time;
        for (kit_name, items, upfront, resupply, vehicle, earnings, dur, k, a, rev, d) in runs {
            let life_id = Uuid::new_v4().to_string();
            let started = cursor;
            let ended = cursor + Duration::seconds(dur);
            let items_json = serde_json::to_string(items).unwrap_or_else(|_| "[]".into());

            self.conn
                .execute(
                    "INSERT INTO lives (id, match_id, session_id, kit_name, kit_items_json, started_at, ended_at, duration_sec, upfront_cost, resupply_cost, vehicle_cost, gross_earnings, kills, assists, revives, deaths, is_active)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 0)",
                    params![
                        life_id,
                        match_id,
                        session_id,
                        kit_name,
                        items_json,
                        started.to_rfc3339(),
                        ended.to_rfc3339(),
                        dur,
                        upfront,
                        resupply,
                        vehicle,
                        earnings,
                        k,
                        a,
                        rev,
                        d
                    ],
                )
                .map_err(|e| e.to_string())?;

            bankroll -= upfront;
            self.conn
                .execute(
                    "INSERT INTO cash_events (id, session_id, match_id, life_id, timestamp, delta, bankroll_after, event_type, source, note)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'kit_buy', 'demo', ?8)",
                    params![Uuid::new_v4().to_string(), session_id, match_id, life_id, started.to_rfc3339(), -upfront, bankroll, kit_name],
                )
                .map_err(|e| e.to_string())?;

            if vehicle > 0 {
                bankroll -= vehicle;
                self.conn
                    .execute(
                        "INSERT INTO cash_events (id, session_id, match_id, life_id, timestamp, delta, bankroll_after, event_type, source, note)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'vehicle', 'demo', 'Light Transport / Heli')",
                        params![Uuid::new_v4().to_string(), session_id, match_id, life_id, (started + Duration::seconds(40)).to_rfc3339(), -vehicle, bankroll],
                    )
                    .map_err(|e| e.to_string())?;
            }

            if resupply > 0 {
                bankroll -= resupply;
                self.conn
                    .execute(
                        "INSERT INTO cash_events (id, session_id, match_id, life_id, timestamp, delta, bankroll_after, event_type, source, note)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'resupply', 'demo', 'Ammo & Meds')",
                        params![Uuid::new_v4().to_string(), session_id, match_id, life_id, (started + Duration::seconds(dur / 2)).to_rfc3339(), -resupply, bankroll],
                    )
                    .map_err(|e| e.to_string())?;
            }

            bankroll += earnings;
            self.conn
                .execute(
                    "INSERT INTO cash_events (id, session_id, match_id, life_id, timestamp, delta, bankroll_after, event_type, source, note)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'earning', 'demo', 'Match combat & objectives')",
                    params![Uuid::new_v4().to_string(), session_id, match_id, life_id, (ended - Duration::seconds(10)).to_rfc3339(), earnings, bankroll],
                )
                .map_err(|e| e.to_string())?;

            cursor = ended + Duration::seconds(20);
        }

        self.conn
            .execute(
                "UPDATE sessions SET current_bankroll = ?1 WHERE id = ?2",
                params![bankroll, session_id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE matches SET end_bankroll = ?1 WHERE id = ?2",
                params![bankroll, match_id],
            )
            .map_err(|e| e.to_string())?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_migrations_and_crud() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.get_meta("schema_version").unwrap().as_deref(), Some("2"));

        let preset = db
            .save_kit_preset(
                None,
                "Test Rifle".into(),
                Some("Assault".into()),
                Some(1),
                vec![KitItemEntry {
                    item_id: "Id.Item.A91".into(),
                    name: "A-91".into(),
                    category: "weapon".into(),
                    slot: "Primary".into(),
                    price: 1500,
                    quantity: 1,
                }],
            )
            .unwrap();
        assert_eq!(preset.total_cost, 1500);
        assert_eq!(db.get_kit_preset_by_hotkey(1).unwrap().unwrap().id, preset.id);

        let session = db.create_session(Some(10_000), false, None).unwrap();
        let m = db.create_match(&session.id, "Europe", Some(10_000)).unwrap();
        let life = db
            .create_life(&session.id, &m.id, Some(&preset.id), &preset.name, &preset.items, 1500)
            .unwrap();

        let ev1 = db
            .insert_cash_event(&session.id, &m.id, Some(&life.id), -1500, 8500, "kit_buy", "manual", None)
            .unwrap();
        let ev2 = db
            .insert_cash_event(&session.id, &m.id, Some(&life.id), -300, 8200, "resupply", "manual", None)
            .unwrap();
        let _ev3 = db
            .insert_cash_event(&session.id, &m.id, Some(&life.id), 2800, 11000, "earning", "manual", None)
            .unwrap();

        db.recalculate_life_totals_from_events(&life.id).unwrap();
        let detail = db.get_session_detail(&session.id).unwrap();
        assert_eq!(detail.lives[0].upfront_cost, 1500);
        assert_eq!(detail.lives[0].resupply_cost, 300);
        assert_eq!(detail.lives[0].gross_earnings, 2800);
        assert_eq!(detail.lives[0].net_profit(), 1000);
        assert!(detail.lives[0].broke_even());

        // Reclassify ev2 as vehicle
        db.reclassify_cash_event(&ev2.id, "vehicle").unwrap();
        let detail2 = db.get_session_detail(&session.id).unwrap();
        assert_eq!(detail2.lives[0].resupply_cost, 0);
        assert_eq!(detail2.lives[0].vehicle_cost, 300);
        assert_eq!(ev1.delta, -1500);
    }

    #[test]
    fn test_demo_seed_and_clear() {
        let db = Database::open_in_memory().unwrap();
        assert!(!db.has_demo_data().unwrap());
        db.seed_demo_data().unwrap();
        assert!(db.has_demo_data().unwrap());
        assert_eq!(db.list_lives(true, None).unwrap().len(), 24);
        assert_eq!(db.list_lives(false, None).unwrap().len(), 0);
        db.clear_demo_data().unwrap();
        assert!(!db.has_demo_data().unwrap());
        assert_eq!(db.list_lives(true, None).unwrap().len(), 0);
    }

    #[test]
    fn test_list_all_catalog_items_does_not_truncate_past_500() {
        let mut db = Database::open_in_memory().unwrap();
        let mut items: Vec<CatalogItem> = (0..604)
            .map(|i| CatalogItem {
                id: format!("item.{i:04}"),
                name: format!("Item {i:04}"),
                category: "attachment".into(),
                slot: "Attachment".into(),
                subtitle: None,
                price: 100 + i as i64,
                unlock_role: None,
                unlock_level: None,
                unlock_cost: None,
                icon_path: None,
                tags: vec![],
                stats: serde_json::json!({}),
            })
            .collect();
        items.push(CatalogItem {
            id: "Id.Item.M500".into(),
            name: "M500".into(),
            category: "weapon".into(),
            slot: "Primary".into(),
            subtitle: Some("Shotgun".into()),
            price: 0,
            unlock_role: None,
            unlock_level: None,
            unlock_cost: None,
            icon_path: None,
            tags: vec![],
            stats: serde_json::json!({}),
        });
        db.replace_catalog_items(&items).unwrap();
        let all = db.list_all_catalog_items().unwrap();
        assert_eq!(all.len(), 605);
        assert!(all.iter().any(|i| i.name == "M500"));
    }

    #[test]
    fn test_wipe_all_tracking_data_preserves_catalog_and_settings() {
        let mut db = Database::open_in_memory().unwrap();
        db.seed_demo_data().unwrap();
        db.replace_catalog_items(&[CatalogItem {
            id: "Id.Item.M500".into(),
            name: "M500".into(),
            category: "weapon".into(),
            slot: "Primary".into(),
            subtitle: Some("Shotgun".into()),
            price: 1200,
            unlock_role: None,
            unlock_level: None,
            unlock_cost: None,
            icon_path: None,
            tags: vec![],
            stats: serde_json::json!({}),
        }])
        .unwrap();
        db.set_meta("ocr_config", "{\"poll_ms\":600}").unwrap();
        db.set_meta("app_settings", "{\"overlay_opacity\":0.85}").unwrap();

        assert!(!db.list_session_summaries(true).unwrap().is_empty());
        assert!(!db.list_lives(true, None).unwrap().is_empty());
        assert!(!db.list_kit_presets().unwrap().is_empty());

        db.wipe_all_tracking_data().unwrap();

        assert!(db.list_session_summaries(true).unwrap().is_empty());
        assert!(db.list_lives(true, None).unwrap().is_empty());
        assert!(db.list_kit_presets().unwrap().is_empty());
        assert_eq!(db.list_all_catalog_items().unwrap().len(), 1);
        assert_eq!(
            db.get_meta("ocr_config").unwrap().as_deref(),
            Some("{\"poll_ms\":600}")
        );
        assert_eq!(
            db.get_meta("app_settings").unwrap().as_deref(),
            Some("{\"overlay_opacity\":0.85}")
        );
    }
}
