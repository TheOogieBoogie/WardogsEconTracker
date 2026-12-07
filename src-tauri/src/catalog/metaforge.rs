use crate::db::{CatalogItem, Database, RewardRates};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub const METAFORGE_BASE: &str = "https://metaforge.app/api/wardogs";
pub const APP_USER_AGENT: &str =
    "WardogsEconTracker/0.1.3 (+https://github.com/TheOogieBoogie/WardogsEconTracker)";

// ── Public Serializable Bundle Types ─────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EconomyActionSummary {
    pub tag: String,
    pub group: String,
    pub family: String,
    pub player_label: String,
    pub slug: Option<String>,
    pub base_cash: Option<i64>,
    pub cz_cash: Option<i64>,
    pub hz_cash: Option<i64>,
    pub base_xp: Option<i64>,
    pub cz_xp: Option<i64>,
    pub hz_xp: Option<i64>,
    pub bonuses: Vec<String>,
    pub diminish_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EconomyData {
    pub generated_at: Option<String>,
    pub actions: Vec<EconomyActionSummary>,
    pub placement: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProgressionLevel {
    pub level: i64,
    pub total_xp: i64,
    pub xp_from_previous: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProgressionRoleSummary {
    pub id: String,
    pub name: String,
    pub max_level: i64,
    pub total_xp_to_max: i64,
    pub levels: Vec<ProgressionLevel>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UnlockTrack {
    pub role: String,
    pub level: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProgressionUnlockEntry {
    pub id: String,
    pub slug: Option<String>,
    pub name: String,
    pub tab: String,
    pub subcategory: Option<String>,
    pub role: String,
    pub level: i64,
    pub total_xp: i64,
    pub cash: i64,
    pub in_database: bool,
    pub other_tracks: Vec<UnlockTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProgressionData {
    pub generated_at: Option<String>,
    pub roles: Vec<ProgressionRoleSummary>,
    pub unlocks: Vec<ProgressionUnlockEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MetaForgeBundle {
    pub synced_at: Option<String>,
    pub build_title: Option<String>,
    pub ballistics: Option<Value>,
    pub economy: Option<EconomyData>,
    pub progression: Option<ProgressionData>,
    pub changelog: Option<Value>,
    pub patch_notes: Option<Value>,
    pub vehicles: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SteamPlayerPoint {
    pub ts: i64,
    pub players: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SteamPlayersSnapshot {
    pub now: i64,
    pub peak_24h: i64,
    pub all_time_peak: i64,
    pub all_time_day: Option<String>,
    pub points: Vec<SteamPlayerPoint>,
    pub fetched_at: i64,
}

#[derive(Debug, Default)]
pub struct MetaForgeSyncPayload {
    pub database_json: Option<String>,
    pub attachment_stats_json: Option<String>,
    pub ballistics_json: Option<String>,
    pub vehicles_json: Option<String>,
    pub economy_json: Option<String>,
    pub progression_json: Option<String>,
    pub changelog_json: Option<String>,
    pub patch_notes_json: Option<String>,
}

// ── Fetching ─────────────────────────────────────────────────────────────────

async fn fetch_optional_text(client: &reqwest::Client, path: &str) -> Option<String> {
    let url = format!("{METAFORGE_BASE}/{path}");
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.text().await.ok()
}

pub async fn fetch_metaforge_sync(client: &reqwest::Client) -> MetaForgeSyncPayload {
    let (
        database_json,
        attachment_stats_json,
        ballistics_json,
        vehicles_json,
        economy_json,
        progression_json,
        changelog_json,
        patch_notes_json,
    ) = tokio::join!(
        fetch_optional_text(client, "database"),
        fetch_optional_text(client, "attachment-stats"),
        fetch_optional_text(client, "ballistics"),
        fetch_optional_text(client, "vehicles"),
        fetch_optional_text(client, "economy"),
        fetch_optional_text(client, "progression"),
        fetch_optional_text(client, "changelog"),
        fetch_optional_text(client, "patch-notes"),
    );

    MetaForgeSyncPayload {
        database_json,
        attachment_stats_json,
        ballistics_json,
        vehicles_json,
        economy_json,
        progression_json,
        changelog_json,
        patch_notes_json,
    }
}

pub async fn fetch_steam_players() -> Result<SteamPlayersSnapshot, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent(APP_USER_AGENT)
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(format!("{METAFORGE_BASE}/steam-players"))
        .send()
        .await
        .map_err(|e| format!("Failed to reach MetaForge steam-players: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "MetaForge steam-players returned HTTP {}",
            resp.status()
        ));
    }

    let root: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid steam-players JSON: {e}"))?;

    let stats = root.get("stats");
    let now = stats
        .and_then(|s| s.get("now"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let peak_24h = stats
        .and_then(|s| s.get("peak24h"))
        .and_then(Value::as_i64)
        .or_else(|| root.get("peak").and_then(Value::as_i64))
        .unwrap_or(0);
    let all_time_peak = stats
        .and_then(|s| s.get("allTime"))
        .and_then(|a| a.get("peak"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let all_time_day = stats
        .and_then(|s| s.get("allTime"))
        .and_then(|a| a.get("day"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let fetched_at = root
        .get("fetched_at")
        .and_then(Value::as_i64)
        .unwrap_or_else(|| Utc::now().timestamp_millis());

    let points = root
        .get("points")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    let ts = p.get("ts").and_then(Value::as_i64)?;
                    let players = p.get("players").and_then(Value::as_i64)?;
                    Some(SteamPlayerPoint { ts, players })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(SteamPlayersSnapshot {
        now,
        peak_24h,
        all_time_peak,
        all_time_day,
        points,
        fetched_at,
    })
}

// ── Economy Parser ───────────────────────────────────────────────────────────

fn clean_when_condition(raw: &str) -> String {
    let mut s = raw
        .replace("ALL(", "")
        .replace("ANY(", "")
        .replace("NONE(", "Not ")
        .replace(')', "");
    s = s.replace("Instigator.", "").replace("Target.", "");
    let mut out = String::with_capacity(s.len() + 8);
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if i > 0
            && c.is_uppercase()
            && chars[i - 1].is_lowercase()
            && !out.ends_with(' ')
        {
            out.push(' ');
        }
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct EvaluatedRule {
    base: Option<i64>,
    cz: Option<i64>,
    hz: Option<i64>,
    bonuses: Vec<String>,
    diminish_note: Option<String>,
}

fn evaluate_term_block(block: &Value, is_cash: bool) -> EvaluatedRule {
    let mut out = EvaluatedRule {
        base: None,
        cz: None,
        hz: None,
        bonuses: Vec::new(),
        diminish_note: None,
    };

    let Some(terms) = block.get("terms").and_then(Value::as_array) else {
        return out;
    };

    let mut base_reward: Option<f64> = None;
    let mut zone_base_mult: Option<f64> = None;
    let mut zone_cz_mult: Option<f64> = None;
    let mut zone_hz_mult: Option<f64> = None;
    let mut diminish_pct: Option<f64> = None;
    let mut diminish_max: Option<i64> = None;

    for term in terms {
        let name = term
            .get("term")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let base_val = term
            .get("base")
            .and_then(|b| b.get("value"))
            .and_then(Value::as_f64);
        let options = term.get("options").and_then(Value::as_array);

        match name {
            "BaseReward" | "BaseValue" | "BaseXP" | "BaseXp" => {
                if let Some(v) = base_val {
                    if v > 0.0 {
                        base_reward = Some(v);
                    }
                }
                if let Some(opts) = options {
                    for opt in opts {
                        let Some(ov) = opt.get("value").and_then(Value::as_f64) else {
                            continue;
                        };
                        if ov <= 0.0 {
                            continue;
                        }
                        if base_reward.is_none() {
                            base_reward = Some(ov);
                        }
                        if is_cash {
                            let when = opt
                                .get("when")
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            if !when.is_empty()
                                && base_reward.is_some_and(|b| (ov - b).abs() >= 1.0)
                                && out.bonuses.len() < 4
                            {
                                let label = clean_when_condition(when);
                                let formatted = format!("{label}: ${}", ov.round() as i64);
                                if !out.bonuses.contains(&formatted) {
                                    out.bonuses.push(formatted);
                                }
                            }
                        }
                    }
                }
            }
            "InstigatorZoneModifier" | "TargetZoneModifier" | "ZoneModifier" => {
                if zone_base_mult.is_none() {
                    zone_base_mult = base_val;
                }
                if let Some(opts) = options {
                    for opt in opts {
                        let Some(ov) = opt.get("value").and_then(Value::as_f64) else {
                            continue;
                        };
                        let when = opt
                            .get("when")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        if when.contains("InControlZone") && zone_cz_mult.is_none() {
                            zone_cz_mult = Some(ov);
                        } else if when.contains("InHotZone") {
                            if !when.contains("Magnet") || zone_hz_mult.is_none() {
                                zone_hz_mult = Some(ov);
                            }
                        }
                    }
                }
            }
            "LastVictimReductionModifier" => {
                if let Some(v) = base_val {
                    if v > 0.0 {
                        diminish_pct = Some(v);
                    }
                }
            }
            "LastVictimCountMax" => {
                if let Some(v) = base_val {
                    if v > 0.0 {
                        diminish_max = Some(v.round() as i64);
                    }
                }
            }
            _ => {}
        }
    }

    if let Some(base) = base_reward {
        let z_base = zone_base_mult.unwrap_or(1.0);
        let z_cz = zone_cz_mult.unwrap_or(z_base);
        let z_hz = zone_hz_mult.unwrap_or(z_cz);

        let b_val = (base * z_base).round() as i64;
        let c_val = (base * z_cz).round() as i64;
        let h_val = (base * z_hz).round() as i64;

        out.base = Some(b_val);
        out.cz = Some(c_val);
        out.hz = Some(h_val);
    }

    if let Some(pct) = diminish_pct {
        let pct_i = (pct * 100.0).round() as i64;
        out.diminish_note = Some(match diminish_max {
            Some(m) => format!("-{pct_i}% per repeat victim (max {m}x)"),
            None => format!("-{pct_i}% per repeat victim"),
        });
    }

    out
}

pub fn parse_economy_data(raw: &str) -> Option<EconomyData> {
    let root: Value = serde_json::from_str(raw).ok()?;
    let generated_at = root
        .get("generatedAt")
        .and_then(Value::as_str)
        .map(str::to_string);
    let placement = root.get("placement").cloned();

    let mut actions = Vec::new();
    if let Some(arr) = root.get("actions").and_then(Value::as_array) {
        for entry in arr {
            let tag = entry
                .get("tag")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let group = entry
                .get("group")
                .and_then(Value::as_str)
                .unwrap_or("Other")
                .to_string();
            let family = entry
                .get("family")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let player_label = entry
                .get("playerLabel")
                .or_else(|| entry.get("familyLabel"))
                .or_else(|| entry.get("name"))
                .and_then(Value::as_str)
                .unwrap_or(&tag)
                .trim()
                .to_string();
            let slug = entry
                .get("slug")
                .and_then(Value::as_str)
                .map(str::to_string);

            let cash_eval = entry
                .get("cash")
                .map(|b| evaluate_term_block(b, true))
                .unwrap_or(EvaluatedRule {
                    base: None,
                    cz: None,
                    hz: None,
                    bonuses: Vec::new(),
                    diminish_note: None,
                });
            let xp_eval = entry
                .get("xp")
                .map(|b| evaluate_term_block(b, false))
                .unwrap_or(EvaluatedRule {
                    base: None,
                    cz: None,
                    hz: None,
                    bonuses: Vec::new(),
                    diminish_note: None,
                });

            if cash_eval.base.is_none() && xp_eval.base.is_none() {
                continue;
            }

            actions.push(EconomyActionSummary {
                tag,
                group,
                family,
                player_label,
                slug,
                base_cash: cash_eval.base,
                cz_cash: cash_eval.cz,
                hz_cash: cash_eval.hz,
                base_xp: xp_eval.base,
                cz_xp: xp_eval.cz,
                hz_xp: xp_eval.hz,
                bonuses: cash_eval.bonuses,
                diminish_note: cash_eval.diminish_note.or(xp_eval.diminish_note),
            });
        }
    }

    actions.sort_by(|a, b| {
        a.group
            .cmp(&b.group)
            .then_with(|| {
                let b_cash = b.hz_cash.or(b.base_cash).unwrap_or(0);
                let a_cash = a.hz_cash.or(a.base_cash).unwrap_or(0);
                b_cash.cmp(&a_cash)
            })
            .then_with(|| a.player_label.cmp(&b.player_label))
    });

    Some(EconomyData {
        generated_at,
        actions,
        placement,
    })
}

pub fn apply_economy_to_reward_rates(econ: &EconomyData, rates: &mut RewardRates) {
    for action in &econ.actions {
        if action.tag == "Challenges.Rewards.PlayerKill" || action.family == "PlayerKill" {
            if let Some(b) = action.base_cash.filter(|&v| v > 0) {
                rates.kill_base = b;
            }
            if let Some(c) = action.cz_cash.filter(|&v| v > 0) {
                rates.kill_cz = c;
            }
            if let Some(h) = action.hz_cash.filter(|&v| v > 0) {
                rates.kill_hz = h;
            }
        } else if action.family.eq_ignore_ascii_case("Revive")
            && action.tag.to_lowercase().contains("revive")
        {
            if let Some(b) = action.base_cash.filter(|&v| v > 0) {
                rates.revive_base = b;
            }
            if let Some(c) = action.cz_cash.filter(|&v| v > 0) {
                rates.revive_cz = c;
            }
            if let Some(h) = action.hz_cash.filter(|&v| v > 0) {
                rates.revive_hz = h;
            }
        }
    }
}

// ── Progression Parser ───────────────────────────────────────────────────────

pub fn parse_progression_data(raw: &str) -> Option<ProgressionData> {
    let root: Value = serde_json::from_str(raw).ok()?;
    let generated_at = root
        .get("generatedAt")
        .and_then(Value::as_str)
        .map(str::to_string);

    let mut roles = Vec::new();
    if let Some(arr) = root.get("roles").and_then(Value::as_array) {
        for r in arr {
            let id = r.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
            let name = r.get("name").and_then(Value::as_str).unwrap_or(&id).to_string();
            let max_level = r.get("maxLevel").and_then(Value::as_i64).unwrap_or(100);
            let total_xp_to_max = r.get("totalXpToMax").and_then(Value::as_i64).unwrap_or(0);
            let levels = r
                .get("levels")
                .and_then(Value::as_array)
                .map(|lvls| {
                    lvls.iter()
                        .filter_map(|l| {
                            Some(ProgressionLevel {
                                level: l.get("level").and_then(Value::as_i64)?,
                                total_xp: l.get("totalXp").and_then(Value::as_i64).unwrap_or(0),
                                xp_from_previous: l
                                    .get("xpFromPrevious")
                                    .and_then(Value::as_i64)
                                    .unwrap_or(0),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !id.is_empty() {
                roles.push(ProgressionRoleSummary {
                    id,
                    name,
                    max_level,
                    total_xp_to_max,
                    levels,
                });
            }
        }
    }

    let mut unlocks = Vec::new();
    if let Some(arr) = root.get("unlocks").and_then(Value::as_array) {
        for u in arr {
            let id = u.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
            let name = u.get("name").and_then(Value::as_str).unwrap_or(&id).to_string();
            if id.is_empty() {
                continue;
            }
            let other_tracks = u
                .get("otherTracks")
                .and_then(Value::as_array)
                .map(|tracks| {
                    tracks
                        .iter()
                        .filter_map(|t| {
                            Some(UnlockTrack {
                                role: t.get("role").and_then(Value::as_str)?.to_string(),
                                level: t.get("level").and_then(Value::as_i64)?,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            unlocks.push(ProgressionUnlockEntry {
                id,
                slug: u.get("slug").and_then(Value::as_str).map(str::to_string),
                name,
                tab: u.get("tab").and_then(Value::as_str).unwrap_or("other").to_string(),
                subcategory: u
                    .get("subcategory")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                role: u.get("role").and_then(Value::as_str).unwrap_or("").to_string(),
                level: u.get("level").and_then(Value::as_i64).unwrap_or(0),
                total_xp: u.get("totalXp").and_then(Value::as_i64).unwrap_or(0),
                cash: u.get("cash").and_then(Value::as_i64).unwrap_or(0),
                in_database: u
                    .get("inDatabase")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
                other_tracks,
            });
        }
    }

    Some(ProgressionData {
        generated_at,
        roles,
        unlocks,
    })
}

// ── Catalog Enrichment ───────────────────────────────────────────────────────

fn map_metaforge_tab(tab: &str, subcategory: Option<&str>) -> (String, String) {
    let sub = subcategory.unwrap_or_default();
    match tab {
        "weapons" | "mounted-weapons" => {
            let slot = if sub.eq_ignore_ascii_case("Pistol") {
                "Secondary"
            } else {
                "Primary"
            };
            ("weapon".into(), slot.into())
        }
        "attachments" => ("attachment".into(), if sub.is_empty() { "Attachment" } else { sub }.into()),
        "ammunition" => ("ammo".into(), "Ammo".into()),
        "armor" => ("armor".into(), if sub.is_empty() { "Armor" } else { sub }.into()),
        "vehicles" => ("vehicle".into(), "Vehicle".into()),
        "throwables" => ("throwable".into(), "Throwable".into()),
        "equipment" => {
            let sl = sub.to_lowercase();
            if sl.contains("med") || sl.contains("heal") {
                ("medical".into(), "Medical".into())
            } else {
                ("utility".into(), "Utility".into())
            }
        }
        "storage" | "deployables" | "buildables" | "keycards" => ("utility".into(), "Utility".into()),
        _ => ("utility".into(), "Utility".into()),
    }
}

pub fn enrich_items_with_metaforge(
    items: &mut Vec<CatalogItem>,
    db_json: Option<&str>,
    att_stats_json: Option<&str>,
    ballistics_json: Option<&str>,
    vehicles_json: Option<&str>,
    progression: Option<&ProgressionData>,
) {
    // Index attachment-stats by slug
    let mut att_modifiers_by_slug: HashMap<String, Value> = HashMap::new();
    if let Some(raw) = att_stats_json {
        if let Ok(root) = serde_json::from_str::<Value>(raw) {
            if let Some(map) = root.get("attachments").and_then(Value::as_object) {
                for (slug, entry) in map {
                    if let Some(mods) = entry.get("modifiers") {
                        att_modifiers_by_slug.insert(slug.to_lowercase(), mods.clone());
                    }
                }
            }
        }
    }

    // Index ballistics weapons by lowercase id & slug
    let mut ballistics_by_id: HashMap<String, Value> = HashMap::new();
    let mut ballistics_by_slug: HashMap<String, Value> = HashMap::new();
    if let Some(raw) = ballistics_json {
        if let Ok(root) = serde_json::from_str::<Value>(raw) {
            if let Some(weapons) = root.get("weapons").and_then(Value::as_array) {
                for w in weapons {
                    if let Some(id) = w.get("id").and_then(Value::as_str) {
                        ballistics_by_id.insert(id.to_lowercase(), w.clone());
                    }
                    if let Some(slug) = w.get("slug").and_then(Value::as_str) {
                        ballistics_by_slug.insert(slug.to_lowercase(), w.clone());
                    }
                }
            }
        }
    }

    // Index vehicle protection/components by slug
    let mut vehicle_info_by_slug: HashMap<String, Value> = HashMap::new();
    if let Some(raw) = vehicles_json {
        if let Ok(root) = serde_json::from_str::<Value>(raw) {
            if let Some(map) = root.get("vehicles").and_then(Value::as_object) {
                for (slug, entry) in map {
                    vehicle_info_by_slug.insert(slug.to_lowercase(), entry.clone());
                }
            }
        }
    }

    // Index progression unlock XP by lowercase id
    let mut unlock_xp_by_id: HashMap<String, i64> = HashMap::new();
    if let Some(prog) = progression {
        for u in &prog.unlocks {
            if u.total_xp > 0 {
                unlock_xp_by_id.insert(u.id.to_lowercase(), u.total_xp);
            }
        }
    }

    // Build lookup index of existing CatalogItems
    let mut idx_by_id: HashMap<String, usize> = HashMap::new();
    let mut idx_by_name: HashMap<String, usize> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        idx_by_id.insert(item.id.to_lowercase(), i);
        idx_by_name.insert(item.name.trim().to_lowercase(), i);
    }

    if let Some(raw) = db_json {
        if let Ok(root) = serde_json::from_str::<Value>(raw) {
            if let Some(mf_items) = root.get("items").and_then(Value::as_array) {
                for mf in mf_items {
                    let Some(id) = mf.get("id").and_then(Value::as_str) else {
                        continue;
                    };
                    let id_l = id.to_lowercase();
                    let name = mf
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(id)
                        .trim()
                        .to_string();
                    let name_l = name.to_lowercase();
                    let tab = mf.get("tab").and_then(Value::as_str).unwrap_or("other");
                    let slug = mf.get("slug").and_then(Value::as_str).map(str::to_string);
                    let in_vendor = mf
                        .get("inVendor")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let price = mf
                        .get("price")
                        .and_then(Value::as_f64)
                        .map(|p| p.round() as i64)
                        .unwrap_or(0);
                    let subcategory = mf.get("subcategory").and_then(Value::as_str);

                    let target_idx = idx_by_id
                        .get(&id_l)
                        .copied()
                        .or_else(|| idx_by_name.get(&name_l).copied());

                    let item_idx = if let Some(idx) = target_idx {
                        idx
                    } else if in_vendor
                        || matches!(
                            tab,
                            "weapons"
                                | "attachments"
                                | "ammunition"
                                | "armor"
                                | "vehicles"
                                | "throwables"
                                | "equipment"
                                | "storage"
                                | "deployables"
                                | "buildables"
                        )
                    {
                        let (cat, slot) = map_metaforge_tab(tab, subcategory);
                        let new_item = CatalogItem {
                            id: id.to_string(),
                            name: name.clone(),
                            category: cat,
                            slot,
                            subtitle: mf
                                .get("subtitle")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                            price,
                            unlock_role: None,
                            unlock_level: None,
                            unlock_cost: None,
                            icon_path: mf.get("icon").and_then(Value::as_str).map(str::to_string),
                            tags: subcategory
                                .map(|s| vec![s.to_string()])
                                .unwrap_or_default(),
                            stats: Value::Object(serde_json::Map::new()),
                        };
                        let new_idx = items.len();
                        items.push(new_item);
                        idx_by_id.insert(id_l.clone(), new_idx);
                        idx_by_name.insert(name_l.clone(), new_idx);
                        new_idx
                    } else {
                        continue;
                    };

                    let item = &mut items[item_idx];
                    if price > 0 {
                        item.price = price;
                    }

                    if let Some(ul) = mf.get("unlock").and_then(Value::as_object) {
                        if let Some(role) = ul
                            .get("role")
                            .and_then(Value::as_str)
                            .filter(|r| !r.is_empty() && !r.eq_ignore_ascii_case("None"))
                        {
                            item.unlock_role = Some(role.to_string());
                        }
                        if let Some(lv) = ul.get("level").and_then(Value::as_i64).filter(|&v| v > 0)
                        {
                            item.unlock_level = Some(lv);
                        }
                        if let Some(cash) = ul
                            .get("cash")
                            .and_then(Value::as_i64)
                            .filter(|&v| v > 0)
                        {
                            item.unlock_cost = Some(cash);
                        }
                    }

                    if !item.stats.is_object() {
                        item.stats = Value::Object(serde_json::Map::new());
                    }
                    if let Some(map) = item.stats.as_object_mut() {
                        map.insert("metaforgeVerified".into(), Value::Bool(true));
                        if in_vendor || tab != "other" {
                            map.insert("wikiVerified".into(), Value::Bool(true));
                        }
                        map.insert("inVendor".into(), Value::Bool(in_vendor));
                        if let Some(banned) = mf.get("limitedGearBanned").and_then(Value::as_bool) {
                            if banned {
                                map.insert("limitedGearBanned".into(), Value::Bool(true));
                            }
                        }
                        if let Some(flavor) = mf
                            .get("flavor")
                            .and_then(Value::as_str)
                            .filter(|s| !s.trim().is_empty())
                        {
                            map.insert("flavor".into(), Value::String(flavor.to_string()));
                        }
                        if let Some(sub) = subcategory.filter(|s| !s.trim().is_empty()) {
                            map.insert("subcategory".into(), Value::String(sub.to_string()));
                        }
                        if let Some(ref s) = slug {
                            map.insert("metaforgeSlug".into(), Value::String(s.clone()));
                        }
                        if let Some(unlocks) = mf.get("unlocks").filter(|v| v.is_array()) {
                            map.insert("unlocks".into(), unlocks.clone());
                        }
                        if let Some(fits) = mf.get("fits").filter(|v| v.is_array()) {
                            map.insert("fits".into(), fits.clone());
                        }
                        if let Some(effects) = mf.get("effects").filter(|v| v.is_array()) {
                            map.insert("effects".into(), effects.clone());
                        }
                        if let Some(attrs) = mf.get("attributes").filter(|v| v.is_object()) {
                            map.insert("attributes".into(), attrs.clone());
                        }
                        if let Some(amt) = mf
                            .get("amount")
                            .and_then(Value::as_i64)
                            .filter(|&a| a > 1)
                        {
                            map.insert("vendorAmount".into(), serde_json::json!(amt));
                        }
                        if let Some(vs) = mf.get("vehicleStack").and_then(Value::as_i64) {
                            map.insert("vehicleStack".into(), serde_json::json!(vs));
                        }
                        if let Some(desc) = mf
                            .get("description")
                            .and_then(Value::as_str)
                            .filter(|s| !s.trim().is_empty())
                        {
                            if !map.contains_key("description") {
                                map.insert("description".into(), Value::String(desc.to_string()));
                            }
                        }

                        // Merge attachment numeric modifiers
                        if let Some(ref s) = slug {
                            let s_l = s.to_lowercase();
                            if let Some(mods) = att_modifiers_by_slug.get(&s_l) {
                                map.insert("modifiers".into(), mods.clone());
                            }
                            if let Some(v_info) = vehicle_info_by_slug.get(&s_l) {
                                if let Some(comps) = v_info.get("components") {
                                    map.insert("components".into(), comps.clone());
                                }
                                if let Some(prot) = v_info.get("protection") {
                                    map.insert("protection".into(), prot.clone());
                                }
                            }
                        }

                        // Merge ballistics weapon telemetry (recoil pattern, hip spread, magSize, etc.)
                        let bw = ballistics_by_id.get(&id_l).or_else(|| {
                            slug.as_ref()
                                .and_then(|s| ballistics_by_slug.get(&s.to_lowercase()))
                        });
                        if let Some(b) = bw {
                            for key in [
                                "recoilPattern",
                                "hipSpread",
                                "magSize",
                                "accuracyMoa",
                                "falloff",
                                "weaponClass",
                                "calibre",
                                "randomDeviation",
                                "focusRecoilReduction",
                                "recoilResetTime",
                            ] {
                                if let Some(v) = b.get(key) {
                                    if !v.is_null() {
                                        map.insert(key.to_string(), v.clone());
                                    }
                                }
                            }
                            if !map.contains_key("rpm") {
                                if let Some(rpm) = b.get("roundsPerMinute") {
                                    map.insert("rpm".into(), rpm.clone());
                                }
                            }
                            if !map.contains_key("muzzleVelocity") {
                                if let Some(mv) = b.get("muzzleVelocity") {
                                    map.insert("muzzleVelocity".into(), mv.clone());
                                }
                            }
                        }

                        // Merge progression XP requirement
                        if let Some(&xp) = unlock_xp_by_id.get(&id_l) {
                            map.insert("unlockTotalXp".into(), serde_json::json!(xp));
                        }
                    }
                }
            }
        }
    }

    // Propagate `.Tracer` unlocks to non-tracer ammo siblings if still missing
    let tracer_unlocks: HashMap<String, (Option<String>, Option<i64>, Option<i64>, Option<Value>)> =
        items
            .iter()
            .filter(|i| {
                i.unlock_cost.unwrap_or(0) > 0
                    || i.unlock_level.unwrap_or(0) > 0
                    || i.unlock_role.is_some()
            })
            .map(|i| {
                (
                    i.id.to_lowercase(),
                    (
                        i.unlock_role.clone(),
                        i.unlock_level,
                        i.unlock_cost,
                        i.stats.get("unlocks").cloned(),
                    ),
                )
            })
            .collect();

    for item in items.iter_mut() {
        let tracer_key = format!("{}.tracer", item.id.to_lowercase());
        if item.unlock_role.is_none() && item.unlock_level.is_none() && item.unlock_cost.is_none() {
            if let Some((role, level, cost, unlocks_val)) = tracer_unlocks.get(&tracer_key) {
                item.unlock_role = role.clone();
                item.unlock_level = *level;
                item.unlock_cost = *cost;
                if let (Some(ul), Some(map)) = (unlocks_val, item.stats.as_object_mut()) {
                    if !map.contains_key("unlocks") {
                        map.insert("unlocks".into(), ul.clone());
                    }
                }
            }
        }
    }
}

pub fn build_bundle_from_payload(payload: &MetaForgeSyncPayload) -> MetaForgeBundle {
    let economy = payload
        .economy_json
        .as_deref()
        .and_then(parse_economy_data);
    let progression = payload
        .progression_json
        .as_deref()
        .and_then(parse_progression_data);
    let ballistics = payload
        .ballistics_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let changelog = payload
        .changelog_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let patch_notes = payload
        .patch_notes_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let vehicles = payload
        .vehicles_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());

    let build_title = changelog
        .as_ref()
        .and_then(|c| c.get("current"))
        .and_then(|cur| {
            let title = cur.get("title").and_then(Value::as_str)?;
            let build = cur.get("build").and_then(Value::as_str);
            Some(match build {
                Some(b) if !b.is_empty() => format!("{title} ({b})"),
                _ => title.to_string(),
            })
        });

    let has_any = ballistics.is_some()
        || economy.is_some()
        || progression.is_some()
        || changelog.is_some()
        || patch_notes.is_some()
        || vehicles.is_some();

    MetaForgeBundle {
        synced_at: if has_any {
            Some(Utc::now().to_rfc3339())
        } else {
            None
        },
        build_title,
        ballistics,
        economy,
        progression,
        changelog,
        patch_notes,
        vehicles,
    }
}

// ── SQLite Persistence (app_meta) ────────────────────────────────────────────

pub fn store_metaforge_bundle(db: &Database, bundle: &MetaForgeBundle) -> Result<(), String> {
    if let Some(ref ts) = bundle.synced_at {
        db.set_meta("metaforge_synced_at", ts)?;
    }
    if let Some(ref bt) = bundle.build_title {
        db.set_meta("metaforge_build", bt)?;
    }
    if let Some(ref b) = bundle.ballistics {
        db.set_meta(
            "metaforge_ballistics",
            &serde_json::to_string(b).map_err(|e| e.to_string())?,
        )?;
    }
    if let Some(ref e) = bundle.economy {
        db.set_meta(
            "metaforge_economy",
            &serde_json::to_string(e).map_err(|e| e.to_string())?,
        )?;
    }
    if let Some(ref p) = bundle.progression {
        db.set_meta(
            "metaforge_progression",
            &serde_json::to_string(p).map_err(|e| e.to_string())?,
        )?;
    }
    if let Some(ref c) = bundle.changelog {
        db.set_meta(
            "metaforge_changelog",
            &serde_json::to_string(c).map_err(|e| e.to_string())?,
        )?;
    }
    if let Some(ref pn) = bundle.patch_notes {
        db.set_meta(
            "metaforge_patch_notes",
            &serde_json::to_string(pn).map_err(|e| e.to_string())?,
        )?;
    }
    if let Some(ref v) = bundle.vehicles {
        db.set_meta(
            "metaforge_vehicles",
            &serde_json::to_string(v).map_err(|e| e.to_string())?,
        )?;
    }
    Ok(())
}

pub fn load_metaforge_bundle(db: &Database) -> MetaForgeBundle {
    let get_json = |key: &str| -> Option<Value> {
        db.get_meta(key)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
    };

    MetaForgeBundle {
        synced_at: db.get_meta("metaforge_synced_at").ok().flatten(),
        build_title: db.get_meta("metaforge_build").ok().flatten(),
        ballistics: get_json("metaforge_ballistics"),
        economy: db
            .get_meta("metaforge_economy")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<EconomyData>(&s).ok()),
        progression: db
            .get_meta("metaforge_progression")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<ProgressionData>(&s).ok()),
        changelog: get_json("metaforge_changelog"),
        patch_notes: get_json("metaforge_patch_notes"),
        vehicles: get_json("metaforge_vehicles"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_economy_data_extracts_base_cz_hz_and_bonuses() {
        let sample = r#"{
            "generatedAt": "2026-11-13",
            "placement": { "flatCash": { "first": 1000, "second": 500, "third": 250 } },
            "actions": [
                {
                    "tag": "Challenges.Rewards.PlayerKill",
                    "group": "Combat",
                    "family": "PlayerKill",
                    "playerLabel": "Kill an enemy",
                    "cash": {
                        "terms": [
                            {
                                "term": "BaseReward",
                                "base": { "value": 300 },
                                "options": [
                                    { "value": 350, "when": "ALL(Headshot)" },
                                    { "value": 450, "when": "ALL(AssaultKill, Headshot)" }
                                ]
                            },
                            {
                                "term": "InstigatorZoneModifier",
                                "base": { "value": 1 },
                                "options": [
                                    { "value": 2, "when": "ALL(Instigator.InControlZone)" },
                                    { "value": 4, "when": "ALL(Instigator.InHotZone)" }
                                ]
                            },
                            { "term": "LastVictimReductionModifier", "base": { "value": 0.24 }, "options": [] },
                            { "term": "LastVictimCountMax", "base": { "value": 4 }, "options": [] }
                        ]
                    },
                    "xp": {
                        "terms": [
                            { "term": "BaseReward", "base": { "value": 100 }, "options": [] },
                            {
                                "term": "InstigatorZoneModifier",
                                "base": { "value": 1 },
                                "options": [
                                    { "value": 2, "when": "ALL(Instigator.InControlZone)" },
                                    { "value": 3, "when": "ALL(Instigator.InHotZone)" }
                                ]
                            }
                        ]
                    }
                }
            ]
        }"#;

        let parsed = parse_economy_data(sample).expect("economy should parse");
        assert_eq!(parsed.actions.len(), 1);
        let kill = &parsed.actions[0];
        assert_eq!(kill.base_cash, Some(300));
        assert_eq!(kill.cz_cash, Some(600));
        assert_eq!(kill.hz_cash, Some(1200));
        assert_eq!(kill.base_xp, Some(100));
        assert_eq!(kill.cz_xp, Some(200));
        assert_eq!(kill.hz_xp, Some(300));
        assert!(kill.bonuses.iter().any(|b| b.contains("350")));
        assert!(kill
            .diminish_note
            .as_deref()
            .unwrap_or("")
            .contains("-24%"));

        let mut rates = RewardRates::default();
        apply_economy_to_reward_rates(&parsed, &mut rates);
        assert_eq!(rates.kill_base, 300);
        assert_eq!(rates.kill_cz, 600);
        assert_eq!(rates.kill_hz, 1200);
    }

    #[test]
    fn test_parse_progression_data_and_enrich_items_with_metaforge() {
        let prog_json = r#"{
            "generatedAt": "2026-11-19",
            "roles": [
                {
                    "id": "support",
                    "name": "Support",
                    "maxLevel": 100,
                    "totalXpToMax": 6600000,
                    "levels": [
                        { "level": 1, "totalXp": 200, "xpFromPrevious": 200 },
                        { "level": 10, "totalXp": 36750, "xpFromPrevious": 14250 }
                    ]
                }
            ],
            "unlocks": [
                {
                    "id": "Id.Item.M500",
                    "slug": "m500",
                    "name": "M500",
                    "tab": "weapons",
                    "subcategory": "Shotgun",
                    "role": "support",
                    "level": 10,
                    "totalXp": 36750,
                    "cash": 50000,
                    "inDatabase": true,
                    "otherTracks": []
                }
            ]
        }"#;

        let db_json = r#"{
            "items": [
                {
                    "id": "Id.Item.M500",
                    "slug": "m500",
                    "name": "M500",
                    "subtitle": "Shotgun",
                    "flavor": "6-shell pump action shotgun.",
                    "tab": "weapons",
                    "price": 1200,
                    "inVendor": true,
                    "subcategory": "Shotgun",
                    "unlock": { "role": "Support", "level": 10, "cash": 50000 }
                },
                {
                    "id": "Id.Item.MUZL_031",
                    "slug": "m500-sabre-brake",
                    "name": "M500 Sabre Brake",
                    "subtitle": "Muzzle",
                    "tab": "attachments",
                    "price": 740,
                    "inVendor": true,
                    "subcategory": "Muzzles",
                    "fits": ["m500"]
                }
            ]
        }"#;

        let att_json = r#"{
            "attachments": {
                "m500-sabre-brake": {
                    "modifiers": [
                        { "attribute": "VerticalRecoilMultiplier", "scope": "weapon", "op": "multiply", "value": 0.85 }
                    ]
                }
            }
        }"#;

        let prog = parse_progression_data(prog_json).expect("progression should parse");
        assert_eq!(prog.roles.len(), 1);
        assert_eq!(prog.unlocks.len(), 1);

        let mut items = vec![CatalogItem {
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
        }];

        enrich_items_with_metaforge(
            &mut items,
            Some(db_json),
            Some(att_json),
            None,
            None,
            Some(&prog),
        );

        assert_eq!(items.len(), 2);
        let m500 = items.iter().find(|i| i.id == "Id.Item.M500").unwrap();
        assert_eq!(m500.price, 1200);
        assert_eq!(m500.unlock_role.as_deref(), Some("Support"));
        assert_eq!(m500.unlock_level, Some(10));
        assert_eq!(m500.unlock_cost, Some(50000));
        assert_eq!(m500.stats["unlockTotalXp"], 36750);
        assert_eq!(m500.stats["metaforgeSlug"], "m500");

        let brake = items.iter().find(|i| i.id == "Id.Item.MUZL_031").unwrap();
        assert_eq!(brake.price, 740);
        assert_eq!(brake.stats["modifiers"][0]["value"], 0.85);
        assert_eq!(brake.stats["fits"][0], "m500");
    }
}
