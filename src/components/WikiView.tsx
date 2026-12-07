import { useEffect, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowLeftRight,
  Award,
  BookOpen,
  Check,
  Crosshair,
  DollarSign,
  ExternalLink,
  FileDiff,
  Flame,
  Package,
  RefreshCw,
  Scale,
  Search,
  Shield,
  ShieldCheck,
  Target,
  Truck,
  Wrench,
  X,
} from "lucide-react";
import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { api, formatCash, formatDuration } from "../lib/tauri";
import type {
  AnalyticsReport,
  CatalogItem,
  CatalogStatus,
  ItemProfitability,
  MetaForgeBundle,
  ProgressionUnlockEntry,
  UnlockGoal,
  VehicleSortieStats,
} from "../types/economy";
import { BallisticsTtkPanel, RecoilPatternSvg } from "./BallisticsTtkPanel";
import { EconomyPayoutsPanel } from "./EconomyPayoutsPanel";
import { CategoryBadge, ItemIcon } from "./ItemIcon";
import { PatchNotesPanel } from "./PatchNotesPanel";
import { ProgressionPanel } from "./ProgressionPanel";

type WikiSubTab = "items" | "ballistics" | "economy" | "patches" | "progression";

const CATEGORIES = [
  { id: "All", label: "All" },
  { id: "weapon", label: "Weapons" },
  { id: "vehicle", label: "Vehicles" },
  { id: "attachment", label: "Attachments" },
  { id: "armor", label: "Armor" },
  { id: "ammo", label: "Ammo" },
  { id: "medical", label: "Medical" },
  { id: "throwable", label: "Throwables" },
  { id: "utility", label: "Utility" },
] as const;

type SortOption =
  | "name_asc"
  | "price_asc"
  | "price_desc"
  | "rpm_desc"
  | "velocity_desc"
  | "speed_desc";

interface FalloffPoint {
  distance: number;
  multiplier: number;
  pct: number;
}

interface FormattedModifier {
  attribute: string;
  label: string;
  formattedValue: string;
  tone: "positive" | "negative" | "neutral";
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type AnyStats = Record<string, any>;

function asNum(v: unknown): number | null {
  if (typeof v === "number" && Number.isFinite(v)) return v;
  if (typeof v === "string" && v.trim() !== "") {
    const n = Number(v);
    if (Number.isFinite(n)) return n;
  }
  return null;
}

function asStr(v: unknown): string | null {
  if (typeof v === "string" && v.trim().length > 0) return v.trim();
  return null;
}

function asStrArray(v: unknown): string[] {
  if (!Array.isArray(v)) return [];
  return v
    .map((x) => {
      if (typeof x === "string") return x.trim();
      if (x && typeof x === "object") {
        const obj = x as Record<string, unknown>;
        return asStr(obj.name) ?? asStr(obj.label) ?? asStr(obj.id) ?? "";
      }
      return "";
    })
    .filter((s) => s.length > 0);
}

function getStats(item: CatalogItem): AnyStats {
  return (item.stats && typeof item.stats === "object"
    ? item.stats
    : {}) as AnyStats;
}

function extractWeight(stats: AnyStats): number | null {
  return asNum(stats.weight) ?? asNum(stats.mass);
}

function extractGridSize(stats: AnyStats): string | null {
  if (typeof stats.gridSize === "string" && stats.gridSize.trim()) {
    return stats.gridSize.trim();
  }
  if (Array.isArray(stats.gridSize) && stats.gridSize.length >= 2) {
    return `${stats.gridSize[0]}×${stats.gridSize[1]}`;
  }
  if (stats.gridSize && typeof stats.gridSize === "object") {
    const w = asNum(stats.gridSize.width ?? stats.gridSize.x ?? stats.gridSize.w);
    const h = asNum(stats.gridSize.height ?? stats.gridSize.y ?? stats.gridSize.h);
    if (w !== null && h !== null) return `${w}×${h}`;
  }
  if (stats.grid && typeof stats.grid === "object") {
    const w = asNum(stats.grid.width ?? stats.grid.x ?? stats.grid.w);
    const h = asNum(stats.grid.height ?? stats.grid.y ?? stats.grid.h);
    if (w !== null && h !== null) return `${w}×${h}`;
  }
  const w = asNum(stats.gridWidth ?? stats.width);
  const h = asNum(stats.gridHeight ?? stats.height);
  if (w !== null && h !== null && w <= 20 && h <= 20) {
    return `${w}×${h}`;
  }
  return null;
}

function extractVelocity(stats: AnyStats): number | null {
  return (
    asNum(stats.muzzleVelocity) ??
    asNum(stats.typicalSpeed) ??
    asNum(stats.speed) ??
    asNum(stats.velocity)
  );
}

function extractTopSpeed(stats: AnyStats): number | null {
  return asNum(stats.maxSpeed) ?? asNum(stats.topSpeed);
}

function extractDamageFalloff(stats: AnyStats): FalloffPoint[] {
  const raw = stats.damageFalloff ?? stats.damage_falloff ?? stats.falloff;
  if (!Array.isArray(raw)) return [];
  const points: FalloffPoint[] = [];
  for (const entry of raw) {
    if (Array.isArray(entry) && entry.length >= 2) {
      const distance = asNum(entry[0]);
      const mult = asNum(entry[1]);
      if (distance !== null && mult !== null) {
        points.push({
          distance: Math.round(distance),
          multiplier: mult,
          pct: Math.round(mult <= 2.5 ? mult * 100 : mult),
        });
      }
    } else if (entry && typeof entry === "object") {
      const obj = entry as Record<string, unknown>;
      const distance = asNum(obj.distance ?? obj.range ?? obj.x);
      const mult = asNum(obj.multiplier ?? obj.damage ?? obj.value ?? obj.y);
      if (distance !== null && mult !== null) {
        points.push({
          distance: Math.round(distance),
          multiplier: mult,
          pct: Math.round(mult <= 2.5 ? mult * 100 : mult),
        });
      }
    }
  }
  return points.sort((a, b) => a.distance - b.distance);
}

function humanizeAttribute(raw: string): string {
  const trimmed = raw.trim();
  const withoutPrefix = trimmed.includes(".")
    ? trimmed.split(".").slice(1).join(" ")
    : trimmed;
  return withoutPrefix
    .replace(/_/g, " ")
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/\s+/g, " ")
    .replace(/\b\w/g, (c) => c.toUpperCase())
    .trim();
}

const LOWER_IS_BETTER_TOKENS = [
  "aimtime",
  "adstime",
  "recoil",
  "spread",
  "sway",
  "bloom",
  "reload",
  "weight",
  "mass",
  "noise",
  "sound",
  "flash",
  "drift",
  "deviation",
  "penalty",
  "cost",
  "burn",
  "delay",
];

function classifyModifierTone(
  attr: string,
  op: string,
  val: number
): "positive" | "negative" | "neutral" {
  const lower = attr.toLowerCase().replace(/[^a-z]/g, "");
  const lowerBetter = LOWER_IS_BETTER_TOKENS.some((tok) => lower.includes(tok));
  if (op === "multiply" || op === "mul" || op === "scale") {
    if (Math.abs(val - 1) < 0.0001) return "neutral";
    const increased = val > 1;
    return lowerBetter
      ? increased
        ? "negative"
        : "positive"
      : increased
        ? "positive"
        : "negative";
  }
  if (op === "add" || op === "offset") {
    if (Math.abs(val) < 0.0001) return "neutral";
    const increased = val > 0;
    return lowerBetter
      ? increased
        ? "negative"
        : "positive"
      : increased
        ? "positive"
        : "negative";
  }
  return "neutral";
}

function parseModifiers(raw: unknown): FormattedModifier[] {
  const out: FormattedModifier[] = [];
  if (!raw) return out;

  if (Array.isArray(raw)) {
    for (const entry of raw) {
      if (!entry || typeof entry !== "object") continue;
      const obj = entry as Record<string, unknown>;
      const attr =
        asStr(obj.attribute) ??
        asStr(obj.name) ??
        asStr(obj.stat) ??
        asStr(obj.key) ??
        asStr(obj.tag);
      if (!attr) continue;
      const val = asNum(obj.value ?? obj.magnitude ?? obj.multiplier ?? obj.amount);
      const op = (asStr(obj.operation) ?? asStr(obj.op) ?? asStr(obj.type) ?? "multiply").toLowerCase();

      if (val === null) {
        const strVal = asStr(obj.value);
        if (strVal) {
          out.push({
            attribute: attr,
            label: humanizeAttribute(attr),
            formattedValue: strVal,
            tone: "neutral",
          });
        }
        continue;
      }

      let formattedValue = String(val);
      if (op.includes("mul") || op.includes("scale")) {
        formattedValue = `×${Number(val.toFixed(3))}`;
      } else if (op.includes("add") || op.includes("off")) {
        formattedValue = `${val > 0 ? "+" : ""}${Number(val.toFixed(3))}`;
      } else if (op.includes("set") || op.includes("over")) {
        formattedValue = `= ${Number(val.toFixed(3))}`;
      } else {
        formattedValue = `${Number(val.toFixed(3))}`;
      }

      out.push({
        attribute: attr,
        label: humanizeAttribute(attr),
        formattedValue,
        tone: classifyModifierTone(attr, op.includes("mul") ? "multiply" : op.includes("add") ? "add" : op, val),
      });
    }
    return out;
  }

  if (typeof raw === "object") {
    for (const [key, value] of Object.entries(raw as Record<string, unknown>)) {
      const val = asNum(value);
      if (val !== null) {
        // Heuristic: values around 0.2..3.0 for modifier maps are usually multipliers unless key implies flat
        const isLikelyMultiplier = val > 0 && val <= 4 && !key.toLowerCase().includes("capacity") && !key.toLowerCase().includes("zoom");
        out.push({
          attribute: key,
          label: humanizeAttribute(key),
          formattedValue: isLikelyMultiplier
            ? `×${Number(val.toFixed(3))}`
            : `= ${Number(val.toFixed(3))}`,
          tone: isLikelyMultiplier
            ? classifyModifierTone(key, "multiply", val)
            : "neutral",
        });
      } else if (typeof value === "string" && value.trim()) {
        out.push({
          attribute: key,
          label: humanizeAttribute(key),
          formattedValue: value.trim(),
          tone: "neutral",
        });
      }
    }
  }

  return out;
}

