import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  BarChart3,
  Clock,
  Crosshair,
  Database,
  DollarSign,
  Flame,
  Percent,
  ShieldAlert,
  Sparkles,
  Target,
  Trash2,
  TrendingDown,
  TrendingUp,
  Trophy,
  Truck,
} from "lucide-react";
import {
  CartesianGrid,
  Cell,
  ReferenceLine,
  ResponsiveContainer,
  Scatter,
  ScatterChart,
  Tooltip,
  XAxis,
  YAxis,
  ZAxis,
} from "recharts";
import { api, formatCash, formatDuration } from "../lib/tauri";
import type {
  AnalyticsReport,
  KdProfitPoint,
  KitProfitability,
  MoneyPitAlert,
} from "../types/economy";
import { CategoryBadge, ItemIcon } from "./ItemIcon";

type Timeframe = "all" | "7" | "30";
type SortKey =
  | "net_profit"
  | "avg_profit_per_life"
  | "roi_pct"
  | "break_even_rate_pct"
  | "profit_per_min"
  | "kd_ratio"
  | "lives";

const ITEM_CATEGORIES = [
  "All",
  "weapon",
  "attachment",
  "armor",
  "vehicle",
  "medical",
  "throwable",
  "ammo",
] as const;

function verdictStyle(verdict: string): string {
  switch (verdict) {
    case "Printer":
      return "bg-emerald-500/15 text-emerald-400 border-emerald-500/30";
    case "Solid":
      return "bg-teal-500/15 text-teal-400 border-teal-500/30";
    case "Break-Even":
      return "bg-zinc-500/15 text-zinc-300 border-zinc-600/40";
    case "Trap":
      return "bg-amber-500/15 text-amber-400 border-amber-500/30";
    case "Money Pit":
      return "bg-rose-500/15 text-rose-400 border-rose-500/30";
    default:
      return "bg-slate-500/15 text-slate-400 border-slate-600/40";
  }
}

function verdictHex(verdict: string): string {
  switch (verdict) {
    case "Printer":
      return "#34d399";
    case "Solid":
      return "#2dd4bf";
    case "Break-Even":
      return "#a1a1aa";
    case "Trap":
      return "#fbbf24";
    case "Money Pit":
      return "#fb7185";
    default:
      return "#94a3b8";
  }
}

function confidenceDot(confidence: string): { color: string; label: string } {
  switch (confidence) {
    case "high":
      return { color: "bg-emerald-400", label: "High sample confidence" };
    case "medium":
      return { color: "bg-amber-400", label: "Medium sample confidence" };
    default:
      return { color: "bg-zinc-500", label: "Low sample confidence" };
  }
}

function recommendationBadge(rec: string): string {
  if (rec === "Keep") {
    return "bg-emerald-500/15 text-emerald-400 border-emerald-500/30";
  }
  if (rec === "Cut / Downgrade") {
    return "bg-rose-500/15 text-rose-400 border-rose-500/30";
  }
  return "bg-amber-500/15 text-amber-400 border-amber-500/30";
}

function alertStyle(severity: MoneyPitAlert["severity"]): {
  container: string;
  badge: string;
  iconColor: string;
  accentBar: string;
} {
  if (severity === "high") {
    return {
      container: "bg-rose-950/30 border-rose-500/35",
      badge: "bg-rose-500/20 text-rose-300 border-rose-500/30",
      iconColor: "text-rose-400",
      accentBar: "bg-gradient-to-r from-rose-500/80 via-rose-400/40 to-transparent",
    };
  }
  if (severity === "medium") {
    return {
      container: "bg-amber-950/25 border-amber-500/35",
      badge: "bg-amber-500/20 text-amber-300 border-amber-500/30",
      iconColor: "text-amber-400",
      accentBar: "bg-gradient-to-r from-amber-500/80 via-amber-400/40 to-transparent",
    };
  }
  return {
    container: "bg-zinc-900/80 border-zinc-700/60",
    badge: "bg-zinc-700/50 text-zinc-300 border-zinc-600/40",
    iconColor: "text-zinc-400",
    accentBar: "bg-gradient-to-r from-zinc-500/70 via-zinc-400/30 to-transparent",
  };
}

function inferKitCategory(kitName: string): string {
  const n = kitName.toLowerCase();
  if (
    n.includes("tank") ||
    n.includes("heli") ||
    n.includes("havoc") ||
    n.includes("pilot") ||
    n.includes("chopper") ||
    n.includes("humvee") ||
    n.includes("buggy") ||
    n.includes("vehicle") ||
    n.includes("apc") ||
    n.includes("ifv") ||
    n.includes("gepard") ||
    n.includes("kodiak") ||
    n.includes("armor column")
  ) {
    return "vehicle";
  }
  if (n.includes("medic") || n.includes("defib") || n.includes("healer")) {
    return "medical";
  }
  if (n.includes("ghillie") || n.includes("juggernaut") || n.includes("heavy plate")) {
    return "armor";
  }
  return "weapon";
}

function pnlColor(value: number): string {
  if (value > 0) return "text-emerald-400";
  if (value < 0) return "text-rose-400";
  return "text-zinc-300";
}

function expenseEventBadge(eventType: string): { label: string; className: string } {
  switch (eventType.toLowerCase()) {
    case "kit_buy":
      return {
        label: "Gear Buy",
        className: "border-rose-500/30 bg-rose-500/15 text-rose-300",
      };
    case "resupply":
      return {
        label: "Resupply",
        className: "border-amber-500/30 bg-amber-500/15 text-amber-300",
      };
    case "vehicle":
      return {
        label: "Vehicle",
        className: "border-sky-500/30 bg-sky-500/15 text-sky-300",
      };
    case "adjustment":
      return {
        label: "Adjustment",
        className: "border-zinc-600/40 bg-zinc-700/40 text-zinc-300",
      };
    default:
      return {
        label: eventType,
        className: "border-rose-500/30 bg-rose-500/15 text-rose-300",
      };
  }
}

interface ScatterTooltipProps {
  active?: boolean;
  payload?: Array<{ payload: KdProfitPoint }>;
}

