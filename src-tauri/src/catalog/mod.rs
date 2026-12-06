pub mod metaforge;

use crate::db::{CatalogItem, Database, RewardRates};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub const WARDOGS_DATA_BASE: &str = "https://warpuppies.github.io/wardogs-data/v1";
pub const WARDOGS_WIKI_API: &str = "https://wardogs.wiki/api.php";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogStatus {
    pub game_build: Option<String>,
    pub synced_at: Option<String>,
    pub item_count: i64,
}

#[derive(Debug, Deserialize)]
struct IndexJson {
    #[serde(rename = "gameBuild")]
    game_build: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ItemsEnvelope {
    items: Vec<RawItem>,
}

#[derive(Debug, Deserialize)]
struct RawItem {
    id: String,
    name: Option<String>,
    subtitle: Option<String>,
    description: Option<String>,
    icon: Option<String>,
    tags: Option<Vec<String>>,
    weight: Option<f64>,
    durability: Option<f64>,
    #[serde(rename = "maxStack")]
    max_stack: Option<i64>,
    grid: Option<Vec<i64>>,
    #[serde(default)]
    developer: Option<bool>,
    unlock: Option<RawUnlock>,
    vendor: Option<Vec<RawVendor>>,
}

#[derive(Debug, Deserialize)]
struct RawUnlock {
    role: Option<String>,
    level: Option<i64>,
    cost: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CategoriesField {
    List(Vec<String>),
    Single(String),
}

impl CategoriesField {
    fn as_joined_string(&self) -> String {
        match self {
            CategoriesField::List(v) => v.join(" "),
            CategoriesField::Single(s) => s.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawVendor {
    price: Option<f64>,
    amount: Option<f64>,
    categories: Option<CategoriesField>,
}

#[derive(Debug, Deserialize)]
struct WeaponsEnvelope {
    weapons: Vec<Value>,
}

#[derive(Debug, Deserialize)]
struct EquipmentEnvelope {
    armor: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize)]
struct VehiclesEnvelope {
    vehicles: Vec<Value>,
}

#[derive(Debug, Deserialize)]
struct AttachmentsEnvelope {
    attachments: Vec<Value>,
}

#[derive(Debug, Deserialize)]
struct AmmoEnvelope {
    projectiles: Vec<Value>,
}

fn insert_if_present(
    map: &mut serde_json::Map<String, Value>,
    dest_key: &str,
    val: Option<&Value>,
) {
    if let Some(v) = val {
        if !v.is_null() {
            map.insert(dest_key.to_string(), v.clone());
        }
    }
}

pub fn get_catalog_status(db: &Database) -> Result<CatalogStatus, String> {
    Ok(CatalogStatus {
        game_build: db.get_meta("catalog_game_build")?,
        synced_at: db.get_meta("catalog_synced_at")?,
        item_count: db.count_catalog_items()?,
    })
}

pub fn parse_catalog_payloads(
    items_json: &str,
    weapons_json: &str,
    equipment_json: &str,
    vehicles_json: &str,
) -> Result<Vec<CatalogItem>, String> {
    parse_catalog_payloads_enriched(
        items_json,
        weapons_json,
        equipment_json,
        vehicles_json,
        "",
        "",
    )
}

pub fn parse_catalog_payloads_enriched(
    items_json: &str,
    weapons_json: &str,
    equipment_json: &str,
    vehicles_json: &str,
    ammo_json: &str,
    attachments_json: &str,
) -> Result<Vec<CatalogItem>, String> {
    let items_env: ItemsEnvelope =
        serde_json::from_str(items_json).map_err(|e| format!("Failed parsing items.json: {e}"))?;

    let mut weapon_map: HashMap<String, Value> = HashMap::new();
    if let Ok(we) = serde_json::from_str::<WeaponsEnvelope>(weapons_json) {
        for w in we.weapons {
            if let Some(id) = w.get("id").and_then(|v| v.as_str()) {
                weapon_map.insert(id.to_string(), w);
            }
        }
    }

    let mut armor_map: HashMap<String, Value> = HashMap::new();
    if let Ok(eq) = serde_json::from_str::<EquipmentEnvelope>(equipment_json) {
        if let Some(armors) = eq.armor {
            for a in armors {
                if let Some(id) = a.get("id").and_then(|v| v.as_str()) {
                    armor_map.insert(id.to_string(), a);
                }
            }
        }
    }

    let mut attachment_map: HashMap<String, Value> = HashMap::new();
    if let Ok(att_env) = serde_json::from_str::<AttachmentsEnvelope>(attachments_json) {
        for att in att_env.attachments {
            if let Some(id) = att.get("id").and_then(|v| v.as_str()) {
                attachment_map.insert(id.to_string(), att);
            }
        }
    }

    let mut ammo_map: HashMap<String, Value> = HashMap::new();
    if let Ok(ammo_env) = serde_json::from_str::<AmmoEnvelope>(ammo_json) {
        for proj in ammo_env.projectiles {
            if let Some(items_arr) = proj.get("items").and_then(|v| v.as_array()) {
                for item_id_val in items_arr {
                    if let Some(item_id) = item_id_val.as_str() {
                        ammo_map.insert(item_id.to_string(), proj.clone());
                    }
                }
            }
            if let Some(id) = proj.get("id").and_then(|v| v.as_str()) {
                ammo_map.insert(id.to_string(), proj);
            }
        }
    }

    let mut vehicle_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    let parsed_vehicles: Vec<Value> = serde_json::from_str::<VehiclesEnvelope>(vehicles_json)
        .map(|ve| ve.vehicles)
        .unwrap_or_default();
    for v in &parsed_vehicles {
        if let Some(id) = v.get("id").and_then(|s| s.as_str()) {
            vehicle_ids.insert(id.to_string());
        }
    }

    let mut out: Vec<CatalogItem> = Vec::with_capacity(items_env.items.len() + 64);
    let mut seen_ids = std::collections::HashSet::new();

    for raw in items_env.items {
        if raw.developer == Some(true) {
            continue;
        }

        let name = raw
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| raw.id.clone());

        let tags = raw.tags.unwrap_or_default();
        let vendor_entry = raw.vendor.as_ref().and_then(|v| {
            v.iter()
                .find(|entry| entry.price.unwrap_or(0.0) > 0.0)
                .or_else(|| v.first())
        });
        let price = vendor_entry
            .and_then(|v| v.price)
            .map(|p| p.round() as i64)
            .unwrap_or(0);
        let vendor_amount = vendor_entry
            .and_then(|v| v.amount)
            .map(|a| a.round() as i64)
            .filter(|&a| a > 1);
        let vendor_cats = vendor_entry
            .and_then(|v| v.categories.as_ref())
            .map(|c| c.as_joined_string())
            .unwrap_or_default();

        if is_internal_junk_item(&raw.id, &name, price, raw.icon.as_deref()) {
            continue;
        }

        let (category, slot) = classify_item(
            &raw.id,
            raw.subtitle.as_deref(),
            &vendor_cats,
            &tags,
            weapon_map.contains_key(&raw.id),
            armor_map.contains_key(&raw.id),
            vehicle_ids.contains(&raw.id),
        );

        let mut stats_map = serde_json::Map::new();
        if let Some(desc) = raw.description.filter(|s| !s.trim().is_empty()) {
            stats_map.insert("description".to_string(), Value::String(desc));
        }
        if let Some(weight) = raw.weight {
            stats_map.insert("weight".to_string(), serde_json::json!(weight));
        }
        if let Some(durability) = raw.durability {
            stats_map.insert("durability".to_string(), serde_json::json!(durability));
        }
        if let Some(max_stack) = raw.max_stack {
            stats_map.insert("maxStack".to_string(), serde_json::json!(max_stack));
        }
        if let Some(v_amt) = vendor_amount {
            stats_map.insert("vendorAmount".to_string(), serde_json::json!(v_amt));
        }
        if let Some(grid) = raw.grid {
            stats_map.insert("grid".to_string(), serde_json::json!(grid));
        }

        if let Some(w) = weapon_map.get(&raw.id) {
            for key in [
                "rpm",
                "calibers",
                "muzzleVelocity",
                "effectiveRange",
                "fireModes",
                "adsTime",
                "accuracy",
                "randomDeviation",
                "meleeDamage",
                "suppressionMultiplier",
                "damageFalloff",
                "zeroing",
                "roundsPerBurst",
            ] {
                insert_if_present(&mut stats_map, key, w.get(key));
            }
        }

        if let Some(a) = armor_map.get(&raw.id) {
            insert_if_present(&mut stats_map, "slot", a.get("slot"));
            insert_if_present(&mut stats_map, "armorDurability", a.get("durability"));
            insert_if_present(&mut stats_map, "modifiers", a.get("modifiers"));
            insert_if_present(&mut stats_map, "coveredLocations", a.get("coveredLocations"));
            insert_if_present(&mut stats_map, "stages", a.get("stages"));
        }

        if let Some(att) = attachment_map.get(&raw.id) {
            insert_if_present(&mut stats_map, "attachmentType", att.get("type"));
            insert_if_present(&mut stats_map, "modifiers", att.get("modifiers"));
            insert_if_present(
                &mut stats_map,
                "characterModifiers",
                att.get("characterModifiers"),
            );
        }

        if let Some(ammo) = ammo_map.get(&raw.id) {
            for key in [
                "damage",
                "damageType",
                "massKg",
                "diameterMm",
                "lengthMm",
                "typicalSpeed",
                "penetration",
                "explosive",
                "suppression",
            ] {
                insert_if_present(&mut stats_map, key, ammo.get(key));
            }
        }

        let stats = Value::Object(stats_map);

        let (unlock_role, unlock_level, unlock_cost) = match raw.unlock {
            Some(u) => (u.role, u.level, u.cost),
            None => (None, None, None),
        };

        seen_ids.insert(raw.id.clone());
        out.push(CatalogItem {
            id: raw.id,
            name,
            category,
            slot,
            subtitle: raw.subtitle,
            price,
            unlock_role,
            unlock_level,
            unlock_cost,
            icon_path: raw.icon,
            tags,
            stats,
        });
    }

    // Add vehicles from vehicles.json if not already present
    for v in parsed_vehicles {
        let id = match v.get("id").and_then(|s| s.as_str()) {
            Some(s) => s.to_string(),
            None => continue,
        };
        if seen_ids.contains(&id) {
            continue;
        }
        let name = v
            .get("name")
            .and_then(|s| s.as_str())
            .unwrap_or(&id)
            .to_string();
        let price = v
            .get("price")
            .or_else(|| v.get("cost"))
            .and_then(|p| p.as_i64())
            .unwrap_or(0);

        let mut veh_stats = serde_json::Map::new();
        for key in [
            "seats",
            "maxSpeed",
            "weapons",
            "health",
            "maxFuel",
            "fuelEconomy",
            "kmPerLiter",
            "mass",
            "counterMeasures",
            "destroyedExplosion",
        ] {
            insert_if_present(&mut veh_stats, key, v.get(key));
        }
        let stats = Value::Object(veh_stats);

        let first_icon = v
            .get("weaponIcons")
            .and_then(|m| m.as_object())
            .and_then(|obj| obj.values().next())
            .and_then(|val| val.as_str())
            .map(str::to_string);

        out.push(CatalogItem {
            id,
            name,
            category: "vehicle".into(),
            slot: "Vehicle".into(),
            subtitle: Some("Vehicle".into()),
            price,
            unlock_role: None,
            unlock_level: None,
            unlock_cost: None,
            icon_path: first_icon,
            tags: vec!["Vehicle".into()],
            stats,
        });
    }

    Ok(out)
}

fn is_internal_junk_item(id: &str, name: &str, price: i64, icon: Option<&str>) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.starts_with("Id.") || trimmed.starts_with("ID.") {
        return true;
    }
    let nl = trimmed.to_lowercase();
    let id_l = id.to_lowercase();