function getKeyStatPill(item: CatalogItem): string | null {
  const s = getStats(item);
  const cat = item.category.toLowerCase();
  if (cat === "weapon") {
    const rpm = asNum(s.rpm);
    if (rpm !== null && rpm > 0) return `${Math.round(rpm)} RPM`;
    const vel = extractVelocity(s);
    if (vel !== null && vel > 0) return `${Math.round(vel)} m/s`;
    const range = asNum(s.effectiveRange);
    if (range !== null && range > 0) return `${Math.round(range)}m`;
  }
  if (cat === "vehicle") {
    const spd = extractTopSpeed(s);
    if (spd !== null && spd > 0) return `${Math.round(spd)} km/h`;
    const seats = asNum(s.seats);
    if (seats !== null && seats > 0) return `${seats} seats`;
  }
  if (cat === "ammo") {
    const dmg = asNum(s.damage);
    if (dmg !== null && dmg > 0) return `${Math.round(dmg)} DMG`;
    const vel = extractVelocity(s);
    if (vel !== null && vel > 0) return `${Math.round(vel)} m/s`;
  }
  if (cat === "armor") {
    const dur = asNum(s.durability ?? s.maxDurability ?? s.armorPoints);
    if (dur !== null && dur > 0) return `${Math.round(dur)} DUR`;
    const zones = asStrArray(s.coveredLocations);
    if (zones.length > 0) return `${zones.length} zones`;
  }
  if (cat === "attachment") {
    const mods = parseModifiers(s.modifiers).length + parseModifiers(s.characterModifiers).length;
    if (mods > 0) return `${mods} mod${mods === 1 ? "" : "s"}`;
  }
  const wt = extractWeight(s);
  if (wt !== null && wt > 0) return `${Number(wt.toFixed(2))} kg`;
  return null;
}

function findPersonalRecord(
  item: CatalogItem,
  analytics: AnalyticsReport | null
): { itemStat: ItemProfitability | null; vehicleStat: VehicleSortieStats | null } {
  if (!analytics) return { itemStat: null, vehicleStat: null };
  const lowerName = item.name.trim().toLowerCase();

  const itemStat =
    analytics.item_breakdown.find(
      (r) =>
        r.item_id === item.id || r.name.trim().toLowerCase() === lowerName
    ) ?? null;

  const vehicleStat =
    item.category.toLowerCase() === "vehicle"
      ? analytics.vehicle_sorties.find(
          (v) =>
            v.item_id === item.id ||
            v.vehicle_name.trim().toLowerCase() === lowerName
        ) ?? null
      : null;

  return { itemStat, vehicleStat };
}

function StatTile({
  label,
  value,
  sub,
  accent = "text-zinc-100",
}: {
  label: string;
  value: string;
  sub?: string;
  accent?: string;
}) {
  return (
    <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 px-3 py-2.5">
      <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
        {label}
      </div>
      <div className={`text-sm font-mono font-bold tabular-nums mt-0.5 ${accent}`}>
        {value}
      </div>
      {sub && <div className="text-[10px] text-zinc-500 mt-0.5 truncate">{sub}</div>}
    </div>
  );
}

