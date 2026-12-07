use crate::tracker::LiveStateSnapshot;
use chrono::{DateTime, Utc};
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub const DISCORD_APP_ID: &str = "1579505728752717906";
pub const GITHUB_URL: &str = "https://github.com/TheOogieBoogie/WardogsEconTracker";
pub const IGY6_URL: &str = "https://igy6.win";
pub const APP_ICON_URL: &str =
    "https://raw.githubusercontent.com/TheOogieBoogie/WardogsEconTracker/main/public/app-icon.png";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresencePayload {
    pub details: String,
    pub state: String,
    pub start_timestamp: i64,
}

enum RpcCommand {
    Update(PresencePayload),
    SetEnabled(bool),
    Shutdown,
}

fn format_cash_commas(abs_val: i64) -> String {
    let digits = abs_val.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn format_signed_cash(amount: i64) -> String {
    let formatted = format_cash_commas(amount.abs());
    if amount > 0 {
        format!("+${formatted}")
    } else if amount < 0 {
        format!("-${formatted}")
    } else {
        "$0".to_string()
    }
}

pub fn build_presence_payload(
    snap: Option<&LiveStateSnapshot>,
    app_start_ts: i64,
) -> PresencePayload {
    let Some(s) = snap else {
        return PresencePayload {
            details: "WARDOGS Economy & Ballistics".to_string(),
            state: "Ready to Deploy · igy6.win".to_string(),
            start_timestamp: app_start_ts,
        };
    };

    let Some(ref session) = s.session else {
        return PresencePayload {
            details: "WARDOGS Economy & Ballistics".to_string(),
            state: "Ready to Deploy · igy6.win".to_string(),
            start_timestamp: app_start_ts,
        };
    };

    let start_timestamp = DateTime::parse_from_rfc3339(&session.started_at)
        .map(|dt| dt.timestamp())
        .unwrap_or(app_start_ts);

    let rate_rounded = s.session_profit_per_hour.round() as i64;
    let details = if s.session_net_profit != 0 {
        let net_str = format_signed_cash(s.session_net_profit);
        if rate_rounded != 0 {
            format!("Session: {net_str} · {}/hr", format_signed_cash(rate_rounded))
        } else {
            format!("Session: {net_str}")
        }
    } else if let Some(bankroll) = s.last_bankroll {
        format!("Tracking WARDOGS · Bankroll ${}", format_cash_commas(bankroll))
    } else {
        "Tracking Live WARDOGS Session".to_string()
    };

    let gear_prefix = if s.hud_mode == "in_vehicle" {
        if let Some(ref v) = s.active_vehicle {
            format!("In Vehicle: {}", v.name)
        } else {
            "In Vehicle".to_string()
        }
    } else if let Some(ref w) = s.active_weapon {
        format!("Holding: {}", w.name)
    } else {
        "Live Deployment".to_string()
    };

    let state = if let Some(ref life) = s.current_life {
        let total_cost = life.upfront_cost + life.resupply_cost + life.vehicle_cost;
        if total_cost > 0 || life.gross_earnings > 0 {
            let life_net = life.gross_earnings - total_cost;
            format!("{gear_prefix} · Life {}", format_signed_cash(life_net))
        } else {
            gear_prefix
        }
    } else {
        gear_prefix
    };

    PresencePayload {
        details,
        state,
        start_timestamp,
    }
}

fn push_activity(client: &mut DiscordIpcClient, payload: &PresencePayload) -> bool {
    let assets = activity::Assets::new()
        .large_image(APP_ICON_URL)
        .large_text("WARDOGS Economy Tracker")
        .large_url(GITHUB_URL);

    let buttons = vec![
        activity::Button::new("GitHub / Download", GITHUB_URL),
        activity::Button::new("IGY6 Community", IGY6_URL),
    ];

    let act = activity::Activity::new()
        .details(&payload.details)
        .state(&payload.state)
        .timestamps(activity::Timestamps::new().start(payload.start_timestamp))
        .assets(assets)
        .buttons(buttons);

    client.set_activity(act).is_ok()
}

pub struct DiscordRpcManager {
    tx: Sender<RpcCommand>,
    app_start_ts: i64,
}

impl DiscordRpcManager {
    pub fn start(initially_enabled: bool) -> Self {
        let (tx, rx) = mpsc::channel::<RpcCommand>();
        let app_start_ts = Utc::now().timestamp();
        let initial_payload = build_presence_payload(None, app_start_ts);

        std::thread::spawn(move || {
            let mut enabled = initially_enabled;
            let mut client: Option<DiscordIpcClient> = None;
            let mut current_payload = initial_payload;
            let mut last_sent_payload: Option<PresencePayload> = None;
            let mut last_connect_attempt: Option<Instant> = None;
            let mut last_push_time: Option<Instant> = None;

            let disconnect = |client_slot: &mut Option<DiscordIpcClient>,
                              last_sent: &mut Option<PresencePayload>| {
                if let Some(mut c) = client_slot.take() {
                    let _ = c.clear_activity();
                    let _ = c.close();
                }
                *last_sent = None;
            };

            loop {
                let mut force_push = false;
                match rx.recv_timeout(Duration::from_secs(5)) {
                    Ok(RpcCommand::Update(p)) => {
                        current_payload = p;
                    }
                    Ok(RpcCommand::SetEnabled(next)) => {
                        if enabled != next {
                            enabled = next;
                            if !enabled {
                                disconnect(&mut client, &mut last_sent_payload);
                            } else {
                                last_connect_attempt = None;
                                force_push = true;
                            }
                        }
                    }
                    Ok(RpcCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                        disconnect(&mut client, &mut last_sent_payload);
                        break;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                }

                if !enabled {
                    continue;
                }

                // Lazily connect (retrying at most once every 20s if Discord isn't running)
                if client.is_none() {
                    let should_try = last_connect_attempt
                        .map(|t| t.elapsed() >= Duration::from_secs(20))
                        .unwrap_or(true);
                    if should_try {
                        last_connect_attempt = Some(Instant::now());
                        let mut c = DiscordIpcClient::new(DISCORD_APP_ID);
                        if c.connect().is_ok() {
                            client = Some(c);
                            force_push = true;
                        }
                    }
                }

                if let Some(ref mut c) = client {
                    let changed = last_sent_payload.as_ref() != Some(&current_payload);
                    let rate_ok = last_push_time
                        .map(|t| t.elapsed() >= Duration::from_secs(4))
                        .unwrap_or(true);

                    if force_push || (changed && rate_ok) {
                        if push_activity(c, &current_payload) {
                            last_sent_payload = Some(current_payload.clone());
                            last_push_time = Some(Instant::now());
                        } else {
                            // Discord closed or pipe broke; drop cleanly and retry later
                            let _ = c.close();
                            client = None;
                            last_sent_payload = None;
                        }
                    }
                }
            }
        });

        Self { tx, app_start_ts }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.tx.send(RpcCommand::SetEnabled(enabled));
    }

    pub fn update_from_snapshot(&self, snap: &LiveStateSnapshot) {
        let payload = build_presence_payload(Some(snap), self.app_start_ts);
        let _ = self.tx.send(RpcCommand::Update(payload));
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(RpcCommand::Shutdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::DetectedHudGear;
    use crate::db::{LifeRecord, SessionRecord};

    #[test]
    fn test_format_presence_idle_and_active_session() {
        assert_eq!(DISCORD_APP_ID, "1579505728752717906");
        assert_eq!(GITHUB_URL, "https://github.com/TheOogieBoogie/WardogsEconTracker");
        assert_eq!(IGY6_URL, "https://igy6.win");

        let idle = build_presence_payload(None, 1_700_000_000);
        assert_eq!(idle.details, "WARDOGS Economy & Ballistics");
        assert!(idle.state.contains("igy6.win"));
        assert_eq!(idle.start_timestamp, 1_700_000_000);

        let snap = LiveStateSnapshot {
            session: Some(SessionRecord {
                id: "s1".into(),
                started_at: "2026-12-07T14:00:00Z".into(),
                ended_at: None,
                start_bankroll: Some(10_000),
                current_bankroll: Some(14_250),
                is_demo: false,
                notes: None,
            }),
            current_match: None,
            current_life: Some(LifeRecord {
                id: "l1".into(),
                match_id: "m1".into(),
                session_id: "s1".into(),
                kit_preset_id: None,
                kit_name: "M500".into(),
                kit_items: vec![],
                started_at: "2026-12-07T14:05:00Z".into(),
                ended_at: None,
                duration_sec: 180,
                upfront_cost: 1200,
                resupply_cost: 0,
                vehicle_cost: 0,
                gross_earnings: 2400,
                kills: 3,
                assists: 0,
                revives: 1,
                deaths: 0,
                is_active: true,
            }),
            active_kit: None,
            last_bankroll: Some(14_250),
            session_net_profit: 4250,
            session_profit_per_hour: 18400.0,
            recent_events: vec![],
            bankroll_series: vec![],
            capture_running: true,
            wardogs_detected: true,
            last_ocr_raw: None,
            hud_mode: "on_foot".into(),
            active_weapon: Some(DetectedHudGear {
                mode: "on_foot".into(),
                name: "M500".into(),
                caliber: Some("12G".into()),
                item_id: Some("Id.Item.M500".into()),
                category: Some("weapon".into()),
                price: Some(1200),
                raw_text: "M500 // 12G".into(),
            }),
            active_vehicle: None,
            recent_feed_entries: vec![],
            last_delta_label: None,
            active_goal: None,
            overlay_visible: true,
            overlay_locked: true,
            last_delta: None,
        };

        let active = build_presence_payload(Some(&snap), 1_700_000_000);
        assert_eq!(active.details, "Session: +$4,250 · +$18,400/hr");
        assert_eq!(active.state, "Holding: M500 · Life +$1,200");
        assert!(active.start_timestamp > 1_700_000_000);
    }
}