    if nl.contains("(sb)")
        || nl.contains("barrel test")
        || nl.contains("hotpotato")
        || nl.contains("hot potato")
        || id_l.contains("hotpotato")
        || nl.contains("vehicle storage")
        || nl.contains("card 1")
        || nl.contains("card 2")
        || nl == "fists"
        || nl == "golden grenade"
    {
        return true;
    }

    if nl == "machine gun" && price == 0 && icon.is_none() {
        return true;
    }

    false
}

fn classify_item(
    id: &str,
    subtitle: Option<&str>,
    vendor_cats: &str,
    tags: &[String],
    is_weapon: bool,
    is_armor: bool,
    is_vehicle: bool,
) -> (String, String) {
    let id_l = id.to_lowercase();
    let sub_l = subtitle.unwrap_or("").to_lowercase();
    let vc_l = vendor_cats.to_lowercase();
    let tags_joined = tags.join(" ").to_lowercase();

    if is_weapon || vc_l.contains("vendor.category.weapon") {
        let slot = if sub_l.contains("pistol") || sub_l.contains("sidearm") || tags_joined.contains("sidearm") {
            "Secondary"
        } else if sub_l.contains("launcher") || tags_joined.contains("launcher") {
            "Launcher"
        } else {
            "Primary"
        };
        return ("weapon".into(), slot.into());
    }

    if is_vehicle
        || vc_l.contains("vendor.category.vehicle")
        || vc_l.contains("vehicle")
        || tags_joined.contains("item.vehicle")
        || id_l.starts_with("vehicle.")
        || id_l.contains("t-72b3")
        || id_l.contains("t72b3")
    {
        return ("vehicle".into(), "Vehicle".into());
    }

    if is_armor || vc_l.contains("armor") || tags_joined.contains("item.armor") || sub_l.contains("armor") {
        return ("armor".into(), "Armor".into());
    }

    if vc_l.contains("attachment") || tags_joined.contains("item.attachment") || sub_l.contains("optic") || sub_l.contains("sight") {
        let slot = if tags_joined.contains("sight") || sub_l.contains("optic") || sub_l.contains("scope") {
            "Sight"
        } else if tags_joined.contains("magazine") || sub_l.contains("mag") {
            "Magazine"
        } else if tags_joined.contains("muzzle") || tags_joined.contains("suppressor") {
            "Muzzle"
        } else if tags_joined.contains("barrel") {
            "Barrel"
        } else if tags_joined.contains("grip") || tags_joined.contains("underbarrel") {
            "Underbarrel"
        } else {
            "Attachment"
        };
        return ("attachment".into(), slot.into());
    }

    if vc_l.contains("ammo") || tags_joined.contains("item.ammo") || sub_l.contains("ammunition") {
        return ("ammo".into(), "Ammo".into());
    }

    let is_med_id = [
        "medkit",
        "medic",
        "bandage",
        "defib",
        "resuscitator",
        "stim",
        "adrenaline",
        "trauma",
        "hemostatic",
    ]
    .iter()
    .any(|kw| id_l.contains(kw));
    if vc_l.contains("medical") || tags_joined.contains("medical") || sub_l.contains("medical") || is_med_id {
        return ("medical".into(), "Medical".into());
    }

    if vc_l.contains("throwable") || vc_l.contains("grenade") || tags_joined.contains("grenade") || tags_joined.contains("throwable") || sub_l.contains("grenade") {
        return ("throwable".into(), "Throwable".into());
    }

    ("utility".into(), "Utility".into())
}

fn normalize_wiki_spelling(s: &str) -> String {
    s.to_lowercase()
        .replace("armoured", "armored")
        .replace("calibre", "caliber")
        .replace("hollowpoint", "hp")
        .replace("hollow point", "hp")
}

fn normalize_wiki_alnum(s: &str) -> String {
    normalize_wiki_spelling(s)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn normalize_wiki_tokens(s: &str) -> Vec<String> {
    normalize_wiki_spelling(s)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn encode_wiki_url(title: &str) -> String {
    let mut out = String::from("https://wardogs.wiki/");
    for b in title.replace(' ', "_").bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'('
            | b')'
            | b'/'
            | b':' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn match_wiki_page(name: &str, category: &str, wiki_titles: &[String]) -> Option<String> {
    if wiki_titles.is_empty() {
        return None;
    }

    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 1. Direct normalized alphanumeric match (handles brackets `[...]` vs `(...)`,
    //    `Stim Pen` vs `Stimpen`, `Armoured` vs `Armored`, punctuation, and casing).
    let target_alnum = normalize_wiki_alnum(trimmed);
    if target_alnum.is_empty() {
        return None;
    }
    if let Some(found) = wiki_titles
        .iter()
        .find(|t| normalize_wiki_alnum(t) == target_alnum)
    {
        return Some(found.clone());
    }

    // 2. Known naming / abbreviation aliases between wardogs-data and wardogs.wiki.
    let lower = normalize_wiki_spelling(trimmed);
    let mut aliases: Vec<String> = Vec::new();

    if lower.contains("supply crate") {
        aliases.push(lower.replace("supply crate", "crate"));
    }
    if category.eq_ignore_ascii_case("ammo") || lower.starts_with('.') || lower.contains("buckshot") || lower.contains("slug") {
        match lower.as_str() {
            ".308 ap" => aliases.push(".308 Win Armor Piercing (AP)".into()),
            ".308 hp" => aliases.push(".308 Win Flesh Damage (HP)".into()),
            "7mm buckshot" => aliases.push("12g 7mm Buckshot".into()),
            "rifled slug" => aliases.push("12g Rifled Slug".into()),
            _ => {
                if lower.contains("buckshot") || lower.contains("slug") {
                    aliases.push(format!("12g {trimmed}"));
                }
            }
        }
    }

    for alias in &aliases {
        let alias_alnum = normalize_wiki_alnum(alias);
        if let Some(found) = wiki_titles
            .iter()
            .find(|t| normalize_wiki_alnum(t) == alias_alnum)
        {
            return Some(found.clone());
        }
    }

    // 3. Clean token-subset match for multi-token names (e.g. `.308 AP` -> `.308 Win Armor Piercing (AP)`,
    //    `7mm Buckshot` -> `12g 7mm Buckshot`).
    let item_tokens = normalize_wiki_tokens(trimmed);
    if item_tokens.len() >= 2 {
        let max_extra = if category.eq_ignore_ascii_case("ammo") { 3 } else { 2 };
        let mut best: Option<(&String, usize)> = None;
        for title in wiki_titles {
            let title_tokens = normalize_wiki_tokens(title);
            if title_tokens.len() < item_tokens.len()
                || title_tokens.len() > item_tokens.len() + max_extra
            {
                continue;
            }
            if item_tokens.iter().all(|tok| title_tokens.iter().any(|tt| tt == tok)) {
                let extra = title_tokens.len() - item_tokens.len();
                if best.is_none_or(|(_, best_extra)| extra < best_extra) {
                    best = Some((title, extra));
                }
            }
        }
        if let Some((title, _)) = best {
            return Some(title.clone());
        }
    }

    None
}

pub fn enrich_items_with_wiki(
    items: &mut [CatalogItem],
    wiki_titles: &[String],
    wiki_meta: &HashMap<String, WikiItemMeta>,
) {
    if wiki_titles.is_empty() {
        return;
    }

    for item in items.iter_mut() {
        if !item.stats.is_object() {
            item.stats = Value::Object(serde_json::Map::new());
        }
        let matched_title = match_wiki_page(&item.name, &item.category, wiki_titles).or_else(|| {
            wiki_meta
                .get(&item.id.to_lowercase())
                .and_then(|m| m.name.as_deref())
                .and_then(|wn| match_wiki_page(wn, &item.category, wiki_titles))
        });

        if let Some(map) = item.stats.as_object_mut() {
            if let Some(title) = matched_title {
                map.insert("wikiVerified".to_string(), Value::Bool(true));
                map.insert("wikiTitle".to_string(), Value::String(title.clone()));
                map.insert("wikiUrl".to_string(), Value::String(encode_wiki_url(&title)));
            } else {
                map.insert("wikiVerified".to_string(), Value::Bool(false));
            }
        }
    }
}

async fn fetch_wardogs_wiki_titles(client: &reqwest::Client) -> Vec<String> {
    let mut titles: Vec<String> = Vec::new();
    let mut apcontinue: Option<String> = None;

    for _ in 0..20 {
        let mut params: Vec<(&str, String)> = vec![
            ("action", "query".into()),
            ("list", "allpages".into()),
            ("aplimit", "500".into()),
            ("format", "json".into()),
        ];
        if let Some(ref cont) = apcontinue {
            params.push(("apcontinue", cont.clone()));
        }

        let resp = match client.get(WARDOGS_WIKI_API).query(&params).send().await {
            Ok(r) => r,
            Err(_) => break,
        };
        let root: Value = match resp.json().await {
            Ok(v) => v,
            Err(_) => break,
        };

        if let Some(pages) = root
            .get("query")
            .and_then(|q| q.get("allpages"))
            .and_then(Value::as_array)
        {
            for page in pages {
                if let Some(title) = page.get("title").and_then(Value::as_str) {
                    // Skip translated subpages (e.g., `M4A1/de`, `M4A1/zh-hans`)
                    if !title.contains('/') {
                        titles.push(title.to_string());
                    }
                }
            }
        }

        apcontinue = root
            .get("continue")
            .and_then(|c| c.get("apcontinue"))
            .and_then(Value::as_str)
            .map(str::to_string);

        if apcontinue.is_none() {
            break;
        }
    }

    titles
}

fn extract_reward_modifier(entry: &Value, key: &str) -> Option<f64> {
    if let Some(mods) = entry.get("modifiers") {
        if let Some(obj) = mods.as_object() {
            if let Some(v) = obj.get(key).and_then(Value::as_f64) {
                return Some(v);
            }
            for (k, v) in obj {
                if k.eq_ignore_ascii_case(key) {
                    if let Some(val) = v.as_f64() {
                        return Some(val);
                    }
                }
            }
        } else if let Some(arr) = mods.as_array() {
            for item in arr {
                let name = item
                    .get("id")
                    .or_else(|| item.get("name"))
                    .or_else(|| item.get("key"))
                    .or_else(|| item.get("tag"))
                    .and_then(Value::as_str);
                if name.is_some_and(|n| n.eq_ignore_ascii_case(key) || n.ends_with(key)) {
                    if let Some(val) = item
                        .get("value")
                        .or_else(|| item.get("multiplier"))
                        .or_else(|| item.get("modifier"))
                        .and_then(Value::as_f64)
                    {
                        return Some(val);
                    }
                }
            }
        }
    }

    entry.get(key).and_then(Value::as_f64)
}

pub fn parse_reward_rates(rewards_json: &str) -> RewardRates {
    let mut rates = RewardRates::default();
    let Ok(root) = serde_json::from_str::<Value>(rewards_json) else {
        return rates;
    };
    let Some(rewards) = root.get("rewards").and_then(Value::as_array) else {
        return rates;
    };

    for entry in rewards {
        let resource = entry
            .get("resource")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if resource != "Cash" {
            continue;
        }
        let action = entry
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let context = entry
            .get("context")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some(base) = entry.get("base").and_then(Value::as_f64) else {
            continue;
        };

        match action {
            "PlayerKill" if context == "DefaultReward" => {
                rates.kill_base = base.round() as i64;
                if let Some(m_cz) = extract_reward_modifier(entry, "ModifierCZ") {
                    rates.kill_cz = (base * m_cz).round() as i64;
                }
                if let Some(m_hz) = extract_reward_modifier(entry, "ModifierHZ") {
                    rates.kill_hz = (base * m_hz).round() as i64;
                }
            }
            "Revive"
                if context == "Id.Item.Resuscitator" || context == "Id.Item.Defibrillator" =>
            {
                rates.revive_base = base.round() as i64;
                if let Some(m_cz) = extract_reward_modifier(entry, "ModifierCZ") {
                    rates.revive_cz = (base * m_cz).round() as i64;
                }
                if let Some(m_hz) = extract_reward_modifier(entry, "ModifierHZ") {
                    rates.revive_hz = (base * m_hz).round() as i64;
                }
            }
            "ControlZoneReward" => {
                if context.ends_with("ControlZoneOwned") {
                    rates.cz_tick = base.round() as i64;
                } else if context.ends_with("HotzoneOwned") {
                    rates.hz_tick = base.round() as i64;
                }
            }
            "VehicleTransport" if context == "Vehicle.Transported" => {
                rates.transport_drop = base.round() as i64;
            }
            _ => {}
        }
    }

    rates
}

#[derive(Debug, Clone, Default)]
pub struct WikiItemMeta {
    pub name: Option<String>,
    pub price: i64,
    pub amount: Option<i64>,
    pub unlock_role: Option<String>,
    pub unlock_level: Option<i64>,
    pub unlock_cost: Option<i64>,
}

pub fn parse_wiki_itemdata_meta(lua: &str) -> HashMap<String, WikiItemMeta> {
    let mut out = HashMap::new();
    let mut current_id: Option<String> = None;
    let mut current_meta = WikiItemMeta::default();
    let mut in_unlock = false;

    let flush = |id: &mut Option<String>,
                 meta: &mut WikiItemMeta,
                 in_ul: &mut bool,
                 map: &mut HashMap<String, WikiItemMeta>| {
        if let Some(k) = id.take() {
            if !k.is_empty() {
                map.insert(k.to_lowercase(), std::mem::take(meta));
            } else {
                *meta = WikiItemMeta::default();
            }
        } else {
            *meta = WikiItemMeta::default();
        }
        *in_ul = false;
    };

    for raw_line in lua.lines() {
        let line = raw_line.trim_end_matches('\r');
        // Top-level entry header starts with exactly one leading tab (not two) and ends with `= {`
        if line.starts_with('\t') && !line.starts_with("\t\t") && line.trim_end().ends_with("= {") {
            flush(&mut current_id, &mut current_meta, &mut in_unlock, &mut out);
            continue;
        }
        let trimmed = line.trim();
        if trimmed == "unlock = {" {
            in_unlock = true;
            continue;
        }
        if in_unlock {
            if trimmed == "}," || trimmed == "}" {
                in_unlock = false;
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("role = \"") {
                if let Some(end) = rest.find('"') {
                    let role = rest[..end].trim();
                    if !role.is_empty() && !role.eq_ignore_ascii_case("None") {
                        current_meta.unlock_role = Some(role.to_string());
                    }
                }
            } else if let Some(rest) = trimmed.strip_prefix("level = ") {
                if let Ok(lv) = rest.trim_end_matches(',').trim().parse::<i64>() {
                    if lv > 0 {
                        current_meta.unlock_level = Some(lv);
                    }
                }
            } else if let Some(rest) = trimmed.strip_prefix("cash = ") {
                if let Ok(cost) = rest.trim_end_matches(',').trim().parse::<i64>() {
                    if cost > 0 {
                        current_meta.unlock_cost = Some(cost);
                    }
                }
            }
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("id = \"") {
            if let Some(end) = rest.find('"') {
                current_id = Some(rest[..end].to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("name = \"") {
            if let Some(end) = rest.find('"') {
                let nm = rest[..end].trim();
                if !nm.is_empty() {
                    current_meta.name = Some(nm.to_string());
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("price = ") {
            let num_str = rest.trim_end_matches(',').trim();
            if let Ok(p) = num_str.parse::<f64>() {
                let rounded = p.round() as i64;
                if rounded > 0 {
                    current_meta.price = rounded;
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("amount = ") {
            let num_str = rest.trim_end_matches(',').trim();
            if let Ok(a) = num_str.parse::<f64>() {
                let rounded = a.round() as i64;
                if rounded > 1 {
                    current_meta.amount = Some(rounded);
                }
            }
        }
    }
    flush(&mut current_id, &mut current_meta, &mut in_unlock, &mut out);
    out
}

pub fn parse_wiki_itemdata_prices(lua: &str) -> HashMap<String, i64> {
    parse_wiki_itemdata_meta(lua)
        .into_iter()
        .filter(|(_, m)| m.price > 0)
        .map(|(k, m)| (k, m.price))
        .collect()
}

async fn fetch_wardogs_wiki_itemdata(client: &reqwest::Client) -> HashMap<String, WikiItemMeta> {
    let titles = [
        "Module:Itemdata/weapons",
        "Module:Itemdata/armor",
        "Module:Itemdata/equipment",
        "Module:Itemdata/storage",
        "Module:Itemdata/throwables",
        "Module:Itemdata/ammunition",
        "Module:Itemdata/attachments",
    ]
    .join("|");

    let params = [
        ("action", "query"),
        ("prop", "revisions"),
        ("rvprop", "content"),
        ("rvslots", "main"),
        ("titles", titles.as_str()),
        ("format", "json"),
    ];

    let resp = match client.get(WARDOGS_WIKI_API).query(&params).send().await {
        Ok(r) => r,
        Err(_) => return HashMap::new(),
    };
    let root: Value = match resp.json().await {
        Ok(v) => v,
        Err(_) => return HashMap::new(),
    };

    let mut combined = HashMap::new();
    if let Some(pages) = root
        .get("query")
        .and_then(|q| q.get("pages"))
        .and_then(Value::as_object)
    {
        for page in pages.values() {
            if let Some(content) = page
                .get("revisions")
                .and_then(Value::as_array)
                .and_then(|revs| revs.first())
                .and_then(|rev| rev.get("slots"))
                .and_then(|slots| slots.get("main"))
                .and_then(|main| main.get("*"))
                .and_then(Value::as_str)
            {
                combined.extend(parse_wiki_itemdata_meta(content));
            }
        }
    }
    combined
}

pub fn backfill_from_wiki_and_siblings(
    items: &mut [CatalogItem],
    wiki_meta: &HashMap<String, WikiItemMeta>,
) {
    // Snapshot live unlocks from current items.json (so latest patch unlocks on `.Tracer`
    // siblings propagate cleanly to non-tracer ammo variants).
    let live_unlocks: HashMap<String, (Option<String>, Option<i64>, Option<i64>)> = items
        .iter()
        .filter(|i| {
            i.unlock_cost.unwrap_or(0) > 0
                || i.unlock_level.unwrap_or(0) > 0
                || i.unlock_role.is_some()
        })
        .map(|i| {
            (
                i.id.to_lowercase(),
                (i.unlock_role.clone(), i.unlock_level, i.unlock_cost),
            )
        })
        .collect();

    for item in items.iter_mut() {
        let id_l = item.id.to_lowercase();
        let tracer_id_l = format!("{id_l}.tracer");

        // 1. Backfill vendor price from wardogs.wiki (direct ID or `.Tracer` sibling)
        if item.price <= 0 {
            let p = wiki_meta
                .get(&id_l)
                .map(|m| m.price)
                .filter(|&p| p > 0)
                .or_else(|| {
                    wiki_meta
                        .get(&tracer_id_l)
                        .map(|m| m.price)
                        .filter(|&p| p > 0)
                });
            if let Some(price) = p {
                item.price = price;
            }
        }

        // 2. Backfill vendorAmount if missing
        let has_vendor_amt = item
            .stats
            .get("vendorAmount")
            .and_then(Value::as_i64)
            .is_some_and(|a| a > 1);
        if !has_vendor_amt {
            let amt = wiki_meta
                .get(&id_l)
                .and_then(|m| m.amount)
                .or_else(|| wiki_meta.get(&tracer_id_l).and_then(|m| m.amount));
            if let Some(v_amt) = amt {
                if !item.stats.is_object() {
                    item.stats = Value::Object(serde_json::Map::new());
                }
                if let Some(map) = item.stats.as_object_mut() {
                    map.insert("vendorAmount".to_string(), serde_json::json!(v_amt));
                }
            }
        }

        // 3. Backfill unlock requirements (prefer live `.Tracer` sibling from items.json,
        //    then fall back to wardogs.wiki Module:Itemdata metadata)
        if item.unlock_role.is_none() && item.unlock_level.is_none() && item.unlock_cost.is_none() {
            if let Some((role, level, cost)) = live_unlocks.get(&tracer_id_l) {
                item.unlock_role = role.clone();
                item.unlock_level = *level;
                item.unlock_cost = *cost;
            } else {
                let meta_ul = wiki_meta
                    .get(&id_l)
                    .filter(|m| m.unlock_cost.unwrap_or(0) > 0 || m.unlock_level.unwrap_or(0) > 0)
                    .or_else(|| {
                        wiki_meta.get(&tracer_id_l).filter(|m| {
                            m.unlock_cost.unwrap_or(0) > 0 || m.unlock_level.unwrap_or(0) > 0
                        })
                    });
                if let Some(m) = meta_ul {
                    item.unlock_role = m.unlock_role.clone();
                    item.unlock_level = m.unlock_level;
                    item.unlock_cost = m.unlock_cost;
                }
            }
        }
    }
}

pub async fn sync_catalog_from_remote(
    force: bool,
) -> Result<(String, Vec<CatalogItem>, RewardRates, metaforge::MetaForgeBundle), String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(metaforge::APP_USER_AGENT)
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let index_url = format!("{WARDOGS_DATA_BASE}/index.json");
    let idx: IndexJson = client
        .get(&index_url)
        .send()
        .await
        .map_err(|e| format!("Failed to reach wardogs-data: {e}"))?
        .error_for_status()
        .map_err(|e| format!("wardogs-data HTTP error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid index.json: {e}"))?;

    let mut game_build = idx.game_build.unwrap_or_else(|| "unknown".into());
    let _ = force;

    let (
        items_res,
        weapons_res,
        equip_res,
        veh_res,
        rewards_res,
        ammo_res,
        attachments_res,
        wiki_titles,
        wiki_meta,
        mf_payload,
    ) = tokio::join!(
        client.get(format!("{WARDOGS_DATA_BASE}/items.json")).send(),
        client.get(format!("{WARDOGS_DATA_BASE}/weapons.json")).send(),
        client.get(format!("{WARDOGS_DATA_BASE}/equipment.json")).send(),
        client.get(format!("{WARDOGS_DATA_BASE}/vehicles.json")).send(),
        client.get(format!("{WARDOGS_DATA_BASE}/rewards.json")).send(),
        client.get(format!("{WARDOGS_DATA_BASE}/ammo.json")).send(),
        client.get(format!("{WARDOGS_DATA_BASE}/attachments.json")).send(),
        fetch_wardogs_wiki_titles(&client),
        fetch_wardogs_wiki_itemdata(&client),
        metaforge::fetch_metaforge_sync(&client),
    );

    let items_txt = items_res
        .map_err(|e| format!("items.json fetch failed: {e}"))?
        .text()
        .await
        .map_err(|e| e.to_string())?;
    let weapons_txt = match weapons_res {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let equip_txt = match equip_res {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let veh_txt = match veh_res {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let rewards_txt = match rewards_res {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let ammo_txt = match ammo_res {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let attachments_txt = match attachments_res {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(_) => String::new(),
    };

    let mut items = parse_catalog_payloads_enriched(
        &items_txt,
        &weapons_txt,
        &equip_txt,
        &veh_txt,
        &ammo_txt,
        &attachments_txt,
    )?;
    backfill_from_wiki_and_siblings(&mut items, &wiki_meta);
    enrich_items_with_wiki(&mut items, &wiki_titles, &wiki_meta);

    let mf_bundle = metaforge::build_bundle_from_payload(&mf_payload);
    metaforge::enrich_items_with_metaforge(
        &mut items,
        mf_payload.database_json.as_deref(),
        mf_payload.attachment_stats_json.as_deref(),
        mf_payload.ballistics_json.as_deref(),
        mf_payload.vehicles_json.as_deref(),
        mf_bundle.progression.as_ref(),
    );
    if let Some(ref bt) = mf_bundle.build_title {
        game_build = bt.clone();
    }

    let mut reward_rates = parse_reward_rates(&rewards_txt);
    if let Some(ref econ) = mf_bundle.economy {
        metaforge::apply_economy_to_reward_rates(econ, &mut reward_rates);
    }

    Ok((game_build, items, reward_rates, mf_bundle))
}

pub fn store_synced_catalog(
    db: &mut Database,
    game_build: &str,
    items: &[CatalogItem],
) -> Result<CatalogStatus, String> {
    let count = db.replace_catalog_items(items)? as i64;
    let now = Utc::now().to_rfc3339();
    db.set_meta("catalog_game_build", game_build)?;
    db.set_meta("catalog_synced_at", &now)?;
    Ok(CatalogStatus {
        game_build: Some(game_build.to_string()),
        synced_at: Some(now),
        item_count: count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_wardogs_data_sample() {
        let items = r#"{
            "items": [
                {
                    "id": "Id.Item.10xScopeMoa",
                    "name": "6-10x Scope MOA",
                    "subtitle": "Optic",
                    "tags": ["Item.Attachment.Sight.Long"],
                    "unlock": {"role": "Recon", "level": 19, "cost": 45000},
                    "vendor": [{"price": 1050.0, "categories": ["Vendor.Category.Attachment"]}]
                },
                {
                    "id": "Id.Item.A91",
                    "name": "A-91",
                    "subtitle": "Assault Rifle",
                    "tags": ["Item.Weapon"],
                    "vendor": [{"price": 1800, "categories": "Vendor.Category.Weapon"}]
                },
                {
                    "id": "Id.Item.DevTest",
                    "name": "Internal Dev Gun",
                    "developer": true,
                    "vendor": [{"price": 1, "categories": ["Vendor.Category.Weapon"]}]
                }
            ]
        }"#;
        let weapons = r#"{ "weapons": [{ "id": "Id.Item.A91", "name": "A-91", "rpm": 700, "calibers": ["556mm"] }] }"#;
        let equip = r#"{ "armor": [] }"#;
        let vehicles = r#"{ "vehicles": [{ "id": "Vehicle.Havoc", "name": "Havoc", "seats": 2, "maxSpeed": 400 }] }"#;

        let parsed = parse_catalog_payloads(items, weapons, equip, vehicles).unwrap();
        assert_eq!(parsed.len(), 3);

        let scope = parsed.iter().find(|i| i.id == "Id.Item.10xScopeMoa").unwrap();
        assert_eq!(scope.category, "attachment");
        assert_eq!(scope.slot, "Sight");
        assert_eq!(scope.price, 1050);

        let a91 = parsed.iter().find(|i| i.id == "Id.Item.A91").unwrap();
        assert_eq!(a91.category, "weapon");
        assert_eq!(a91.slot, "Primary");
        assert_eq!(a91.stats["rpm"], 700);

        let havoc = parsed.iter().find(|i| i.id == "Vehicle.Havoc").unwrap();
        assert_eq!(havoc.category, "vehicle");
    }

    #[test]
    fn test_parse_reward_rates() {
        let json = r#"{
            "rewards": [
                {
                    "resource": "Cash",
                    "action": "PlayerKill",
                    "context": "DefaultReward",
                    "base": 300,
                    "modifiers": { "ModifierCZ": 4.0, "ModifierHZ": 8.0 }
                },
                {
                    "resource": "Cash",
                    "action": "Revive",
                    "context": "Id.Item.Resuscitator",
                    "base": 900,
                    "modifiers": { "ModifierCZ": 1.25, "ModifierHZ": 1.5 }
                },
                {
                    "resource": "Cash",
                    "action": "ControlZoneReward",
                    "context": "Zone.ControlZoneOwned",
                    "base": 200
                },
                {
                    "resource": "Cash",
                    "action": "ControlZoneReward",
                    "context": "Zone.HotzoneOwned",
                    "base": 750
                },
                {
                    "resource": "Cash",
                    "action": "VehicleTransport",
                    "context": "Vehicle.Transported",
                    "base": 350
                },
                {
                    "resource": "XP",
                    "action": "PlayerKill",
                    "context": "DefaultReward",
                    "base": 9999
                }
            ]
        }"#;

        let rates = parse_reward_rates(json);
        assert_eq!(rates.kill_base, 300);
        assert_eq!(rates.kill_cz, 1200);
        assert_eq!(rates.kill_hz, 2400);
        assert_eq!(rates.revive_base, 900);
        assert_eq!(rates.revive_cz, 1125);
        assert_eq!(rates.revive_hz, 1350);
        assert_eq!(rates.cz_tick, 200);
        assert_eq!(rates.hz_tick, 750);
        assert_eq!(rates.transport_drop, 350);

        // Malformed JSON falls back gracefully to defaults
        let fallback = parse_reward_rates("not valid json");
        let defaults = RewardRates::default();
        assert_eq!(fallback.kill_base, defaults.kill_base);
        assert_eq!(fallback.hz_tick, defaults.hz_tick);
    }

    #[test]
    fn test_parse_enriched_wiki_stats() {
        let items = r#"{
            "items": [
                {
                    "id": "Id.Item.M4A1",
                    "name": "M4A1",
                    "subtitle": "Assault Rifle",
                    "description": "Versatile 5.56mm carbine.",
                    "weight": 3.1,
                    "durability": 100.0,
                    "maxStack": 1,
                    "grid": [4, 2],
                    "tags": ["Item.Weapon"],
                    "vendor": [{"price": 1500, "categories": ["Vendor.Category.Weapon"]}]
                },
                {
                    "id": "Id.Item.Suppressor556",
                    "name": "5.56 Suppressor",
                    "subtitle": "Muzzle Attachment",
                    "weight": 0.45,
                    "tags": ["Item.Attachment.Muzzle"],
                    "vendor": [{"price": 620, "categories": ["Vendor.Category.Attachment"]}]
                },
                {
                    "id": "Id.Item.Ammo556AP",
                    "name": "5.56x45mm AP",
                    "subtitle": "Ammunition",
                    "maxStack": 60,
                    "tags": ["Item.Ammo"],
                    "vendor": [{"price": 120, "categories": ["Vendor.Category.Ammo"]}]
                }
            ]
        }"#;
        let weapons = r#"{
            "weapons": [
                {
                    "id": "Id.Item.M4A1",
                    "rpm": 800,
                    "adsTime": 0.24,
                    "damageFalloff": [{"range": 50, "multiplier": 1.0}, {"range": 300, "multiplier": 0.65}],
                    "zeroing": [100, 200, 300]
                }
            ]
        }"#;
        let equip = r#"{ "armor": [] }"#;
        let vehicles = r#"{ "vehicles": [] }"#;
        let attachments = r#"{
            "attachments": [
                {
                    "id": "Id.Item.Suppressor556",
                    "type": "Muzzle",
                    "modifiers": { "recoil": -0.15, "muzzleVelocity": 0.05 },
                    "characterModifiers": { "adsSpeed": -0.04 }
                }
            ]
        }"#;
        let ammo = r#"{
            "projectiles": [
                {
                    "id": "Proj.556AP",
                    "items": ["Id.Item.Ammo556AP"],
                    "damage": 42,
                    "damageType": "Ballistic",
                    "penetration": 38.5,
                    "explosive": { "radius": 0.0, "damage": 0.0 },
                    "typicalSpeed": 910
                }
            ]
        }"#;

        let parsed =
            parse_catalog_payloads_enriched(items, weapons, equip, vehicles, ammo, attachments)
                .unwrap();
        assert_eq!(parsed.len(), 3);

        let m4 = parsed.iter().find(|i| i.id == "Id.Item.M4A1").unwrap();
        assert_eq!(m4.stats["description"], "Versatile 5.56mm carbine.");
        assert_eq!(m4.stats["weight"], 3.1);
        assert_eq!(m4.stats["adsTime"], 0.24);
        assert_eq!(m4.stats["damageFalloff"][1]["range"], 300);

        let supp = parsed
            .iter()
            .find(|i| i.id == "Id.Item.Suppressor556")
            .unwrap();
        assert_eq!(supp.stats["attachmentType"], "Muzzle");
        assert_eq!(supp.stats["modifiers"]["recoil"], -0.15);
        assert_eq!(supp.stats["characterModifiers"]["adsSpeed"], -0.04);

        let ap = parsed.iter().find(|i| i.id == "Id.Item.Ammo556AP").unwrap();
        assert_eq!(ap.stats["damage"], 42);
        assert_eq!(ap.stats["penetration"], 38.5);
        assert_eq!(ap.stats["explosive"]["radius"], 0.0);
        assert_eq!(ap.stats["maxStack"], 60);
    }

    #[test]
    fn test_junk_filter_and_classify_fixes() {
        assert!(is_internal_junk_item("Id.Item.M500Barrel", "Id.Item.M500Barrel", 0, None));
        assert!(is_internal_junk_item("ID.Item.AR_01", "ID.Item.AR_01_BRL_02", 0, None));
        assert!(is_internal_junk_item("Id.Item.SB155", "155mm Expensive (SB)", 500, None));
        assert!(is_internal_junk_item("Id.Item.TankTest", "Tank Barrel Test", 0, None));
        assert!(is_internal_junk_item("Id.Item.HotPotato", "HotPotato", 0, None));
        assert!(is_internal_junk_item("Id.Item.VehStor", "Medium Vehicle Storage", 0, None));
        assert!(is_internal_junk_item("Id.Item.Card", "Alpha Card 1", 0, None));
        assert!(is_internal_junk_item("Id.Item.Fists", "Fists", 0, None));
        assert!(is_internal_junk_item("Id.Item.MG", "Machine Gun", 0, None));
        assert!(!is_internal_junk_item("Id.Item.M500", "M500", 1200, Some("m500.png")));
        assert!(!is_internal_junk_item("Id.Item.MediumBackpack", "Medium Backpack", 400, Some("bp.png")));

        // Medium Backpack must be utility, not medical
        let (cat, slot) = classify_item("Id.Item.MediumBackpack", Some("Backpack"), "", &[], false, false, false);
        assert_eq!(cat, "utility");
        assert_eq!(slot, "Utility");

        // T-72B3 must be vehicle, not armor
        let (vcat, vslot) = classify_item("Id.Item.T-72B3", Some("Armored MBT"), "", &[], false, true, false);
        assert_eq!(vcat, "vehicle");
        assert_eq!(vslot, "Vehicle");

        // Actual medical items still classify as medical
        let (mcat, _) = classify_item("Id.Item.Medkit", None, "", &[], false, false, false);
        assert_eq!(mcat, "medical");
    }

    #[test]
    fn test_match_wiki_page_variants() {
        let wiki_titles: Vec<String> = vec![
            "M500".into(),
            "Kodiak (Pickup)".into(),
            "Humvee (M249)".into(),
            "Stimpen".into(),
            "Large Armored Crate".into(),
            ".308 Win Armor Piercing (AP)".into(),
            ".308 Win Flesh Damage (HP)".into(),
            "12g 7mm Buckshot".into(),
            "12g Rifled Slug".into(),
        ];

        assert_eq!(match_wiki_page("M500", "weapon", &wiki_titles).as_deref(), Some("M500"));
        assert_eq!(match_wiki_page("Kodiak [Pickup]", "vehicle", &wiki_titles).as_deref(), Some("Kodiak (Pickup)"));
        assert_eq!(match_wiki_page("Humvee [M249]", "vehicle", &wiki_titles).as_deref(), Some("Humvee (M249)"));
        assert_eq!(match_wiki_page("Stim Pen", "medical", &wiki_titles).as_deref(), Some("Stimpen"));
        assert_eq!(
            match_wiki_page("Large Armoured Supply Crate", "utility", &wiki_titles).as_deref(),
            Some("Large Armored Crate")
        );
        assert_eq!(
            match_wiki_page(".308 AP", "ammo", &wiki_titles).as_deref(),
            Some(".308 Win Armor Piercing (AP)")
        );
        assert_eq!(
            match_wiki_page(".308 HP", "ammo", &wiki_titles).as_deref(),
            Some(".308 Win Flesh Damage (HP)")
        );
        assert_eq!(
            match_wiki_page("7mm Buckshot", "ammo", &wiki_titles).as_deref(),
            Some("12g 7mm Buckshot")
        );
        assert_eq!(
            match_wiki_page("Rifled Slug", "ammo", &wiki_titles).as_deref(),
            Some("12g Rifled Slug")
        );
        assert_eq!(match_wiki_page("Unreleased Prototype X99", "weapon", &wiki_titles), None);
    }

    #[test]
    fn test_parse_wiki_itemdata_prices() {
        let lua = "return {\n\t[\"9k333-verba\"] = {\n\t\tid = \"Id.Item.Launcher_04\",\n\t\tname = \"9K333 Verba\",\n\t\tprice = 800,\n\t},\n\tm500 = {\n\t\tid = \"Id.Item.M500\",\n\t\tname = \"M500\",\n\t\tprice = 1200,\n\t},\n\t[\"5-56mm-hp-t\"] = {\n\t\tamount = 30,\n\t\tid = \"Id.Item.556mm.HollowPoint.Tracer\",\n\t\tname = \"5.56mm Flesh Damage (HP) (T)\",\n\t\tprice = 25,\n\t\tunlock = {\n\t\t\tcash = 5000,\n\t\t\tlevel = 10,\n\t\t\trole = \"Career\",\n\t\t},\n\t},\n}";
        let meta = parse_wiki_itemdata_meta(lua);
        assert_eq!(meta.get("id.item.launcher_04").map(|m| m.price), Some(800));
        assert_eq!(meta.get("id.item.m500").map(|m| m.price), Some(1200));
        let hp_t = meta.get("id.item.556mm.hollowpoint.tracer").unwrap();
        assert_eq!(hp_t.price, 25);
        assert_eq!(hp_t.amount, Some(30));
        assert_eq!(hp_t.unlock_role.as_deref(), Some("Career"));
        assert_eq!(hp_t.unlock_level, Some(10));
        assert_eq!(hp_t.unlock_cost, Some(5000));

        // Verify sibling unlock + wiki price backfill for non-(T) ammo
        let mut items = vec![
            CatalogItem {
                id: "Id.Item.556mm.HollowPoint".into(),
                name: "5.56mm HP".into(),
                category: "ammo".into(),
                slot: "Ammo".into(),
                subtitle: Some("Ammunition".into()),
                price: 0,
                unlock_role: None,
                unlock_level: None,
                unlock_cost: None,
                icon_path: None,
                tags: vec!["Item.Ammo".into()],
                stats: serde_json::json!({}),
            },
            CatalogItem {
                id: "Id.Item.556mm.HollowPoint.Tracer".into(),
                name: "5.56mm HP (T)".into(),
                category: "ammo".into(),
                slot: "Ammo".into(),
                subtitle: Some("Ammunition".into()),
                price: 0,
                unlock_role: Some("Wardog".into()),
                unlock_level: Some(12),
                unlock_cost: Some(15000),
                icon_path: None,
                tags: vec!["Item.Ammo".into()],
                stats: serde_json::json!({}),
            },
        ];
        backfill_from_wiki_and_siblings(&mut items, &meta);
        assert_eq!(items[0].price, 25);
        assert_eq!(items[0].unlock_role.as_deref(), Some("Wardog"));
        assert_eq!(items[0].unlock_level, Some(12));
        assert_eq!(items[0].unlock_cost, Some(15000));
        assert_eq!(items[0].stats["vendorAmount"], 30);
    }

    #[tokio::test]
    async fn test_live_wardogs_data_sync_parses_all_items() {
        let (game_build, items, reward_rates, _mf_bundle) =
            sync_catalog_from_remote(true).await.unwrap();
        assert!(!game_build.is_empty());
        assert!(items.len() > 200, "Expected >200 live items, got {}", items.len());
        assert!(items.iter().any(|i| i.category == "weapon" && i.price > 0));
        assert!(items.iter().any(|i| i.category == "attachment" && i.price > 0));
        assert!(reward_rates.kill_base > 0);
        let m500 = items.iter().find(|i| i.id == "Id.Item.M500").expect("M500 missing");
        assert!(m500.price > 0, "Expected M500 price backfilled from wardogs.wiki, got {}", m500.price);
        let hp556 = items
            .iter()
            .find(|i| i.id == "Id.Item.556mm.HollowPoint")
            .expect("5.56mm HP missing");
        assert!(hp556.price > 0, "Expected 5.56mm HP price > 0, got {}", hp556.price);
        assert!(
            hp556.unlock_cost.unwrap_or(0) > 0,
            "Expected 5.56mm HP unlock_cost > 0, got {:?}",
            hp556.unlock_cost
        );
        let ap308 = items
            .iter()
            .find(|i| i.id == "Id.Item.308Win.ArmorPiercing")
            .expect(".308 AP missing");
        assert!(ap308.price > 0, "Expected .308 AP price > 0, got {}", ap308.price);
        assert!(
            ap308.unlock_cost.unwrap_or(0) > 0,
            "Expected .308 AP unlock_cost > 0, got {:?}",
            ap308.unlock_cost
        );
        let verified_count = items
            .iter()
            .filter(|i| i.stats.get("wikiVerified").and_then(Value::as_bool) == Some(true))
            .count();
        assert!(
            verified_count > 200,
            "Expected >200 wiki-verified items, got {verified_count}"
        );
    }
}
