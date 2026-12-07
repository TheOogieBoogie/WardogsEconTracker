import { useEffect, useState } from "react";
import { Lock, Move } from "lucide-react";
import { api, formatCash, formatDuration } from "../lib/tauri";
import type { AppSettings, LiveStateSnapshot } from "../types/economy";
import { ItemIcon } from "./ItemIcon";

const DEFAULT_SETTINGS: AppSettings = {
  overlay_opacity: 0.9,
  overlay_compact: false,
  overlay_show_gear: true,
  overlay_show_break_even: true,
  overlay_show_goal: true,
  overlay_show_last_delta: true,
  overlay_x: null,
  overlay_y: null,
  pause_ocr_when_unfocused: true,
  default_include_demo: false,
  discord_rpc_enabled: true,
  hotkey_toggle_overlay: "Ctrl+Shift+O",
  hotkey_toggle_lock: "Ctrl+Shift+L",
  hotkey_respawn: "Ctrl+Shift+N",
};

export function OverlayView() {
  const [liveState, setLiveState] = useState<LiveStateSnapshot | null>(null);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [nowMs, setNowMs] = useState(() => Date.now());

  useEffect(() => {
    let active = true;
    let unlistenState: (() => void) | null = null;
    let unlistenSettings: (() => void) | null = null;

    api
      .getLiveState()
      .then((snap) => {
        if (active) setLiveState(snap);
      })
      .catch(() => {});

    api
      .getAppSettings()
      .then((s) => {
        if (active) setSettings(s);
      })
      .catch(() => {});

    api
      .onLiveState((snap) => {
        if (active) setLiveState(snap);
      })
      .then((fn) => {
        if (active) {
          unlistenState = fn;
        } else {
          fn();
        }
      })
      .catch(() => {});

    api
      .onSettingsUpdated((s) => {
        if (active) setSettings(s);
      })
      .then((fn) => {
        if (active) {
          unlistenSettings = fn;
        } else {
          fn();
        }
      })
      .catch(() => {});

    const timer = window.setInterval(() => {
      setNowMs(Date.now());
    }, 1000);

    return () => {
      active = false;
      window.clearInterval(timer);
      if (unlistenState) unlistenState();
      if (unlistenSettings) unlistenSettings();
    };
  }, []);

  const locked = liveState?.overlay_locked ?? true;
  const life = liveState?.current_life ?? null;
  const activeKit = liveState?.active_kit ?? null;
  const kitName = life?.kit_name || activeKit?.name || "Live Deployment";

  const totalCost = life
    ? life.upfront_cost + life.resupply_cost + life.vehicle_cost
    : activeKit?.total_cost ?? 0;
  const grossEarnings = life?.gross_earnings ?? 0;
  const lifeNet = life ? grossEarnings - totalCost : 0;

  const breakEvenPct =
    totalCost > 0
      ? Math.min(100, Math.max(0, (grossEarnings / totalCost) * 100))
      : grossEarnings > 0
        ? 100
        : 0;
  const isBreakEven = totalCost > 0 ? grossEarnings >= totalCost : grossEarnings > 0;
  const remainingToBreakEven = Math.max(0, totalCost - grossEarnings);

  const elapsedSec = (() => {
    if (!life) return 0;
    if (life.is_active) {
      const startedMs = Date.parse(life.started_at);
      if (!Number.isNaN(startedMs)) {
        return Math.max(life.duration_sec, Math.floor((nowMs - startedMs) / 1000));
      }
    }
    return life.duration_sec;
  })();

  const sessionNet = liveState?.session_net_profit ?? 0;
  const profitPerHr = liveState?.session_profit_per_hour ?? 0;
  const lastDelta = liveState?.last_delta ?? null;
  const lastDeltaLabel = liveState?.last_delta_label ?? null;
  const activeGoal = liveState?.active_goal ?? null;
  const lastBankroll = liveState?.last_bankroll ?? null;
  const goalPct =
    activeGoal && lastBankroll !== null
      ? activeGoal.target_cost > 0
        ? Math.max(0, Math.round((lastBankroll / activeGoal.target_cost) * 100))
        : 100
      : null;

  const overlayIconSpec = (() => {
    if (liveState?.hud_mode === "in_vehicle" && liveState.active_vehicle) {
      return {
        itemId: liveState.active_vehicle.item_id,
        name: liveState.active_vehicle.name,
        category: liveState.active_vehicle.category ?? "vehicle",
        slot: "vehicle",
      };
    }
    if (liveState?.active_weapon) {
      return {
        itemId: liveState.active_weapon.item_id,
        name: liveState.active_weapon.name,
        category: liveState.active_weapon.category ?? "weapon",
        slot: "primary",
      };
    }
    const items = life?.kit_items?.length
      ? life.kit_items
      : activeKit?.items ?? [];
    const primary =
      items.find(
        (it) =>
          it.category.toLowerCase() === "weapon" &&
          it.slot.toLowerCase() === "primary"
      ) ??
      items.find(
        (it) =>
          it.category.toLowerCase() === "weapon" ||
          it.category.toLowerCase() === "vehicle"
      ) ??
      items[0] ??
      null;
    if (primary) {
      return {
        itemId: primary.item_id,
        name: primary.name,
        category: primary.category,
        slot: primary.slot,
      };
    }
    return {
      itemId: null,
      name: kitName,
      category: "weapon",
      slot: "primary",
    };
  })();

  const compact = settings.overlay_compact;
  const clampedOpacity = Math.min(1, Math.max(0.3, settings.overlay_opacity));

  return (
    <div className={`h-screen w-screen bg-transparent select-none ${compact ? "p-1" : "p-1.5"}`}>
      <div
        style={{ backgroundColor: `rgba(7, 12, 24, ${clampedOpacity})` }}
        className={`h-full w-full rounded-xl backdrop-blur-md border border-sky-400/30 flex flex-col justify-between shadow-[0_12px_36px_rgba(7,12,24,0.85),0_0_20px_-6px_rgba(47,107,255,0.4)] overflow-hidden ${
          compact ? "px-2.5 py-1.5" : "px-3 py-2"
        }`}
      >
        {/* Top Header / Drag Handle */}
        <div
          {...(!locked ? { "data-tauri-drag-region": true } : {})}
          className={`flex items-center justify-between gap-2 pb-1 border-b border-zinc-800/80 ${
            !locked ? "cursor-move" : ""
          }`}
        >
          {!locked ? (
            <div
              data-tauri-drag-region
              className="flex items-center gap-1.5 text-[10px] font-mono font-semibold text-amber-400 tracking-wide truncate"
            >
              <Move className="h-3 w-3 shrink-0" />
              <span className="truncate">
                DRAG TO MOVE — {(settings.hotkey_toggle_lock || "Ctrl+Shift+L").toUpperCase()} TO LOCK
              </span>
            </div>
          ) : (
            <div className="flex items-center gap-1.5 min-w-0">
              <span
                className={`h-1.5 w-1.5 rounded-full shrink-0 ${
                  liveState?.capture_running
                    ? "bg-emerald-400 animate-pulse"
                    : "bg-zinc-600"
                }`}
              />
              <span className="text-[10px] font-mono font-semibold tracking-[0.16em] text-sky-300/85 uppercase truncate">
                WARDOGS ECON
              </span>
              <Lock className="h-2.5 w-2.5 text-zinc-500 shrink-0" />
            </div>
          )}

          {settings.overlay_show_last_delta && lastDelta !== null && lastDelta !== 0 && (
            <div className="flex items-center gap-1.5 min-w-0 shrink-0">
              {lastDeltaLabel && (
                <span
                  title={lastDeltaLabel}
                  className="truncate max-w-[140px] text-[10px] font-medium text-zinc-300"
                >
                  {lastDeltaLabel}
                </span>
              )}
              <span
                className={`shrink-0 px-1.5 py-0.5 rounded text-[10px] font-mono font-bold tabular-nums border ${
                  lastDelta > 0
                    ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/35"
                    : "bg-rose-500/15 text-rose-400 border-rose-500/35"
                }`}
              >
                {formatCash(lastDelta, true)}
              </span>
            </div>
          )}
        </div>

        {/* Active Kit + Current Life P/L + Timer */}
        <div className="flex items-center justify-between gap-2 min-w-0">
          <div className="flex items-center gap-2 min-w-0 flex-1">
            <ItemIcon
              size={compact ? "xs" : "sm"}
              itemId={overlayIconSpec.itemId}
              name={overlayIconSpec.name}
              category={overlayIconSpec.category}
              slot={overlayIconSpec.slot}
            />
            <div className="min-w-0 flex-1">
              <div
                className={`${
                  compact ? "text-[11px]" : "text-xs"
                } font-semibold text-zinc-100 truncate leading-tight`}
              >
                {kitName}
              </div>
              <div className="flex items-center gap-1.5 min-w-0 mt-0.5">
                <span className="text-[10px] font-mono tabular-nums text-zinc-400 shrink-0">
                  Cost {formatCash(totalCost)}
                </span>
                {settings.overlay_show_gear &&
                  (liveState?.hud_mode === "in_vehicle" && liveState.active_vehicle ? (
                    <span className="min-w-0 truncate px-1.5 py-px rounded text-[9px] font-mono font-semibold bg-sky-500/15 text-sky-300 border border-sky-500/35 leading-tight">
                      VEH: {liveState.active_vehicle.name}
                    </span>
                  ) : liveState?.active_weapon ? (
                    <span className="min-w-0 truncate px-1.5 py-px rounded text-[9px] font-mono font-medium bg-emerald-500/12 text-emerald-300 border border-emerald-500/30 leading-tight">
                      {liveState.active_weapon.name}
                      {liveState.active_weapon.caliber
                        ? ` · ${liveState.active_weapon.caliber}`
                        : ""}
                    </span>
                  ) : null)}
              </div>
            </div>
          </div>

          <div className="text-right shrink-0">
            <div
              className={`${
                compact ? "text-xs" : "text-sm"
              } font-mono font-bold tabular-nums leading-tight ${
                lifeNet > 0
                  ? "text-emerald-400"
                  : lifeNet < 0
                    ? "text-rose-400"
                    : "text-zinc-200"
              }`}
            >
              {formatCash(lifeNet, true)}
            </div>
            <div className="text-[10px] font-mono tabular-nums text-zinc-400">
              {life ? formatDuration(elapsedSec) : "0:00"}
            </div>
          </div>
        </div>

        {/* Break-Even Bar */}
        {settings.overlay_show_break_even && (
          <div className="space-y-1">
            <div className="flex items-center justify-between text-[10px] font-mono tabular-nums">
              <span className="text-zinc-400">
                {formatCash(grossEarnings)} / {formatCash(totalCost)}
              </span>
              {isBreakEven ? (
                <span className="font-bold text-emerald-400">
                  {formatCash(lifeNet, true)} PROFIT
                </span>
              ) : totalCost > 0 ? (
                <span className="text-amber-400">
                  {formatCash(remainingToBreakEven)} to break even
                </span>
              ) : (
                <span className="text-zinc-500">Standby</span>
              )}
            </div>
            <div className="h-1.5 w-full rounded-full bg-zinc-800 overflow-hidden">
              <div
                className={`h-full rounded-full transition-all duration-300 ${
                  isBreakEven
                    ? "bg-emerald-400 shadow-[0_0_8px_rgba(52,245,157,0.75)]"
                    : "bg-gradient-to-r from-[#2f6bff] to-[#61d5ff] shadow-[0_0_8px_rgba(97,213,255,0.5)]"
                }`}
                style={{ width: `${breakEvenPct}%` }}
              />
            </div>
          </div>
        )}

        {/* Bottom Session Summary */}
        <div
          className={`flex items-center justify-between gap-2 pt-1 border-t border-zinc-800/80 ${
            compact ? "text-[10px]" : "text-[11px]"
          } font-mono tabular-nums min-w-0`}
        >
          <div className="flex items-center gap-1 min-w-0 truncate">
            <span className="text-zinc-500 text-[10px] uppercase shrink-0">Session</span>
            <span
              className={`font-semibold truncate ${
                sessionNet > 0
                  ? "text-emerald-400"
                  : sessionNet < 0
                    ? "text-rose-400"
                    : "text-zinc-300"
              }`}
            >
              {formatCash(sessionNet, true)}
            </span>
          </div>

          {settings.overlay_show_goal && goalPct !== null && activeGoal && (
            <span
              title={`${activeGoal.name}: ${formatCash(lastBankroll ?? 0)} / ${formatCash(activeGoal.target_cost)}`}
              className={`shrink-0 max-w-[92px] truncate px-1.5 py-px rounded border text-[9px] font-mono font-bold uppercase tracking-wide ${
                goalPct >= 100
                  ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/35"
                  : "bg-amber-500/15 text-amber-300 border-amber-500/35"
              }`}
            >
              {goalPct >= 100 ? "GOAL READY" : `GOAL ${goalPct}%`}
            </span>
          )}

          <div className="flex items-center gap-1 min-w-0 truncate">
            <span className="text-zinc-500 text-[10px] uppercase shrink-0">Rate</span>
            <span
              className={`font-semibold truncate ${
                profitPerHr > 0
                  ? "text-emerald-400"
                  : profitPerHr < 0
                    ? "text-rose-400"
                    : "text-zinc-300"
              }`}
            >
              {formatCash(profitPerHr, true)}/hr
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
