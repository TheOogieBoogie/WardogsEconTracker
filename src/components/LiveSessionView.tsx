import { useEffect, useMemo, useState } from "react";
import {
  Activity,
  AlertCircle,
  Check,
  Crosshair,
  DollarSign,
  HeartHandshake,
  MapPin,
  Play,
  Plus,
  Radio,
  RotateCcw,
  Skull,
  Square,
  Swords,
  Target,
  Timer,
  Trash2,
  TrendingDown,
  TrendingUp,
  Truck,
  Wallet,
  X,
} from "lucide-react";
import {
  Area,
  AreaChart,
  CartesianGrid,
  ReferenceLine,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { api, formatCash, formatDuration } from "../lib/tauri";
import type {
  KitItemEntry,
  KitPreset,
  LiveStateSnapshot,
  UnlockGoal,
} from "../types/economy";
import { EventTypeIcon, ItemIcon } from "./ItemIcon";
import type { AppTab } from "./Sidebar";

interface LiveSessionViewProps {
  liveState: LiveStateSnapshot | null;
  presets: KitPreset[];
  onStateUpdate: (state: LiveStateSnapshot) => void;
  onRefresh: () => Promise<void>;
  onNavigate: (tab: AppTab) => void;
}

const EVENT_TYPE_OPTIONS: { value: string; label: string }[] = [
  { value: "earning", label: "Earning" },
  { value: "kit_buy", label: "Kit Buy" },
  { value: "resupply", label: "Resupply" },
  { value: "vehicle", label: "Vehicle" },
  { value: "adjustment", label: "Adjustment" },
];

function formatClockTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

function pickPrimaryAndExtras(items: KitItemEntry[]): {
  primary: KitItemEntry | null;
  extras: KitItemEntry[];
} {
  if (!items.length) return { primary: null, extras: [] };

  let primaryIdx = items.findIndex(
    (it) =>
      it.category.toLowerCase() === "weapon" &&
      it.slot.toLowerCase() === "primary"
  );
  if (primaryIdx === -1) {
    primaryIdx = items.findIndex(
      (it) =>
        it.category.toLowerCase() === "weapon" ||
        it.category.toLowerCase() === "vehicle"
    );
  }
  if (primaryIdx === -1) primaryIdx = 0;

  const primary = items[primaryIdx];
  const rest = items.filter((_, idx) => idx !== primaryIdx);

  const priority = (it: KitItemEntry): number => {
    const c = it.category.toLowerCase();
    const s = it.slot.toLowerCase();
    if (s === "secondary" || c === "weapon") return 0;
    if (c === "armor") return 1;
    if (c === "attachment" && (s === "sight" || it.name.toLowerCase().includes("scope") || it.name.toLowerCase().includes("optic"))) return 2;
    if (c === "attachment") return 3;
    if (c === "vehicle") return 4;
    if (c === "medical") return 5;
    return 6;
  };

  const extras = [...rest].sort((a, b) => priority(a) - priority(b)).slice(0, 3);
  return { primary, extras };
}

function sourceBadgeClass(source: string): string {
  switch (source.toLowerCase()) {
    case "ocr":
      return "bg-emerald-500/15 text-emerald-400 border-emerald-500/30";
    case "hotkey":
      return "bg-amber-500/15 text-amber-400 border-amber-500/30";
    case "manual":
      return "bg-sky-500/15 text-sky-400 border-sky-500/30";
    default:
      return "bg-zinc-800 text-zinc-400 border-zinc-700";
  }
}

export function LiveSessionView({
  liveState,
  presets,
  onStateUpdate,
  onRefresh,
  onNavigate,
}: LiveSessionViewProps) {
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [mapInput, setMapInput] = useState("");
  const [manualAmount, setManualAmount] = useState("500");
  const [manualNote, setManualNote] = useState("");
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Unlock & Cash Goal Tracker state
  const [goals, setGoals] = useState<UnlockGoal[]>([]);
  const [showCustomGoalForm, setShowCustomGoalForm] = useState(false);
  const [customGoalName, setCustomGoalName] = useState("");
  const [customGoalCost, setCustomGoalCost] = useState("");

  useEffect(() => {
    const timer = window.setInterval(() => {
      setNowMs(Date.now());
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    let active = true;
    api
      .listGoals()
      .then((list) => {
        if (active) setGoals(list);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [liveState?.active_goal?.id]);

  const runAction = async (
    key: string,
    fn: () => Promise<LiveStateSnapshot | void>
  ) => {
    setErrorMsg(null);
    setBusyAction(key);
    try {
      const res = await fn();
      if (res) {
        onStateUpdate(res);
      } else {
        await onRefresh();
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const session = liveState?.session ?? null;
  const currentMatch = liveState?.current_match ?? null;
  const life = liveState?.current_life ?? null;
  const activeKit = liveState?.active_kit ?? null;
  const captureRunning = liveState?.capture_running ?? false;

  const totalCost = life
    ? life.upfront_cost + life.resupply_cost + life.vehicle_cost
    : 0;
  const grossEarnings = life?.gross_earnings ?? 0;
  const lifeNet = life ? grossEarnings - totalCost : 0;

  const breakEvenPct =
    totalCost > 0
      ? Math.min(100, Math.max(0, (grossEarnings / totalCost) * 100))
      : grossEarnings > 0
        ? 100
        : 0;
  const isBreakEven =
    totalCost > 0 ? grossEarnings >= totalCost : grossEarnings > 0;
  const remainingToBreakEven = Math.max(0, totalCost - grossEarnings);

  const elapsedSec = useMemo(() => {
    if (!life) return 0;
    if (life.is_active) {
      const startedMs = Date.parse(life.started_at);
      if (!Number.isNaN(startedMs)) {
        return Math.max(life.duration_sec, Math.floor((nowMs - startedMs) / 1000));
      }
    }
    return life.duration_sec;
  }, [life, nowMs]);

  const hotkeySlots = useMemo(() => {
    return [1, 2, 3, 4, 5].map((slot) => ({
      slot,
      preset: presets.find((p) => p.hotkey_slot === slot) ?? null,
    }));
  }, [presets]);

  const chartData = useMemo(() => {
    const series = liveState?.bankroll_series ?? [];
    return series.map((pt, idx) => ({
      idx,
      time: formatClockTime(pt.timestamp),
      bankroll: pt.bankroll,
      delta: pt.delta,
      event_type: pt.event_type,
    }));
  }, [liveState?.bankroll_series]);

  const sortedEvents = useMemo(() => {
    const events = liveState?.recent_events ?? [];
    return [...events].sort(
      (a, b) => Date.parse(b.timestamp) - Date.parse(a.timestamp)
    );
  }, [liveState?.recent_events]);

  const sessionNet = liveState?.session_net_profit ?? 0;
  const sessionRate = liveState?.session_profit_per_hour ?? 0;
  const chartPositive = sessionNet >= 0;
  const chartColor = chartPositive ? "#10b981" : "#f43f5e";
  const startBankrollRef = session?.start_bankroll ?? null;

  const activeLoadoutItems = useMemo(() => {
    if (life?.kit_items && life.kit_items.length > 0) return life.kit_items;
    if (activeKit?.items && activeKit.items.length > 0) return activeKit.items;
    return [];
  }, [life?.kit_items, activeKit?.items]);

  const heroIconSpec = useMemo(() => {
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
    const { primary } = pickPrimaryAndExtras(activeLoadoutItems);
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
      name: life?.kit_name || activeKit?.name || "Loadout",
      category: "weapon",
      slot: "primary",
    };
  }, [
    liveState?.hud_mode,
    liveState?.active_vehicle,
    liveState?.active_weapon,
    activeLoadoutItems,
    life?.kit_name,
    activeKit?.name,
  ]);

  const handleManualCash = (
    eventType: "earning" | "resupply" | "vehicle",
    sign: 1 | -1
  ) => {
    const parsed = Number.parseFloat(manualAmount.replace(/[^0-9.]/g, ""));
    if (!Number.isFinite(parsed) || parsed <= 0) {
      setErrorMsg("Enter a valid positive cash amount.");
      return;
    }
    const delta = Math.round(parsed) * sign;
    const note = manualNote.trim() || null;
    runAction(`manual-${eventType}`, async () => {
      const snap = await api.recordManualDelta(delta, eventType, note);
      setManualNote("");
      return snap;
    });
  };

  const handleStartMatch = () => {
    const name = mapInput.trim() || "Match";
    runAction("new-match", async () => {
      const snap = await api.startNewMatch(name);
      setMapInput("");
      return snap;
    });
  };

  const activeGoal = liveState?.active_goal ?? null;
  const currentBankroll = liveState?.last_bankroll ?? 0;
  const goalProgressPct = activeGoal
    ? activeGoal.target_cost > 0
      ? Math.min(100, Math.max(0, (currentBankroll / activeGoal.target_cost) * 100))
      : 100
    : 0;
  const goalRemaining = activeGoal
    ? Math.max(0, activeGoal.target_cost - currentBankroll)
    : 0;
  const goalReached = activeGoal ? currentBankroll >= activeGoal.target_cost : false;

  const goalEtaText = useMemo(() => {
    if (!activeGoal) return "";
    if (goalReached) return "Goal Reached!";
    if (sessionRate > 0) {
      const totalMins = Math.max(1, Math.ceil((goalRemaining / sessionRate) * 60));
      if (totalMins >= 60) {
        const hrs = Math.floor(totalMins / 60);
        const mins = totalMins % 60;
        return mins > 0
          ? `~${hrs}h ${mins}m at current pace`
          : `~${hrs}h at current pace`;
      }
      return `~${totalMins} min at current pace`;
    }
    return "Need positive session pace";
  }, [activeGoal, goalReached, goalRemaining, sessionRate]);

  const handleSwitchGoal = (goalId: string) => {
    runAction("switch-goal", async () => {
      const updated = await api.setActiveGoal(goalId || null);
      setGoals(updated);
    });
  };

  const handleSaveCustomGoal = () => {
    const trimmedName = customGoalName.trim();
    const parsedCost = Number.parseFloat(customGoalCost.replace(/[^0-9.]/g, ""));
    if (!trimmedName) {
      setErrorMsg("Enter a name for your custom goal.");
      return;
    }
    if (!Number.isFinite(parsedCost) || parsedCost <= 0) {
      setErrorMsg("Enter a valid positive target cash amount.");
      return;
    }
    runAction("save-goal", async () => {
      const updated = await api.saveGoal({
        id: "",
        name: trimmedName,
        item_id: null,
        category: "utility",
        slot: null,
        target_cost: Math.round(parsedCost),
        unlock_role: null,
        unlock_level: null,
        is_active: true,
        created_at: "",
      });
      setGoals(updated);
      setCustomGoalName("");
      setCustomGoalCost("");
      setShowCustomGoalForm(false);
    });
  };

  const handleRemoveGoal = (goalId: string) => {
    runAction("delete-goal", async () => {
      const updated = await api.deleteGoal(goalId);
      setGoals(updated);
    });
  };

  return (
    <div className="p-6 space-y-5 max-w-[1440px] mx-auto">
      {/* Error Banner */}
      {errorMsg && (
        <div className="flex items-center justify-between gap-3 rounded-xl bg-rose-500/10 border border-rose-500/35 px-4 py-2.5 text-sm text-rose-300">
          <div className="flex items-center gap-2 min-w-0">
            <AlertCircle className="h-4 w-4 shrink-0 text-rose-400" />
            <span className="truncate">{errorMsg}</span>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            {errorMsg.toLowerCase().includes("roi") && (
              <button
                type="button"
                onClick={() => onNavigate("calibrate")}
                className="px-2.5 py-1 rounded-md bg-rose-500/20 hover:bg-rose-500/30 text-xs font-medium text-rose-200 cursor-pointer"
              >
                Open Calibrator
              </button>
            )}
            <button
              type="button"
              onClick={() => setErrorMsg(null)}
              className="text-xs text-rose-400 hover:text-rose-200 cursor-pointer"
            >
              Dismiss
            </button>
          </div>
        </div>
      )}

      {/* Top KPI Strip & Controls */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
        <div className="xl:col-span-7 grid grid-cols-1 sm:grid-cols-3 gap-3">
          {/* Current Bankroll */}
          <div className="rounded-xl bg-zinc-900/80 border border-zinc-800 p-4">
            <div className="flex items-center justify-between text-xs text-zinc-400 mb-1.5">
              <span>Current Bankroll</span>
              <Wallet className="h-4 w-4 text-zinc-500" />
            </div>
            <div className="text-2xl font-mono font-bold tabular-nums text-zinc-100">
              {liveState?.last_bankroll !== null &&
              liveState?.last_bankroll !== undefined
                ? formatCash(liveState.last_bankroll)
                : "—"}
            </div>
            <div className="text-[11px] font-mono text-zinc-500 mt-1 truncate">
              {currentMatch ? `Map: ${currentMatch.map_name}` : "No active match"}
            </div>
          </div>

          {/* Session Net P/L */}
          <div className="rounded-xl bg-zinc-900/80 border border-zinc-800 p-4">
            <div className="flex items-center justify-between text-xs text-zinc-400 mb-1.5">
              <span>Session Net P/L</span>
              {sessionNet >= 0 ? (
                <TrendingUp className="h-4 w-4 text-emerald-400" />
              ) : (
                <TrendingDown className="h-4 w-4 text-rose-400" />
              )}
            </div>
            <div
              className={`text-2xl font-mono font-bold tabular-nums ${
                sessionNet > 0
                  ? "text-emerald-400"
                  : sessionNet < 0
                    ? "text-rose-400"
                    : "text-zinc-200"
              }`}
            >
              {formatCash(sessionNet, true)}
            </div>
            <div className="text-[11px] font-mono text-zinc-500 mt-1">
              {session ? "Session Live" : "Session Inactive"}
            </div>
          </div>

          {/* Session Profit/Hr */}
          <div className="rounded-xl bg-zinc-900/80 border border-zinc-800 p-4">
            <div className="flex items-center justify-between text-xs text-zinc-400 mb-1.5">
              <span>Session Profit/Hr</span>
              <Activity className="h-4 w-4 text-zinc-500" />
            </div>
            <div
              className={`text-2xl font-mono font-bold tabular-nums ${
                sessionRate > 0
                  ? "text-emerald-400"
                  : sessionRate < 0
                    ? "text-rose-400"
                    : "text-zinc-200"
              }`}
            >
              {formatCash(sessionRate, true)}
              <span className="text-sm font-normal text-zinc-500">/hr</span>
            </div>
            <div className="text-[11px] font-mono text-zinc-500 mt-1 truncate">
              {liveState?.last_ocr_raw
                ? `Last OCR: ${liveState.last_ocr_raw}`
                : "Manual / Hotkey Ready"}
            </div>
          </div>
        </div>

        {/* Session / OCR / New Match Controls */}
        <div className="xl:col-span-5 rounded-xl bg-zinc-900/80 border border-zinc-800 p-4 flex flex-col justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            {session ? (
              <button
                type="button"
                disabled={busyAction !== null}
                onClick={() => runAction("end-session", () => api.endSession())}
                className="flex-1 inline-flex items-center justify-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold bg-rose-500/15 text-rose-300 border border-rose-500/40 hover:bg-rose-500/25 disabled:opacity-50 cursor-pointer"
              >
                <Square className="h-3.5 w-3.5" />
                End Session
              </button>
            ) : (
              <button
                type="button"
                disabled={busyAction !== null}
                onClick={() =>
                  runAction("start-session", () =>
                    api.startSession(null, mapInput.trim() || null)
                  )
                }
                className="flex-1 inline-flex items-center justify-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold bg-emerald-500/20 text-emerald-300 border border-emerald-500/40 hover:bg-emerald-500/30 disabled:opacity-50 cursor-pointer"
              >
                <Play className="h-3.5 w-3.5" />
                Start Session
              </button>
            )}

            <button
              type="button"
              disabled={busyAction !== null}
              onClick={() =>
                runAction("toggle-ocr", () =>
                  captureRunning
                    ? api.stopLiveCapture()
                    : api.startLiveCapture()
                )
              }
              className={`flex-1 inline-flex items-center justify-center gap-2 px-3 py-2 rounded-lg text-xs font-semibold border transition-colors disabled:opacity-50 cursor-pointer ${
                captureRunning
                  ? "bg-amber-500/15 text-amber-300 border-amber-500/40 hover:bg-amber-500/25"
                  : "bg-zinc-800 text-zinc-200 border-zinc-700 hover:bg-zinc-700/80"
              }`}
            >
              <Radio
                className={`h-3.5 w-3.5 ${
                  captureRunning ? "text-emerald-400 animate-pulse" : ""
                }`}
              />
              {captureRunning ? "Stop Live OCR" : "Start Live OCR"}
            </button>
          </div>

          <div className="flex items-center gap-2">
            <div className="relative flex-1">
              <MapPin className="h-3.5 w-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={mapInput}
                onChange={(e) => setMapInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && session) handleStartMatch();
                }}
                placeholder="Map name (e.g. Refinery, Harbor)..."
                className="w-full pl-8 pr-3 py-1.5 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-emerald-500/50"
              />
            </div>
            <button
              type="button"
              disabled={busyAction !== null}
              onClick={handleStartMatch}
              className="shrink-0 px-3 py-1.5 rounded-lg text-xs font-semibold bg-zinc-800 hover:bg-zinc-700 text-zinc-100 border border-zinc-700 disabled:opacity-50 cursor-pointer"
            >
              New Match
            </button>
          </div>
        </div>
      </div>

      {/* Unlock & Cash Goal Tracker */}
      <div
        className={`rounded-xl border bg-zinc-900/80 px-4 py-3.5 transition-all ${
          activeGoal && goalReached
            ? "border-emerald-500/40 shadow-[0_0_20px_rgba(16,185,129,0.1)]"
            : "border-zinc-800"
        }`}
      >
        {activeGoal ? (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-3 min-w-0">
                <ItemIcon
                  size="md"
                  itemId={activeGoal.item_id}
                  name={activeGoal.name}
                  category={activeGoal.category}
                  slot={activeGoal.slot}
                />
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-[10px] font-mono uppercase tracking-wider text-amber-400">
                      Active Goal
                    </span>
                    {(activeGoal.unlock_role || activeGoal.unlock_level) && (
                      <span className="rounded border border-sky-500/30 bg-sky-500/10 px-1.5 py-0.5 font-mono text-[10px] font-medium text-sky-300">
                        {activeGoal.unlock_role ?? "Role"}
                        {activeGoal.unlock_level ? ` Lv.${activeGoal.unlock_level}` : ""}
                      </span>
                    )}
                  </div>
                  <div className="truncate text-sm font-semibold text-zinc-100">
                    {activeGoal.name}
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                {goals.length > 1 && (
                  <select
                    aria-label="Switch Goal"
                    value={activeGoal.id}
                    disabled={busyAction !== null}
                    onChange={(e) => handleSwitchGoal(e.target.value)}
                    className="rounded-lg border border-zinc-700/80 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200 focus:border-emerald-500/50 focus:outline-none disabled:opacity-50 cursor-pointer"
                  >
                    {goals.map((g) => (
                      <option key={g.id} value={g.id}>
                        {g.name} ({formatCash(g.target_cost)})
                      </option>
                    ))}
                  </select>
                )}

                <button
                  type="button"
                  disabled={busyAction !== null}
                  onClick={() => setShowCustomGoalForm((v) => !v)}
                  className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-800/80 px-2.5 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-700 disabled:opacity-50 cursor-pointer"
                >
                  <Plus className="h-3.5 w-3.5" />
                  Custom Goal
                </button>

                <button
                  type="button"
                  title="Remove Goal"
                  disabled={busyAction !== null}
                  onClick={() => handleRemoveGoal(activeGoal.id)}
                  className="inline-flex items-center gap-1 rounded-lg border border-rose-500/30 bg-rose-500/10 px-2.5 py-1.5 text-xs font-medium text-rose-300 transition hover:bg-rose-500/20 disabled:opacity-50 cursor-pointer"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Remove
                </button>
              </div>
            </div>

            <div className="space-y-1.5">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs font-mono tabular-nums">
                <div className="flex items-center gap-2">
                  <span className="font-semibold text-zinc-100">
                    {formatCash(currentBankroll)} / {formatCash(activeGoal.target_cost)}
                  </span>
                  <span className="text-zinc-500">
                    ({Math.round(goalProgressPct)}%)
                  </span>
                  {!goalReached && (
                    <span className="text-amber-300">
                      · {formatCash(goalRemaining)} remaining
                    </span>
                  )}
                </div>

                <span
                  className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-semibold ${
                    goalReached
                      ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-400"
                      : sessionRate > 0
                        ? "border-sky-500/30 bg-sky-500/10 text-sky-300"
                        : "border-zinc-700 bg-zinc-800/80 text-zinc-400"
                  }`}
                >
                  <Target className="h-3 w-3" />
                  {goalEtaText}
                </span>
              </div>

              <div className="h-2.5 w-full overflow-hidden rounded-full bg-zinc-800 p-0.5">
                <div
                  className={`h-full rounded-full transition-all duration-300 ${
                    goalReached
                      ? "bg-gradient-to-r from-emerald-500 to-emerald-400 shadow-[0_0_10px_rgba(16,185,129,0.7)]"
                      : "bg-gradient-to-r from-amber-500 to-amber-400"
                  }`}
                  style={{ width: `${goalProgressPct}%` }}
                />
              </div>
            </div>
          </div>
        ) : (
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2.5 text-xs text-zinc-400">
              <span className="flex h-7 w-7 items-center justify-center rounded-lg border border-amber-500/30 bg-amber-500/10 text-amber-400">
                <Target className="h-4 w-4" />
              </span>
              <span>
                No Cash/Unlock Goal set — pin any item in Kit Builder or create a custom target
              </span>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {goals.length > 0 && (
                <select
                  aria-label="Activate Saved Goal"
                  value=""
                  disabled={busyAction !== null}
                  onChange={(e) => {
                    if (e.target.value) handleSwitchGoal(e.target.value);
                  }}
                  className="rounded-lg border border-zinc-700/80 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200 focus:border-emerald-500/50 focus:outline-none disabled:opacity-50 cursor-pointer"
                >
                  <option value="">Pin saved goal...</option>
                  {goals.map((g) => (
                    <option key={g.id} value={g.id}>
                      {g.name} ({formatCash(g.target_cost)})
                    </option>
                  ))}
                </select>
              )}

              <button
                type="button"
                disabled={busyAction !== null}
                onClick={() => setShowCustomGoalForm((v) => !v)}
                className="inline-flex items-center gap-1.5 rounded-lg border border-amber-500/35 bg-amber-500/15 px-3 py-1.5 text-xs font-semibold text-amber-300 transition hover:bg-amber-500/25 disabled:opacity-50 cursor-pointer"
              >
                <Plus className="h-3.5 w-3.5" />
                Set Custom Goal
              </button>
            </div>
          </div>
        )}

        {/* Compact Inline Custom Goal Form */}
        {showCustomGoalForm && (
          <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-zinc-800/90 pt-3">
            <input
              type="text"
              value={customGoalName}
              onChange={(e) => setCustomGoalName(e.target.value)}
              placeholder="Goal name (e.g. Havoc Attack Heli, $100k Reserve)..."
              className="flex-1 min-w-[200px] rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-xs text-zinc-100 placeholder:text-zinc-500 focus:border-emerald-500/50 focus:outline-none"
            />
            <div className="relative w-32">
              <DollarSign className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
              <input
                type="number"
                min="1"
                step="500"
                value={customGoalCost}
                onChange={(e) => setCustomGoalCost(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleSaveCustomGoal();
                }}
                placeholder="25000"
                className="w-full rounded-lg border border-zinc-700 bg-zinc-950 py-1.5 pl-7 pr-2.5 font-mono text-xs tabular-nums text-zinc-100 placeholder:text-zinc-500 focus:border-emerald-500/50 focus:outline-none"
              />
            </div>
            <button
              type="button"
              disabled={busyAction !== null}
              onClick={handleSaveCustomGoal}
              className="inline-flex items-center gap-1 rounded-lg border border-emerald-500/40 bg-emerald-500/20 px-3 py-1.5 text-xs font-semibold text-emerald-300 transition hover:bg-emerald-500/30 disabled:opacity-50 cursor-pointer"
            >
              <Check className="h-3.5 w-3.5" />
              Save Goal
            </button>
            <button
              type="button"
              onClick={() => setShowCustomGoalForm(false)}
              className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-400 transition hover:text-zinc-200 cursor-pointer"
            >
              <X className="h-3.5 w-3.5" />
              Cancel
            </button>
          </div>
        )}
      </div>

      {/* Current Life Hero Card */}
      <div className="rounded-xl bg-zinc-900/80 border border-zinc-800 p-5 space-y-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-3.5 min-w-0">
            <ItemIcon
              size="lg"
              itemId={heroIconSpec.itemId}
              name={heroIconSpec.name}
              category={heroIconSpec.category}
              slot={heroIconSpec.slot}
              className="mt-0.5"
            />
            <div className="space-y-1.5 min-w-0">
              <div className="flex items-center gap-2">
                <span className="text-[11px] font-mono uppercase tracking-wider text-zinc-400">
                  Current Life
                </span>
                {life?.is_active ? (
                  <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-mono font-semibold bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                    <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse" />
                    IN DEPLOYMENT
                  </span>
                ) : (
                  <span className="inline-flex items-center px-2 py-0.5 rounded-full text-[10px] font-mono font-semibold bg-zinc-800 text-zinc-400 border border-zinc-700">
                    STANDBY
                  </span>
                )}
              </div>
              <div className="flex flex-wrap items-center gap-2.5">
                <h2 className="text-xl font-bold text-zinc-100">
                  {life?.kit_name || activeKit?.name || "No Kit Selected"}
                </h2>
                {activeKit?.role && (
                  <span className="px-2 py-0.5 rounded-md text-xs font-medium bg-zinc-800 text-zinc-300 border border-zinc-700/80">
                    {activeKit.role}
                  </span>
                )}
              </div>

              {/* Active Loadout Strip (up to 6 items + overflow) */}
              {activeLoadoutItems.length > 0 && (
                <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
                  {activeLoadoutItems.slice(0, 6).map((item, idx) => (
                    <span
                      key={`${item.item_id}-${idx}`}
                      title={`${item.name}${item.quantity > 1 ? ` ×${item.quantity}` : ""}`}
                      className="inline-flex items-center gap-1 rounded-md bg-zinc-950/80 border border-zinc-800/90 pr-1.5 pl-0.5 py-0.5"
                    >
                      <ItemIcon
                        size="xs"
                        itemId={item.item_id}
                        name={item.name}
                        category={item.category}
                        slot={item.slot}
                      />
                      <span className="text-[10px] text-zinc-300 max-w-[96px] truncate">
                        {item.name}
                      </span>
                    </span>
                  ))}
                  {activeLoadoutItems.length > 6 && (
                    <span className="inline-flex items-center px-1.5 py-0.5 rounded-md bg-zinc-800/90 border border-zinc-700/80 text-[10px] font-mono font-semibold text-zinc-300">
                      +{activeLoadoutItems.length - 6}
                    </span>
                  )}
                </div>
              )}

              {/* Live Detected Gear / Vehicle HUD Bar */}
              {(liveState?.hud_mode === "in_vehicle" && liveState.active_vehicle) ||
              (liveState?.hud_mode === "on_foot" && liveState.active_weapon) ||
              (captureRunning && liveState?.hud_mode === "unknown") ? (
                <div className="flex flex-wrap items-center gap-2 pt-0.5">
                  {liveState?.hud_mode === "in_vehicle" && liveState.active_vehicle ? (
                    <>
                      <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[11px] font-mono font-semibold bg-sky-500/15 text-sky-300 border border-sky-500/35">
                        <Truck className="h-3 w-3 shrink-0" />
                        IN VEHICLE: {liveState.active_vehicle.name}
                      </span>
                      {liveState.active_weapon && (
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-mono bg-zinc-800/90 text-zinc-400 border border-zinc-700/80">
                          <Crosshair className="h-3 w-3 shrink-0 text-zinc-500" />
                          {liveState.active_weapon.name}
                          {liveState.active_weapon.caliber
                            ? ` · ${liveState.active_weapon.caliber}`
                            : ""}
                        </span>
                      )}
                    </>
                  ) : liveState?.hud_mode === "on_foot" && liveState.active_weapon ? (
                    <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[11px] font-mono font-semibold bg-emerald-500/15 text-emerald-300 border border-emerald-500/35">
                      <Crosshair className="h-3 w-3 shrink-0" />
                      HOLDING: {liveState.active_weapon.name}
                      {liveState.active_weapon.caliber
                        ? ` · ${liveState.active_weapon.caliber}`
                        : ""}
                    </span>
                  ) : (
                    <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[11px] font-mono bg-zinc-800/70 text-zinc-500 border border-zinc-800">
                      HUD Gear: Waiting for weapon/vehicle read...
                    </span>
                  )}
                </div>
              ) : null}
            </div>
          </div>

          {/* Live Survival Timer + Life Net */}
          <div className="flex items-center gap-5">
            <div className="text-right">
              <div className="text-[11px] text-zinc-400 flex items-center justify-end gap-1">
                <Timer className="h-3.5 w-3.5 text-zinc-500" />
                Survival Time
              </div>
              <div className="text-2xl font-mono font-bold tabular-nums text-zinc-100">
                {formatDuration(elapsedSec)}
              </div>
            </div>

            <div className="h-10 w-px bg-zinc-800" />

            <div className="text-right">
              <div className="text-[11px] text-zinc-400">Life Net P/L</div>
              <div
                className={`text-2xl font-mono font-bold tabular-nums ${
                  lifeNet > 0
                    ? "text-emerald-400"
                    : lifeNet < 0
                      ? "text-rose-400"
                      : "text-zinc-200"
                }`}
              >
                {formatCash(lifeNet, true)}
              </div>
            </div>
          </div>
        </div>

        {/* Life Financial Breakdown */}
        <div className="grid grid-cols-2 sm:grid-cols-5 gap-3">
          <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 px-3 py-2.5">
            <div className="text-[11px] text-zinc-500">Upfront Kit</div>
            <div className="text-base font-mono font-semibold tabular-nums text-zinc-200 mt-0.5">
              {formatCash(life?.upfront_cost ?? 0)}
            </div>
          </div>
          <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 px-3 py-2.5">
            <div className="text-[11px] text-zinc-500">Resupply</div>
            <div className="text-base font-mono font-semibold tabular-nums text-amber-400 mt-0.5">
              {formatCash(life?.resupply_cost ?? 0)}
            </div>
          </div>
          <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 px-3 py-2.5">
            <div className="text-[11px] text-zinc-500">Vehicles</div>
            <div className="text-base font-mono font-semibold tabular-nums text-amber-400 mt-0.5">
              {formatCash(life?.vehicle_cost ?? 0)}
            </div>
          </div>
          <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 px-3 py-2.5">
            <div className="text-[11px] text-zinc-500">Gross Earnings</div>
            <div className="text-base font-mono font-semibold tabular-nums text-emerald-400 mt-0.5">
              {formatCash(grossEarnings)}
            </div>
          </div>
          <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 px-3 py-2.5 col-span-2 sm:col-span-1">
            <div className="text-[11px] text-zinc-500">Total Invested</div>
            <div className="text-base font-mono font-semibold tabular-nums text-rose-400 mt-0.5">
              {formatCash(totalCost)}
            </div>
          </div>
        </div>

        {/* Prominent Break-Even Progress Bar */}
        <div
          className={`rounded-xl bg-zinc-950/85 border p-4 space-y-2.5 transition-all duration-300 ${
            isBreakEven
              ? "border-emerald-500/35 glow-profit"
              : "border-zinc-800/90"
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-300">
                Break-Even Progress
              </span>
              <span className="text-xs font-mono tabular-nums text-zinc-400">
                ({formatCash(grossEarnings)} / {formatCash(totalCost)})
              </span>
            </div>

            {isBreakEven ? (
              <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-xs font-mono font-bold tabular-nums bg-emerald-500/20 text-emerald-400 border border-emerald-500/40">
                {formatCash(lifeNet, true)} PROFIT
              </span>
            ) : totalCost > 0 ? (
              <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-xs font-mono font-semibold tabular-nums bg-amber-500/15 text-amber-400 border border-amber-500/30">
                {formatCash(remainingToBreakEven)} left to break even ({Math.round(breakEvenPct)}%)
              </span>
            ) : (
              <span className="text-xs font-mono text-zinc-500">
                Start a life with a kit to track break-even
              </span>
            )}
          </div>

          <div className="h-3.5 w-full rounded-full bg-zinc-800 overflow-hidden p-0.5">
            <div
              className={`h-full rounded-full transition-all duration-300 ${
                isBreakEven
                  ? "bg-gradient-to-r from-emerald-500 to-emerald-400 shadow-[0_0_12px_rgba(16,185,129,0.75)]"
                  : breakEvenPct >= 50
                    ? "bg-gradient-to-r from-amber-500 to-amber-400"
                    : "bg-zinc-400"
              }`}
              style={{ width: `${breakEvenPct}%` }}
            />
          </div>
        </div>

        {/* Quick Combat Stats & Life Lifecycle Actions */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={!life?.is_active || busyAction !== null}
              onClick={() =>
                runAction("stat-kill", () => api.incrementLifeStat("kills"))
              }
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-zinc-800 hover:bg-zinc-700 text-zinc-100 border border-zinc-700 disabled:opacity-40 cursor-pointer"
            >
              <Crosshair className="h-3.5 w-3.5 text-emerald-400" />
              +Kill
              <span className="ml-1 px-1.5 py-0.5 rounded bg-zinc-950 font-mono tabular-nums text-[11px] text-zinc-300">
                {life?.kills ?? 0}
              </span>
            </button>

            <button
              type="button"
              disabled={!life?.is_active || busyAction !== null}
              onClick={() =>
                runAction("stat-assist", () => api.incrementLifeStat("assists"))
              }
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-zinc-800 hover:bg-zinc-700 text-zinc-100 border border-zinc-700 disabled:opacity-40 cursor-pointer"
            >
              <Swords className="h-3.5 w-3.5 text-amber-400" />
              +Assist
              <span className="ml-1 px-1.5 py-0.5 rounded bg-zinc-950 font-mono tabular-nums text-[11px] text-zinc-300">
                {life?.assists ?? 0}
              </span>
            </button>

            <button
              type="button"
              disabled={!life?.is_active || busyAction !== null}
              onClick={() =>
                runAction("stat-revive", () => api.incrementLifeStat("revives"))
              }
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-zinc-800 hover:bg-zinc-700 text-zinc-100 border border-zinc-700 disabled:opacity-40 cursor-pointer"
            >
              <HeartHandshake className="h-3.5 w-3.5 text-sky-400" />
              +Revive
              <span className="ml-1 px-1.5 py-0.5 rounded bg-zinc-950 font-mono tabular-nums text-[11px] text-zinc-300">
                {life?.revives ?? 0}
              </span>
            </button>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={busyAction !== null}
              onClick={() =>
                runAction("new-life", () =>
                  api.startNewLife(activeKit?.id ?? null, true)
                )
              }
              className="inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold bg-emerald-500/20 hover:bg-emerald-500/30 text-emerald-300 border border-emerald-500/40 disabled:opacity-50 cursor-pointer"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              New Life
              <kbd className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-zinc-950/80 text-emerald-300/90 border border-emerald-500/30">
                Ctrl+Shift+N
              </kbd>
            </button>

            <button
              type="button"
              disabled={!life?.is_active || busyAction !== null}
              onClick={() =>
                runAction("end-life", () => api.endCurrentLife(true))
              }
              className="inline-flex items-center gap-2 px-3.5 py-2 rounded-lg text-xs font-semibold bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 border border-rose-500/40 disabled:opacity-40 cursor-pointer"
            >
              <Skull className="h-3.5 w-3.5" />
              Died / End Life
              <kbd className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-zinc-950/80 text-rose-300/90 border border-rose-500/30">
                Ctrl+Shift+D
              </kbd>
            </button>
          </div>
        </div>

        {/* Quick Manual Cash Entry Row */}
        <div className="pt-3 border-t border-zinc-800/90 flex flex-wrap items-center gap-2.5">
          <div className="text-xs font-medium text-zinc-400 mr-1">
            Manual Cash:
          </div>

          <div className="relative w-28">
            <DollarSign className="h-3.5 w-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              type="number"
              min="1"
              step="50"
              value={manualAmount}
              onChange={(e) => setManualAmount(e.target.value)}
              className="w-full pl-7 pr-2.5 py-1.5 rounded-lg bg-zinc-950 border border-zinc-800 text-xs font-mono tabular-nums text-zinc-100 focus:outline-none focus:border-emerald-500/50"
              placeholder="500"
            />
          </div>

          <input
            type="text"
            value={manualNote}
            onChange={(e) => setManualNote(e.target.value)}
            placeholder="Optional note (e.g. Objective cap, Ammo box)"
            className="flex-1 min-w-[180px] px-3 py-1.5 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-200 placeholder:text-zinc-500 focus:outline-none focus:border-emerald-500/50"
          />

          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={busyAction !== null}
              onClick={() => handleManualCash("earning", 1)}
              className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-semibold bg-emerald-500/15 hover:bg-emerald-500/25 text-emerald-300 border border-emerald-500/35 disabled:opacity-50 cursor-pointer"
            >
              <Plus className="h-3.5 w-3.5" />
              +$ Earning
            </button>

            <button
              type="button"
              disabled={busyAction !== null}
              onClick={() => handleManualCash("resupply", -1)}
              className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-semibold bg-amber-500/15 hover:bg-amber-500/25 text-amber-300 border border-amber-500/35 disabled:opacity-50 cursor-pointer"
            >
              -$ Resupply
            </button>

            <button
              type="button"
              disabled={busyAction !== null}
              onClick={() => handleManualCash("vehicle", -1)}
              className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-semibold bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 border border-rose-500/35 disabled:opacity-50 cursor-pointer"
            >
              <Truck className="h-3.5 w-3.5" />
              -$ Vehicle
            </button>
          </div>
        </div>
      </div>

      {/* Quick Kit Hotkey Bar (Slots 1-5) */}
      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <h3 className="text-xs font-mono uppercase tracking-wider text-zinc-400">
            Quick Kit Hotkey Slots (Ctrl+Shift+1–5)
          </h3>
          <button
            type="button"
            onClick={() => onNavigate("kits")}
            className="text-xs text-emerald-400 hover:text-emerald-300 cursor-pointer"
          >
            Manage Kits →
          </button>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-3">
          {hotkeySlots.map(({ slot, preset }) => {
            const isSelected = Boolean(preset && activeKit?.id === preset.id);
            if (!preset) {
              return (
                <button
                  key={slot}
                  type="button"
                  onClick={() => onNavigate("kits")}
                  className="rounded-xl border border-dashed border-zinc-800 bg-zinc-900/30 hover:bg-zinc-900/60 hover:border-zinc-700 p-3 text-left transition-colors cursor-pointer"
                >
                  <div className="flex items-center justify-between mb-1">
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-zinc-500">
                      Slot {slot}
                    </span>
                    <Plus className="h-3.5 w-3.5 text-zinc-600" />
                  </div>
                  <div className="text-xs text-zinc-500">Empty Preset Slot</div>
                </button>
              );
            }

            const { primary, extras } = pickPrimaryAndExtras(preset.items);

            return (
              <button
                key={slot}
                type="button"
                disabled={busyAction !== null}
                onClick={() =>
                  runAction(`kit-${preset.id}`, () =>
                    api.selectKitPreset(preset.id)
                  )
                }
                className={`rounded-xl border p-3 text-left transition-all cursor-pointer flex flex-col justify-between gap-2 ${
                  isSelected
                    ? "bg-emerald-500/12 border-emerald-500/50 shadow-[0_0_16px_rgba(16,185,129,0.14)]"
                    : "bg-zinc-900/80 border-zinc-800 hover:border-zinc-700 hover:bg-zinc-900"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span
                    className={`text-[10px] font-mono px-1.5 py-0.5 rounded border ${
                      isSelected
                        ? "bg-emerald-500/20 text-emerald-300 border-emerald-500/40"
                        : "bg-zinc-950 text-zinc-400 border-zinc-800"
                    }`}
                  >
                    #{slot}
                  </span>
                  <span className="text-xs font-mono font-bold tabular-nums text-zinc-200">
                    {formatCash(preset.total_cost)}
                  </span>
                </div>

                <div className="flex items-center gap-2.5 min-w-0">
                  <ItemIcon
                    size="sm"
                    itemId={primary?.item_id}
                    name={primary?.name ?? preset.name}
                    category={primary?.category ?? "weapon"}
                    slot={primary?.slot ?? "primary"}
                  />
                  <div className="min-w-0 flex-1">
                    <div className="text-sm font-semibold text-zinc-100 truncate">
                      {preset.name}
                    </div>
                    <div className="text-[11px] text-zinc-500 truncate">
                      {preset.role || `${preset.items.length} items`}
                    </div>
                  </div>
                </div>

                {extras.length > 0 && (
                  <div className="flex items-center gap-1 pt-1 border-t border-zinc-800/70">
                    {extras.map((ex, idx) => (
                      <ItemIcon
                        key={`${ex.item_id}-${idx}`}
                        size="xs"
                        itemId={ex.item_id}
                        name={ex.name}
                        category={ex.category}
                        slot={ex.slot}
                      />
                    ))}
                    {preset.items.length > extras.length + 1 && (
                      <span className="text-[10px] font-mono text-zinc-500 ml-0.5">
                        +{preset.items.length - extras.length - 1}
                      </span>
                    )}
                  </div>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {/* Bottom Split: Bankroll Curve + Live Cash Event Feed */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        {/* Real-Time Bankroll Curve */}
        <div className="lg:col-span-7 rounded-xl bg-zinc-900/80 border border-zinc-800 p-4 flex flex-col">
          <div className="flex items-center justify-between mb-3">
            <div>
              <h3 className="text-sm font-semibold text-zinc-100">
                Real-Time Bankroll Curve
              </h3>
              <p className="text-xs text-zinc-500">
                Session bankroll trajectory across OCR, hotkey, and manual events
              </p>
            </div>
            <span className="text-xs font-mono tabular-nums text-zinc-400">
              {chartData.length} pts
            </span>
          </div>

          <div className="h-64 w-full">
            {chartData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <AreaChart
                  data={chartData}
                  margin={{ top: 8, right: 12, left: 4, bottom: 0 }}
                >
                  <defs>
                    <linearGradient
                      id="bankrollGradient"
                      x1="0"
                      y1="0"
                      x2="0"
                      y2="1"
                    >
                      <stop
                        offset="5%"
                        stopColor={chartColor}
                        stopOpacity={0.35}
                      />
                      <stop
                        offset="95%"
                        stopColor={chartColor}
                        stopOpacity={0.02}
                      />
                    </linearGradient>
                  </defs>
                  <CartesianGrid
                    strokeDasharray="3 3"
                    stroke="#27272a"
                    vertical={false}
                  />
                  <XAxis
                    dataKey="time"
                    stroke="#71717a"
                    fontSize={11}
                    tickLine={false}
                    axisLine={false}
                    minTickGap={28}
                  />
                  <YAxis
                    stroke="#71717a"
                    fontSize={11}
                    tickLine={false}
                    axisLine={false}
                    width={64}
                    tickFormatter={(v: number) => `$${Math.round(v).toLocaleString()}`}
                  />
                  <Tooltip
                    contentStyle={{
                      backgroundColor: "#09090b",
                      borderColor: "#27272a",
                      borderRadius: "0.75rem",
                      fontSize: "12px",
                    }}
                    labelStyle={{ color: "#a1a1aa", fontFamily: "monospace" }}
                    formatter={(value) => [
                      formatCash(Number(value ?? 0)),
                      "Bankroll",
                    ]}
                  />
                  {startBankrollRef !== null && (
                    <ReferenceLine
                      y={startBankrollRef}
                      stroke="#71717a"
                      strokeDasharray="4 4"
                    />
                  )}
                  <Area
                    type="monotone"
                    dataKey="bankroll"
                    stroke={chartColor}
                    strokeWidth={2}
                    fillOpacity={1}
                    fill="url(#bankrollGradient)"
                    isAnimationActive={false}
                  />
                </AreaChart>
              </ResponsiveContainer>
            ) : (
              <div className="h-full flex flex-col items-center justify-center text-center border border-dashed border-zinc-800 rounded-lg text-zinc-500 px-4">
                <Activity className="h-6 w-6 mb-2 text-zinc-600" />
                <div className="text-xs font-medium text-zinc-400">
                  No bankroll telemetry yet
                </div>
                <div className="text-[11px] text-zinc-500 mt-0.5">
                  Start Live OCR or log a manual cash event to plot your curve.
                </div>
              </div>
            )}
          </div>
        </div>

        {/* Live Cash Event Feed */}
        <div className="lg:col-span-5 rounded-xl bg-zinc-900/80 border border-zinc-800 p-4 flex flex-col">
          <div className="flex items-start justify-between gap-2 mb-3">
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h3 className="text-sm font-semibold text-zinc-100">
                  Live Cash Event Feed
                </h3>
                {liveState?.recent_feed_entries &&
                  liveState.recent_feed_entries.length > 0 && (() => {
                    const latest = liveState.recent_feed_entries[0];
                    return (
                      <span
                        title={latest.raw_line}
                        className={`inline-flex items-center gap-1.5 max-w-[220px] rounded-full border px-2 py-0.5 text-[10px] font-mono ${
                          latest.delta > 0
                            ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                            : latest.delta < 0
                              ? "border-rose-500/30 bg-rose-500/10 text-rose-300"
                              : "border-zinc-700 bg-zinc-800/80 text-zinc-300"
                        }`}
                      >
                        <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-current animate-pulse" />
                        <span className="text-zinc-400 shrink-0">Live Feed:</span>
                        <span className="truncate font-sans font-medium text-zinc-200">
                          {latest.label}
                        </span>
                        <span className="shrink-0 font-bold tabular-nums">
                          {formatCash(latest.delta, true)}
                        </span>
                      </span>
                    );
                  })()}
              </div>
              <p className="text-xs text-zinc-500 mt-0.5">
                Reclassify any event type inline
              </p>
            </div>
            <span className="shrink-0 text-xs font-mono tabular-nums text-zinc-400">
              {sortedEvents.length} events
            </span>
          </div>

          <div className="flex-1 max-h-64 overflow-y-auto space-y-2 pr-1">
            {sortedEvents.length > 0 ? (
              sortedEvents.map((ev) => (
                <div
                  key={ev.id}
                  className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 px-3 py-2 flex items-center justify-between gap-2.5"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <span className="h-7 w-7 rounded-lg bg-zinc-900 border border-zinc-800 flex items-center justify-center shrink-0">
                      <EventTypeIcon eventType={ev.event_type} className="w-3.5 h-3.5" />
                    </span>
                    <div className="min-w-0 space-y-0.5">
                      <div className="flex items-center gap-2 min-w-0">
                        <span
                          className={`shrink-0 text-sm font-mono font-bold tabular-nums ${
                            ev.delta > 0
                              ? "text-emerald-400"
                              : ev.delta < 0
                                ? "text-rose-400"
                                : "text-zinc-300"
                          }`}
                        >
                          {formatCash(ev.delta, true)}
                        </span>
                        <span
                          className={`shrink-0 px-1.5 py-0.5 rounded text-[10px] font-mono uppercase border ${sourceBadgeClass(
                            ev.source
                          )}`}
                        >
                          {ev.source}
                        </span>
                      </div>
                      {ev.note && (
                        <div
                          className="text-xs font-medium text-zinc-200 truncate"
                          title={ev.note}
                        >
                          {ev.note}
                        </div>
                      )}
                      <div className="text-[11px] font-mono tabular-nums text-zinc-500 truncate">
                        {formatClockTime(ev.timestamp)} · Bal{" "}
                        {formatCash(ev.bankroll_after)}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    <select
                      value={ev.event_type}
                      disabled={busyAction !== null}
                      onChange={(e) => {
                        const nextType = e.target.value;
                        runAction(`reclass-${ev.id}`, async () => {
                          await api.reclassifyCashEvent(ev.id, nextType);
                        });
                      }}
                      className="rounded-md bg-zinc-900 border border-zinc-700/80 px-2 py-1 text-xs text-zinc-200 focus:outline-none focus:border-emerald-500/50 disabled:opacity-50 cursor-pointer"
                    >
                      {EVENT_TYPE_OPTIONS.map((opt) => (
                        <option key={opt.value} value={opt.value}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      title="Delete event"
                      disabled={busyAction !== null}
                      onClick={() =>
                        runAction(`del-ev-${ev.id}`, () =>
                          api.deleteCashEvent(ev.id)
                        )
                      }
                      className="rounded p-1.5 text-zinc-500 transition hover:bg-rose-500/15 hover:text-rose-400 disabled:opacity-50 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))
            ) : (
              <div className="h-52 flex flex-col items-center justify-center text-center border border-dashed border-zinc-800 rounded-lg text-zinc-500 px-4">
                <div className="text-xs font-medium text-zinc-400">
                  Waiting for cash events
                </div>
                <div className="text-[11px] text-zinc-500 mt-0.5">
                  Earnings, kit buys, resupplies, and vehicles will stream here.
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
