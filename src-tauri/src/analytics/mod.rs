use crate::db::{Database, LifeRecord};
use chrono::{Duration, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverviewStats {
    pub total_sessions: i64,
    pub total_matches: i64,
    pub total_lives: i64,
    pub total_cost: i64,
    pub total_earnings: i64,
    pub net_profit: i64,
    pub overall_roi_pct: f64,
    pub break_even_rate_pct: f64,
    pub profit_per_hour: f64,
    pub best_kit_name: Option<String>,
    pub best_kit_net: i64,
    pub worst_kit_name: Option<String>,
    pub worst_kit_net: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitProfitability {
    pub kit_name: String,
    pub lives: i64,
    pub total_cost: i64,
    pub upfront_cost_avg: f64,
    pub resupply_cost_avg: f64,
    pub vehicle_cost_avg: f64,
    pub total_earnings: i64,
    pub net_profit: i64,
    pub avg_profit_per_life: f64,
    pub profit_per_min: f64,
    pub roi_pct: f64,
    pub break_even_rate_pct: f64,
    pub avg_survival_sec: f64,
    pub kills_per_life: f64,
    pub deaths: i64,
    pub kd_ratio: f64,
    pub confidence: String,
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemProfitability {
    pub item_id: String,
    pub name: String,
    pub category: String,
    pub slot: String,
    pub price: i64,
    pub lives: i64,
    pub total_cost: i64,
    pub total_earnings: i64,
    pub net_profit: i64,
    pub avg_profit_per_life: f64,
    pub roi_pct: f64,
    pub break_even_rate_pct: f64,
    pub avg_survival_sec: f64,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarginalGearImpact {
    pub item_id: String,
    pub name: String,
    pub category: String,
    pub slot: String,
    pub lives_with: i64,
    pub lives_without: i64,
    pub delta_cost_per_life: f64,
    pub delta_survival_sec: f64,
    pub delta_net_profit_per_life: f64,
    pub delta_break_even_pct: f64,
    pub recommendation: String,
    pub explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyPitAlert {
    pub id: String,
    pub severity: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub cash_impact: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KdProfitPoint {
    pub kit_name: String,
    pub kd_ratio: f64,
    pub avg_profit_per_life: f64,
    pub lives: i64,
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasonBreakdown {
    pub reason: String,
    pub event_type: String,
    pub count: i64,
    pub total_amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VehicleSortieStats {
    pub vehicle_name: String,
    pub item_id: Option<String>,
    pub sorties: i64,
    pub purchase_cost: i64,
    pub refuel_cost: i64,
    pub repair_cost: i64,
    pub total_cost: i64,
    pub transport_earnings: i64,
    pub combat_earnings: i64,
    pub total_earnings: i64,
    pub net_profit: i64,
    pub avg_profit_per_sortie: f64,
    pub roi_pct: f64,
    pub upkeep_burn_per_min: f64,
    pub break_even_rate_pct: f64,
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsReport {
    pub overview: OverviewStats,
    pub kit_rankings: Vec<KitProfitability>,
    pub item_breakdown: Vec<ItemProfitability>,
    pub marginal_impacts: Vec<MarginalGearImpact>,
    pub money_pits: Vec<MoneyPitAlert>,
    pub kd_vs_profit: Vec<KdProfitPoint>,
    pub top_income_sources: Vec<ReasonBreakdown>,
    pub top_expense_reasons: Vec<ReasonBreakdown>,
    pub vehicle_sorties: Vec<VehicleSortieStats>,
}

fn confidence_label(lives: i64) -> String {
    if lives < 5 {
        "low".to_string()
    } else if lives < 15 {
        "medium".to_string()
    } else {
        "high".to_string()
    }
}

fn kit_verdict(
    lives: i64,
    avg_profit_per_life: f64,
    break_even_rate_pct: f64,
    kd_ratio: f64,
) -> String {
    if lives < 3 {
        "Low Sample".to_string()
    } else if avg_profit_per_life >= 500.0 && break_even_rate_pct >= 65.0 {
        "Printer".to_string()
    } else if avg_profit_per_life > 100.0 {
        "Solid".to_string()
    } else if avg_profit_per_life >= -100.0 {
        "Break-Even".to_string()
    } else if kd_ratio >= 1.5 {
        "Trap".to_string()
    } else {
        "Money Pit".to_string()
    }
}

fn format_signed_cash(amount: f64) -> String {
    let rounded = amount.round() as i64;
    if rounded >= 0 {
        format!("+${rounded}")
    } else {
        format!("-${}", rounded.abs())
    }
}

fn friendly_event_type_reason(event_type: &str) -> &'static str {
    match event_type {
        "kit_buy" => "Gear Buy",
        "resupply" => "Resupply",
        "vehicle" => "Vehicle",
        "earning" => "Combat & Objectives",
        "adjustment" => "Adjustment",
        _ => "Other",
    }
}

fn resolve_loadout_label(life: &LifeRecord) -> String {
    let trimmed = life.kit_name.trim();
    if !trimmed.is_empty()
        && trimmed != "Custom / Unassigned"
        && trimmed != "Live Deployment"
    {
        return trimmed.to_string();
    }
    if let Some(primary) = life
        .kit_items
        .iter()
        .find(|i| i.category.eq_ignore_ascii_case("weapon"))
        .or_else(|| {
            life.kit_items
                .iter()
                .find(|i| i.category.eq_ignore_ascii_case("vehicle"))
        })
        .or_else(|| life.kit_items.first())
    {
        if !primary.name.trim().is_empty() {
            return primary.name.clone();
        }
    }
    "General Deployment".to_string()
}

fn extract_event_reason(note: Option<&str>, event_type: &str) -> String {
    if let Some(raw) = note {
        let before_sep = raw.split(" · ").next().unwrap_or(raw).trim();
        if !before_sep.is_empty() {
            return before_sep.to_string();
        }
    }
    friendly_event_type_reason(event_type).to_string()
}

fn merge_fuzzy_reason_buckets(
    map: HashMap<(String, String), (i64, i64)>,
    extra_canonicals: &[String],
) -> Vec<ReasonBreakdown> {
    let mut items: Vec<(String, String, String, bool, usize, i64, i64)> = map
        .into_iter()
        .map(|((reason, event_type), (count, total_amount))| {
            let skel = crate::capture::event_label_skeleton(&reason);
            let is_canon =
                crate::capture::is_known_canonical_event_label(&reason, extra_canonicals);
            let space_count = reason.chars().filter(|&c| c == ' ').count();
            (
                reason,
                event_type,
                skel,
                is_canon,
                space_count,
                count,
                total_amount,
            )
        })
        .collect();

    // Prioritize known canonical labels, then labels with proper word spacing, then higher frequency,
    // then longer (non-truncated) spelling over dropped-character typos.
    items.sort_by(|a, b| {
        b.3.cmp(&a.3)
            .then_with(|| b.4.cmp(&a.4))
            .then_with(|| b.5.cmp(&a.5))
            .then_with(|| b.6.cmp(&a.6))
            .then_with(|| b.0.len().cmp(&a.0.len()))
            .then_with(|| a.0.cmp(&b.0))
    });

    // (display_reason, event_type, skeleton, is_canonical, count, total_amount)
    let mut clusters: Vec<(String, String, String, bool, i64, i64)> = Vec::new();

    for (reason, event_type, skel, is_canon, _spaces, count, total_amount) in items {
        let mut merged_idx: Option<usize> = None;
        for (idx, cluster) in clusters.iter().enumerate() {
            if cluster.1 != event_type {
                continue;
            }
            if !skel.is_empty() && cluster.2 == skel {
                merged_idx = Some(idx);
                break;
            }
            // Never merge two distinct known canonical event names
            if is_canon && cluster.3 {
                continue;
            }
            let min_len = skel.len().min(cluster.2.len());
            if min_len >= 8 {
                let max_dist = if min_len >= 13 { 2 } else { 1 };
                if skel.len().abs_diff(cluster.2.len()) <= max_dist
                    && crate::capture::levenshtein(&skel, &cluster.2) <= max_dist
                {
                    merged_idx = Some(idx);
                    break;
                }
            }
        }

        if let Some(idx) = merged_idx {
            clusters[idx].4 += count;
            clusters[idx].5 += total_amount;
        } else {
            clusters.push((reason, event_type, skel, is_canon, count, total_amount));
        }
    }

    let mut out: Vec<ReasonBreakdown> = clusters
        .into_iter()
        .map(|(reason, event_type, _, _, count, total_amount)| ReasonBreakdown {
            reason,
            event_type,
            count,
            total_amount,
        })
        .collect();
    out.sort_by(|a, b| {
        b.total_amount
            .cmp(&a.total_amount)
            .then_with(|| a.reason.cmp(&b.reason))
    });
    out.truncate(10);
    out
}

fn compute_reason_breakdowns(
    db: &Database,
    include_demo: bool,
    since_iso: Option<&str>,
) -> Result<(Vec<ReasonBreakdown>, Vec<ReasonBreakdown>), String> {
    let extra_canonicals: Vec<String> = crate::catalog::metaforge::load_metaforge_bundle(db)
        .economy
        .map(|e| {
            e.actions
                .into_iter()
                .map(|a| a.player_label.trim().to_string())
                .filter(|l| l.len() >= 3)
                .collect()
        })
        .unwrap_or_default();

    let include_demo_int = i64::from(include_demo);
    let mut stmt = db
        .conn
        .prepare(
            "SELECT ce.delta, ce.event_type, ce.note
             FROM cash_events ce
             JOIN sessions s ON s.id = ce.session_id
             WHERE (?1 = 1 OR s.is_demo = 0)
               AND (?2 IS NULL OR ce.timestamp >= ?2)",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![include_demo_int, since_iso], |row| {
            let delta: i64 = row.get(0)?;
            let event_type: String = row.get(1)?;
            let note: Option<String> = row.get(2)?;
            Ok((delta, event_type, note))
        })
        .map_err(|e| e.to_string())?;

    let mut income_map: HashMap<(String, String), (i64, i64)> = HashMap::new();
    let mut expense_map: HashMap<(String, String), (i64, i64)> = HashMap::new();

    for row_res in rows {
        let (delta, event_type, note) = row_res.map_err(|e| e.to_string())?;
        if delta == 0 {
            continue;
        }
        let raw_reason = extract_event_reason(note.as_deref(), &event_type);
        let reason = crate::capture::canonicalize_event_label(&raw_reason, &extra_canonicals);
        let key = (reason, event_type);
        let entry = if delta > 0 {
            income_map.entry(key).or_insert((0, 0))
        } else {
            expense_map.entry(key).or_insert((0, 0))
        };
        entry.0 += 1;
        entry.1 += delta.abs();
    }

    let top_income_sources = merge_fuzzy_reason_buckets(income_map, &extra_canonicals);
    let top_expense_reasons = merge_fuzzy_reason_buckets(expense_map, &extra_canonicals);

    Ok((top_income_sources, top_expense_reasons))
}

fn vehicle_sortie_verdict(
    sorties: i64,
    avg_profit_per_sortie: f64,
    break_even_rate_pct: f64,
) -> String {
    if sorties < 2 {
        "Low Sample".to_string()
    } else if avg_profit_per_sortie >= 500.0 && break_even_rate_pct >= 65.0 {
        "Printer".to_string()
    } else if avg_profit_per_sortie > 100.0 {
        "Solid".to_string()
    } else if avg_profit_per_sortie >= -100.0 {
        "Break-Even".to_string()
    } else {
        "Money Pit".to_string()
    }
}

#[derive(Default)]
struct VehicleAccumulator {
    item_id: Option<String>,
    purchase_cost: i64,
    refuel_cost: i64,
    repair_cost: i64,
    transport_earnings: i64,
    combat_earnings: i64,
    // sortie_key (life_id or synthetic) -> (sortie_cost, sortie_earnings)
    per_sortie: HashMap<String, (i64, i64)>,
}

fn compute_vehicle_sorties(
    db: &Database,
    lives: &[LifeRecord],
    include_demo: bool,
    since_iso: Option<&str>,
) -> Result<Vec<VehicleSortieStats>, String> {
    // Catalog lookup: lowercase vehicle name -> (canonical name, item_id)
    let catalog_vehicles = db
        .search_catalog_items(None, Some("vehicle"), 500)
        .unwrap_or_default();
    let mut catalog_by_lower: HashMap<String, (String, String)> = HashMap::new();
    for item in catalog_vehicles {
        catalog_by_lower.insert(
            item.name.trim().to_lowercase(),
            (item.name.trim().to_string(), item.id),
        );
    }

    let life_map: HashMap<&str, &LifeRecord> = lives.iter().map(|l| (l.id.as_str(), l)).collect();
    let mut life_vehicle: HashMap<String, (String, Option<String>)> = HashMap::new();
    let mut accumulators: HashMap<String, VehicleAccumulator> = HashMap::new();

    // 1. Identify vehicles attached to lives via kit_items
    for life in lives {
        if let Some(veh_entry) = life
            .kit_items
            .iter()
            .find(|e| e.category.eq_ignore_ascii_case("vehicle"))
        {
            let vname = veh_entry.name.trim().to_string();
            let vid = Some(veh_entry.item_id.clone());
            life_vehicle.insert(life.id.clone(), (vname.clone(), vid.clone()));
            let acc = accumulators.entry(vname).or_default();
            if acc.item_id.is_none() {
                acc.item_id = vid;
            }
            acc.per_sortie.entry(life.id.clone()).or_insert((0, 0));
        }
    }

    // 2. Scan cash_events joined with sessions
    let include_demo_int = i64::from(include_demo);
    let mut stmt = db
        .conn
        .prepare(
            "SELECT ce.life_id, ce.delta, ce.event_type, ce.note
             FROM cash_events ce
             JOIN sessions s ON s.id = ce.session_id
             WHERE (?1 = 1 OR s.is_demo = 0)
               AND (?2 IS NULL OR ce.timestamp >= ?2)",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![include_demo_int, since_iso], |row| {
            let life_id: Option<String> = row.get(0)?;
            let delta: i64 = row.get(1)?;
            let event_type: String = row.get(2)?;
            let note: Option<String> = row.get(3)?;
            Ok((life_id, delta, event_type, note))
        })
        .map_err(|e| e.to_string())?;

    let mut orphan_idx: usize = 0;

    for row_res in rows {
        let (life_id, delta, event_type, note) = row_res.map_err(|e| e.to_string())?;
        if delta == 0 {
            continue;
        }

        let note_str = note.as_deref().unwrap_or("");
        let note_upper = note_str.to_uppercase();

        // Try matching vehicle name mentioned after " · " in note
        let mut matched: Option<(String, Option<String>)> = None;
        if let Some((_, after_sep)) = note_str.split_once(" · ") {
            let suffix = after_sep.trim();
            let suffix_lower = suffix.to_lowercase();
            if let Some((canon_name, cid)) = catalog_by_lower.get(&suffix_lower) {
                matched = Some((canon_name.clone(), Some(cid.clone())));
            } else if let Some((existing_name, existing_acc)) = accumulators
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(suffix))
            {
                matched = Some((existing_name.clone(), existing_acc.item_id.clone()));
            }
        }

        // Fall back to vehicle associated with this life_id
        if matched.is_none() {
            if let Some(ref lid) = life_id {
                if let Some((vname, vid)) = life_vehicle.get(lid) {
                    matched = Some((vname.clone(), vid.clone()));
                }
            }
        }

        // Fall back to "Unassigned Vehicle" if event_type == "vehicle"
        if matched.is_none() && event_type == "vehicle" {
            matched = Some(("Unassigned Vehicle".to_string(), None));
        }

        let Some((vehicle_name, item_id)) = matched else {
            continue;
        };

        // For negative events, only count vehicle costs (refuel, repair, or event_type == "vehicle")
        let is_refuel = delta < 0 && (note_upper.contains("REFUEL") || note_upper.contains("FUEL"));
        let is_repair = delta < 0 && note_upper.contains("REPAIR");
        let is_vehicle_purchase = delta < 0 && !is_refuel && !is_repair && event_type == "vehicle";
        let is_earning = delta > 0;

        if !is_refuel && !is_repair && !is_vehicle_purchase && !is_earning {
            continue;
        }

        let sortie_key = match life_id {
            Some(ref lid) => lid.clone(),
            None => {
                orphan_idx += 1;
                format!("orphan:{orphan_idx}")
            }
        };

        let acc = accumulators.entry(vehicle_name).or_default();
        if acc.item_id.is_none() && item_id.is_some() {
            acc.item_id = item_id;
        }
        let sortie_totals = acc.per_sortie.entry(sortie_key).or_insert((0, 0));

        if is_refuel {
            let cost = delta.abs();
            acc.refuel_cost += cost;
            sortie_totals.0 += cost;
        } else if is_repair {
            let cost = delta.abs();
            acc.repair_cost += cost;
            sortie_totals.0 += cost;
        } else if is_vehicle_purchase {
            let cost = delta.abs();
            acc.purchase_cost += cost;
            sortie_totals.0 += cost;
        } else if is_earning {
            if note_upper.contains("TRANSPORT")
                || note_upper.contains("SUPPLY")
                || note_upper.contains("SPAWN")
            {
                acc.transport_earnings += delta;
            } else {
                acc.combat_earnings += delta;
            }
            sortie_totals.1 += delta;
        }
    }

    let mut out: Vec<VehicleSortieStats> = accumulators
        .into_iter()
        .filter(|(_, acc)| !acc.per_sortie.is_empty())
        .map(|(vehicle_name, acc)| {
            let sorties = acc.per_sortie.len() as i64;
            let sorties_f = sorties as f64;
            let total_cost = acc.purchase_cost + acc.refuel_cost + acc.repair_cost;
            let total_earnings = acc.transport_earnings + acc.combat_earnings;
            let net_profit = total_earnings - total_cost;
            let avg_profit_per_sortie = (net_profit as f64) / sorties_f;
            let roi_pct = if total_cost > 0 {
                ((net_profit as f64) / (total_cost as f64)) * 100.0
            } else {
                0.0
            };

            let total_duration_sec: i64 = acc
                .per_sortie
                .keys()
                .filter_map(|lid| life_map.get(lid.as_str()).map(|l| l.duration_sec))
                .sum();
            let upkeep_burn_per_min = ((acc.refuel_cost + acc.repair_cost) as f64)
                / ((total_duration_sec.max(60) as f64) / 60.0);

            let broke_even_sorties = acc
                .per_sortie
                .values()
                .filter(|(cost, earn)| earn >= cost)
                .count() as f64;
            let break_even_rate_pct = (broke_even_sorties / sorties_f) * 100.0;
            let verdict = vehicle_sortie_verdict(sorties, avg_profit_per_sortie, break_even_rate_pct);

            VehicleSortieStats {
                vehicle_name,
                item_id: acc.item_id,
                sorties,
                purchase_cost: acc.purchase_cost,
                refuel_cost: acc.refuel_cost,
                repair_cost: acc.repair_cost,
                total_cost,
                transport_earnings: acc.transport_earnings,
                combat_earnings: acc.combat_earnings,
                total_earnings,
                net_profit,
                avg_profit_per_sortie,
                roi_pct,
                upkeep_burn_per_min,
                break_even_rate_pct,
                verdict,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.sorties
            .cmp(&a.sorties)
            .then_with(|| b.net_profit.cmp(&a.net_profit))
            .then_with(|| a.vehicle_name.cmp(&b.vehicle_name))
    });

    Ok(out)
}

pub fn compute_analytics(
    db: &Database,
    include_demo: bool,
    days: Option<i64>,
) -> Result<AnalyticsReport, String> {
    let since_iso = days.map(|d| (Utc::now() - Duration::days(d)).to_rfc3339());
    let raw_lives = db.list_lives(include_demo, since_iso.as_deref())?;

    let lives: Vec<LifeRecord> = raw_lives
        .into_iter()
        .filter(|l| !l.is_active || l.total_cost() > 0 || l.gross_earnings > 0)
        .collect();

    if lives.is_empty() {
        return Ok(AnalyticsReport {
            overview: OverviewStats {
                total_sessions: 0,
                total_matches: 0,
                total_lives: 0,
                total_cost: 0,
                total_earnings: 0,
                net_profit: 0,
                overall_roi_pct: 0.0,
                break_even_rate_pct: 0.0,
                profit_per_hour: 0.0,
                best_kit_name: None,
                best_kit_net: 0,
                worst_kit_name: None,
                worst_kit_net: 0,
            },
            kit_rankings: Vec::new(),
            item_breakdown: Vec::new(),
            marginal_impacts: Vec::new(),
            money_pits: Vec::new(),
            kd_vs_profit: Vec::new(),
            top_income_sources: Vec::new(),
            top_expense_reasons: Vec::new(),
            vehicle_sorties: Vec::new(),
        });
    }

    // 1. Group lives by resolved loadout / primary detected gear
    let mut by_kit: HashMap<String, Vec<&LifeRecord>> = HashMap::new();
    for life in &lives {
        by_kit
            .entry(resolve_loadout_label(life))
            .or_default()
            .push(life);
    }

    let mut kit_rankings: Vec<KitProfitability> = by_kit
        .into_iter()
        .map(|(kit_name, group)| {
            let count = group.len() as i64;
            let count_f = count as f64;
            let total_upfront: i64 = group.iter().map(|l| l.upfront_cost).sum();
            let total_resupply: i64 = group.iter().map(|l| l.resupply_cost).sum();
            let total_vehicle: i64 = group.iter().map(|l| l.vehicle_cost).sum();
            let total_cost = total_upfront + total_resupply + total_vehicle;
            let total_earnings: i64 = group.iter().map(|l| l.gross_earnings).sum();
            let net_profit = total_earnings - total_cost;
            let avg_profit_per_life = (net_profit as f64) / count_f;
            let total_dur_sec: i64 = group.iter().map(|l| l.duration_sec).sum();
            let profit_per_min = if total_dur_sec > 0 {
                (net_profit as f64) / ((total_dur_sec as f64) / 60.0)
            } else {
                0.0
            };
            let roi_pct = if total_cost > 0 {
                ((net_profit as f64) / (total_cost as f64)) * 100.0
            } else {
                0.0
            };
            let broke_even_count = group.iter().filter(|l| l.broke_even()).count() as f64;
            let break_even_rate_pct = (broke_even_count / count_f) * 100.0;
            let avg_survival_sec = (total_dur_sec as f64) / count_f;
            let total_kills: i64 = group.iter().map(|l| l.kills).sum();
            let total_deaths: i64 = group.iter().map(|l| l.deaths).sum();
            let kills_per_life = (total_kills as f64) / count_f;
            let kd_ratio = if total_deaths > 0 {
                (total_kills as f64) / (total_deaths as f64)
            } else {
                total_kills as f64
            };
            let confidence = confidence_label(count);
            let verdict = kit_verdict(count, avg_profit_per_life, break_even_rate_pct, kd_ratio);

            KitProfitability {
                kit_name,
                lives: count,
                total_cost,
                upfront_cost_avg: (total_upfront as f64) / count_f,
                resupply_cost_avg: (total_resupply as f64) / count_f,
                vehicle_cost_avg: (total_vehicle as f64) / count_f,
                total_earnings,
                net_profit,
                avg_profit_per_life,
                profit_per_min,
                roi_pct,
                break_even_rate_pct,
                avg_survival_sec,
                kills_per_life,
                deaths: total_deaths,
                kd_ratio,
                confidence,
                verdict,
            }
        })
        .collect();

    kit_rankings.sort_by(|a, b| {
        b.net_profit
            .cmp(&a.net_profit)
            .then_with(|| a.kit_name.cmp(&b.kit_name))
    });

    // 2. Overview stats
    let session_ids: HashSet<&str> = lives.iter().map(|l| l.session_id.as_str()).collect();
    let match_ids: HashSet<&str> = lives.iter().map(|l| l.match_id.as_str()).collect();
    let total_lives = lives.len() as i64;
    let total_cost: i64 = lives.iter().map(|l| l.total_cost()).sum();
    let total_earnings: i64 = lives.iter().map(|l| l.gross_earnings).sum();
    let net_profit = total_earnings - total_cost;
    let overall_roi_pct = if total_cost > 0 {
        ((net_profit as f64) / (total_cost as f64)) * 100.0
    } else {
        0.0
    };
    let broke_even_total = lives.iter().filter(|l| l.broke_even()).count() as f64;
    let break_even_rate_pct = (broke_even_total / (total_lives as f64)) * 100.0;
    let total_dur_sec: i64 = lives.iter().map(|l| l.duration_sec).sum();
    let profit_per_hour = if total_dur_sec > 0 {
        (net_profit as f64) / ((total_dur_sec as f64) / 3600.0)
    } else {
        0.0
    };

    let (best_kit_name, best_kit_net, worst_kit_name, worst_kit_net) = match kit_rankings.len() {
        0 => (None, 0, None, 0),
        1 => {
            let only = &kit_rankings[0];
            if only.net_profit >= 0 {
                (Some(only.kit_name.clone()), only.net_profit, None, 0)
            } else {
                (None, 0, Some(only.kit_name.clone()), only.net_profit)
            }
        }
        _ => {
            let best = kit_rankings.first().unwrap();
            let worst = kit_rankings.last().unwrap();
            (
                Some(best.kit_name.clone()),
                best.net_profit,
                Some(worst.kit_name.clone()),
                worst.net_profit,
            )
        }
    };

    let overview = OverviewStats {
        total_sessions: session_ids.len() as i64,
        total_matches: match_ids.len() as i64,
        total_lives,
        total_cost,
        total_earnings,
        net_profit,
        overall_roi_pct,
        break_even_rate_pct,
        profit_per_hour,
        best_kit_name,
        best_kit_net,
        worst_kit_name,
        worst_kit_net,
    };

    // 3. Item breakdown (deduplicated per life)
    struct ItemMeta {
        item_id: String,
        name: String,
        category: String,
        slot: String,
        price: i64,
    }

    let mut item_meta: HashMap<String, ItemMeta> = HashMap::new();
    let mut item_lives: HashMap<String, Vec<&LifeRecord>> = HashMap::new();

    for life in &lives {
        let mut seen_in_life: HashSet<&str> = HashSet::new();
        for entry in &life.kit_items {
            if !seen_in_life.insert(entry.item_id.as_str()) {
                continue;
            }
            item_meta
                .entry(entry.item_id.clone())
                .or_insert_with(|| ItemMeta {
                    item_id: entry.item_id.clone(),
                    name: entry.name.clone(),
                    category: entry.category.clone(),
                    slot: entry.slot.clone(),
                    price: entry.price,
                });
            item_lives
                .entry(entry.item_id.clone())
                .or_default()
                .push(life);
        }
    }

    let mut item_breakdown: Vec<ItemProfitability> = item_lives
        .iter()
        .filter_map(|(item_id, group)| {
            let meta = item_meta.get(item_id)?;
            let count = group.len() as i64;
            let count_f = count as f64;
            let cost: i64 = group.iter().map(|l| l.total_cost()).sum();
            let earnings: i64 = group.iter().map(|l| l.gross_earnings).sum();
            let net = earnings - cost;
            let avg_profit = (net as f64) / count_f;
            let roi = if cost > 0 {
                ((net as f64) / (cost as f64)) * 100.0
            } else {
                0.0
            };
            let be = (group.iter().filter(|l| l.broke_even()).count() as f64 / count_f) * 100.0;
            let avg_surv = (group.iter().map(|l| l.duration_sec).sum::<i64>() as f64) / count_f;

            Some(ItemProfitability {
                item_id: meta.item_id.clone(),
                name: meta.name.clone(),
                category: meta.category.clone(),
                slot: meta.slot.clone(),
                price: meta.price,
                lives: count,
                total_cost: cost,
                total_earnings: earnings,
                net_profit: net,
                avg_profit_per_life: avg_profit,
                roi_pct: roi,
                break_even_rate_pct: be,
                avg_survival_sec: avg_surv,
                confidence: confidence_label(count),
            })
        })
        .collect();

    item_breakdown.sort_by(|a, b| {
        b.net_profit
            .cmp(&a.net_profit)
            .then_with(|| a.name.cmp(&b.name))
    });

    // 4. Marginal gear impact
    let mut marginal_impacts: Vec<MarginalGearImpact> = Vec::new();
    for (item_id, with_group) in &item_lives {
        let lives_with = with_group.len() as i64;
        if lives_with < 3 {
            continue;
        }
        let meta = match item_meta.get(item_id) {
            Some(m) => m,
            None => continue,
        };

        // Compare against all lives that have a DIFFERENT item in the same slot
        let without_group: Vec<&LifeRecord> = lives
            .iter()
            .filter(|life| {
                let has_this_item = life.kit_items.iter().any(|e| e.item_id == *item_id);
                let has_other_in_slot = life
                    .kit_items
                    .iter()
                    .any(|e| e.slot == meta.slot && e.item_id != *item_id);
                !has_this_item && has_other_in_slot
            })
            .collect();

        let lives_without = without_group.len() as i64;
        if lives_without < 3 {
            continue;
        }

        let with_f = lives_with as f64;
        let without_f = lives_without as f64;

        let avg_cost_with =
            (with_group.iter().map(|l| l.total_cost()).sum::<i64>() as f64) / with_f;
        let avg_cost_without =
            (without_group.iter().map(|l| l.total_cost()).sum::<i64>() as f64) / without_f;
        let delta_cost_per_life = avg_cost_with - avg_cost_without;

        let avg_surv_with =
            (with_group.iter().map(|l| l.duration_sec).sum::<i64>() as f64) / with_f;
        let avg_surv_without =
            (without_group.iter().map(|l| l.duration_sec).sum::<i64>() as f64) / without_f;
        let delta_survival_sec = avg_surv_with - avg_surv_without;

        let avg_net_with =
            (with_group.iter().map(|l| l.net_profit()).sum::<i64>() as f64) / with_f;
        let avg_net_without =
            (without_group.iter().map(|l| l.net_profit()).sum::<i64>() as f64) / without_f;
        let delta_net_profit_per_life = avg_net_with - avg_net_without;

        let be_with =
            (with_group.iter().filter(|l| l.broke_even()).count() as f64 / with_f) * 100.0;
        let be_without =
            (without_group.iter().filter(|l| l.broke_even()).count() as f64 / without_f) * 100.0;
        let delta_break_even_pct = be_with - be_without;

        let recommendation = if delta_net_profit_per_life >= 250.0 {
            "Keep".to_string()
        } else if delta_net_profit_per_life <= -250.0 {
            "Cut / Downgrade".to_string()
        } else {
            "Situational".to_string()
        };

        let surv_sign = if delta_survival_sec >= 0.0 { "+" } else { "" };
        let explanation = format!(
            "Compared to other {} choices ({} vs {} lives): {} cost/life, {}{:.0}s survival, {} net profit/life ({:+.1}% break-even).",
            meta.slot,
            lives_with,
            lives_without,
            format_signed_cash(delta_cost_per_life),
            surv_sign,
            delta_survival_sec,
            format_signed_cash(delta_net_profit_per_life),
            delta_break_even_pct
        );

        marginal_impacts.push(MarginalGearImpact {
            item_id: meta.item_id.clone(),
            name: meta.name.clone(),
            category: meta.category.clone(),
            slot: meta.slot.clone(),
            lives_with,
            lives_without,
            delta_cost_per_life,
            delta_survival_sec,
            delta_net_profit_per_life,
            delta_break_even_pct,
            recommendation,
            explanation,
        });
    }

    marginal_impacts.sort_by(|a, b| {
        b.delta_net_profit_per_life
            .abs()
            .partial_cmp(&a.delta_net_profit_per_life.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.name.cmp(&b.name))
    });

    // 5. Money pit alerts
    let mut money_pits: Vec<MoneyPitAlert> = Vec::new();

    for kit in &kit_rankings {
        if kit.net_profit < 0 && kit.break_even_rate_pct < 50.0 {
            let is_trap = kit.kd_ratio >= 1.5;
            let kind = if is_trap { "trap_kit" } else { "money_pit" };
            let severity = if kit.net_profit <= -5000 {
                "high"
            } else {
                "medium"
            };
            let title = if is_trap {
                format!("Trap Loadout: {}", kit.kit_name)
            } else {
                format!("Money Pit: {}", kit.kit_name)
            };
            let detail = if is_trap {
                format!(
                    "{:.2} K/D looks strong, but only {:.0}% of {} lives broke even ({} net, {} avg/life).",
                    kit.kd_ratio,
                    kit.break_even_rate_pct,
                    kit.lives,
                    format_signed_cash(kit.net_profit as f64),
                    format_signed_cash(kit.avg_profit_per_life)
                )
            } else {
                format!(
                    "Only {:.0}% of {} lives broke even, draining {} total ({} avg/life).",
                    kit.break_even_rate_pct,
                    kit.lives,
                    format_signed_cash(kit.net_profit as f64),
                    format_signed_cash(kit.avg_profit_per_life)
                )
            };

            money_pits.push(MoneyPitAlert {
                id: format!("{kind}:{}", kit.kit_name),
                severity: severity.to_string(),
                kind: kind.to_string(),
                title,
                detail,
                cash_impact: kit.net_profit,
            });
        }

        if kit.resupply_cost_avg > kit.upfront_cost_avg * 0.30 && kit.resupply_cost_avg >= 300.0 {
            let total_resupply = (kit.resupply_cost_avg * (kit.lives as f64)).round() as i64;
            money_pits.push(MoneyPitAlert {
                id: format!("resupply_bleed:{}", kit.kit_name),
                severity: "medium".to_string(),
                kind: "resupply_bleed".to_string(),
                title: format!("Resupply Bleed: {}", kit.kit_name),
                detail: format!(
                    "Avg resupply (${:.0}/life) exceeds 30% of upfront gear cost (${:.0}/life) across {} lives.",
                    kit.resupply_cost_avg, kit.upfront_cost_avg, kit.lives
                ),
                cash_impact: -total_resupply,
            });
        }
    }

    let vehicle_lives: Vec<&LifeRecord> = lives.iter().filter(|l| l.vehicle_cost > 0).collect();
    if !vehicle_lives.is_empty() {
        let vehicle_net: i64 = vehicle_lives.iter().map(|l| l.net_profit()).sum();
        if vehicle_net < 0 {
            let total_vehicle_spend: i64 = vehicle_lives.iter().map(|l| l.vehicle_cost).sum();
            let severity = if vehicle_net <= -5000 {
                "high"
            } else {
                "medium"
            };
            money_pits.push(MoneyPitAlert {
                id: "vehicle_sink:all".to_string(),
                severity: severity.to_string(),
                kind: "vehicle_sink".to_string(),
                title: "Vehicle Cash Sink".to_string(),
                detail: format!(
                    "{} vehicle-pull life/lives spent ${} on vehicles and netted {} overall.",
                    vehicle_lives.len(),
                    total_vehicle_spend,
                    format_signed_cash(vehicle_net as f64)
                ),
                cash_impact: vehicle_net,
            });
        }
    }

    money_pits.sort_by(|a, b| a.cash_impact.cmp(&b.cash_impact));

    // 6. K/D vs Profit scatter points
    let kd_vs_profit: Vec<KdProfitPoint> = kit_rankings
        .iter()
        .map(|k| KdProfitPoint {
            kit_name: k.kit_name.clone(),
            kd_ratio: k.kd_ratio,
            avg_profit_per_life: k.avg_profit_per_life,
            lives: k.lives,
            verdict: k.verdict.clone(),
        })
        .collect();

    // 7. Income & expense reason breakdown
    let (top_income_sources, top_expense_reasons) =
        compute_reason_breakdowns(db, include_demo, since_iso.as_deref())?;

    // 8. Vehicle sortie economics
    let vehicle_sorties =
        compute_vehicle_sorties(db, &lives, include_demo, since_iso.as_deref())?;

    Ok(AnalyticsReport {
        overview,
        kit_rankings,
        item_breakdown,
        marginal_impacts,
        money_pits,
        kd_vs_profit,
        top_income_sources,
        top_expense_reasons,
        vehicle_sorties,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_demo_analytics_rankings_marginal_and_alerts() {
        let db = Database::open_in_memory().unwrap();
        db.seed_demo_data().unwrap();

        let report = compute_analytics(&db, true, None).unwrap();

        assert_eq!(report.overview.total_lives, 24);
        assert_eq!(report.overview.total_sessions, 1);
        assert_eq!(report.overview.total_matches, 1);

        // Budget Rifleman & Squad Medic should be positive "Printer"s
        let budget = report
            .kit_rankings
            .iter()
            .find(|k| k.kit_name == "Budget Rifleman")
            .expect("Budget Rifleman ranking");
        assert!(budget.net_profit > 0);
        assert_eq!(budget.verdict, "Printer");

        let medic = report
            .kit_rankings
            .iter()
            .find(|k| k.kit_name == "Squad Medic")
            .expect("Squad Medic ranking");
        assert!(medic.net_profit > 0);
        assert_eq!(medic.verdict, "Printer");

        // Heavy Assault (T3) should be detected as Trap / Money Pit with negative profit
        let heavy = report
            .kit_rankings
            .iter()
            .find(|k| k.kit_name == "Heavy Assault (T3)")
            .expect("Heavy Assault ranking");
        assert!(heavy.net_profit < 0);
        assert!(heavy.verdict == "Trap" || heavy.verdict == "Money Pit");

        // Marginal gear impact: Heavy Juggernaut Rig vs other Armor (Medium Plate Carrier / Ghillie)
        let heavy_rig = report
            .marginal_impacts
            .iter()
            .find(|m| m.item_id == "demo.armor_t3")
            .expect("Heavy Juggernaut Rig marginal impact");
        assert_eq!(heavy_rig.slot, "Armor");
        assert!(heavy_rig.delta_net_profit_per_life <= -250.0);
        assert_eq!(heavy_rig.recommendation, "Cut / Downgrade");

        let med_plate = report
            .marginal_impacts
            .iter()
            .find(|m| m.item_id == "demo.armor_t2")
            .expect("Medium Plate Carrier marginal impact");
        assert_eq!(med_plate.recommendation, "Keep");

        // Money pit alerts include vehicle sink and negative kits
        assert!(!report.money_pits.is_empty());
        assert!(report
            .money_pits
            .iter()
            .any(|a| a.kind == "vehicle_sink" && a.cash_impact < 0));
        assert!(report
            .money_pits
            .iter()
            .any(|a| (a.kind == "trap_kit" || a.kind == "money_pit") && a.cash_impact < 0));

        // K/D vs profit has one entry per ranked kit
        assert_eq!(report.kd_vs_profit.len(), report.kit_rankings.len());

        // Reason breakdowns should be populated from cash_events
        assert!(!report.top_income_sources.is_empty());
        assert!(!report.top_expense_reasons.is_empty());
    }

    #[test]
    fn test_vehicle_sortie_economics() {
        let mut db = Database::open_in_memory().unwrap();
        let catalog = vec![crate::db::CatalogItem {
            id: "Vehicle.KodiakPickup".to_string(),
            name: "Kodiak [Pickup]".to_string(),
            category: "vehicle".to_string(),
            slot: "Vehicle".to_string(),
            subtitle: Some("Vehicle".to_string()),
            price: 4000,
            unlock_role: None,
            unlock_level: None,
            unlock_cost: None,
            icon_path: None,
            tags: vec!["Vehicle".to_string()],
            stats: serde_json::json!({}),
        }];
        db.replace_catalog_items(&catalog).unwrap();

        let session = db.create_session(Some(20_000), false, None).unwrap();
        let m = db
            .create_match(&session.id, "Industrial", Some(20_000))
            .unwrap();

        let veh_kit = vec![crate::db::KitItemEntry {
            item_id: "Vehicle.KodiakPickup".to_string(),
            name: "Kodiak [Pickup]".to_string(),
            category: "vehicle".to_string(),
            slot: "Vehicle".to_string(),
            price: 4000,
            quantity: 1,
        }];

        // Sortie 1: 120s duration (2 min), purchase $4000, refuel $120, repair $80, transport $2500, combat $3000 => net +$1300
        let mut life1 = db
            .create_life(&session.id, &m.id, None, "Transport Run", &veh_kit, 0)
            .unwrap();
        life1.duration_sec = 120;
        life1.vehicle_cost = 4200;
        life1.gross_earnings = 5500;
        life1.is_active = false;
        db.update_life(&life1).unwrap();

        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life1.id),
            -4000,
            16_000,
            "vehicle",
            "ocr",
            Some("Vehicle Purchase · Kodiak [Pickup]"),
        )
        .unwrap();
        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life1.id),
            -120,
            15_880,
            "vehicle",
            "ocr",
            Some("Vehicle Refuelling · Kodiak [Pickup]"),
        )
        .unwrap();
        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life1.id),
            -80,
            15_800,
            "vehicle",
            "ocr",
            Some("Vehicle Repairing · Kodiak [Pickup]"),
        )
        .unwrap();
        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life1.id),
            2500,
            18_300,
            "earning",
            "ocr",
            Some("Vehicle Transport · Kodiak [Pickup]"),
        )
        .unwrap();
        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life1.id),
            3000,
            21_300,
            "earning",
            "ocr",
            Some("Player Kill · Kodiak [Pickup]"),
        )
        .unwrap();

        // Sortie 2: 180s duration (3 min), purchase $4000, refuel $60, repair $40, transport $5000 => net +$900
        let mut life2 = db
            .create_life(&session.id, &m.id, None, "Transport Run", &veh_kit, 0)
            .unwrap();
        life2.duration_sec = 180;
        life2.vehicle_cost = 4100;
        life2.gross_earnings = 5000;
        life2.is_active = false;
        db.update_life(&life2).unwrap();

        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life2.id),
            -4000,
            17_300,
            "vehicle",
            "ocr",
            Some("Vehicle Purchase · Kodiak [Pickup]"),
        )
        .unwrap();
        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life2.id),
            -60,
            17_240,
            "vehicle",
            "ocr",
            Some("Vehicle Refuelling · Kodiak [Pickup]"),
        )
        .unwrap();
        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life2.id),
            -40,
            17_200,
            "vehicle",
            "ocr",
            Some("Vehicle Repairing · Kodiak [Pickup]"),
        )
        .unwrap();
        db.insert_cash_event(
            &session.id,
            &m.id,
            Some(&life2.id),
            5000,
            22_200,
            "earning",
            "ocr",
            Some("Supply Drop · Kodiak [Pickup]"),
        )
        .unwrap();

        let report = compute_analytics(&db, false, None).unwrap();
        let kodiak = report
            .vehicle_sorties
            .iter()
            .find(|v| v.vehicle_name == "Kodiak [Pickup]")
            .expect("Kodiak [Pickup] sortie stats");

        assert_eq!(kodiak.item_id.as_deref(), Some("Vehicle.KodiakPickup"));
        assert_eq!(kodiak.sorties, 2);
        assert_eq!(kodiak.purchase_cost, 8000);
        assert_eq!(kodiak.refuel_cost, 180);
        assert_eq!(kodiak.repair_cost, 120);
        assert_eq!(kodiak.total_cost, 8300);
        assert_eq!(kodiak.transport_earnings, 7500);
        assert_eq!(kodiak.combat_earnings, 3000);
        assert_eq!(kodiak.total_earnings, 10_500);
        assert_eq!(kodiak.net_profit, 2200);
        assert!((kodiak.avg_profit_per_sortie - 1100.0).abs() < 0.01);
        // Upkeep = 180 + 120 = 300 over 300s (5 min) => $60/min
        assert!((kodiak.upkeep_burn_per_min - 60.0).abs() < 0.01);
        assert!((kodiak.break_even_rate_pct - 100.0).abs() < 0.01);
        assert_eq!(kodiak.verdict, "Printer");
    }

    #[test]
    fn test_unassigned_lives_group_by_detected_weapon_and_avoid_duplicate_best_worst() {
        let db = Database::open_in_memory().unwrap();
        let session = db.create_session(Some(10_000), false, None).unwrap();
        let m = db.create_match(&session.id, "Test Map", Some(10_000)).unwrap();
        let gear = vec![crate::db::KitItemEntry {
            item_id: "Id.Item.M500".into(),
            name: "M500".into(),
            category: "weapon".into(),
            slot: "Primary".into(),
            price: 1200,
            quantity: 1,
        }];
        let mut life = db
            .create_life(&session.id, &m.id, None, "Custom / Unassigned", &gear, 1200)
            .unwrap();
        life.gross_earnings = 400;
        life.deaths = 1;
        life.is_active = false;
        db.update_life(&life).unwrap();

        let report = compute_analytics(&db, false, None).unwrap();
        assert_eq!(report.kit_rankings.len(), 1);
        assert_eq!(report.kit_rankings[0].kit_name, "M500");
        assert!(report.overview.best_kit_name.is_none());
        assert_eq!(report.overview.worst_kit_name.as_deref(), Some("M500"));
    }

    #[test]
    fn test_reason_breakdown_merges_ocr_variants_and_preserves_distinct_events() {
        let db = Database::open_in_memory().unwrap();
        let session = db.create_session(Some(10_000), false, None).unwrap();
        let m = db.create_match(&session.id, "Test Map", Some(10_000)).unwrap();
        let mut life = db
            .create_life(&session.id, &m.id, None, "M500", &[], 0)
            .unwrap();
        life.gross_earnings = 15_000;
        life.is_active = false;
        db.update_life(&life).unwrap();

        let events = [
            (1800, "Supplies Deposited"),
            (1800, "Supplies Deposited"),
            (1800, "Supplies Deposited"),
            (1200, "Supplies Delivered"),
            (1200, "Supplies Delivered"),
            (1163, "Supplies Delivered"),
            (1750, "Suppliesdelivered"),
            (1750, "Suppliesdelivered"),
            (250, "Control Zone Entered"),
            (250, "Control Z0ne Entered"),
            (200, "Control Zone Presence"),
            (200, "Control Zonepresence"),
            // Novel unknown event with missing space + dropped character
            (500, "Convoy Escorted"),
            (500, "Convoyescorted"),
            (500, "Convoy Escortd"),
        ];

        let mut bankroll = 10_000;
        for (delta, note) in events {
            bankroll += delta;
            db.insert_cash_event(
                &session.id,
                &m.id,
                Some(&life.id),
                delta,
                bankroll,
                "earning",
                "ocr",
                Some(note),
            )
            .unwrap();
        }

        let report = compute_analytics(&db, false, None).unwrap();
        let sources = &report.top_income_sources;
        assert_eq!(
            sources.len(),
            5,
            "Expected 5 merged income sources, got: {:?}",
            sources
        );

        let find = |name: &str| sources.iter().find(|s| s.reason == name).unwrap();
        let delivered = find("Supplies Delivered");
        assert_eq!(delivered.count, 5);
        assert_eq!(delivered.total_amount, 7063);

        let deposited = find("Supplies Deposited");
        assert_eq!(deposited.count, 3);
        assert_eq!(deposited.total_amount, 5400);

        let convoy = find("Convoy Escorted");
        assert_eq!(convoy.count, 3);
        assert_eq!(convoy.total_amount, 1500);

        let cz_entered = find("Control Zone Entered");
        assert_eq!(cz_entered.count, 2);
        assert_eq!(cz_entered.total_amount, 500);

        let cz_pres = find("Control Zone Presence");
        assert_eq!(cz_pres.count, 2);
        assert_eq!(cz_pres.total_amount, 400);
    }
}
