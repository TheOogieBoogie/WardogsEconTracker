import { useMemo, useState } from "react";
import { Award, Search, Target } from "lucide-react";
import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { formatCash } from "../lib/tauri";
import type { ProgressionData, ProgressionUnlockEntry } from "../types/economy";

export function ProgressionPanel({
  progression,
  onSetUnlockGoal,
}: {
  progression: ProgressionData;
  onSetUnlockGoal: (entry: ProgressionUnlockEntry) => void;
}) {
  const roles = progression.roles ?? [];
  const [selectedRoleId, setSelectedRoleId] = useState<string>(
    () => roles[0]?.id ?? ""
  );
  const [query, setQuery] = useState("");

  const activeRole =
    roles.find((r) => r.id === selectedRoleId) ?? roles[0] ?? null;

  const chartData = useMemo(() => {
    if (!activeRole) return [];
    return activeRole.levels
      .filter((l) => l.level > 0 && (l.level <= 20 || l.level % 5 === 0))
      .map((l) => ({
        level: `Lv.${l.level}`,
        totalXp: l.total_xp,
        stepXp: l.xp_from_previous,
      }));
  }, [activeRole]);

  const roleUnlocks = useMemo(() => {
    if (!activeRole) return [];
    const q = query.trim().toLowerCase();
    return progression.unlocks
      .filter((u) => {
        const matchesRole =
          u.role.toLowerCase() === activeRole.id.toLowerCase() ||
          u.role.toLowerCase() === activeRole.name.toLowerCase() ||
          u.other_tracks.some(
            (t) =>
              t.role.toLowerCase() === activeRole.id.toLowerCase() ||
              t.role.toLowerCase() === activeRole.name.toLowerCase()
          );
        if (!matchesRole) return false;
        if (!q) return true;
        return (
          u.name.toLowerCase().includes(q) ||
          (u.subcategory ?? "").toLowerCase().includes(q) ||
          u.tab.toLowerCase().includes(q)
        );
      })
      .sort((a, b) => a.level - b.level || a.name.localeCompare(b.name));
  }, [progression.unlocks, activeRole, query]);

  if (!activeRole) {
    return (
      <div className="rounded-xl bg-zinc-900/70 border border-zinc-800 p-8 text-center text-xs text-zinc-400">
        No progression role data available.
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {/* Role Tabs */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl bg-zinc-900/85 border border-zinc-800 p-3">
        <div className="flex flex-wrap gap-1.5">
          {roles.map((r) => {
            const active = r.id === activeRole.id;
            return (
              <button
                key={r.id}
                type="button"
                onClick={() => setSelectedRoleId(r.id)}
                className={`px-3 py-1.5 rounded-lg text-xs font-semibold border transition-colors cursor-pointer ${
                  active
                    ? "bg-sky-400/20 text-sky-300 border-sky-400/45"
                    : "bg-zinc-950 text-zinc-400 border-zinc-800 hover:text-zinc-200"
                }`}
              >
                {r.name}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-3 text-xs font-mono text-zinc-400">
          <span className="inline-flex items-center gap-1.5">
            <Award className="h-3.5 w-3.5 text-amber-400" />
            Max Lv.{activeRole.max_level}
          </span>
          <span className="text-zinc-600">·</span>
          <span className="text-sky-300 font-semibold">
            {activeRole.total_xp_to_max.toLocaleString()} Total XP
          </span>
        </div>
      </div>

      {/* XP Curve Chart */}
      <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4">
        <div className="flex items-center justify-between mb-3">
          <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
            {activeRole.name} Cumulative XP Curve (Lv.1 – Lv.{activeRole.max_level})
          </h3>
          <span className="text-[10px] font-mono text-zinc-500">
            {roleUnlocks.length} unlocks in track
          </span>
        </div>
        <div className="h-44 w-full">
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart data={chartData} margin={{ top: 6, right: 12, left: 0, bottom: 0 }}>
              <defs>
                <linearGradient id="xpCurveGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="#38bdf8" stopOpacity={0.35} />
                  <stop offset="95%" stopColor="#38bdf8" stopOpacity={0.0} />
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke="#27272a" />
              <XAxis
                dataKey="level"
                tick={{ fill: "#71717a", fontSize: 10 }}
                interval="preserveStartEnd"
              />
              <YAxis
                tick={{ fill: "#71717a", fontSize: 10 }}
                tickFormatter={(v) =>
                  v >= 1_000_000
                    ? `${(v / 1_000_000).toFixed(1)}M`
                    : v >= 1_000
                      ? `${Math.round(v / 1_000)}k`
                      : String(v)
                }
                width={48}
              />
              <Tooltip
                contentStyle={{
                  backgroundColor: "#090d1a",
                  border: "1px solid #27272a",
                  borderRadius: 8,
                  fontSize: 11,
                }}
                formatter={(value: unknown) => [
                  `${Number(value).toLocaleString()} XP`,
                  "Total XP",
                ]}
              />
              <Area
                type="monotone"
                dataKey="totalXp"
                stroke="#38bdf8"
                strokeWidth={2}
                fill="url(#xpCurveGrad)"
              />
            </AreaChart>
          </ResponsiveContainer>
        </div>
      </div>

      {/* Role Unlocks Table */}
      <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 overflow-hidden">
        <div className="p-3 border-b border-zinc-800 flex flex-wrap items-center justify-between gap-2">
          <div className="relative flex-1 min-w-[220px]">
            <Search className="h-3.5 w-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={`Filter ${activeRole.name} unlocks...`}
              className="w-full pl-9 pr-3 py-1.5 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-sky-400/60"
            />
          </div>
          <span className="text-[11px] font-mono text-zinc-500">
            {roleUnlocks.length} items
          </span>
        </div>

        <div className="overflow-x-auto max-h-[420px] overflow-y-auto">
          <table className="w-full text-xs">
            <thead className="sticky top-0 z-10 bg-zinc-950 border-b border-zinc-800 text-[10px] font-mono uppercase text-zinc-500">
              <tr>
                <th className="text-left px-4 py-2">Level</th>
                <th className="text-left px-3 py-2">Item</th>
                <th className="text-right px-3 py-2">XP Required</th>
                <th className="text-right px-3 py-2">Unlock Cash</th>
                <th className="text-left px-3 py-2">Alt Tracks</th>
                <th className="text-right px-4 py-2">Goal</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-800/60">
              {roleUnlocks.map((u) => (
                <tr key={`${u.id}-${u.role}-${u.level}`} className="hover:bg-zinc-800/35">
                  <td className="px-4 py-2 font-mono font-bold text-sky-300 whitespace-nowrap">
                    Lv.{u.level}
                  </td>
                  <td className="px-3 py-2">
                    <div className="font-medium text-zinc-100">{u.name}</div>
                    <div className="text-[10px] text-zinc-500">
                      {u.subcategory ?? u.tab}
                    </div>
                  </td>
                  <td className="px-3 py-2 text-right font-mono tabular-nums text-violet-300 whitespace-nowrap">
                    {u.total_xp.toLocaleString()} XP
                  </td>
                  <td className="px-3 py-2 text-right font-mono font-semibold tabular-nums text-amber-300 whitespace-nowrap">
                    {u.cash > 0 ? formatCash(u.cash) : "Free"}
                  </td>
                  <td className="px-3 py-2">
                    <div className="flex flex-wrap gap-1">
                      {u.other_tracks.slice(0, 3).map((t) => (
                        <span
                          key={`${t.role}-${t.level}`}
                          className="px-1.5 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-[10px] font-mono text-zinc-400 capitalize"
                        >
                          {t.role} Lv.{t.level}
                        </span>
                      ))}
                      {u.other_tracks.length > 3 && (
                        <span className="text-[10px] font-mono text-zinc-500">
                          +{u.other_tracks.length - 3}
                        </span>
                      )}
                    </div>
                  </td>
                  <td className="px-4 py-2 text-right">
                    <button
                      type="button"
                      onClick={() => onSetUnlockGoal(u)}
                      className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/35 text-[10px] font-semibold text-emerald-300 transition-colors cursor-pointer"
                    >
                      <Target className="h-3 w-3" />
                      <span>Set Goal</span>
                    </button>
                  </td>
                </tr>
              ))}
              {roleUnlocks.length === 0 && (
                <tr>
                  <td colSpan={6} className="px-4 py-8 text-center text-zinc-500">
                    No matching unlocks for {activeRole.name}.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
