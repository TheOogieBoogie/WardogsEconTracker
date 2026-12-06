use crate::capture::{CashFeedEntry, DetectedHudGear};
use crate::db::{
    CashEventRecord, Database, KitItemEntry, KitPreset, LifeRecord, MatchRecord, SessionRecord,
    UnlockGoal,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankrollPoint {
    pub timestamp: String,
    pub bankroll: i64,
    pub delta: i64,
    pub event_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveStateSnapshot {
    pub session: Option<SessionRecord>,
    pub current_match: Option<MatchRecord>,
    pub current_life: Option<LifeRecord>,
    pub active_kit: Option<KitPreset>,
    pub last_bankroll: Option<i64>,
    pub session_net_profit: i64,
    pub session_profit_per_hour: f64,
    pub recent_events: Vec<CashEventRecord>,
    pub bankroll_series: Vec<BankrollPoint>,
    pub capture_running: bool,
    pub wardogs_detected: bool,
    pub last_ocr_raw: Option<String>,
    pub overlay_visible: bool,
    pub overlay_locked: bool,
    pub last_delta: Option<i64>,
    pub hud_mode: String,
    pub active_weapon: Option<DetectedHudGear>,
    pub active_vehicle: Option<DetectedHudGear>,
    pub recent_feed_entries: Vec<CashFeedEntry>,
    pub last_delta_label: Option<String>,
    pub active_goal: Option<UnlockGoal>,
}

#[derive(Debug, Clone)]
pub struct TrackerEngine {
    pub session: Option<SessionRecord>,
    pub current_match: Option<MatchRecord>,
    pub current_life: Option<LifeRecord>,
    pub active_kit: Option<KitPreset>,
    pub last_bankroll: Option<i64>,
    pub capture_running: bool,
    pub wardogs_detected: bool,
    pub last_ocr_raw: Option<String>,
    pub overlay_visible: bool,
    pub overlay_locked: bool,
    pub last_delta: Option<i64>,
    pub hud_mode: String,
    pub active_weapon: Option<DetectedHudGear>,
    pub active_vehicle: Option<DetectedHudGear>,
    pub recent_feed_entries: Vec<CashFeedEntry>,
    pub last_delta_label: Option<String>,
    pending_feed: Vec<(DateTime<Utc>, CashFeedEntry)>,
    last_uncorroborated_ocr_drop: Option<(DateTime<Utc>, String, i64, i64)>,
    last_uncorroborated_ocr_spike: Option<(DateTime<Utc>, String, i64, i64)>,
}

impl Default for TrackerEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn elapsed_seconds_since(iso: &str) -> i64 {
    DateTime::parse_from_rfc3339(iso)
        .map(|dt| (Utc::now() - dt.with_timezone(&Utc)).num_seconds().max(0))
        .unwrap_or(0)
}

fn seconds_between(start_iso: &str, end_iso: &str) -> i64 {
    match (
        DateTime::parse_from_rfc3339(start_iso),
        DateTime::parse_from_rfc3339(end_iso),
    ) {
        (Ok(s), Ok(e)) => (e.with_timezone(&Utc) - s.with_timezone(&Utc))
            .num_seconds()
            .max(0),
        _ => 0,
    }
}

impl TrackerEngine {
    pub fn new() -> Self {
        Self {
            session: None,
            current_match: None,
            current_life: None,
            active_kit: None,
            last_bankroll: None,
            capture_running: false,
            wardogs_detected: false,
            last_ocr_raw: None,
            overlay_visible: false,
            overlay_locked: true,
            last_delta: None,
            hud_mode: "unknown".to_string(),
            active_weapon: None,
            active_vehicle: None,
            recent_feed_entries: Vec::new(),
            last_delta_label: None,
            pending_feed: Vec::new(),
            last_uncorroborated_ocr_drop: None,
            last_uncorroborated_ocr_spike: None,
        }
    }

    pub fn snapshot(&self, db: &Database) -> LiveStateSnapshot {
        let mut current_life = self.current_life.clone();
        if let Some(ref mut life) = current_life {
            if life.is_active {
                life.duration_sec = elapsed_seconds_since(&life.started_at);
            }
        }

        let all_events = self
            .session
            .as_ref()
            .and_then(|s| db.list_events_for_session(&s.id).ok())
            .unwrap_or_default();

        let mut bankroll_series = Vec::with_capacity(all_events.len() + 1);
        if let Some(ref session) = self.session {
            if let Some(start_b) = session.start_bankroll {
                bankroll_series.push(BankrollPoint {
                    timestamp: session.started_at.clone(),
                    bankroll: start_b,
                    delta: 0,
                    event_type: "session_start".to_string(),
                });
            }
        }
        for ev in &all_events {
            bankroll_series.push(BankrollPoint {
                timestamp: ev.timestamp.clone(),
                bankroll: ev.bankroll_after,
                delta: ev.delta,
                event_type: ev.event_type.clone(),
            });
        }

        let recent_events: Vec<CashEventRecord> =
            all_events.iter().rev().take(40).cloned().collect();

        let session_net_profit = if let Some(ref session) = self.session {
            if !all_events.is_empty() {
                all_events.iter().map(|e| e.delta).sum()
            } else if let (Some(start), Some(cur)) = (
                session.start_bankroll,
                self.last_bankroll.or(session.current_bankroll),
            ) {
                cur - start
            } else {
                0
            }
        } else {
            0
        };

        let session_profit_per_hour = if session_net_profit == 0 {
            0.0
        } else if let Some(ref session) = self.session {
            let elapsed_sec = match &session.ended_at {
                Some(end_iso) => seconds_between(&session.started_at, end_iso),
                None => elapsed_seconds_since(&session.started_at),
            };
            let hours = (elapsed_sec.max(60) as f64) / 3600.0;
            (session_net_profit as f64) / hours
        } else {
            0.0
        };

        LiveStateSnapshot {
            session: self.session.clone(),
            current_match: self.current_match.clone(),
            current_life,
            active_kit: self.active_kit.clone(),
            last_bankroll: self.last_bankroll,
            session_net_profit,
            session_profit_per_hour,
            recent_events,
            bankroll_series,
            capture_running: self.capture_running,
            wardogs_detected: self.wardogs_detected,
            last_ocr_raw: self.last_ocr_raw.clone(),
            overlay_visible: self.overlay_visible,
            overlay_locked: self.overlay_locked,
            last_delta: self.last_delta,
            hud_mode: self.hud_mode.clone(),
            active_weapon: self.active_weapon.clone(),
            active_vehicle: self.active_vehicle.clone(),
            recent_feed_entries: self.recent_feed_entries.clone(),
            last_delta_label: self.last_delta_label.clone(),
            active_goal: db.list_goals().into_iter().find(|g| g.is_active),
        }
    }

    pub fn start_session(
        &mut self,
        db: &Database,
        initial_bankroll: Option<i64>,
        map_name: Option<String>,
    ) -> Result<LiveStateSnapshot, String> {
        if self.session.is_some() {
            self.end_session(db)?;
        }

        let session = db.create_session(initial_bankroll, false, None)?;
        let map = map_name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown Zone".to_string());
        let match_rec = db.create_match(&session.id, &map, initial_bankroll)?;

        let (kit_preset_id, kit_name, kit_items) = self.active_kit_fields();
        let life = db.create_life(
            &session.id,
            &match_rec.id,
            kit_preset_id.as_deref(),
            &kit_name,
            &kit_items,
            0,
        )?;

        self.session = Some(session);
        self.current_match = Some(match_rec);
        self.current_life = Some(life);
        self.last_bankroll = initial_bankroll;
        self.last_delta = None;
        self.last_delta_label = None;
        self.last_uncorroborated_ocr_drop = None;

        Ok(self.snapshot(db))
    }

    pub fn end_session(&mut self, db: &Database) -> Result<LiveStateSnapshot, String> {
        if self
            .current_life
            .as_ref()
            .map(|l| l.is_active)
            .unwrap_or(false)
        {
            self.end_current_life(db, false)?;
        }

        if let Some(ref m) = self.current_match {
            db.end_match(&m.id, None, self.last_bankroll)?;
        }

        if let Some(ref s) = self.session {
            db.end_session(&s.id)?;
        }

        self.session = None;
        self.current_match = None;
        self.current_life = None;
        self.last_delta = None;
        self.last_delta_label = None;
        self.active_vehicle = None;
        self.hud_mode = "unknown".to_string();
        self.pending_feed.clear();
        self.recent_feed_entries.clear();
        self.last_uncorroborated_ocr_drop = None;

        Ok(self.snapshot(db))
    }

    pub fn start_new_match(
        &mut self,
        db: &Database,
        map_name: String,
    ) -> Result<LiveStateSnapshot, String> {
        let map = {
            let trimmed = map_name.trim();
            if trimmed.is_empty() {
                "Unknown Zone".to_string()
            } else {
                trimmed.to_string()
            }
        };

        if self.session.is_none() {
            return self.start_session(db, self.last_bankroll, Some(map));
        }

        if self
            .current_life
            .as_ref()
            .map(|l| l.is_active)
            .unwrap_or(false)
        {
            self.end_current_life(db, false)?;
        }

        if let Some(ref m) = self.current_match {
            db.end_match(&m.id, None, self.last_bankroll)?;
        }

        let session_id = self
            .session
            .as_ref()
            .ok_or_else(|| "No active session".to_string())?
            .id
            .clone();
        let match_rec = db.create_match(&session_id, &map, self.last_bankroll)?;

        let (kit_preset_id, kit_name, kit_items) = self.active_kit_fields();
        let life = db.create_life(
            &session_id,
            &match_rec.id,
            kit_preset_id.as_deref(),
            &kit_name,
            &kit_items,
            0,
        )?;

        self.current_match = Some(match_rec);
        self.current_life = Some(life);

        Ok(self.snapshot(db))
    }

    pub fn select_kit_preset(
        &mut self,
        db: &Database,
        preset_id: &str,
    ) -> Result<LiveStateSnapshot, String> {
        let preset = db
            .get_kit_preset(preset_id)?
            .ok_or_else(|| format!("Kit preset not found: {preset_id}"))?;
        self.active_kit = Some(preset.clone());

        if let Some(ref mut life) = self.current_life {
            if life.is_active && life.gross_earnings == 0 && life.upfront_cost == 0 {
                life.kit_preset_id = Some(preset.id.clone());
                life.kit_name = preset.name.clone();
                life.kit_items = preset.items.clone();
                db.update_life(life)?;
            }
        }

        Ok(self.snapshot(db))
    }

    pub fn start_new_life(
        &mut self,
        db: &Database,
        kit_preset_id: Option<String>,
        deduct_kit_cost: bool,
    ) -> Result<LiveStateSnapshot, String> {
        if let Some(ref pid) = kit_preset_id {
            let preset = db
                .get_kit_preset(pid)?
                .ok_or_else(|| format!("Kit preset not found: {pid}"))?;
            self.active_kit = Some(preset);
        }

        if self.session.is_none() {
            let session = db.create_session(self.last_bankroll, false, None)?;
            let match_rec = db.create_match(&session.id, "Unknown Zone", self.last_bankroll)?;
            self.session = Some(session);
            self.current_match = Some(match_rec);
        } else if self.current_match.is_none() {
            let session_id = self.session.as_ref().unwrap().id.clone();
            let match_rec = db.create_match(&session_id, "Unknown Zone", self.last_bankroll)?;
            self.current_match = Some(match_rec);
        }

        if self
            .current_life
            .as_ref()
            .map(|l| l.is_active)
            .unwrap_or(false)
        {
            self.end_current_life(db, false)?;
        }

        let session_id = self.session.as_ref().unwrap().id.clone();
        let match_id = self.current_match.as_ref().unwrap().id.clone();
        let (preset_id, kit_name, kit_items) = self.active_kit_fields();
        let kit_cost = self
            .active_kit
            .as_ref()
            .map(|k| k.total_cost)
            .unwrap_or(0);

        let upfront = if deduct_kit_cost && kit_cost > 0 {
            kit_cost
        } else {
            0
        };

        let life = db.create_life(
            &session_id,
            &match_id,
            preset_id.as_deref(),
            &kit_name,
            &kit_items,
            upfront,
        )?;

        if upfront > 0 {
            let new_bankroll = self.last_bankroll.unwrap_or(0) - upfront;
            self.last_bankroll = Some(new_bankroll);
            self.last_delta = Some(-upfront);
            self.sync_session_bankroll(db, new_bankroll)?;
            db.insert_cash_event(
                &session_id,
                &match_id,
                Some(&life.id),
                -upfront,
                new_bankroll,
                "kit_buy",
                "hotkey",
                Some(&kit_name),
            )?;
        }

        self.current_life = Some(life);
        self.active_vehicle = None;
        Ok(self.snapshot(db))
    }

    pub fn respawn(&mut self, db: &Database) -> Result<LiveStateSnapshot, String> {
        if self
            .current_life
            .as_ref()
            .is_some_and(|l| l.is_active)
        {
            self.end_current_life(db, true)?;
        }
        self.start_new_life(db, None, false)
    }

    pub fn reset_after_wipe(&mut self, db: &Database) -> LiveStateSnapshot {
        self.session = None;
        self.current_match = None;
        self.current_life = None;
        self.active_kit = None;
        self.last_bankroll = None;
        self.last_delta = None;
        self.last_delta_label = None;
        self.recent_feed_entries.clear();
        self.pending_feed.clear();
        self.last_uncorroborated_ocr_drop = None;
        self.last_uncorroborated_ocr_spike = None;
        self.snapshot(db)
    }

    pub fn end_current_life(
        &mut self,
        db: &Database,
        died: bool,
    ) -> Result<LiveStateSnapshot, String> {
        if let Some(ref mut life) = self.current_life {
            if life.is_active {
                life.duration_sec = elapsed_seconds_since(&life.started_at);
                life.deaths = if died { 1 } else { 0 };
                life.is_active = false;
                life.ended_at = Some(Utc::now().to_rfc3339());
                db.update_life(life)?;
            }
        }
        Ok(self.snapshot(db))
    }

    pub fn increment_life_stat(
        &mut self,
        db: &Database,
        stat: &str,
    ) -> Result<LiveStateSnapshot, String> {
        if let Some(ref mut life) = self.current_life {
            match stat {
                "kills" => life.kills += 1,
                "assists" => life.assists += 1,
                "revives" => life.revives += 1,
                other => return Err(format!("Unknown life stat: {other}")),
            }
            db.update_life(life)?;
        }
        Ok(self.snapshot(db))
    }

    pub fn record_manual_delta(
        &mut self,
        db: &Database,
        delta: i64,
        event_type: &str,
        note: Option<String>,
    ) -> Result<LiveStateSnapshot, String> {
        if self.session.is_none() {
            self.start_session(db, self.last_bankroll, None)?;
        }
        if !self
            .current_life
            .as_ref()
            .map(|l| l.is_active)
            .unwrap_or(false)
        {
            self.start_new_life(db, None, false)?;
        }

        let new_bankroll = self.last_bankroll.unwrap_or(0) + delta;
        self.apply_delta_internal(db, delta, new_bankroll, event_type, "manual", note.as_deref())?;
        Ok(self.snapshot(db))
    }

    pub fn ingest_ocr_feed(
        &mut self,
        db: &Database,
        new_entries: Vec<CashFeedEntry>,
        full_snapshot: Vec<CashFeedEntry>,
    ) -> Result<Option<LiveStateSnapshot>, String> {
        self.recent_feed_entries = full_snapshot;
        let now = Utc::now();
        self.pending_feed
            .retain(|(ts, _)| (now - *ts).num_seconds() <= 8);

        for entry in &new_entries {
            self.pending_feed.push((now, entry.clone()));
        }

        if let Some(ref mut life) = self.current_life {
            if life.is_active {
                let mut updated = false;
                for entry in &new_entries {
                    if entry.delta > 0 {
                        let u = entry.label.to_uppercase();
                        if u.contains("REVIVE") {
                            life.revives += 1;
                            updated = true;
                        } else if u.contains("ASSIST") {
                            life.assists += 1;
                            updated = true;
                        } else if u.contains("KILL")
                            && !u.contains("VEHICLE")
                            && !u.contains("DEPLOYABLE")
                        {
                            life.kills += 1;
                            updated = true;
                        }
                    }
                }
                if updated {
                    db.update_life(life)?;
                }
            }
        }

        if new_entries.is_empty() {
            Ok(None)
        } else {
            Ok(Some(self.snapshot(db)))
        }
    }

    fn combine_feed_entries(entries: &[CashFeedEntry]) -> (String, String) {
        let mut unique_labels: Vec<String> = Vec::new();
        for e in entries {
            if !unique_labels
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&e.label))
            {
                unique_labels.push(e.label.clone());
                if unique_labels.len() == 2 {
                    break;
                }
            }
        }
        let reason = unique_labels.join(" + ");
        let event_type = if entries.iter().any(|e| e.inferred_type == "vehicle") {
            "vehicle".to_string()
        } else {
            entries
                .first()
                .map(|e| e.inferred_type.clone())
                .unwrap_or_else(|| "resupply".to_string())
        };
        (event_type, reason)
    }

    fn find_batched_feed_indices(
        pending: &[(DateTime<Utc>, CashFeedEntry)],
        same_sign_indices: &[usize],
        target_delta: i64,
    ) -> Option<Vec<usize>> {
        // Search up to the 8 most recent same-sign entries for a subset of size 2..=4 summing to target_delta
        let start = same_sign_indices.len().saturating_sub(8);
        let pool = &same_sign_indices[start..];
        let n = pool.len();

        // Size 2
        for i in 0..n {
            for j in (i + 1)..n {
                if pending[pool[i]].1.delta + pending[pool[j]].1.delta == target_delta {
                    return Some(vec![pool[i], pool[j]]);
                }
            }
        }
        // Size 3
        for i in 0..n {
            for j in (i + 1)..n {
                for k in (j + 1)..n {
                    if pending[pool[i]].1.delta
                        + pending[pool[j]].1.delta
                        + pending[pool[k]].1.delta
                        == target_delta
                    {
                        return Some(vec![pool[i], pool[j], pool[k]]);
                    }
                }
            }
        }
        // Size 4
        for i in 0..n {
            for j in (i + 1)..n {
                for k in (j + 1)..n {
                    for l in (k + 1)..n {
                        if pending[pool[i]].1.delta
                            + pending[pool[j]].1.delta
                            + pending[pool[k]].1.delta
                            + pending[pool[l]].1.delta
                            == target_delta
                        {
                            return Some(vec![pool[i], pool[j], pool[k], pool[l]]);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn apply_ocr_bankroll(
        &mut self,
        db: &Database,
        new_bankroll: i64,
        raw_text: String,
    ) -> Result<Option<LiveStateSnapshot>, String> {
        self.last_ocr_raw = Some(raw_text);

        if self.session.is_none() {
            let snap = self.start_session(db, Some(new_bankroll), None)?;
            return Ok(Some(snap));
        }

        let mut prev = match self.last_bankroll {
            Some(b) => b,
            None => {
                self.last_bankroll = Some(new_bankroll);
                self.sync_session_bankroll(db, new_bankroll)?;
                return Ok(Some(self.snapshot(db)));
            }
        };

        if new_bankroll == prev {
            return Ok(None);
        }

        let now = Utc::now();

        // Snap-back rollback check (phantom dip): recover cleanly from an uncorroborated OCR occlusion dip
        if new_bankroll > prev && (new_bankroll - prev) >= 2000 {
            if let Some((drop_ts, phantom_event_id, bankroll_before, _drop_delta)) =
                self.last_uncorroborated_ocr_drop.clone()
            {
                let tolerance = 3000.max((bankroll_before.abs() * 15) / 100);
                if (now - drop_ts).num_seconds() <= 90
                    && (new_bankroll - bankroll_before).abs() <= tolerance
                {
                    db.delete_cash_event(&phantom_event_id)?;
                    if let Some(ref life) = self.current_life {
                        if let Some(refreshed) = db.get_life(&life.id)? {
                            self.current_life = Some(refreshed);
                        }
                    }
                    self.last_uncorroborated_ocr_drop = None;
                    prev = bankroll_before;

                    if new_bankroll - prev == 0 {
                        self.last_bankroll = Some(new_bankroll);
                        self.sync_session_bankroll(db, new_bankroll)?;
                        self.last_delta = None;
                        self.last_delta_label = None;
                        return Ok(Some(self.snapshot(db)));
                    }
                }
            }
        }

        // Snap-back rollback check (phantom spike): recover cleanly from an uncorroborated upward OCR glitch
        // (e.g., comma misread as '1' turning $15,481 -> $151,481 -> $15,481)
        if new_bankroll < prev && (prev - new_bankroll) >= 2000 {
            if let Some((spike_ts, phantom_event_id, bankroll_before, _spike_delta)) =
                self.last_uncorroborated_ocr_spike.clone()
            {
                let tolerance = 3000.max((bankroll_before.abs() * 15) / 100);
                if (now - spike_ts).num_seconds() <= 90
                    && (new_bankroll - bankroll_before).abs() <= tolerance
                {
                    db.delete_cash_event(&phantom_event_id)?;
                    if let Some(ref life) = self.current_life {
                        if let Some(refreshed) = db.get_life(&life.id)? {
                            self.current_life = Some(refreshed);
                        }
                    }
                    self.last_uncorroborated_ocr_spike = None;
                    prev = bankroll_before;

                    if new_bankroll - prev == 0 {
                        self.last_bankroll = Some(new_bankroll);
                        self.sync_session_bankroll(db, new_bankroll)?;
                        self.last_delta = None;
                        self.last_delta_label = None;
                        return Ok(Some(self.snapshot(db)));
                    }
                }
            }
        }

        if !self
            .current_life
            .as_ref()
            .map(|l| l.is_active)
            .unwrap_or(false)
        {
            self.start_new_life(db, None, false)?;
        }

        let delta = new_bankroll - prev;
        self.pending_feed
            .retain(|(ts, _)| (now - *ts).num_seconds() <= 8);

        let same_sign_indices: Vec<usize> = self
            .pending_feed
            .iter()
            .enumerate()
            .filter(|(_, (_, e))| (e.delta > 0) == (delta > 0))
            .map(|(idx, _)| idx)
            .collect();

        let (event_type, reason, matched_from_feed) = if let Some(&exact_idx) = same_sign_indices
            .iter()
            .find(|&&idx| self.pending_feed[idx].1.delta == delta)
        {
            let (_, entry) = self.pending_feed.remove(exact_idx);
            (entry.inferred_type, entry.label, true)
        } else if let Some(mut matched_indices) =
            Self::find_batched_feed_indices(&self.pending_feed, &same_sign_indices, delta)
        {
            matched_indices.sort_unstable();
            let matched: Vec<CashFeedEntry> = matched_indices
                .iter()
                .map(|&idx| self.pending_feed[idx].1.clone())
                .collect();
            for &idx in matched_indices.iter().rev() {
                self.pending_feed.remove(idx);
            }
            let (et, r) = Self::combine_feed_entries(&matched);
            (et, r, true)
        } else {
            let recent_same_sign: Vec<usize> = same_sign_indices
                .into_iter()
                .filter(|&idx| (now - self.pending_feed[idx].0).num_seconds() <= 4)
                .collect();
            if !recent_same_sign.is_empty() {
                let take_start = recent_same_sign.len().saturating_sub(4);
                let selected_indices = &recent_same_sign[take_start..];
                let matched: Vec<CashFeedEntry> = selected_indices
                    .iter()
                    .map(|&idx| self.pending_feed[idx].1.clone())
                    .collect();
                for &idx in selected_indices.iter().rev() {
                    self.pending_feed.remove(idx);
                }
                let (et, r) = Self::combine_feed_entries(&matched);
                (et, r, true)
            } else if delta > 0 {
                ("earning".to_string(), "Earning".to_string(), false)
            } else {
                let spend = -delta;
                let (life_elapsed, life_upfront) = self
                    .current_life
                    .as_ref()
                    .map(|l| (elapsed_seconds_since(&l.started_at), l.upfront_cost))
                    .unwrap_or((999, 0));
                let matches_active_kit = self
                    .active_kit
                    .as_ref()
                    .map(|k| {
                        k.total_cost > 0
                            && (spend - k.total_cost).abs() <= (k.total_cost / 5).max(150)
                    })
                    .unwrap_or(false);

                if (life_elapsed <= 15 && life_upfront == 0 && spend >= 200) || matches_active_kit {
                    ("kit_buy".to_string(), "Gear Buy".to_string(), false)
                } else if spend >= 5000 {
                    ("vehicle".to_string(), "Vehicle".to_string(), false)
                } else {
                    ("resupply".to_string(), "Resupply".to_string(), false)
                }
            }
        };

        self.last_delta_label = Some(reason.clone());

        let gear_label = if self.hud_mode == "in_vehicle" {
            self.active_vehicle.as_ref().map(|v| v.name.as_str())
        } else if self.hud_mode == "on_foot" {
            self.active_weapon.as_ref().map(|w| w.name.as_str())
        } else {
            None
        };
        let note = match gear_label {
            Some(g) => format!("{reason} · {g}"),
            None => reason,
        };

        let event = self.apply_delta_internal(db, delta, new_bankroll, &event_type, "ocr", Some(&note))?;
        if !matched_from_feed && delta <= -2000 {
            self.last_uncorroborated_ocr_drop = Some((now, event.id.clone(), prev, delta));
        } else if delta < 0 {
            self.last_uncorroborated_ocr_drop = None;
        }
        if !matched_from_feed && delta >= 2000 {
            self.last_uncorroborated_ocr_spike = Some((now, event.id.clone(), prev, delta));
        } else if delta > 0 {
            self.last_uncorroborated_ocr_spike = None;
        }
        Ok(Some(self.snapshot(db)))
    }

    pub fn delete_cash_event(
        &mut self,
        db: &Database,
        event_id: &str,
    ) -> Result<LiveStateSnapshot, String> {
        let affected_life = db.delete_cash_event(event_id)?;

        if self
            .last_uncorroborated_ocr_drop
            .as_ref()
            .is_some_and(|(_, id, _, _)| id == event_id)
        {
            self.last_uncorroborated_ocr_drop = None;
        }
        if self
            .last_uncorroborated_ocr_spike
            .as_ref()
            .is_some_and(|(_, id, _, _)| id == event_id)
        {
            self.last_uncorroborated_ocr_spike = None;
        }

        if let (Some(ref lid), Some(ref cur)) = (&affected_life, &self.current_life) {
            if lid == &cur.id {
                if let Some(refreshed) = db.get_life(lid)? {
                    self.current_life = Some(refreshed);
                }
            }
        }

        if let Some(ref session) = self.session {
            let events = db.list_events_for_session(&session.id)?;
            let next_bankroll = events
                .last()
                .map(|e| e.bankroll_after)
                .or(session.start_bankroll);
            self.last_bankroll = next_bankroll;
            if let Some(b) = next_bankroll {
                self.sync_session_bankroll(db, b)?;
            }
        }

        Ok(self.snapshot(db))
    }

    pub fn apply_ocr_gear(
        &mut self,
        db: &Database,
        gear: DetectedHudGear,
    ) -> Result<Option<LiveStateSnapshot>, String> {
        // Strictly ignore any OCR result that did not match an item in the synced catalog database
        if gear.item_id.is_none() {
            return Ok(None);
        }

        if gear.mode == "in_vehicle" {
            if self.hud_mode == "in_vehicle"
                && self.active_vehicle.as_ref().map(|v| v.name.as_str())
                    == Some(gear.name.as_str())
            {
                return Ok(None);
            }
            self.hud_mode = "in_vehicle".to_string();
            self.active_vehicle = Some(gear.clone());
        } else {
            if self.hud_mode == "on_foot"
                && self.active_weapon.as_ref().map(|w| w.name.as_str())
                    == Some(gear.name.as_str())
                && self.active_vehicle.is_none()
            {
                return Ok(None);
            }
            self.hud_mode = "on_foot".to_string();
            self.active_weapon = Some(gear.clone());
            self.active_vehicle = None;
        }

        if let Some(ref mut life) = self.current_life {
            if life.is_active {
                let already_present = life.kit_items.iter().any(|existing| {
                    gear.item_id
                        .as_deref()
                        .map(|id| !id.is_empty() && existing.item_id == id)
                        .unwrap_or(false)
                        || existing.name.eq_ignore_ascii_case(&gear.name)
                });
                if !already_present {
                    let is_vehicle = gear.mode == "in_vehicle";
                    let item_id = gear.item_id.clone().unwrap_or_else(|| {
                        format!("hud.{}", gear.name.to_lowercase().replace(' ', "_"))
                    });
                    let category = gear.category.clone().unwrap_or_else(|| {
                        if is_vehicle {
                            "vehicle".to_string()
                        } else {
                            "weapon".to_string()
                        }
                    });
                    let slot = if is_vehicle {
                        "Vehicle".to_string()
                    } else {
                        "Primary".to_string()
                    };
                    life.kit_items.push(KitItemEntry {
                        item_id,
                        name: gear.name.clone(),
                        category,
                        slot,
                        price: gear.price.unwrap_or(0),
                        quantity: 1,
                    });
                    if life.kit_name.trim().is_empty()
                        || life.kit_name == "Live Deployment"
                        || life.kit_name == "Custom / Unassigned"
                    {
                        life.kit_name = gear.name.clone();
                    }
                    db.update_life(life)?;
                }
            }
        }

        Ok(Some(self.snapshot(db)))
    }

    fn active_kit_fields(&self) -> (Option<String>, String, Vec<KitItemEntry>) {
        if let Some(ref kit) = self.active_kit {
            (Some(kit.id.clone()), kit.name.clone(), kit.items.clone())
        } else {
            (None, "Live Deployment".to_string(), Vec::new())
        }
    }

    fn sync_session_bankroll(&mut self, db: &Database, bankroll: i64) -> Result<(), String> {
        if let Some(ref mut session) = self.session {
            db.update_session_bankroll(&session.id, bankroll)?;
            if session.start_bankroll.is_none() {
                session.start_bankroll = Some(bankroll);
            }
            session.current_bankroll = Some(bankroll);
        }
        Ok(())
    }

    fn apply_delta_internal(
        &mut self,
        db: &Database,
        delta: i64,
        new_bankroll: i64,
        event_type: &str,
        source: &str,
        note: Option<&str>,
    ) -> Result<CashEventRecord, String> {
        let session_id = self
            .session
            .as_ref()
            .ok_or_else(|| "No active session".to_string())?
            .id
            .clone();
        let match_id = self
            .current_match
            .as_ref()
            .ok_or_else(|| "No active match".to_string())?
            .id
            .clone();
        let life_id = self.current_life.as_ref().map(|l| l.id.clone());

        self.last_bankroll = Some(new_bankroll);
        self.last_delta = Some(delta);
        self.sync_session_bankroll(db, new_bankroll)?;

        let event = db.insert_cash_event(
            &session_id,
            &match_id,
            life_id.as_deref(),
            delta,
            new_bankroll,
            event_type,
            source,
            note,
        )?;

        if let Some(ref mut life) = self.current_life {
            match event_type {
                "kit_buy" => life.upfront_cost += delta.abs(),
                "resupply" => life.resupply_cost += delta.abs(),
                "vehicle" => life.vehicle_cost += delta.abs(),
                "earning" => life.gross_earnings += delta.max(0),
                _ => {
                    if delta > 0 {
                        life.gross_earnings += delta;
                    }
                }
            }
            db.update_life(life)?;
        }

        Ok(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_life_cycle_with_ocr_and_break_even() {
        let db = Database::open_in_memory().unwrap();
        let preset = db
            .save_kit_preset(
                None,
                "Budget Rifleman".into(),
                Some("Assault".into()),
                Some(1),
                vec![
                    KitItemEntry {
                        item_id: "test.m4".into(),
                        name: "M4A1".into(),
                        category: "weapon".into(),
                        slot: "Primary".into(),
                        price: 1500,
                        quantity: 1,
                    },
                    KitItemEntry {
                        item_id: "test.armor".into(),
                        name: "Plate Carrier".into(),
                        category: "armor".into(),
                        slot: "Armor".into(),
                        price: 500,
                        quantity: 1,
                    },
                ],
            )
            .unwrap();

        let mut engine = TrackerEngine::new();
        assert!(engine.overlay_locked);

        // 1. Start session with $10,000 bankroll
        let snap = engine
            .start_session(&db, Some(10_000), Some("Kavkazi".into()))
            .unwrap();
        assert_eq!(snap.last_bankroll, Some(10_000));
        assert_eq!(snap.session_net_profit, 0);
        assert!(snap.current_life.is_some());

        // 2. Start new life with preset and upfront kit cost deducted ($2,000)
        let snap = engine
            .start_new_life(&db, Some(preset.id.clone()), true)
            .unwrap();
        assert_eq!(snap.last_bankroll, Some(8_000));
        assert_eq!(snap.last_delta, Some(-2_000));
        let life = snap.current_life.as_ref().unwrap();
        assert_eq!(life.kit_name, "Budget Rifleman");
        assert_eq!(life.upfront_cost, 2_000);

        // 3. OCR detects resupply spend of -$300 (8000 -> 7700)
        let snap = engine
            .apply_ocr_bankroll(&db, 7_700, "$7,700".into())
            .unwrap()
            .expect("should emit snapshot on change");
        assert_eq!(snap.last_bankroll, Some(7_700));
        assert_eq!(snap.last_delta, Some(-300));
        assert_eq!(snap.last_ocr_raw.as_deref(), Some("$7,700"));
        assert_eq!(snap.current_life.as_ref().unwrap().resupply_cost, 300);

        // Unchanged OCR reading returns Ok(None)
        assert!(engine
            .apply_ocr_bankroll(&db, 7_700, "$7,700".into())
            .unwrap()
            .is_none());

        // 4. OCR detects earnings of +$3,800 (7700 -> 11500)
        let snap = engine
            .apply_ocr_bankroll(&db, 11_500, "$11,500".into())
            .unwrap()
            .expect("should emit snapshot on earnings");
        assert_eq!(snap.last_bankroll, Some(11_500));
        assert_eq!(snap.session_net_profit, 1_500);
        let life = snap.current_life.as_ref().unwrap();
        assert_eq!(life.gross_earnings, 3_800);
        assert_eq!(life.total_cost(), 2_300);
        assert_eq!(life.net_profit(), 1_500);
        assert!(life.broke_even());

        // Increment stats
        engine.increment_life_stat(&db, "kills").unwrap();
        engine.increment_life_stat(&db, "kills").unwrap();
        engine.increment_life_stat(&db, "revives").unwrap();

        // 5. End current life (died)
        let snap = engine.end_current_life(&db, true).unwrap();
        let ended_life = snap.current_life.as_ref().unwrap();
        assert!(!ended_life.is_active);
        assert_eq!(ended_life.deaths, 1);
        assert_eq!(ended_life.kills, 2);
        assert_eq!(ended_life.revives, 1);
        assert!(ended_life.ended_at.is_some());
        assert_eq!(ended_life.net_profit(), 1_500);
        assert!(ended_life.broke_even());

        // Recent events are reverse chronological (earning first, then resupply, then kit_buy)
        assert_eq!(snap.recent_events.len(), 3);
        assert_eq!(snap.recent_events[0].event_type, "earning");
        assert_eq!(snap.recent_events[1].event_type, "resupply");
        assert_eq!(snap.recent_events[2].event_type, "kit_buy");
    }

    #[test]
    fn test_ocr_auto_start_and_vehicle_classification() {
        let db = Database::open_in_memory().unwrap();
        let mut engine = TrackerEngine::new();

        // Auto-starts session on first OCR reading
        let snap = engine
            .apply_ocr_bankroll(&db, 20_000, "$20,000".into())
            .unwrap()
            .expect("auto-start session");
        assert!(snap.session.is_some());
        assert_eq!(snap.last_bankroll, Some(20_000));

        // First spend within 15s with upfront_cost == 0 -> kit_buy
        let snap = engine
            .apply_ocr_bankroll(&db, 18_000, "$18,000".into())
            .unwrap()
            .unwrap();
        assert_eq!(snap.current_life.as_ref().unwrap().upfront_cost, 2_000);

        // Large spend >= 5000 after upfront_cost is set -> vehicle
        let snap = engine
            .apply_ocr_bankroll(&db, 11_000, "$11,000".into())
            .unwrap()
            .unwrap();
        assert_eq!(snap.current_life.as_ref().unwrap().vehicle_cost, 7_000);
        assert_eq!(snap.recent_events[0].event_type, "vehicle");
    }

    #[test]
    fn test_apply_ocr_gear_weapon_and_vehicle_attribution() {
        let db = Database::open_in_memory().unwrap();
        let mut engine = TrackerEngine::new();
        engine
            .start_session(&db, Some(20_000), Some("Kavkazi".into()))
            .unwrap();

        let m500 = DetectedHudGear {
            mode: "on_foot".into(),
            name: "M500".into(),
            caliber: Some("12G".into()),
            item_id: Some("w.m500".into()),
            category: Some("weapon".into()),
            price: Some(950),
            raw_text: "M500 // 12G // SN 28YRH9J".into(),
        };

        // Detect on-foot weapon
        let snap = engine.apply_ocr_gear(&db, m500.clone()).unwrap().unwrap();
        assert_eq!(snap.hud_mode, "on_foot");
        assert_eq!(snap.active_weapon.as_ref().map(|w| w.name.as_str()), Some("M500"));
        assert!(snap.active_vehicle.is_none());
        assert_eq!(snap.current_life.as_ref().unwrap().kit_items.len(), 1);
        assert_eq!(snap.current_life.as_ref().unwrap().kit_items[0].name, "M500");

        // Duplicate weapon reading returns Ok(None)
        assert!(engine.apply_ocr_gear(&db, m500.clone()).unwrap().is_none());

        // Earning while on foot attributes to M500
        let snap = engine
            .apply_ocr_bankroll(&db, 21_500, "$21,500".into())
            .unwrap()
            .unwrap();
        assert_eq!(
            snap.recent_events[0].note.as_deref(),
            Some("Earning · M500")
        );

        // Enter vehicle
        let kodiak = DetectedHudGear {
            mode: "in_vehicle".into(),
            name: "Kodiak [Pickup]".into(),
            caliber: None,
            item_id: Some("v.kodiak_pickup".into()),
            category: Some("vehicle".into()),
            price: Some(4_000),
            raw_text: "KODIAK [PICKUP]".into(),
        };
        let snap = engine.apply_ocr_gear(&db, kodiak.clone()).unwrap().unwrap();
        assert_eq!(snap.hud_mode, "in_vehicle");
        assert_eq!(
            snap.active_vehicle.as_ref().map(|v| v.name.as_str()),
            Some("Kodiak [Pickup]")
        );
        assert_eq!(snap.current_life.as_ref().unwrap().kit_items.len(), 2);

        // Duplicate vehicle reading returns Ok(None)
        assert!(engine.apply_ocr_gear(&db, kodiak).unwrap().is_none());

        // Earning while in vehicle attributes to Kodiak [Pickup]
        let snap = engine
            .apply_ocr_bankroll(&db, 23_000, "$23,000".into())
            .unwrap()
            .unwrap();
        assert_eq!(
            snap.recent_events[0].note.as_deref(),
            Some("Earning · Kodiak [Pickup]")
        );

        // Exit vehicle back to on-foot weapon
        let snap = engine.apply_ocr_gear(&db, m500).unwrap().unwrap();
        assert_eq!(snap.hud_mode, "on_foot");
        assert!(snap.active_vehicle.is_none());
        // Should not duplicate M500 in kit_items
        assert_eq!(snap.current_life.as_ref().unwrap().kit_items.len(), 2);

        // Ending session resets hud_mode and active_vehicle
        let snap = engine.end_session(&db).unwrap();
        assert_eq!(snap.hud_mode, "unknown");
        assert!(snap.active_vehicle.is_none());
    }

    #[test]
    fn test_feed_fusion_labels_refuelling_as_vehicle_and_counts_revive() {
        let db = Database::open_in_memory().unwrap();
        let mut engine = TrackerEngine::new();
        engine
            .start_session(&db, Some(10_000), Some("Kavkazi".into()))
            .unwrap();

        // Put player in a vehicle so gear attribution also attaches
        let kodiak = DetectedHudGear {
            mode: "in_vehicle".into(),
            name: "Kodiak [Pickup]".into(),
            caliber: None,
            item_id: Some("v.kodiak_pickup".into()),
            category: Some("vehicle".into()),
            price: Some(4_000),
            raw_text: "KODIAK [PICKUP]".into(),
        };
        engine.apply_ocr_gear(&db, kodiak).unwrap();

        // Feed sees VEHICLE REFUELLING -$20 and REVIVE +$200
        let refuel = CashFeedEntry {
            label: "Vehicle Refuelling".into(),
            delta: -20,
            inferred_type: "vehicle".into(),
            raw_line: "VEHICLE REFUELLING -$20".into(),
        };
        let revive = CashFeedEntry {
            label: "Revive".into(),
            delta: 200,
            inferred_type: "earning".into(),
            raw_line: "REVIVE +$200".into(),
        };

        let snap = engine
            .ingest_ocr_feed(
                &db,
                vec![refuel.clone(), revive.clone()],
                vec![refuel.clone(), revive.clone()],
            )
            .unwrap()
            .expect("should emit snapshot on new feed entries");
        assert_eq!(snap.recent_feed_entries.len(), 2);
        assert_eq!(snap.current_life.as_ref().unwrap().revives, 1);

        // Bankroll drops by -$20 -> fuses with Vehicle Refuelling and classifies as vehicle
        let snap = engine
            .apply_ocr_bankroll(&db, 9_980, "$9,980".into())
            .unwrap()
            .unwrap();
        assert_eq!(snap.last_delta, Some(-20));
        assert_eq!(snap.last_delta_label.as_deref(), Some("Vehicle Refuelling"));
        assert_eq!(snap.recent_events[0].event_type, "vehicle");
        assert_eq!(
            snap.recent_events[0].note.as_deref(),
            Some("Vehicle Refuelling · Kodiak [Pickup]")
        );
        assert_eq!(snap.current_life.as_ref().unwrap().vehicle_cost, 20);

        // Bankroll increases by +$200 -> fuses with Revive
        let snap = engine
            .apply_ocr_bankroll(&db, 10_180, "$10,180".into())
            .unwrap()
            .unwrap();
        assert_eq!(snap.last_delta, Some(200));
        assert_eq!(snap.last_delta_label.as_deref(), Some("Revive"));
        assert_eq!(snap.recent_events[0].event_type, "earning");
        assert_eq!(
            snap.recent_events[0].note.as_deref(),
            Some("Revive · Kodiak [Pickup]")
        );
        assert_eq!(snap.current_life.as_ref().unwrap().gross_earnings, 200);

        // Ending session clears feed state
        let snap = engine.end_session(&db).unwrap();
        assert!(snap.recent_feed_entries.is_empty());
        assert!(snap.last_delta_label.is_none());
    }

    #[test]
    fn test_inventory_occlusion_dip_and_snapback_auto_rollback() {
        let db = Database::open_in_memory().unwrap();
        let mut engine = TrackerEngine::new();
        engine
            .start_session(&db, Some(29_789), Some("Kavkazi".into()))
            .unwrap();

        // Simulate uncorroborated OCR dip to $65 during inventory occlusion (-$29,724)
        let dip_snap = engine
            .apply_ocr_bankroll(&db, 65, "$65".into())
            .unwrap()
            .expect("dip emits initial snapshot");
        assert_eq!(dip_snap.last_bankroll, Some(65));
        assert_eq!(dip_snap.recent_events.len(), 1);
        assert_eq!(dip_snap.recent_events[0].delta, -29_724);

        // OCR returns to $29,784 after closing inventory -> auto-rollback phantom dip and record true -$5
        let snap = engine
            .apply_ocr_bankroll(&db, 29_784, "$29,784".into())
            .unwrap()
            .expect("snapback emits corrected snapshot");

        let life = snap.current_life.as_ref().unwrap();
        assert_eq!(life.vehicle_cost, 0);
        assert_eq!(life.gross_earnings, 0);
        assert_eq!(life.upfront_cost, 0);
        assert_eq!(life.resupply_cost, 5);
        assert_eq!(snap.last_bankroll, Some(29_784));
        assert_eq!(snap.recent_events.len(), 1);
        assert_eq!(snap.recent_events[0].delta, -5);
        assert_eq!(snap.recent_events[0].bankroll_after, 29_784);
    }

    #[test]
    fn test_phantom_spike_snapback_auto_rollback() {
        let db = Database::open_in_memory().unwrap();
        let mut engine = TrackerEngine::new();
        engine
            .start_session(&db, Some(15_481), Some("Kavkazi".into()))
            .unwrap();

        // Simulate uncorroborated OCR comma-as-1 spike ($15,481 -> $151,481)
        let spike_snap = engine
            .apply_ocr_bankroll(&db, 151_481, "$151481".into())
            .unwrap()
            .expect("spike emits initial snapshot");
        assert_eq!(spike_snap.last_bankroll, Some(151_481));
        assert_eq!(spike_snap.recent_events.len(), 1);
        assert_eq!(spike_snap.recent_events[0].delta, 136_000);

        // Next clean read returns to $15,481 -> auto-rollback phantom spike cleanly
        let snap = engine
            .apply_ocr_bankroll(&db, 15_481, "$15,481".into())
            .unwrap()
            .expect("snapback emits corrected snapshot");

        let life = snap.current_life.as_ref().unwrap();
        assert_eq!(life.gross_earnings, 0);
        assert_eq!(life.resupply_cost, 0);
        assert_eq!(snap.last_bankroll, Some(15_481));
        assert!(snap.recent_events.is_empty());
    }

    #[test]
    fn test_respawn_ends_active_life_as_death_and_starts_fresh() {
        let db = Database::open_in_memory().unwrap();
        let mut engine = TrackerEngine::new();
        engine
            .start_session(&db, Some(10_000), Some("Refinery".into()))
            .unwrap();
        let first_life_id = engine.current_life.as_ref().unwrap().id.clone();

        let snap = engine.respawn(&db).unwrap();
        let new_life = snap.current_life.as_ref().unwrap();
        assert_ne!(new_life.id, first_life_id);
        assert!(new_life.is_active);
        assert_eq!(new_life.deaths, 0);

        let prev_life = db.get_life(&first_life_id).unwrap().unwrap();
        assert!(!prev_life.is_active);
        assert_eq!(prev_life.deaths, 1);
        assert!(prev_life.ended_at.is_some());
    }
}