function ModifierList({
  title,
  modifiers,
}: {
  title: string;
  modifiers: FormattedModifier[];
}) {
  if (modifiers.length === 0) return null;
  return (
    <div className="space-y-2">
      <div className="text-[11px] font-mono uppercase tracking-wider text-zinc-400">
        {title}
      </div>
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
        {modifiers.map((m, idx) => (
          <div
            key={`${m.attribute}-${idx}`}
            className="flex items-center justify-between gap-2 rounded-lg bg-zinc-950/75 border border-zinc-800/80 px-3 py-2"
          >
            <span className="text-xs text-zinc-300 truncate" title={m.attribute}>
              {m.label}
            </span>
            <span
              className={`shrink-0 px-2 py-0.5 rounded border text-xs font-mono font-semibold tabular-nums ${
                m.tone === "positive"
                  ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/35"
                  : m.tone === "negative"
                    ? "bg-rose-500/15 text-rose-300 border-rose-500/35"
                    : "bg-violet-500/15 text-violet-300 border-violet-500/35"
              }`}
            >
              {m.formattedValue}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

export function WikiView(props: {
  includeDemo: boolean;
  catalogStatus: CatalogStatus | null;
  onCatalogSynced: (status: CatalogStatus) => void;
}) {
  const { includeDemo, catalogStatus, onCatalogSynced } = props;

  const [items, setItems] = useState<CatalogItem[]>([]);
  const [analytics, setAnalytics] = useState<AnalyticsReport | null>(null);
  const [mfBundle, setMfBundle] = useState<MetaForgeBundle | null>(null);
  const [subTab, setSubTab] = useState<WikiSubTab>("items");
  const [loading, setLoading] = useState(true);
  const [syncing, setSyncing] = useState(false);

  const [searchQuery, setSearchQuery] = useState("");
  const [category, setCategory] = useState<string>("All");
  const [sortBy, setSortBy] = useState<SortOption>("name_asc");
  const [showUnverified, setShowUnverified] = useState(false);

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [compareIds, setCompareIds] = useState<string[]>([]);
  const [compareMode, setCompareMode] = useState(false);

  const [toast, setToast] = useState<{
    kind: "success" | "info" | "error";
    text: string;
  } | null>(null);

  const showToast = (kind: "success" | "info" | "error", text: string) => {
    setToast({ kind, text });
    window.setTimeout(() => {
      setToast((curr) => (curr?.text === text ? null : curr));
    }, 3500);
  };

  useEffect(() => {
    let active = true;
    setLoading(true);
    Promise.all([
      api.searchCatalogItems(undefined, undefined, 2000).catch(() => [] as CatalogItem[]),
      api.getAnalytics(includeDemo, null).catch(() => null),
      api.getMetaForgeBundle().catch(() => null),
    ]).then(([catalogList, report, bundle]) => {
      if (!active) return;
      setItems(catalogList);
      setAnalytics(report);
      if (bundle) setMfBundle(bundle);
      setLoading(false);
    });
    return () => {
      active = false;
    };
  }, [catalogStatus?.item_count, catalogStatus?.synced_at, includeDemo]);

  const handleSyncPatchStats = async () => {
    setSyncing(true);
    try {
      const status = await api.syncCatalog(true);
      onCatalogSynced(status);
      const [fresh, bundle] = await Promise.all([
        api.searchCatalogItems(undefined, undefined, 2000),
        api.getMetaForgeBundle().catch(() => null),
      ]);
      setItems(fresh);
      if (bundle) setMfBundle(bundle);
      showToast(
        "success",
        `Synced ${status.item_count} items${status.game_build ? ` (${status.game_build})` : ""}`
      );
    } catch (err) {
      showToast("error", `Sync failed: ${String(err)}`);
    } finally {
      setSyncing(false);
    }
  };

  const hasWikiMetadata = useMemo(
    () => items.some((item) => getStats(item).wikiVerified === true),
    [items]
  );

  const verifiedCount = useMemo(
    () => items.filter((item) => getStats(item).wikiVerified === true).length,
    [items]
  );

  const unverifiedCount = useMemo(
    () => Math.max(0, items.length - verifiedCount),
    [items.length, verifiedCount]
  );

  const visiblePool = useMemo(() => {
    if (!hasWikiMetadata || showUnverified) return items;
    return items.filter((item) => getStats(item).wikiVerified === true);
  }, [items, hasWikiMetadata, showUnverified]);

  const categoryCounts = useMemo(() => {
    const counts: Record<string, number> = { All: visiblePool.length };
    for (const item of visiblePool) {
      const cat = item.category.toLowerCase();
      counts[cat] = (counts[cat] ?? 0) + 1;
    }
    return counts;
  }, [visiblePool]);

  const filteredItems = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = visiblePool.filter((item) => {
      if (category !== "All" && item.category.toLowerCase() !== category) {
        return false;
      }
      if (!q) return true;
      const inName = item.name.toLowerCase().includes(q);
      const inSub = (item.subtitle ?? "").toLowerCase().includes(q);
      const inSlot = item.slot.toLowerCase().includes(q);
      const inTags = item.tags.some((t) => t.toLowerCase().includes(q));
      const inId = item.id.toLowerCase().includes(q);
      return inName || inSub || inSlot || inTags || inId;
    });

    const sorted = [...list];
    sorted.sort((a, b) => {
      const sa = getStats(a);
      const sb = getStats(b);
      switch (sortBy) {
        case "price_asc":
          return (a.price || a.unlock_cost || 0) - (b.price || b.unlock_cost || 0);
        case "price_desc":
          return (b.price || b.unlock_cost || 0) - (a.price || a.unlock_cost || 0);
        case "rpm_desc":
          return (asNum(sb.rpm) ?? -1) - (asNum(sa.rpm) ?? -1) || a.name.localeCompare(b.name);
        case "velocity_desc":
          return (
            (extractVelocity(sb) ?? -1) - (extractVelocity(sa) ?? -1) ||
            a.name.localeCompare(b.name)
          );
        case "speed_desc":
          return (
            (extractTopSpeed(sb) ?? -1) - (extractTopSpeed(sa) ?? -1) ||
            a.name.localeCompare(b.name)
          );
        case "name_asc":
        default:
          return a.name.localeCompare(b.name);
      }
    });
    return sorted;
  }, [visiblePool, searchQuery, category, sortBy]);

  useEffect(() => {
    if (filteredItems.length === 0) return;
    if (!selectedId || !filteredItems.some((i) => i.id === selectedId)) {
      setSelectedId(filteredItems[0].id);
    }
  }, [filteredItems, selectedId]);

  const selectedItem = useMemo(
    () => items.find((i) => i.id === selectedId) ?? filteredItems[0] ?? null,
    [items, selectedId, filteredItems]
  );

  const compareItems = useMemo(
    () =>
      compareIds
        .map((id) => items.find((i) => i.id === id))
        .filter((x): x is CatalogItem => Boolean(x)),
    [compareIds, items]
  );

  const toggleCompare = (id: string) => {
    setCompareIds((prev) => {
      if (prev.includes(id)) {
        const next = prev.filter((x) => x !== id);
        if (next.length < 2) setCompareMode(false);
        return next;
      }
      if (prev.length >= 2) {
        return [prev[1], id];
      }
      return [...prev, id];
    });
  };

  const handleSetGoal = async (item: CatalogItem) => {
    const targetCost =
      item.unlock_cost && item.unlock_cost > 0
        ? item.unlock_cost
        : item.price > 0
          ? item.price
          : 1000;
    const goal: UnlockGoal = {
      id:
        typeof crypto !== "undefined" && "randomUUID" in crypto
          ? crypto.randomUUID()
          : `goal-${Date.now()}`,
      name: item.name,
      item_id: item.id,
      category: item.category,
      slot: item.slot || null,
      target_cost: targetCost,
      unlock_role: item.unlock_role,
      unlock_level: item.unlock_level,
      is_active: true,
      created_at: new Date().toISOString(),
    };
    try {
      await api.saveGoal(goal);
      showToast(
        "success",
        `Active unlock goal set: ${item.name} (${formatCash(targetCost)})`
      );
    } catch (err) {
      showToast("error", `Failed to save goal: ${String(err)}`);
    }
  };

  const handleSetUnlockGoal = async (entry: ProgressionUnlockEntry) => {
    const targetCost = entry.cash > 0 ? entry.cash : 1000;
    const roleCap = entry.role
      ? entry.role.charAt(0).toUpperCase() + entry.role.slice(1)
      : null;
    const goal: UnlockGoal = {
      id:
        typeof crypto !== "undefined" && "randomUUID" in crypto
          ? crypto.randomUUID()
          : `goal-${Date.now()}`,
      name: entry.name,
      item_id: entry.id,
      category: entry.tab,
      slot: entry.subcategory ?? null,
      target_cost: targetCost,
      unlock_role: roleCap,
      unlock_level: entry.level > 0 ? entry.level : null,
      is_active: true,
      created_at: new Date().toISOString(),
    };
    try {
      await api.saveGoal(goal);
      showToast(
        "success",
        `Active unlock goal set: ${entry.name} (${formatCash(targetCost)})`
      );
    } catch (err) {
      showToast("error", `Failed to save goal: ${String(err)}`);
    }
  };

  return (
    <div className="h-full flex flex-col p-6 gap-4 max-w-[1600px] mx-auto">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2.5">
            <BookOpen className="h-5 w-5 text-sky-400" />
            <h1 className="font-display text-2xl font-extrabold uppercase tracking-wide text-zinc-100">
              WARDOGS Wiki &amp; Stats Compendium
            </h1>
            {catalogStatus?.game_build && (
              <span className="px-2 py-0.5 rounded-md bg-zinc-900 border border-zinc-800 text-[11px] font-mono text-zinc-400">
                {catalogStatus.game_build}
              </span>
            )}
          </div>
          <p className="text-xs text-zinc-400 mt-0.5">
            Browse weapon ballistics, attachment modifiers, vehicle specs, and your real tracked P/L record.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {toast && (
            <div
              className={`px-3 py-1.5 rounded-lg border text-xs font-medium flex items-center gap-1.5 ${
                toast.kind === "success"
                  ? "bg-emerald-500/15 border-emerald-500/35 text-emerald-300"
                  : toast.kind === "error"
                    ? "bg-rose-500/15 border-rose-500/35 text-rose-300"
                    : "bg-sky-500/15 border-sky-500/35 text-sky-300"
              }`}
            >
              {toast.kind === "success" && <Check className="h-3.5 w-3.5" />}
              <span>{toast.text}</span>
            </div>
          )}

          {/* Compare Pill */}
          <div className="flex items-center gap-1.5 rounded-lg bg-zinc-900/90 border border-zinc-800 px-2.5 py-1.5">
            <ArrowLeftRight className="h-3.5 w-3.5 text-amber-400" />
            <span className="text-xs font-mono text-zinc-300">
              Compare {compareItems.length}/2
            </span>
            {compareItems.length === 2 && (
              <button
                type="button"
                onClick={() => setCompareMode((v) => !v)}
                className={`ml-1 px-2 py-0.5 rounded text-[11px] font-semibold border transition-colors cursor-pointer ${
                  compareMode
                    ? "bg-amber-500/20 text-amber-300 border-amber-500/40"
                    : "bg-emerald-500/15 text-emerald-300 border-emerald-500/35 hover:bg-emerald-500/25"
                }`}
              >
                {compareMode ? "Single View" : "Compare Side-by-Side"}
              </button>
            )}
            {compareItems.length > 0 && (
              <button
                type="button"
                onClick={() => {
                  setCompareIds([]);
                  setCompareMode(false);
                }}
                className="ml-0.5 p-0.5 rounded text-zinc-400 hover:text-zinc-100 hover:bg-zinc-800 cursor-pointer"
                title="Clear compared items"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          <button
            type="button"
            onClick={handleSyncPatchStats}
            disabled={syncing}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-zinc-900 border border-sky-400/35 hover:border-sky-400/70 hover:bg-zinc-800 text-xs font-medium text-zinc-100 transition-colors disabled:opacity-50 cursor-pointer"
          >
            <RefreshCw className={`h-3.5 w-3.5 text-sky-400 ${syncing ? "animate-spin" : ""}`} />
            <span>{syncing ? "Syncing..." : "Sync Patch Stats"}</span>
          </button>
        </div>
      </div>

      {/* Wiki Sub-Navigation Tabs */}
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-zinc-900/75 border border-zinc-800 p-1.5">
        <div className="flex flex-wrap items-center gap-1">
          {(
            [
              { id: "items", label: "Items & Gear", icon: Package },
              { id: "ballistics", label: "Ballistics & TTK", icon: Crosshair },
              { id: "economy", label: "Cash & XP Payouts", icon: DollarSign },
              { id: "patches", label: "Patch Notes & Diffs", icon: FileDiff },
              { id: "progression", label: "Progression & Ranks", icon: Award },
            ] as const
          ).map((t) => {
            const Icon = t.icon;
            const active = subTab === t.id;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => setSubTab(t.id)}
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                  active
                    ? "bg-sky-400/18 text-sky-300 border border-sky-400/40"
                    : "text-zinc-400 hover:text-zinc-100 hover:bg-zinc-800/70 border border-transparent"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{t.label}</span>
              </button>
            );
          })}
        </div>

        <a
          href="https://metaforge.app/wardogs"
          target="_blank"
          rel="noreferrer"
          className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md text-[10px] font-mono text-zinc-400 hover:text-sky-300 transition-colors"
        >
          <span>Data by MetaForge</span>
          <ExternalLink className="h-2.5 w-2.5" />
        </a>
      </div>

      {subTab === "ballistics" && (
        <div className="flex-1 min-h-0 overflow-y-auto pr-1">
          {mfBundle?.ballistics ? (
            <BallisticsTtkPanel
              ballistics={mfBundle.ballistics}
              catalogItems={items}
            />
          ) : (
            <MetaForgeSyncPrompt
              title="Ballistics & TTK Calculator"
              syncing={syncing}
              onSync={handleSyncPatchStats}
            />
          )}
        </div>
      )}

      {subTab === "economy" && (
        <div className="flex-1 min-h-0 overflow-y-auto pr-1">
          {mfBundle?.economy ? (
            <EconomyPayoutsPanel economy={mfBundle.economy} />
          ) : (
            <MetaForgeSyncPrompt
              title="Cash & XP Payout Rules"
              syncing={syncing}
              onSync={handleSyncPatchStats}
            />
          )}
        </div>
      )}

      {subTab === "patches" && (
        <div className="flex-1 min-h-0 overflow-y-auto pr-1">
          {mfBundle?.changelog || mfBundle?.patch_notes ? (
            <PatchNotesPanel
              changelog={mfBundle.changelog}
              patchNotes={mfBundle.patch_notes}
            />
          ) : (
            <MetaForgeSyncPrompt
              title="Patch Notes & Build Diffs"
              syncing={syncing}
              onSync={handleSyncPatchStats}
            />
          )}
        </div>
      )}

      {subTab === "progression" && (
        <div className="flex-1 min-h-0 overflow-y-auto pr-1">
          {mfBundle?.progression ? (
            <ProgressionPanel
              progression={mfBundle.progression}
              onSetUnlockGoal={handleSetUnlockGoal}
            />
          ) : (
            <MetaForgeSyncPrompt
              title="Role Progression & Unlock Trees"
              syncing={syncing}
              onSync={handleSyncPatchStats}
            />
          )}
        </div>
      )}

      {subTab === "items" && (
      <>
      {/* Top Filter & Sort Bar */}
      <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-3 space-y-2.5">
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="relative flex-1 min-w-[240px]">
            <Search className="h-4 w-4 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search weapons, attachments, ammo, armor, vehicles..."
              className="w-full pl-9 pr-8 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-sm text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-sky-400/60"
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => setSearchQuery("")}
                className="absolute right-2.5 top-1/2 -translate-y-1/2 text-zinc-500 hover:text-zinc-200 cursor-pointer"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          <div className="flex items-center gap-2">
            <span className="text-[11px] font-mono uppercase tracking-wider text-zinc-500">
              Sort
            </span>
            <select
              value={sortBy}
              onChange={(e) => setSortBy(e.target.value as SortOption)}
              className="rounded-lg bg-zinc-950 border border-zinc-800 px-3 py-2 text-xs text-zinc-200 focus:outline-none focus:border-emerald-500/50 cursor-pointer"
            >
              <option value="name_asc">Name A-Z</option>
              <option value="price_asc">Price Low-High</option>
              <option value="price_desc">Price High-Low</option>
              <option value="rpm_desc">RPM High-Low</option>
              <option value="velocity_desc">Velocity High-Low</option>
              <option value="speed_desc">Top Speed High-Low</option>
            </select>
          </div>

          {hasWikiMetadata && unverifiedCount > 0 && (
            <button
              type="button"
              onClick={() => setShowUnverified((v) => !v)}
              title="Toggle unreleased or datamined items not listed on wardogs.wiki"
              className={`inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
                showUnverified
                  ? "bg-amber-500/15 text-amber-300 border-amber-500/40 hover:bg-amber-500/25"
                  : "bg-zinc-950 text-zinc-300 border-zinc-800 hover:border-zinc-700 hover:text-zinc-100"
              }`}
            >
              {showUnverified ? (
                <AlertTriangle className="h-3.5 w-3.5 text-amber-400" />
              ) : (
                <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
              )}
              <span>
                {showUnverified
                  ? `Showing Unverified (+${unverifiedCount})`
                  : `Include Unverified (${unverifiedCount})`}
              </span>
            </button>
          )}
        </div>

        {!loading && items.length > 0 && !hasWikiMetadata && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-sky-500/10 border border-sky-500/25 px-3 py-2 text-xs text-sky-200/90">
            <span>
              Your local catalog hasn&apos;t been cross-referenced with{" "}
              <span className="font-mono text-sky-300">wardogs.wiki</span> yet. Click{" "}
              <span className="font-semibold text-zinc-100">Sync Patch Stats</span> to filter out unreleased/datamined items.
            </span>
            <button
              type="button"
              onClick={handleSyncPatchStats}
              disabled={syncing}
              className="shrink-0 px-2.5 py-1 rounded-md bg-sky-500/20 hover:bg-sky-500/30 border border-sky-500/40 text-[11px] font-semibold text-sky-200 transition-colors disabled:opacity-50 cursor-pointer"
            >
              {syncing ? "Syncing..." : "Sync Now"}
            </button>
          </div>
        )}

        <div className="flex flex-wrap items-center gap-1.5">
          {CATEGORIES.map((cat) => {
            const active = category === cat.id;
            const count = categoryCounts[cat.id] ?? 0;
            return (
              <button
                key={cat.id}
                type="button"
                onClick={() => setCategory(cat.id)}
                className={`px-2.5 py-1 rounded-lg text-xs font-medium border transition-colors cursor-pointer flex items-center gap-1.5 ${
                  active
                    ? "bg-sky-400/15 text-sky-300 border-sky-400/45"
                    : "bg-zinc-950/70 text-zinc-400 border-zinc-800 hover:text-zinc-200 hover:border-zinc-700"
                }`}
              >
                <span>{cat.label}</span>
                <span className="text-[10px] font-mono tabular-nums opacity-70">
                  {count}
                </span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Main Split Pane */}
      <div className="flex-1 min-h-0 grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* Left List Pane */}
        <div className="lg:col-span-4 xl:col-span-4 rounded-xl bg-zinc-900/85 border border-zinc-800 flex flex-col min-h-[380px] overflow-hidden">
          <div className="px-3.5 py-2.5 border-b border-zinc-800/80 flex items-center justify-between text-xs">
            <span className="font-mono uppercase tracking-wider text-zinc-400">
              Catalog ({filteredItems.length})
            </span>
            {compareItems.length > 0 && (
              <span className="text-[11px] text-amber-400 font-mono">
                {compareItems.map((i) => i.name).join(" vs ")}
              </span>
            )}
          </div>

          <div className="flex-1 overflow-y-auto divide-y divide-zinc-800/60">
            {loading ? (
              <div className="p-8 text-center text-xs text-zinc-500">
                Loading WARDOGS catalog...
              </div>
            ) : filteredItems.length === 0 ? (
              <div className="p-8 text-center space-y-2">
                <div className="text-sm font-medium text-zinc-300">
                  No matching items
                </div>
                <div className="text-xs text-zinc-500">
                  Try clearing your search or syncing latest patch stats.
                </div>
              </div>
            ) : (
              filteredItems.map((item) => {
                const isSelected = !compareMode && selectedItem?.id === item.id;
                const isPinned = compareIds.includes(item.id);
                const keyStat = getKeyStatPill(item);
                const displayPrice =
                  item.price > 0
                    ? formatCash(item.price)
                    : item.unlock_cost && item.unlock_cost > 0
                      ? `Unlock ${formatCash(item.unlock_cost)}`
                      : "N/A";
                const unlockHint =
                  item.price > 0 && item.unlock_cost && item.unlock_cost > 0
                    ? `Unlock ${formatCash(item.unlock_cost)}`
                    : item.slot || null;

                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => {
                      setSelectedId(item.id);
                      if (compareMode) setCompareMode(false);
                    }}
                    className={`w-full text-left px-3 py-2.5 flex items-center gap-3 transition-colors cursor-pointer ${
                      isSelected
                        ? "bg-sky-400/12 border-l-2 border-l-sky-400"
                        : "hover:bg-zinc-800/50 border-l-2 border-l-transparent"
                    }`}
                  >
                    <ItemIcon
                      size="md"
                      itemId={item.id}
                      iconPath={item.icon_path}
                      name={item.name}
                      category={item.category}
                      slot={item.slot}
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5">
                        <span className="text-sm font-semibold text-zinc-100 truncate">
                          {item.name}
                        </span>
                        {isPinned && (
                          <span className="shrink-0 px-1.5 py-px rounded text-[9px] font-mono font-bold uppercase bg-amber-500/20 text-amber-300 border border-amber-500/40">
                            VS
                          </span>
                        )}
                      </div>
                      <div className="flex items-center gap-1.5 mt-1 flex-wrap">
                        <CategoryBadge category={item.category} />
                        {showUnverified &&
                          hasWikiMetadata &&
                          getStats(item).wikiVerified !== true && (
                            <span className="px-1.5 py-0.5 rounded bg-amber-500/15 border border-amber-500/35 text-[9px] font-mono uppercase text-amber-300">
                              Unverified
                            </span>
                          )}
                        {keyStat && (
                          <span className="px-1.5 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-[10px] font-mono tabular-nums text-zinc-300">
                            {keyStat}
                          </span>
                        )}
                      </div>
                    </div>
                    <div className="text-right shrink-0">
                      <div className="text-xs font-mono font-semibold tabular-nums text-zinc-200">
                        {displayPrice}
                      </div>
                      {unlockHint && (
                        <div className="text-[10px] text-zinc-500 mt-0.5">
                          {unlockHint}
                        </div>
                      )}
                    </div>
                  </button>
                );
              })
            )}
          </div>
        </div>

        {/* Right Detail / Compare Pane */}
        <div className="lg:col-span-8 xl:col-span-8 rounded-xl bg-zinc-900/85 border border-zinc-800 overflow-y-auto p-5">
          {compareMode && compareItems.length === 2 ? (
            <SideBySideCompare
              itemA={compareItems[0]}
              itemB={compareItems[1]}
              analytics={analytics}
              onClose={() => setCompareMode(false)}
              onRemove={(id) => toggleCompare(id)}
            />
          ) : selectedItem ? (
            <SingleItemDetail
              item={selectedItem}
              analytics={analytics}
              isPinned={compareIds.includes(selectedItem.id)}
              onToggleCompare={() => toggleCompare(selectedItem.id)}
              onSetGoal={() => handleSetGoal(selectedItem)}
            />
          ) : (
            <div className="h-full flex flex-col items-center justify-center text-center py-16 text-zinc-500">
              <BookOpen className="h-10 w-10 mb-3 opacity-30" />
              <div className="text-sm font-medium text-zinc-300">
                Select an item from the catalog
              </div>
              <div className="text-xs mt-1">
                Inspect weapon ballistics, damage falloff, modifiers, and personal P/L.
              </div>
            </div>
          )}
        </div>
      </div>
      </>
      )}
    </div>
  );
}

function MetaForgeSyncPrompt({
  title,
  syncing,
  onSync,
}: {
  title: string;
  syncing: boolean;
  onSync: () => void;
}) {
  return (
    <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-8 text-center space-y-3">
      <div className="text-sm font-semibold text-zinc-100">{title}</div>
      <p className="text-xs text-zinc-400 max-w-md mx-auto">
        Click <span className="text-zinc-200 font-medium">Sync Patch Stats</span> to fetch and
        cache the latest WARDOGS data from{" "}
        <a
          href="https://metaforge.app/wardogs"
          target="_blank"
          rel="noreferrer"
          className="text-sky-400 hover:underline"
        >
          MetaForge
        </a>{" "}
        locally in SQLite.
      </p>
      <button
        type="button"
        disabled={syncing}
        onClick={onSync}
        className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-sky-400/15 hover:bg-sky-400/25 border border-sky-400/40 text-xs font-semibold text-sky-300 transition-colors disabled:opacity-50 cursor-pointer"
      >
        <RefreshCw className={`h-3.5 w-3.5 ${syncing ? "animate-spin" : ""}`} />
        <span>{syncing ? "Syncing..." : "Sync Patch & MetaForge Data"}</span>
      </button>
    </div>
  );
}

function SingleItemDetail({
  item,
  analytics,
  isPinned,
  onToggleCompare,
  onSetGoal,
}: {
  item: CatalogItem;
  analytics: AnalyticsReport | null;
  isPinned: boolean;
  onToggleCompare: () => void;
  onSetGoal: () => void;
}) {
  const stats = getStats(item);
  const description = asStr(stats.description);
  const weight = extractWeight(stats);
  const gridSize = extractGridSize(stats);
  const cat = item.category.toLowerCase();
  const wikiVerified = stats.wikiVerified === true;
  const wikiUnverified = stats.wikiVerified === false;
  const wikiUrl = asStr(stats.wikiUrl);
  const metaforgeSlug = asStr(stats.metaforgeSlug);
  const flavor = asStr(stats.flavor);
  const limitedGearBanned = stats.limitedGearBanned === true;
  const unlockTotalXp = asNum(stats.unlockTotalXp);
  const multiUnlocks = Array.isArray(stats.unlocks)
    ? (stats.unlocks as { role?: string; level?: number; cash?: number }[])
    : [];

  const { itemStat, vehicleStat } = findPersonalRecord(item, analytics);

  return (
    <div className="space-y-5">
      {/* Hero Header */}
      <div className="flex flex-wrap items-start justify-between gap-4 pb-4 border-b border-zinc-800/80">
        <div className="flex items-start gap-4 min-w-0 flex-1">
          <ItemIcon
            size="lg"
            itemId={item.id}
            iconPath={item.icon_path}
            name={item.name}
            category={item.category}
            slot={item.slot}
          />
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-xl font-bold text-zinc-100 tracking-tight">
                {item.name}
              </h2>
              <CategoryBadge category={item.category} />
              {item.slot && (
                <span className="px-2 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-[10px] font-mono uppercase tracking-wider text-zinc-400">
                  {item.slot}
                </span>
              )}
              {wikiVerified && (
                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/35 text-[10px] font-mono font-semibold text-emerald-300">
                  <ShieldCheck className="h-3 w-3" />
                  Verified on wardogs.wiki
                </span>
              )}
              {wikiUnverified && (
                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-amber-500/15 border border-amber-500/35 text-[10px] font-mono font-semibold text-amber-300">
                  <AlertTriangle className="h-3 w-3" />
                  Unverified / Datamined
                </span>
              )}
              {wikiUrl && (
                <a
                  href={wikiUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-zinc-950 hover:bg-zinc-800 border border-zinc-700 hover:border-emerald-500/40 text-[10px] font-mono text-zinc-300 hover:text-emerald-300 transition-colors"
                >
                  <span>wardogs.wiki</span>
                  <ExternalLink className="h-2.5 w-2.5" />
                </a>
              )}
              {metaforgeSlug && (
                <a
                  href={`https://metaforge.app/wardogs/database/item/${metaforgeSlug}`}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-zinc-950 hover:bg-zinc-800 border border-zinc-700 hover:border-sky-400/45 text-[10px] font-mono text-zinc-300 hover:text-sky-300 transition-colors"
                >
                  <span>MetaForge</span>
                  <ExternalLink className="h-2.5 w-2.5" />
                </a>
              )}
              {limitedGearBanned && (
                <span className="inline-flex items-center px-2 py-0.5 rounded bg-rose-500/15 border border-rose-500/35 text-[10px] font-mono font-semibold text-rose-300">
                  Limited Gear Banned
                </span>
              )}
            </div>
            {item.subtitle && (
              <div className="text-xs text-zinc-400 mt-0.5">{item.subtitle}</div>
            )}
            {flavor && (
              <p className="text-[11px] italic text-zinc-400 mt-1.5 leading-relaxed max-w-2xl">
                "{flavor}"
              </p>
            )}
            {description && (
              <p className="text-xs text-zinc-300/90 mt-1.5 leading-relaxed max-w-2xl whitespace-pre-line">
                {description}
              </p>
            )}
          </div>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={onSetGoal}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/35 text-xs font-semibold text-emerald-300 transition-colors cursor-pointer"
          >
            <Target className="h-3.5 w-3.5" />
            <span>Set Goal</span>
          </button>
          <button
            type="button"
            onClick={onToggleCompare}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg border text-xs font-semibold transition-colors cursor-pointer ${
              isPinned
                ? "bg-amber-500/20 text-amber-300 border-amber-500/40 hover:bg-amber-500/30"
                : "bg-zinc-950 text-zinc-300 border-zinc-700 hover:border-amber-500/40 hover:text-amber-300"
            }`}
          >
            <ArrowLeftRight className="h-3.5 w-3.5" />
            <span>{isPinned ? "Pinned to Compare" : "+ Compare"}</span>
          </button>
        </div>
      </div>

      {/* Economy & Logistics Meta Strip */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
        <StatTile
          label="Vendor Price"
          value={item.price > 0 ? formatCash(item.price) : "N/A"}
          accent={item.price > 0 ? "text-amber-300" : "text-zinc-400"}
        />
        <StatTile
          label="Unlock Req"
          value={
            item.unlock_role || item.unlock_level
              ? `${item.unlock_role ?? "Rank"}${item.unlock_level ? ` Lv.${item.unlock_level}` : ""}`
              : "None"
          }
          sub={
            [
              item.unlock_cost && item.unlock_cost > 0
                ? `Unlock: ${formatCash(item.unlock_cost)}`
                : null,
              unlockTotalXp && unlockTotalXp > 0
                ? `${unlockTotalXp.toLocaleString()} XP`
                : null,
            ]
              .filter(Boolean)
              .join(" · ") || undefined
          }
        />
        <StatTile
          label="Weight"
          value={weight !== null ? `${Number(weight.toFixed(2))} kg` : "—"}
        />
        <StatTile
          label="Grid Size"
          value={gridSize ?? "—"}
          sub={item.tags.length > 0 ? item.tags.slice(0, 2).join(" · ") : undefined}
        />
      </div>

      {/* Multi-Role Unlock Tracks (from MetaForge) */}
      {multiUnlocks.length > 1 && (
        <div className="rounded-lg bg-zinc-950/60 border border-zinc-800/80 px-3 py-2 flex flex-wrap items-center gap-1.5">
          <span className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mr-1">
            Unlock Tracks:
          </span>
          {multiUnlocks.map((u, i) => (
            <span
              key={`${u.role}-${u.level}-${i}`}
              className="px-2 py-0.5 rounded bg-zinc-900 border border-zinc-800 text-[10px] font-mono text-zinc-300"
            >
              {u.role} Lv.{u.level}
            </span>
          ))}
        </div>
      )}

      {/* Category-Specific Stat Panel */}
      {cat === "weapon" && <WeaponStatsPanel stats={stats} />}
      {cat === "attachment" && <AttachmentStatsPanel stats={stats} />}
      {cat === "ammo" && <AmmoStatsPanel stats={stats} />}
      {cat === "armor" && <ArmorStatsPanel stats={stats} />}
      {cat === "vehicle" && <VehicleStatsPanel stats={stats} />}
      {!["weapon", "attachment", "ammo", "armor", "vehicle"].includes(cat) && (
        <GenericStatsPanel stats={stats} />
      )}

      {/* Your Personal Tracked Record */}
      <div className="rounded-xl bg-zinc-950/70 border border-zinc-800/90 p-4 space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Activity className="h-4 w-4 text-emerald-400" />
            <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
              Your Personal Tracked Record
            </h3>
          </div>
          {vehicleStat && (
            <span className="px-2 py-0.5 rounded border text-[10px] font-mono font-semibold bg-sky-500/15 text-sky-300 border-sky-500/35">
              {vehicleStat.verdict}
            </span>
          )}
        </div>

        {vehicleStat ? (
          <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5">
            <StatTile label="Sorties" value={String(vehicleStat.sorties)} />
            <StatTile
              label="Net P/L"
              value={formatCash(vehicleStat.net_profit, true)}
              accent={
                vehicleStat.net_profit > 0
                  ? "text-emerald-400"
                  : vehicleStat.net_profit < 0
                    ? "text-rose-400"
                    : "text-zinc-200"
              }
            />
            <StatTile
              label="Avg / Sortie"
              value={formatCash(vehicleStat.avg_profit_per_sortie, true)}
              accent={
                vehicleStat.avg_profit_per_sortie >= 0
                  ? "text-emerald-300"
                  : "text-rose-300"
              }
            />
            <StatTile
              label="ROI %"
              value={`${vehicleStat.roi_pct >= 0 ? "+" : ""}${vehicleStat.roi_pct.toFixed(1)}%`}
              accent={vehicleStat.roi_pct >= 0 ? "text-emerald-400" : "text-rose-400"}
            />
            <StatTile
              label="Break-Even %"
              value={`${vehicleStat.break_even_rate_pct.toFixed(0)}%`}
              sub={`Upkeep ${formatCash(vehicleStat.upkeep_burn_per_min)}/m`}
            />
          </div>
        ) : itemStat ? (
          <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5">
            <StatTile
              label="Lives"
              value={String(itemStat.lives)}
              sub={`Avg ${formatDuration(itemStat.avg_survival_sec)}`}
            />
            <StatTile
              label="Net P/L"
              value={formatCash(itemStat.net_profit, true)}
              accent={
                itemStat.net_profit > 0
                  ? "text-emerald-400"
                  : itemStat.net_profit < 0
                    ? "text-rose-400"
                    : "text-zinc-200"
              }
            />
            <StatTile
              label="Avg / Life"
              value={formatCash(itemStat.avg_profit_per_life, true)}
              accent={
                itemStat.avg_profit_per_life >= 0
                  ? "text-emerald-300"
                  : "text-rose-300"
              }
            />
            <StatTile
              label="ROI %"
              value={`${itemStat.roi_pct >= 0 ? "+" : ""}${itemStat.roi_pct.toFixed(1)}%`}
              accent={itemStat.roi_pct >= 0 ? "text-emerald-400" : "text-rose-400"}
            />
            <StatTile
              label="Break-Even %"
              value={`${itemStat.break_even_rate_pct.toFixed(0)}%`}
              sub={`${itemStat.confidence} confidence`}
            />
          </div>
        ) : (
          <div className="text-xs text-zinc-500 py-2">
            No tracked lives or sorties using <span className="text-zinc-300">{item.name}</span> yet. Deploy with it during a Live Session to track its personal ROI.
          </div>
        )}
      </div>
    </div>
  );
}

function WeaponStatsPanel({ stats }: { stats: AnyStats }) {
  const rpm = asNum(stats.rpm);
  const muzzleVelocity = extractVelocity(stats);
  const effectiveRange = asNum(stats.effectiveRange);
  const adsTime = asNum(stats.adsTime ?? stats.aimTime);
  const accuracy = asNum(stats.accuracy);
  const suppression = asNum(stats.suppression);
  const fireModes = asStrArray(stats.fireModes);
  const calibers = asStrArray(stats.calibers);
  const falloff = extractDamageFalloff(stats);

  return (
    <div className="space-y-4">
      <div className="flex items-center gap-2">
        <Crosshair className="h-4 w-4 text-amber-400" />
        <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
          Weapon Ballistics &amp; Handling
        </h3>
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
        <StatTile
          label="Fire Rate"
          value={rpm !== null ? `${Math.round(rpm)} RPM` : "—"}
          accent="text-amber-300"
        />
        <StatTile
          label="Muzzle Velocity"
          value={muzzleVelocity !== null ? `${Math.round(muzzleVelocity)} m/s` : "—"}
        />
        <StatTile
          label="Effective Range"
          value={effectiveRange !== null ? `${Math.round(effectiveRange)} m` : "—"}
        />
        <StatTile
          label="ADS Time"
          value={adsTime !== null ? `${Number(adsTime.toFixed(2))} s` : "—"}
        />
        <StatTile
          label="Accuracy"
          value={accuracy !== null ? `${Number(accuracy.toFixed(2))}` : "—"}
        />
        <StatTile
          label="Suppression"
          value={suppression !== null ? `${Number(suppression.toFixed(2))}` : "—"}
        />
      </div>

      {(fireModes.length > 0 || calibers.length > 0) && (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          {fireModes.length > 0 && (
            <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 p-3">
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1.5">
                Fire Modes
              </div>
              <div className="flex flex-wrap gap-1.5">
                {fireModes.map((fm) => (
                  <span
                    key={fm}
                    className="px-2 py-0.5 rounded bg-amber-500/12 border border-amber-500/30 text-[11px] font-mono text-amber-300"
                  >
                    {fm}
                  </span>
                ))}
              </div>
            </div>
          )}

          {calibers.length > 0 && (
            <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 p-3">
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1.5">
                Compatible Calibers
              </div>
              <div className="flex flex-wrap gap-1.5">
                {calibers.map((cal) => (
                  <span
                    key={cal}
                    className="px-2 py-0.5 rounded bg-yellow-500/12 border border-yellow-500/30 text-[11px] font-mono text-yellow-300"
                  >
                    {cal}
                  </span>
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {falloff.length >= 2 && (
        <div className="rounded-xl bg-zinc-950/75 border border-zinc-800/80 p-4 space-y-2">
          <div className="flex items-center justify-between">
            <div className="text-[11px] font-mono uppercase tracking-wider text-zinc-300">
              Damage Falloff Curve
            </div>
            <span className="text-[10px] font-mono text-zinc-500">
              Distance (m) vs Damage Multiplier (%)
            </span>
          </div>
          <div className="h-48 w-full">
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart data={falloff} margin={{ top: 8, right: 12, left: -12, bottom: 0 }}>
                <defs>
                  <linearGradient id="falloffGrad" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="#f59e0b" stopOpacity={0.35} />
                    <stop offset="95%" stopColor="#f59e0b" stopOpacity={0.02} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke="#27272a" />
                <XAxis
                  dataKey="distance"
                  tick={{ fill: "#a1a1aa", fontSize: 11 }}
                  tickFormatter={(v) => `${v}m`}
                  stroke="#3f3f46"
                />
                <YAxis
                  domain={[0, 100]}
                  tick={{ fill: "#a1a1aa", fontSize: 11 }}
                  tickFormatter={(v) => `${v}%`}
                  stroke="#3f3f46"
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: "#09090b",
                    borderColor: "#3f3f46",
                    borderRadius: "8px",
                    fontSize: "12px",
                  }}
                  formatter={(value: unknown) => [`${value}%`, "Damage"]}
                  labelFormatter={(label) => `Range: ${label} m`}
                />
                <Area
                  type="monotone"
                  dataKey="pct"
                  stroke="#f59e0b"
                  strokeWidth={2}
                  fill="url(#falloffGrad)"
                  dot={{ r: 3, fill: "#fbbf24", stroke: "#09090b" }}
                />
              </AreaChart>
            </ResponsiveContainer>
          </div>
        </div>
      )}

      {Array.isArray(stats.recoilPattern) && stats.recoilPattern.length >= 2 && (
        <div className="rounded-xl bg-zinc-950/75 border border-zinc-800/80 p-3.5 space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-mono uppercase tracking-wider text-zinc-400">
              Recoil Pattern ({stats.recoilPattern.length} shots)
            </span>
            <span className="text-[10px] font-mono text-zinc-500">
              <span className="text-emerald-400">●</span> Start ·{" "}
              <span className="text-rose-400">●</span> End
            </span>
          </div>
          <RecoilPatternSvg
            points={stats.recoilPattern}
            className="w-full h-44"
            randomDeviation={asNum(stats.randomDeviation) ?? 15}
            accuracyMoa={asNum(stats.accuracy) ?? asNum(stats.accuracyMoa) ?? 1.5}
          />
        </div>
      )}
    </div>
  );
}

function AttachmentStatsPanel({ stats }: { stats: AnyStats }) {
  const weaponMods = parseModifiers(stats.modifiers);
  const charMods = parseModifiers(stats.characterModifiers);
  const fits = asStrArray(stats.fits);
  const effects = Array.isArray(stats.effects)
    ? (stats.effects as { label?: string; magnitude?: number; benefit?: boolean }[])
    : [];

  return (
    <div className="space-y-4">
      <div className="flex items-center gap-2">
        <Wrench className="h-4 w-4 text-violet-400" />
        <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
          Attachment Modifiers
        </h3>
      </div>

      {effects.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {effects.map((ef, idx) => (
            <span
              key={`${ef.label}-${idx}`}
              className={`px-2 py-0.5 rounded text-[11px] font-mono border ${
                ef.benefit
                  ? "bg-emerald-500/12 text-emerald-300 border-emerald-500/30"
                  : "bg-rose-500/12 text-rose-300 border-rose-500/30"
              }`}
            >
              {ef.benefit ? "+" : "−"}
              {ef.magnitude ? "·".repeat(Math.min(3, ef.magnitude)) + " " : " "}
              {ef.label}
            </span>
          ))}
        </div>
      )}

      {weaponMods.length === 0 && charMods.length === 0 ? (
        <div className="rounded-lg bg-zinc-950/60 border border-zinc-800/80 p-4 text-xs text-zinc-500">
          No modifier data synced for this attachment yet. Click{" "}
          <span className="text-zinc-300 font-medium">Sync Patch Stats</span> to pull latest
          attachment stats from MetaForge.
        </div>
      ) : (
        <div className="space-y-4">
          <ModifierList title="Weapon Modifiers" modifiers={weaponMods} />
          <ModifierList title="Character Modifiers" modifiers={charMods} />
        </div>
      )}

      {fits.length > 0 && (
        <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 p-3">
          <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1.5">
            Compatible Weapons ({fits.length})
          </div>
          <div className="flex flex-wrap gap-1.5">
            {fits.map((slug) => (
              <span
                key={slug}
                className="px-2 py-0.5 rounded bg-zinc-900 border border-zinc-800 text-[11px] font-mono text-zinc-300 uppercase"
              >
                {slug.replace(/-/g, " ")}
              </span>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

function AmmoStatsPanel({ stats }: { stats: AnyStats }) {
  const damage = asNum(stats.damage);
  const damageType = asStr(stats.damageType);
  const typicalSpeed = extractVelocity(stats);
  const diameter = asNum(stats.diameter);
  const length = asNum(stats.length);
  const mass = asNum(stats.mass ?? stats.weight);
  const penetration = asNum(stats.penetration ?? stats.armorPenetration);
  const ricochet = asNum(stats.ricochet ?? stats.ricochetChance ?? stats.ricochetAngle);
  const explosiveRadius = asNum(stats.explosiveRadius);
  const effectiveRadius = asNum(stats.effectiveRadius);
  const bluntDamage = asNum(stats.bluntDamage);

  return (
    <div className="space-y-4">
      <div className="flex items-center gap-2">
        <Flame className="h-4 w-4 text-yellow-400" />
        <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
          Ammo &amp; Ballistics
        </h3>
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
        <StatTile
          label="Damage"
          value={damage !== null ? `${Number(damage.toFixed(1))}` : "—"}
          sub={damageType ?? undefined}
          accent="text-yellow-300"
        />
        <StatTile
          label="Typical Speed"
          value={typicalSpeed !== null ? `${Math.round(typicalSpeed)} m/s` : "—"}
        />
        <StatTile
          label="Dimensions"
          value={
            diameter !== null && length !== null
              ? `${Number(diameter.toFixed(2))} × ${Number(length.toFixed(2))} mm`
              : diameter !== null
                ? `${Number(diameter.toFixed(2))} mm`
                : "—"
          }
        />
        <StatTile
          label="Mass"
          value={mass !== null ? `${Number(mass.toFixed(4))} kg` : "—"}
        />
        <StatTile
          label="Penetration / Ricochet"
          value={
            penetration !== null || ricochet !== null
              ? `${penetration !== null ? penetration : "—"} / ${ricochet !== null ? ricochet : "—"}`
              : "—"
          }
        />
        <StatTile
          label="Blast / Blunt"
          value={
            explosiveRadius !== null
              ? `${explosiveRadius}m blast`
              : bluntDamage !== null
                ? `${bluntDamage} blunt`
                : "—"
          }
          sub={
            effectiveRadius !== null
              ? `Effective radius: ${effectiveRadius}m`
              : undefined
          }
        />
      </div>
    </div>
  );
}

function ArmorStatsPanel({ stats }: { stats: AnyStats }) {
  const durability = asNum(stats.durability ?? stats.maxDurability ?? stats.armorPoints);
  const covered = asStrArray(stats.coveredLocations);
  const mods = parseModifiers(stats.modifiers);

  return (
    <div className="space-y-4">
      <div className="flex items-center gap-2">
        <Shield className="h-4 w-4 text-indigo-400" />
        <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
          Armor Protection
        </h3>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
        <StatTile
          label="Durability"
          value={durability !== null ? `${Math.round(durability)}` : "—"}
          accent="text-indigo-300"
        />
        <div className="sm:col-span-2 rounded-lg bg-zinc-950/75 border border-zinc-800/80 px-3 py-2.5">
          <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1.5">
            Covered Locations
          </div>
          {covered.length > 0 ? (
            <div className="flex flex-wrap gap-1.5">
              {covered.map((loc) => (
                <span
                  key={loc}
                  className="px-2 py-0.5 rounded bg-indigo-500/15 border border-indigo-500/35 text-[11px] font-mono text-indigo-300"
                >
                  {humanizeAttribute(loc)}
                </span>
              ))}
            </div>
          ) : (
            <span className="text-xs text-zinc-500">—</span>
          )}
        </div>
      </div>

      <ModifierList title="Armor Modifiers" modifiers={mods} />
    </div>
  );
}

function VehicleStatsPanel({ stats }: { stats: AnyStats }) {
  const topSpeed = extractTopSpeed(stats);
  const seats = asNum(stats.seats);
  const healthMax =
    asNum(stats.health) ??
    (stats.health && typeof stats.health === "object"
      ? asNum(stats.health.max ?? stats.health.total)
      : null);
  const healthCrit =
    asNum(stats.criticalHealth) ??
    (stats.health && typeof stats.health === "object"
      ? asNum(stats.health.critical)
      : null);
  const maxFuel = asNum(stats.maxFuel ?? stats.fuelCapacity);
  const fuelEconomy = asNum(stats.fuelEconomy);
  const mass = asNum(stats.mass ?? stats.weight);
  const countermeasures =
    typeof stats.countermeasures === "boolean"
      ? stats.countermeasures
        ? "Equipped"
        : "None"
      : asNum(stats.countermeasures) !== null
        ? `${stats.countermeasures} charges`
        : asStr(stats.countermeasures) ??
          (Array.isArray(stats.countermeasures) && stats.countermeasures.length > 0
            ? asStrArray(stats.countermeasures).join(", ")
            : null);
  const armaments = asStrArray(stats.weapons ?? stats.armaments);

  return (
    <div className="space-y-4">
      <div className="flex items-center gap-2">
        <Truck className="h-4 w-4 text-sky-400" />
        <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
          Vehicle Specifications
        </h3>
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
        <StatTile
          label="Top Speed"
          value={topSpeed !== null ? `${Math.round(topSpeed)} km/h` : "—"}
          accent="text-sky-300"
        />
        <StatTile
          label="Seats"
          value={seats !== null ? `${seats}` : "—"}
        />
        <StatTile
          label="Health / Critical"
          value={
            healthMax !== null
              ? `${Math.round(healthMax)}${healthCrit !== null ? ` / ${Math.round(healthCrit)}` : ""}`
              : "—"
          }
        />
        <StatTile
          label="Max Fuel"
          value={maxFuel !== null ? `${Math.round(maxFuel)} L` : "—"}
        />
        <StatTile
          label="Fuel Economy"
          value={fuelEconomy !== null ? `${Number(fuelEconomy.toFixed(2))} km/L` : "—"}
        />
        <StatTile
          label="Mass"
          value={mass !== null ? `${Math.round(mass).toLocaleString()} kg` : "—"}
        />
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 p-3">
          <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1">
            Countermeasures
          </div>
          <div className="text-xs font-mono text-zinc-200">
            {countermeasures ?? "None"}
          </div>
        </div>

        <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 p-3">
          <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1.5">
            Armaments
          </div>
          {armaments.length > 0 ? (
            <div className="flex flex-wrap gap-1.5">
              {armaments.map((arm, idx) => (
                <span
                  key={`${arm}-${idx}`}
                  className="px-2 py-0.5 rounded bg-sky-500/15 border border-sky-500/35 text-[11px] font-mono text-sky-300"
                >
                  {arm}
                </span>
              ))}
            </div>
          ) : (
            <span className="text-xs text-zinc-500">Unarmed / Transport</span>
          )}
        </div>
      </div>

      {/* MetaForge Vehicle Components & Damage Protection */}
      {(Array.isArray(stats.components) && stats.components.length > 0) ||
      (Array.isArray(stats.protection) && stats.protection.length > 0) ? (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          {Array.isArray(stats.components) && stats.components.length > 0 && (
            <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 p-3">
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1.5">
                Damageable Components
              </div>
              <div className="flex flex-wrap gap-1.5">
                {asStrArray(stats.components).map((comp) => (
                  <span
                    key={comp}
                    className="px-2 py-0.5 rounded bg-zinc-900 border border-zinc-800 text-[10px] font-mono text-zinc-300"
                  >
                    {comp}
                  </span>
                ))}
              </div>
            </div>
          )}

          {Array.isArray(stats.protection) && stats.protection.length > 0 && (
            <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 p-3">
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1.5">
                Ballistic Protection
              </div>
              <div className="space-y-1">
                {(stats.protection as { sources?: string[]; percent?: number }[]).map((p, i) => (
                  <div
                    key={i}
                    className="flex items-center justify-between text-[11px] font-mono"
                  >
                    <span className="text-zinc-300">
                      {(p.sources ?? []).join(", ")}
                    </span>
                    <span className="text-emerald-400 font-semibold">
                      {p.percent ?? 0}% dmg
                    </span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      ) : null}
    </div>
  );
}

function GenericStatsPanel({ stats }: { stats: AnyStats }) {
  const entries = Object.entries(stats).filter(
    ([k, v]) =>
      k !== "description" &&
      k !== "wikiVerified" &&
      k !== "wikiTitle" &&
      k !== "wikiUrl" &&
      v !== null &&
      v !== undefined &&
      (typeof v === "number" || typeof v === "string" || typeof v === "boolean")
  );
  if (entries.length === 0) return null;

  return (
    <div className="space-y-3">
      <div className="flex items-center gap-2">
        <Package className="h-4 w-4 text-teal-400" />
        <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
          Item Properties
        </h3>
      </div>
      <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
        {entries.slice(0, 9).map(([k, v]) => (
          <StatTile
            key={k}
            label={humanizeAttribute(k)}
            value={typeof v === "boolean" ? (v ? "Yes" : "No") : String(v)}
          />
        ))}
      </div>
    </div>
  );
}

interface CompareRowSpec {
  label: string;
  valA: number | null;
  valB: number | null;
  format: (v: number) => string;
  higherIsBetter: boolean;
  alwaysShow?: boolean;
}

function SideBySideCompare({
  itemA,
  itemB,
  analytics,
  onClose,
  onRemove,
}: {
  itemA: CatalogItem;
  itemB: CatalogItem;
  analytics: AnalyticsReport | null;
  onClose: () => void;
  onRemove: (id: string) => void;
}) {
  const sA = getStats(itemA);
  const sB = getStats(itemB);
  const recA = findPersonalRecord(itemA, analytics);
  const recB = findPersonalRecord(itemB, analytics);

  const netA = recA.vehicleStat?.net_profit ?? recA.itemStat?.net_profit ?? null;
  const netB = recB.vehicleStat?.net_profit ?? recB.itemStat?.net_profit ?? null;
  const roiA = recA.vehicleStat?.roi_pct ?? recA.itemStat?.roi_pct ?? null;
  const roiB = recB.vehicleStat?.roi_pct ?? recB.itemStat?.roi_pct ?? null;
  const livesA = recA.vehicleStat?.sorties ?? recA.itemStat?.lives ?? null;
  const livesB = recB.vehicleStat?.sorties ?? recB.itemStat?.lives ?? null;

  const allRows: CompareRowSpec[] = [
    {
      label: "Vendor Price",
      valA: itemA.price > 0 ? itemA.price : null,
      valB: itemB.price > 0 ? itemB.price : null,
      format: (v) => formatCash(v),
      higherIsBetter: false,
      alwaysShow: true,
    },
    {
      label: "Unlock Cost",
      valA: itemA.unlock_cost ?? null,
      valB: itemB.unlock_cost ?? null,
      format: (v) => formatCash(v),
      higherIsBetter: false,
    },
    {
      label: "Fire Rate (RPM)",
      valA: asNum(sA.rpm),
      valB: asNum(sB.rpm),
      format: (v) => `${Math.round(v)} RPM`,
      higherIsBetter: true,
    },
    {
      label: "Muzzle Velocity",
      valA: extractVelocity(sA),
      valB: extractVelocity(sB),
      format: (v) => `${Math.round(v)} m/s`,
      higherIsBetter: true,
    },
    {
      label: "Effective Range",
      valA: asNum(sA.effectiveRange),
      valB: asNum(sB.effectiveRange),
      format: (v) => `${Math.round(v)} m`,
      higherIsBetter: true,
    },
    {
      label: "ADS Time",
      valA: asNum(sA.adsTime ?? sA.aimTime),
      valB: asNum(sB.adsTime ?? sB.aimTime),
      format: (v) => `${Number(v.toFixed(2))} s`,
      higherIsBetter: false,
    },
    {
      label: "Top Speed",
      valA: extractTopSpeed(sA),
      valB: extractTopSpeed(sB),
      format: (v) => `${Math.round(v)} km/h`,
      higherIsBetter: true,
    },
    {
      label: "Seats",
      valA: asNum(sA.seats),
      valB: asNum(sB.seats),
      format: (v) => String(Math.round(v)),
      higherIsBetter: true,
    },
    {
      label: "Damage",
      valA: asNum(sA.damage),
      valB: asNum(sB.damage),
      format: (v) => `${Number(v.toFixed(1))}`,
      higherIsBetter: true,
    },
    {
      label: "Durability",
      valA: asNum(sA.durability ?? sA.maxDurability),
      valB: asNum(sB.durability ?? sB.maxDurability),
      format: (v) => `${Math.round(v)}`,
      higherIsBetter: true,
    },
    {
      label: "Weight",
      valA: extractWeight(sA),
      valB: extractWeight(sB),
      format: (v) => `${Number(v.toFixed(2))} kg`,
      higherIsBetter: false,
    },
    {
      label: "Tracked Lives / Sorties",
      valA: livesA,
      valB: livesB,
      format: (v) => String(Math.round(v)),
      higherIsBetter: true,
      alwaysShow: true,
    },
    {
      label: "Personal Net P/L",
      valA: netA,
      valB: netB,
      format: (v) => formatCash(v, true),
      higherIsBetter: true,
      alwaysShow: true,
    },
    {
      label: "Personal ROI %",
      valA: roiA,
      valB: roiB,
      format: (v) => `${v >= 0 ? "+" : ""}${v.toFixed(1)}%`,
      higherIsBetter: true,
      alwaysShow: true,
    },
  ];
  const rows = allRows.filter((r) => r.alwaysShow || r.valA !== null || r.valB !== null);

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between pb-3 border-b border-zinc-800/80">
        <div className="flex items-center gap-2">
          <Scale className="h-4 w-4 text-amber-400" />
          <h2 className="text-base font-bold text-zinc-100">
            Side-by-Side Comparison
          </h2>
        </div>
        <button
          type="button"
          onClick={onClose}
          className="px-2.5 py-1 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-300 hover:text-zinc-100 hover:border-zinc-700 cursor-pointer"
        >
          Back to Single View
        </button>
      </div>

      {/* Item Column Headers */}
      <div className="grid grid-cols-12 gap-3 items-stretch">
        <div className="col-span-4 flex items-end pb-2 text-[10px] font-mono uppercase tracking-wider text-zinc-500">
          Metric (Better Highlighted)
        </div>
        {[itemA, itemB].map((it) => (
          <div
            key={it.id}
            className="col-span-4 rounded-xl bg-zinc-950/80 border border-zinc-800 p-3 flex items-center gap-2.5"
          >
            <ItemIcon
              size="md"
              itemId={it.id}
              iconPath={it.icon_path}
              name={it.name}
              category={it.category}
              slot={it.slot}
            />
            <div className="min-w-0 flex-1">
              <div className="text-sm font-bold text-zinc-100 truncate">
                {it.name}
              </div>
              <div className="mt-1">
                <CategoryBadge category={it.category} />
              </div>
            </div>
            <button
              type="button"
              onClick={() => onRemove(it.id)}
              className="p-1 rounded text-zinc-500 hover:text-zinc-200 hover:bg-zinc-800 cursor-pointer"
              title="Remove from comparison"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        ))}
      </div>

      {/* Comparison Rows */}
      <div className="divide-y divide-zinc-800/70 rounded-xl border border-zinc-800 bg-zinc-950/50 overflow-hidden">
        {rows.map((row) => {
          const bothPresent = row.valA !== null && row.valB !== null && row.valA !== row.valB;
          const aWins =
            bothPresent &&
            (row.higherIsBetter
              ? (row.valA as number) > (row.valB as number)
              : (row.valA as number) < (row.valB as number));
          const bWins =
            bothPresent &&
            (row.higherIsBetter
              ? (row.valB as number) > (row.valA as number)
              : (row.valB as number) < (row.valA as number));

          return (
            <div
              key={row.label}
              className="grid grid-cols-12 gap-3 items-center px-4 py-2.5 text-xs"
            >
              <div className="col-span-4 text-zinc-400 font-medium">
                {row.label}
              </div>
              <div className="col-span-4">
                <span
                  className={`inline-flex items-center gap-1 px-2.5 py-1 rounded-md font-mono font-semibold tabular-nums border ${
                    aWins
                      ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/35"
                      : "bg-zinc-900/70 text-zinc-200 border-zinc-800"
                  }`}
                >
                  {row.valA !== null ? row.format(row.valA) : "—"}
                </span>
              </div>
              <div className="col-span-4">
                <span
                  className={`inline-flex items-center gap-1 px-2.5 py-1 rounded-md font-mono font-semibold tabular-nums border ${
                    bWins
                      ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/35"
                      : "bg-zinc-900/70 text-zinc-200 border-zinc-800"
                  }`}
                >
                  {row.valB !== null ? row.format(row.valB) : "—"}
                </span>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