function KdScatterTooltip({ active, payload }: ScatterTooltipProps) {
  if (!active || !payload || payload.length === 0) return null;
  const pt = payload[0].payload;
  return (
    <div className="rounded-lg border border-zinc-700 bg-zinc-950/95 px-3 py-2 text-xs shadow-xl">
      <div className="flex items-center justify-between gap-3">
        <span className="font-semibold text-zinc-100">{pt.kit_name}</span>
        <span
          className={`rounded border px-1.5 py-0.5 text-[10px] font-medium ${verdictStyle(
            pt.verdict
          )}`}
        >
          {pt.verdict}
        </span>
      </div>
      <div className="mt-1.5 grid grid-cols-2 gap-x-4 gap-y-1 font-mono tabular-nums text-zinc-400">
        <span>K/D Ratio:</span>
        <span className="text-right text-zinc-100">{pt.kd_ratio.toFixed(2)}</span>
        <span>Avg Profit/Life:</span>
        <span className={`text-right ${pnlColor(pt.avg_profit_per_life)}`}>
          {formatCash(pt.avg_profit_per_life, true)}
        </span>
        <span>Sample Size:</span>
        <span className="text-right text-zinc-200">{pt.lives} lives</span>
      </div>
    </div>
  );
}

export function AnalyticsView(props: {
  includeDemo: boolean;
  onToggleDemo: (v: boolean) => void;
  onDemoSeeded: () => void;
}) {
  const { includeDemo, onToggleDemo, onDemoSeeded } = props;

  const [timeframe, setTimeframe] = useState<Timeframe>("all");
  const [report, setReport] = useState<AnalyticsReport | null>(null);
  const [hasDemo, setHasDemo] = useState(false);
  const [loading, setLoading] = useState(true);
  const [demoBusy, setDemoBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [sortKey, setSortKey] = useState<SortKey>("net_profit");
  const [sortDir, setSortDir] = useState<"asc" | "desc">("desc");
  const [itemCategory, setItemCategory] = useState<string>("All");

  const daysParam = timeframe === "all" ? null : Number(timeframe);

  async function loadAnalytics() {
    setLoading(true);
    setError(null);
    try {
      const [rep, demoExists] = await Promise.all([
        api.getAnalytics(includeDemo, daysParam),
        api.hasDemoData(),
      ]);
      setReport(rep);
      setHasDemo(demoExists);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void loadAnalytics();
  }, [includeDemo, timeframe]);

  async function handleSeedDemo() {
    setDemoBusy(true);
    setError(null);
    try {
      await api.seedDemoData();
      if (!includeDemo) {
        onToggleDemo(true);
      }
      onDemoSeeded();
      await loadAnalytics();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setDemoBusy(false);
    }
  }

  async function handleClearDemo() {
    setDemoBusy(true);
    setError(null);
    try {
      await api.clearDemoData();
      onDemoSeeded();
      await loadAnalytics();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setDemoBusy(false);
    }
  }

  function handleSort(key: SortKey) {
    if (sortKey === key) {
      setSortDir((d) => (d === "desc" ? "asc" : "desc"));
    } else {
      setSortKey(key);
      setSortDir("desc");
    }
  }

  const sortedKits = useMemo<KitProfitability[]>(() => {
    if (!report) return [];
    return [...report.kit_rankings].sort((a, b) => {
      const diff = a[sortKey] - b[sortKey];
      return sortDir === "desc" ? -diff : diff;
    });
  }, [report, sortKey, sortDir]);

  const filteredItems = useMemo(() => {
    if (!report) return [];
    if (itemCategory === "All") return report.item_breakdown;
    return report.item_breakdown.filter(
      (i) => i.category.toLowerCase() === itemCategory.toLowerCase()
    );
  }, [report, itemCategory]);

  const renderSortIcon = (key: SortKey) => {
    if (sortKey !== key) {
      return <ArrowUpDown className="h-3.5 w-3.5 text-zinc-500" />;
    }
    return sortDir === "desc" ? (
      <ArrowDown className="h-3.5 w-3.5 text-emerald-400" />
    ) : (
      <ArrowUp className="h-3.5 w-3.5 text-emerald-400" />
    );
  };

  const hasLives = (report?.overview.total_lives ?? 0) > 0;

  return (
    <div className="space-y-6">
      {/* Header Controls */}
      <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-zinc-800 bg-zinc-900/80 px-5 py-4">
        <div>
          <h1 className="flex items-center gap-2 text-lg font-semibold tracking-tight text-zinc-100">
            <BarChart3 className="h-5 w-5 text-emerald-400" />
            Economy Analytics &amp; Loadout ROI
          </h1>
          <p className="mt-0.5 text-xs text-zinc-400">
            Profitability leaderboard, money-pit detection, and marginal gear impact across your
            WARDOGS lives.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          {/* Timeframe Pills */}
          <div className="flex items-center rounded-lg border border-zinc-800 bg-zinc-950 p-1 text-xs">
            {(
              [
                { id: "all", label: "All Time" },
                { id: "7", label: "7 Days" },
                { id: "30", label: "30 Days" },
              ] as const
            ).map((tf) => (
              <button
                key={tf.id}
                type="button"
                onClick={() => setTimeframe(tf.id)}
                className={`rounded-md px-3 py-1.5 font-medium transition ${
                  timeframe === tf.id
                    ? "bg-zinc-800 text-zinc-100 shadow-sm"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {tf.label}
              </button>
            ))}
          </div>

          {/* Include Demo Toggle */}
          <label className="flex cursor-pointer items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 text-xs text-zinc-300 select-none">
            <input
              type="checkbox"
              checked={includeDemo}
              onChange={(e) => onToggleDemo(e.target.checked)}
              className="h-3.5 w-3.5 rounded border-zinc-700 bg-zinc-900 accent-emerald-500"
            />
            <span>Include Demo Data</span>
          </label>

          {/* Load / Clear Demo Button */}
          {hasDemo ? (
            <button
              type="button"
              disabled={demoBusy}
              onClick={handleClearDemo}
              className="inline-flex items-center gap-1.5 rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-1.5 text-xs font-medium text-rose-300 transition hover:bg-rose-500/20 disabled:opacity-50"
            >
              <Trash2 className="h-3.5 w-3.5" />
              {demoBusy ? "Clearing..." : "Clear Sample Data"}
            </button>
          ) : (
            <button
              type="button"
              disabled={demoBusy}
              onClick={handleSeedDemo}
              className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/30 bg-emerald-500/15 px-3 py-1.5 text-xs font-medium text-emerald-300 transition hover:bg-emerald-500/25 disabled:opacity-50"
            >
              <Sparkles className="h-3.5 w-3.5" />
              {demoBusy ? "Loading..." : "Load Sample Data"}
            </button>
          )}
        </div>
      </div>

      {error && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/40 px-4 py-3 text-sm text-rose-300">
          {error}
        </div>
      )}

      {/* Loading or Empty State */}
      {loading ? (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-6">
          {Array.from({ length: 6 }).map((_, idx) => (
            <div
              key={idx}
              className="h-24 animate-pulse rounded-xl border border-zinc-800 bg-zinc-900/60"
            />
          ))}
        </div>
      ) : !hasLives || !report ? (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-zinc-800 bg-zinc-900/50 px-6 py-16 text-center">
          <div className="flex h-14 w-14 items-center justify-center rounded-2xl border border-emerald-500/30 bg-emerald-500/10 text-emerald-400">
            <Database className="h-7 w-7" />
          </div>
          <h2 className="mt-4 text-lg font-semibold text-zinc-100">
            No Tracked Lives Yet
          </h2>
          <p className="mt-1.5 max-w-md text-sm text-zinc-400">
            Start a live session in the Live Tracker tab or load a realistic sample WARDOGS
            session to preview loadout &amp; weapon ROI, K/D vs. profit quadrants, and marginal gear
            analysis immediately.
          </p>
          <button
            type="button"
            disabled={demoBusy}
            onClick={handleSeedDemo}
            className="mt-6 inline-flex items-center gap-2 rounded-lg bg-emerald-500 px-5 py-2.5 text-sm font-semibold text-zinc-950 shadow-lg shadow-emerald-500/20 transition hover:bg-emerald-400 disabled:opacity-50"
          >
            <Sparkles className="h-4 w-4" />
            {demoBusy ? "Seeding Sample Session..." : "Load Sample WARDOGS Session"}
          </button>
        </div>
      ) : (
        <>
          {/* Overview KPI Strip */}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-6">
            <div className="relative overflow-hidden rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
              <div
                className={`absolute inset-x-0 top-0 h-0.5 ${
                  report.overview.net_profit >= 0 ? "bg-emerald-500/70" : "bg-rose-500/70"
                }`}
              />
              <div className="flex items-center justify-between text-xs text-zinc-400">
                <span>Net P/L</span>
                <DollarSign className="h-4 w-4 text-zinc-500" />
              </div>
              <div
                className={`mt-2 font-mono text-2xl font-bold tabular-nums ${pnlColor(
                  report.overview.net_profit
                )}`}
              >
                {formatCash(report.overview.net_profit, true)}
              </div>
              <div className="mt-1 font-mono text-[11px] tabular-nums text-zinc-500">
                {report.overview.total_lives} lives · {report.overview.total_matches} matches
              </div>
            </div>

            <div className="relative overflow-hidden rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
              <div
                className={`absolute inset-x-0 top-0 h-0.5 ${
                  report.overview.overall_roi_pct >= 0 ? "bg-emerald-500/70" : "bg-rose-500/70"
                }`}
              />
              <div className="flex items-center justify-between text-xs text-zinc-400">
                <span>Overall ROI</span>
                <Percent className="h-4 w-4 text-zinc-500" />
              </div>
              <div
                className={`mt-2 font-mono text-2xl font-bold tabular-nums ${pnlColor(
                  report.overview.overall_roi_pct
                )}`}
              >
                {report.overview.overall_roi_pct >= 0 ? "+" : ""}
                {report.overview.overall_roi_pct.toFixed(1)}%
              </div>
              <div className="mt-1 font-mono text-[11px] tabular-nums text-zinc-500">
                Cost {formatCash(report.overview.total_cost)}
              </div>
            </div>

            <div className="relative overflow-hidden rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
              <div
                className={`absolute inset-x-0 top-0 h-0.5 ${
                  report.overview.break_even_rate_pct >= 55
                    ? "bg-emerald-500/70"
                    : report.overview.break_even_rate_pct >= 40
                    ? "bg-amber-500/70"
                    : "bg-rose-500/70"
                }`}
              />
              <div className="flex items-center justify-between text-xs text-zinc-400">
                <span>Break-Even Rate</span>
                <Target className="h-4 w-4 text-zinc-500" />
              </div>
              <div
                className={`mt-2 font-mono text-2xl font-bold tabular-nums ${
                  report.overview.break_even_rate_pct >= 55
                    ? "text-emerald-400"
                    : report.overview.break_even_rate_pct >= 40
                    ? "text-amber-400"
                    : "text-rose-400"
                }`}
              >
                {report.overview.break_even_rate_pct.toFixed(0)}%
              </div>
              <div className="mt-1 text-[11px] text-zinc-500">Lives earning ≥ cost</div>
            </div>

            <div className="relative overflow-hidden rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
              <div
                className={`absolute inset-x-0 top-0 h-0.5 ${
                  report.overview.profit_per_hour >= 0 ? "bg-teal-500/70" : "bg-rose-500/70"
                }`}
              />
              <div className="flex items-center justify-between text-xs text-zinc-400">
                <span>Profit / Hour</span>
                <Clock className="h-4 w-4 text-zinc-500" />
              </div>
              <div
                className={`mt-2 font-mono text-2xl font-bold tabular-nums ${pnlColor(
                  report.overview.profit_per_hour
                )}`}
              >
                {formatCash(report.overview.profit_per_hour, true)}
              </div>
              <div className="mt-1 text-[11px] text-zinc-500">Active combat pace</div>
            </div>

            <div className="relative overflow-hidden rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
              <div className="absolute inset-x-0 top-0 h-0.5 bg-emerald-400/80" />
              <div className="flex items-center justify-between text-xs text-zinc-400">
                <span>Best Loadout</span>
                <Trophy className="h-4 w-4 text-emerald-400" />
              </div>
              <div
                className="mt-2 truncate text-base font-semibold text-zinc-100"
                title={report.overview.best_kit_name ?? "—"}
              >
                {report.overview.best_kit_name ?? "—"}
              </div>
              <div className="mt-1 font-mono text-xs font-medium tabular-nums text-emerald-400">
                {report.overview.best_kit_name
                  ? formatCash(report.overview.best_kit_net, true)
                  : "N/A"}
              </div>
            </div>

            <div className="relative overflow-hidden rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
              <div className="absolute inset-x-0 top-0 h-0.5 bg-rose-500/80" />
              <div className="flex items-center justify-between text-xs text-zinc-400">
                <span>Worst Drain</span>
                <Flame className="h-4 w-4 text-rose-400" />
              </div>
              <div
                className="mt-2 truncate text-base font-semibold text-zinc-100"
                title={report.overview.worst_kit_name ?? "—"}
              >
                {report.overview.worst_kit_name ?? "—"}
              </div>
              <div
                className={`mt-1 font-mono text-xs font-medium tabular-nums ${pnlColor(
                  report.overview.worst_kit_net
                )}`}
              >
                {report.overview.worst_kit_name
                  ? formatCash(report.overview.worst_kit_net, true)
                  : "N/A"}
              </div>
            </div>
          </div>

          {/* Money Pit & Cash Drain Alerts */}
          {report.money_pits.length > 0 && (
            <section className="space-y-3">
              <div className="flex items-center gap-2">
                <ShieldAlert className="h-4 w-4 text-rose-400" />
                <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-300">
                  Money Pit &amp; Cash Drain Alerts
                </h2>
              </div>
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                {report.money_pits.map((alert) => {
                  const style = alertStyle(alert.severity);
                  return (
                    <div
                      key={alert.id}
                      className={`relative overflow-hidden flex items-start justify-between gap-4 rounded-xl border p-4 ${style.container}`}
                    >
                      <div className={`absolute inset-x-0 top-0 h-0.5 ${style.accentBar}`} />
                      <div className="flex items-start gap-3">
                        <AlertTriangle
                          className={`mt-0.5 h-5 w-5 shrink-0 ${style.iconColor}`}
                        />
                        <div>
                          <div className="flex flex-wrap items-center gap-2">
                            <h3 className="text-sm font-semibold text-zinc-100">
                              {alert.title}
                            </h3>
                            <span
                              className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${style.badge}`}
                            >
                              {alert.severity}
                            </span>
                          </div>
                          <p className="mt-1 text-xs leading-relaxed text-zinc-300">
                            {alert.detail}
                          </p>
                        </div>
                      </div>
                      <div className="shrink-0 text-right">
                        <div className="text-[10px] uppercase tracking-wider text-zinc-500">
                          Impact
                        </div>
                        <div
                          className={`font-mono text-sm font-bold tabular-nums ${pnlColor(
                            alert.cash_impact
                          )}`}
                        >
                          {formatCash(alert.cash_impact, true)}
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            </section>
          )}

          {/* Loadout & Weapon Profitability Leaderboard */}
          <section className="rounded-xl border border-zinc-800 bg-zinc-900/80">
            <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-3.5">
              <div>
                <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-200">
                  Loadout &amp; Weapon Profitability
                </h2>
                <p className="text-xs text-zinc-500">
                  Click any metric header to re-rank your detected weapons, vehicles, and deployments.
                </p>
              </div>
              <div className="flex items-center gap-3 text-[11px] text-zinc-400">
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-emerald-400" /> High conf.
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-amber-400" /> Med
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-zinc-500" /> Low
                </span>
              </div>
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-zinc-800 bg-zinc-950/60 text-[11px] uppercase tracking-wider text-zinc-400">
                  <tr>
                    <th className="px-4 py-3 font-medium">Loadout / Gear</th>
                    <th className="px-3 py-3 font-medium">Verdict</th>
                    <th className="px-3 py-3 text-right font-medium">
                      <button
                        type="button"
                        onClick={() => handleSort("net_profit")}
                        className="ml-auto inline-flex items-center gap-1 hover:text-zinc-100"
                      >
                        Net P/L {renderSortIcon("net_profit")}
                      </button>
                    </th>
                    <th className="px-3 py-3 text-right font-medium">
                      <button
                        type="button"
                        onClick={() => handleSort("avg_profit_per_life")}
                        className="ml-auto inline-flex items-center gap-1 hover:text-zinc-100"
                      >
                        Avg/Life {renderSortIcon("avg_profit_per_life")}
                      </button>
                    </th>
                    <th className="px-3 py-3 text-right font-medium">
                      <button
                        type="button"
                        onClick={() => handleSort("roi_pct")}
                        className="ml-auto inline-flex items-center gap-1 hover:text-zinc-100"
                      >
                        ROI % {renderSortIcon("roi_pct")}
                      </button>
                    </th>
                    <th className="px-3 py-3 text-right font-medium">
                      <button
                        type="button"
                        onClick={() => handleSort("break_even_rate_pct")}
                        className="ml-auto inline-flex items-center gap-1 hover:text-zinc-100"
                      >
                        Break-Even % {renderSortIcon("break_even_rate_pct")}
                      </button>
                    </th>
                    <th className="px-3 py-3 text-right font-medium">
                      <button
                        type="button"
                        onClick={() => handleSort("profit_per_min")}
                        className="ml-auto inline-flex items-center gap-1 hover:text-zinc-100"
                      >
                        Profit/Min {renderSortIcon("profit_per_min")}
                      </button>
                    </th>
                    <th className="px-3 py-3 text-right font-medium">
                      <button
                        type="button"
                        onClick={() => handleSort("kd_ratio")}
                        className="ml-auto inline-flex items-center gap-1 hover:text-zinc-100"
                      >
                        K/D {renderSortIcon("kd_ratio")}
                      </button>
                    </th>
                    <th className="px-4 py-3 text-right font-medium">
                      <button
                        type="button"
                        onClick={() => handleSort("lives")}
                        className="ml-auto inline-flex items-center gap-1 hover:text-zinc-100"
                      >
                        Lives {renderSortIcon("lives")}
                      </button>
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/70">
                  {sortedKits.map((kit) => {
                    const conf = confidenceDot(kit.confidence);
                    return (
                      <tr
                        key={kit.kit_name}
                        className="transition hover:bg-zinc-800/35"
                      >
                        <td className="px-4 py-3">
                          <div className="flex items-center gap-2.5">
                            <span
                              title={conf.label}
                              className={`h-2 w-2 shrink-0 rounded-full ${conf.color}`}
                            />
                            <ItemIcon
                              size="sm"
                              name={kit.kit_name}
                              category={inferKitCategory(kit.kit_name)}
                            />
                            <div>
                              <div className="font-semibold text-zinc-100">
                                {kit.kit_name}
                              </div>
                              <div className="font-mono text-[11px] tabular-nums text-zinc-500">
                                Avg cost {formatCash(kit.upfront_cost_avg)}
                                {kit.resupply_cost_avg > 0
                                  ? ` + ${formatCash(kit.resupply_cost_avg)} resupply`
                                  : ""}
                              </div>
                            </div>
                          </div>
                        </td>
                        <td className="px-3 py-3">
                          <span
                            className={`inline-flex rounded-full border px-2.5 py-0.5 text-[11px] font-medium ${verdictStyle(
                              kit.verdict
                            )}`}
                          >
                            {kit.verdict}
                          </span>
                        </td>
                        <td
                          className={`px-3 py-3 text-right font-mono font-semibold tabular-nums ${pnlColor(
                            kit.net_profit
                          )}`}
                        >
                          {formatCash(kit.net_profit, true)}
                        </td>
                        <td
                          className={`px-3 py-3 text-right font-mono tabular-nums ${pnlColor(
                            kit.avg_profit_per_life
                          )}`}
                        >
                          {formatCash(kit.avg_profit_per_life, true)}
                        </td>
                        <td
                          className={`px-3 py-3 text-right font-mono tabular-nums ${pnlColor(
                            kit.roi_pct
                          )}`}
                        >
                          {kit.roi_pct >= 0 ? "+" : ""}
                          {kit.roi_pct.toFixed(1)}%
                        </td>
                        <td className="px-3 py-3 text-right font-mono tabular-nums text-zinc-200">
                          {kit.break_even_rate_pct.toFixed(0)}%
                        </td>
                        <td
                          className={`px-3 py-3 text-right font-mono tabular-nums ${pnlColor(
                            kit.profit_per_min
                          )}`}
                        >
                          {formatCash(kit.profit_per_min, true)}
                        </td>
                        <td className="px-3 py-3 text-right font-mono tabular-nums text-zinc-200">
                          {kit.kd_ratio.toFixed(2)}
                        </td>
                        <td className="px-4 py-3 text-right font-mono tabular-nums text-zinc-300">
                          {kit.lives}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </section>

          {/* Two-Column Middle: K/D vs Profit Scatter & Marginal Gear Impact */}
          <div className="grid grid-cols-1 gap-6 xl:grid-cols-12">
            {/* Scatter Quadrant */}
            <section className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-5 xl:col-span-6">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h2 className="flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-zinc-200">
                    <Crosshair className="h-4 w-4 text-emerald-400" />
                    K/D vs. Avg Profit / Life
                  </h2>
                  <p className="mt-0.5 text-xs text-zinc-500">
                    Top-right = Printers · Bottom-right = Trap Loadouts (high K/D, negative cash) ·
                    Bottom-left = Money Pits
                  </p>
                </div>
              </div>

              <div className="mt-4 h-72 w-full">
                <ResponsiveContainer width="100%" height="100%">
                  <ScatterChart margin={{ top: 16, right: 20, bottom: 20, left: 10 }}>
                    <CartesianGrid strokeDasharray="3 3" stroke="#27272a" />
                    <XAxis
                      type="number"
                      dataKey="kd_ratio"
                      name="K/D"
                      stroke="#71717a"
                      tick={{ fill: "#a1a1aa", fontSize: 11 }}
                      label={{
                        value: "K/D Ratio",
                        position: "insideBottom",
                        offset: -10,
                        fill: "#71717a",
                        fontSize: 11,
                      }}
                    />
                    <YAxis
                      type="number"
                      dataKey="avg_profit_per_life"
                      name="Avg Profit/Life"
                      stroke="#71717a"
                      tick={{ fill: "#a1a1aa", fontSize: 11 }}
                      tickFormatter={(v: number) => `$${v}`}
                    />
                    <ZAxis type="number" dataKey="lives" range={[60, 260]} name="Lives" />
                    <ReferenceLine
                      x={1}
                      stroke="#52525b"
                      strokeDasharray="4 4"
                      label={{
                        value: "1.0 K/D",
                        position: "top",
                        fill: "#71717a",
                        fontSize: 10,
                      }}
                    />
                    <ReferenceLine
                      y={0}
                      stroke="#52525b"
                      strokeDasharray="4 4"
                      label={{
                        value: "Break-Even $0",
                        position: "right",
                        fill: "#71717a",
                        fontSize: 10,
                      }}
                    />
                    <Tooltip
                      cursor={{ strokeDasharray: "3 3", stroke: "#52525b" }}
                      content={<KdScatterTooltip />}
                    />
                    <Scatter data={report.kd_vs_profit} name="Loadouts">
                      {report.kd_vs_profit.map((pt) => (
                        <Cell
                          key={pt.kit_name}
                          fill={verdictHex(pt.verdict)}
                          fillOpacity={0.85}
                          stroke="#09090b"
                          strokeWidth={1.5}
                        />
                      ))}
                    </Scatter>
                  </ScatterChart>
                </ResponsiveContainer>
              </div>

              <div className="mt-2 grid grid-cols-2 gap-2 text-[11px] text-zinc-400">
                <div className="rounded-lg border border-zinc-800/80 bg-zinc-950/60 px-3 py-1.5">
                  <span className="font-semibold text-emerald-400">Printers:</span> K/D ≥ 1.0 &amp;
                  Profit &gt; $0
                </div>
                <div className="rounded-lg border border-zinc-800/80 bg-zinc-950/60 px-3 py-1.5">
                  <span className="font-semibold text-amber-400">Trap Loadouts:</span> K/D ≥ 1.0 but
                  losing cash
                </div>
              </div>
            </section>

            {/* Marginal Gear Impact */}
            <section className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-5 xl:col-span-6">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-zinc-200">
                  <TrendingUp className="h-4 w-4 text-emerald-400" />
                  Marginal Gear Impact
                </h2>
                <p className="mt-0.5 text-xs text-zinc-500">
                  &ldquo;Is this upgrade actually worth it for YOU?&rdquo; — compares lives with
                  vs. without each item.
                </p>
              </div>

              {report.marginal_impacts.length === 0 ? (
                <div className="mt-6 rounded-lg border border-dashed border-zinc-800 bg-zinc-950/50 p-6 text-center text-xs text-zinc-500">
                  Need lives both with and without specific upgrades to compute marginal gear
                  impact.
                </div>
              ) : (
                <div className="mt-4 max-h-80 space-y-3 overflow-y-auto pr-1">
                  {report.marginal_impacts.map((imp) => (
                    <div
                      key={imp.item_id}
                      className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3.5"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2.5 min-w-0">
                          <ItemIcon
                            size="md"
                            itemId={imp.item_id}
                            name={imp.name}
                            category={imp.category}
                            slot={imp.slot}
                          />
                          <div className="min-w-0">
                            <div className="truncate text-sm font-semibold text-zinc-100">
                              {imp.name}
                            </div>
                            <div className="mt-0.5 flex items-center gap-1.5">
                              <CategoryBadge category={imp.category} />
                              <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] uppercase text-zinc-400">
                                {imp.slot}
                              </span>
                            </div>
                          </div>
                        </div>
                        <span
                          className={`rounded-full border px-2.5 py-0.5 text-[11px] font-semibold ${recommendationBadge(
                            imp.recommendation
                          )}`}
                        >
                          {imp.recommendation}
                        </span>
                      </div>

                      <div className="mt-2.5 grid grid-cols-3 gap-2 rounded-md border border-zinc-800/80 bg-zinc-900/60 px-3 py-2 font-mono text-xs tabular-nums">
                        <div>
                          <div className="font-sans text-[10px] uppercase text-zinc-500">
                            Δ Cost/Life
                          </div>
                          <div className="mt-0.5 text-zinc-200">
                            {formatCash(imp.delta_cost_per_life, true)}
                          </div>
                        </div>
                        <div>
                          <div className="font-sans text-[10px] uppercase text-zinc-500">
                            Δ Survival
                          </div>
                          <div
                            className={`mt-0.5 ${
                              imp.delta_survival_sec >= 0
                                ? "text-emerald-400"
                                : "text-rose-400"
                            }`}
                          >
                            {imp.delta_survival_sec >= 0 ? "+" : "-"}
                            {formatDuration(Math.abs(imp.delta_survival_sec))}
                          </div>
                        </div>
                        <div>
                          <div className="font-sans text-[10px] uppercase text-zinc-500">
                            Δ Net Profit/Life
                          </div>
                          <div
                            className={`mt-0.5 font-semibold ${pnlColor(
                              imp.delta_net_profit_per_life
                            )}`}
                          >
                            {formatCash(imp.delta_net_profit_per_life, true)}
                          </div>
                        </div>
                      </div>

                      <p className="mt-2 text-xs leading-relaxed text-zinc-400">
                        {imp.explanation}
                      </p>
                      <div className="mt-1.5 text-[10px] text-zinc-500">
                        Sample: {imp.lives_with} lives with · {imp.lives_without} lives without
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </div>

          {/* Income Sources & Expense Reasons */}
          <div className="grid grid-cols-1 gap-6 xl:grid-cols-12">
            {/* Top Income Sources */}
            <section className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-5 xl:col-span-6">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h2 className="flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-zinc-200">
                    <TrendingUp className="h-4 w-4 text-emerald-400" />
                    Top Income Sources
                  </h2>
                  <p className="mt-0.5 text-xs text-zinc-500">
                    Where your earnings come from across objectives, revives, and kills.
                  </p>
                </div>
                <span className="font-mono text-[11px] tabular-nums text-zinc-500">
                  {report.top_income_sources?.length ?? 0} sources
                </span>
              </div>

              {!report.top_income_sources || report.top_income_sources.length === 0 ? (
                <div className="mt-5 rounded-lg border border-dashed border-zinc-800 bg-zinc-950/50 p-6 text-center text-xs text-zinc-500">
                  No labeled income events recorded yet. Calibrate the Balance Change Feed ROI to
                  auto-tag earnings.
                </div>
              ) : (
                <div className="mt-4 space-y-3">
                  {(() => {
                    const maxIncome = Math.max(
                      1,
                      ...report.top_income_sources.map((s) => Math.abs(s.total_amount))
                    );
                    return report.top_income_sources.map((src, idx) => {
                      const amount = Math.abs(src.total_amount);
                      const pct = Math.max(4, Math.min(100, (amount / maxIncome) * 100));
                      return (
                        <div key={`${src.reason}-${idx}`} className="space-y-1.5">
                          <div className="flex items-center justify-between gap-2 text-xs">
                            <div className="flex min-w-0 items-center gap-2">
                              <span
                                className="truncate font-medium text-zinc-100"
                                title={src.reason}
                              >
                                {src.reason}
                              </span>
                              <span className="shrink-0 rounded bg-zinc-800/90 px-1.5 py-0.5 font-mono text-[10px] tabular-nums text-zinc-400">
                                ×{src.count}
                              </span>
                            </div>
                            <span className="shrink-0 font-mono font-semibold tabular-nums text-emerald-400">
                              {formatCash(amount, true)}
                            </span>
                          </div>
                          <div className="h-2 w-full overflow-hidden rounded-full bg-zinc-800/80">
                            <div
                              className="h-full rounded-full bg-gradient-to-r from-emerald-500 to-emerald-400 transition-all duration-300"
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        </div>
                      );
                    });
                  })()}
                </div>
              )}
            </section>

            {/* Top Expense Reasons */}
            <section className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-5 xl:col-span-6">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h2 className="flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-zinc-200">
                    <TrendingDown className="h-4 w-4 text-rose-400" />
                    Top Expense Reasons
                  </h2>
                  <p className="mt-0.5 text-xs text-zinc-500">
                    Biggest cash drains from kits, vehicle refuelling, resupplies, and repairs.
                  </p>
                </div>
                <span className="font-mono text-[11px] tabular-nums text-zinc-500">
                  {report.top_expense_reasons?.length ?? 0} drains
                </span>
              </div>

              {!report.top_expense_reasons || report.top_expense_reasons.length === 0 ? (
                <div className="mt-5 rounded-lg border border-dashed border-zinc-800 bg-zinc-950/50 p-6 text-center text-xs text-zinc-500">
                  No labeled expense events recorded yet. Calibrate the Balance Change Feed ROI to
                  auto-tag deductions.
                </div>
              ) : (
                <div className="mt-4 space-y-3">
                  {(() => {
                    const maxExpense = Math.max(
                      1,
                      ...report.top_expense_reasons.map((e) => Math.abs(e.total_amount))
                    );
                    return report.top_expense_reasons.map((exp, idx) => {
                      const amount = Math.abs(exp.total_amount);
                      const pct = Math.max(4, Math.min(100, (amount / maxExpense) * 100));
                      const badge = expenseEventBadge(exp.event_type);
                      const isAmber =
                        exp.event_type.toLowerCase() === "resupply" ||
                        exp.event_type.toLowerCase() === "vehicle";
                      return (
                        <div key={`${exp.reason}-${exp.event_type}-${idx}`} className="space-y-1.5">
                          <div className="flex items-center justify-between gap-2 text-xs">
                            <div className="flex min-w-0 items-center gap-2">
                              <span
                                className="truncate font-medium text-zinc-100"
                                title={exp.reason}
                              >
                                {exp.reason}
                              </span>
                              <span
                                className={`shrink-0 rounded-full border px-1.5 py-0.5 text-[10px] font-medium ${badge.className}`}
                              >
                                {badge.label}
                              </span>
                              <span className="shrink-0 rounded bg-zinc-800/90 px-1.5 py-0.5 font-mono text-[10px] tabular-nums text-zinc-400">
                                ×{exp.count}
                              </span>
                            </div>
                            <span
                              className={`shrink-0 font-mono font-semibold tabular-nums ${
                                isAmber ? "text-amber-400" : "text-rose-400"
                              }`}
                            >
                              {formatCash(-amount, true)}
                            </span>
                          </div>
                          <div className="h-2 w-full overflow-hidden rounded-full bg-zinc-800/80">
                            <div
                              className={`h-full rounded-full transition-all duration-300 ${
                                isAmber
                                  ? "bg-gradient-to-r from-amber-500 to-amber-400"
                                  : "bg-gradient-to-r from-rose-500 to-rose-400"
                              }`}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        </div>
                      );
                    });
                  })()}
                </div>
              )}
            </section>
          </div>

          {/* Vehicle Sortie Economics */}
          {report.vehicle_sorties && report.vehicle_sorties.length > 0 && (
            <section className="rounded-xl border border-zinc-800 bg-zinc-900/80">
              <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800 px-5 py-3.5">
                <div>
                  <h2 className="flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-zinc-200">
                    <Truck className="h-4 w-4 text-sky-400" />
                    Vehicle Sortie Economics
                  </h2>
                  <p className="mt-0.5 text-xs text-zinc-500">
                    Per-vehicle purchase, refuel, and repair upkeep versus transport and combat
                    earnings.
                  </p>
                </div>
                <span className="font-mono text-[11px] tabular-nums text-zinc-500">
                  {report.vehicle_sorties.length}{" "}
                  {report.vehicle_sorties.length === 1 ? "vehicle" : "vehicles"}
                </span>
              </div>

              <div className="grid grid-cols-1 gap-4 p-5 xl:grid-cols-2">
                {report.vehicle_sorties.map((v) => (
                  <div
                    key={v.vehicle_name}
                    className="rounded-xl border border-zinc-800 bg-zinc-950/70 p-4 space-y-3.5 transition hover:border-zinc-700/90"
                  >
                    {/* Header: Icon, Name, Sorties, Verdict */}
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex items-center gap-3 min-w-0">
                        <ItemIcon
                          size="md"
                          itemId={v.item_id}
                          name={v.vehicle_name}
                          category="vehicle"
                          slot="Vehicle"
                        />
                        <div className="min-w-0">
                          <div
                            className="truncate text-sm font-semibold text-zinc-100"
                            title={v.vehicle_name}
                          >
                            {v.vehicle_name}
                          </div>
                          <div className="mt-0.5 flex items-center gap-2 font-mono text-[11px] tabular-nums text-zinc-400">
                            <span>
                              {v.sorties} {v.sorties === 1 ? "sortie" : "sorties"}
                            </span>
                            <span className="text-zinc-600">·</span>
                            <span className="text-amber-300/90">
                              Upkeep: {formatCash(v.upkeep_burn_per_min)}/min
                            </span>
                          </div>
                        </div>
                      </div>
                      <span
                        className={`shrink-0 rounded-full border px-2.5 py-0.5 text-[11px] font-medium ${verdictStyle(
                          v.verdict
                        )}`}
                      >
                        {v.verdict}
                      </span>
                    </div>

                    {/* Prominent Metrics Row */}
                    <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 rounded-lg border border-zinc-800/80 bg-zinc-900/70 px-3 py-2.5 font-mono tabular-nums">
                      <div>
                        <div className="font-sans text-[10px] uppercase tracking-wider text-zinc-500">
                          Net P/L
                        </div>
                        <div
                          className={`mt-0.5 text-sm font-bold ${pnlColor(v.net_profit)}`}
                        >
                          {formatCash(v.net_profit, true)}
                        </div>
                      </div>
                      <div>
                        <div className="font-sans text-[10px] uppercase tracking-wider text-zinc-500">
                          Avg / Sortie
                        </div>
                        <div
                          className={`mt-0.5 text-sm font-semibold ${pnlColor(
                            v.avg_profit_per_sortie
                          )}`}
                        >
                          {formatCash(v.avg_profit_per_sortie, true)}
                        </div>
                      </div>
                      <div>
                        <div className="font-sans text-[10px] uppercase tracking-wider text-zinc-500">
                          ROI %
                        </div>
                        <div
                          className={`mt-0.5 text-sm font-semibold ${pnlColor(v.roi_pct)}`}
                        >
                          {v.roi_pct >= 0 ? "+" : ""}
                          {v.roi_pct.toFixed(1)}%
                        </div>
                      </div>
                      <div>
                        <div className="font-sans text-[10px] uppercase tracking-wider text-zinc-500">
                          Break-Even %
                        </div>
                        <div className="mt-0.5 text-sm font-semibold text-zinc-200">
                          {v.break_even_rate_pct.toFixed(0)}%
                        </div>
                      </div>
                    </div>

                    {/* Cost & Earnings Breakdown Pills */}
                    <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] font-mono tabular-nums">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="rounded-md border border-sky-500/25 bg-sky-500/10 px-2 py-0.5 text-sky-300">
                          Purchase {formatCash(v.purchase_cost)}
                        </span>
                        <span className="rounded-md border border-amber-500/25 bg-amber-500/10 px-2 py-0.5 text-amber-300">
                          Refuel {formatCash(v.refuel_cost)}
                        </span>
                        <span className="rounded-md border border-rose-500/25 bg-rose-500/10 px-2 py-0.5 text-rose-300">
                          Repair {formatCash(v.repair_cost)}
                        </span>
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="rounded-md border border-emerald-500/25 bg-emerald-500/10 px-2 py-0.5 text-emerald-300">
                          Transport {formatCash(v.transport_earnings, true)}
                        </span>
                        <span className="rounded-md border border-teal-500/25 bg-teal-500/10 px-2 py-0.5 text-teal-300">
                          Combat {formatCash(v.combat_earnings, true)}
                        </span>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}

          {/* Individual Weapon & Gear Breakdown */}
          <section className="rounded-xl border border-zinc-800 bg-zinc-900/80">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800 px-5 py-3.5">
              <div>
                <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-200">
                  Individual Weapon &amp; Gear Breakdown
                </h2>
                <p className="text-xs text-zinc-500">
                  Profitability attributed across all lives carrying each catalog item.
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                {ITEM_CATEGORIES.map((cat) => (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => setItemCategory(cat)}
                    className={`rounded-full px-3 py-1 text-xs font-medium capitalize transition ${
                      itemCategory === cat
                        ? "bg-emerald-500/20 text-emerald-300 ring-1 ring-emerald-500/40"
                        : "bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    {cat}
                  </button>
                ))}
              </div>
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-zinc-800 bg-zinc-950/60 text-[11px] uppercase tracking-wider text-zinc-400">
                  <tr>
                    <th className="px-4 py-3 font-medium">Item</th>
                    <th className="px-3 py-3 font-medium">Category / Slot</th>
                    <th className="px-3 py-3 text-right font-medium">Price</th>
                    <th className="px-3 py-3 text-right font-medium">Lives</th>
                    <th className="px-3 py-3 text-right font-medium">Net P/L</th>
                    <th className="px-3 py-3 text-right font-medium">Avg/Life</th>
                    <th className="px-3 py-3 text-right font-medium">ROI %</th>
                    <th className="px-3 py-3 text-right font-medium">Break-Even %</th>
                    <th className="px-4 py-3 text-right font-medium">Avg Survival</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/70">
                  {filteredItems.length === 0 ? (
                    <tr>
                      <td
                        colSpan={9}
                        className="px-4 py-8 text-center text-xs text-zinc-500"
                      >
                        No items recorded in this category yet.
                      </td>
                    </tr>
                  ) : (
                    filteredItems.map((item) => {
                      const conf = confidenceDot(item.confidence);
                      return (
                        <tr
                          key={item.item_id}
                          className="transition hover:bg-zinc-800/35"
                        >
                          <td className="px-4 py-2.5">
                            <div className="flex items-center gap-2.5">
                              <span
                                title={conf.label}
                                className={`h-2 w-2 shrink-0 rounded-full ${conf.color}`}
                              />
                              <ItemIcon
                                size="sm"
                                itemId={item.item_id}
                                name={item.name}
                                category={item.category}
                                slot={item.slot}
                              />
                              <span className="font-medium text-zinc-100">
                                {item.name}
                              </span>
                            </div>
                          </td>
                          <td className="px-3 py-2.5 text-zinc-400">
                            <div className="flex items-center gap-1.5">
                              <CategoryBadge category={item.category} />
                              <span className="text-[11px] text-zinc-500">{item.slot}</span>
                            </div>
                          </td>
                          <td className="px-3 py-2.5 text-right font-mono tabular-nums text-zinc-300">
                            {formatCash(item.price)}
                          </td>
                          <td className="px-3 py-2.5 text-right font-mono tabular-nums text-zinc-300">
                            {item.lives}
                          </td>
                          <td
                            className={`px-3 py-2.5 text-right font-mono font-semibold tabular-nums ${pnlColor(
                              item.net_profit
                            )}`}
                          >
                            {formatCash(item.net_profit, true)}
                          </td>
                          <td
                            className={`px-3 py-2.5 text-right font-mono tabular-nums ${pnlColor(
                              item.avg_profit_per_life
                            )}`}
                          >
                            {formatCash(item.avg_profit_per_life, true)}
                          </td>
                          <td
                            className={`px-3 py-2.5 text-right font-mono tabular-nums ${pnlColor(
                              item.roi_pct
                            )}`}
                          >
                            <span className="inline-flex items-center gap-0.5">
                              {item.roi_pct < 0 && (
                                <TrendingDown className="h-3 w-3 text-rose-400" />
                              )}
                              {item.roi_pct >= 0 ? "+" : ""}
                              {item.roi_pct.toFixed(1)}%
                            </span>
                          </td>
                          <td className="px-3 py-2.5 text-right font-mono tabular-nums text-zinc-300">
                            {item.break_even_rate_pct.toFixed(0)}%
                          </td>
                          <td className="px-4 py-2.5 text-right font-mono tabular-nums text-zinc-400">
                            {formatDuration(item.avg_survival_sec)}
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          </section>
        </>
      )}
    </div>
  );
}
