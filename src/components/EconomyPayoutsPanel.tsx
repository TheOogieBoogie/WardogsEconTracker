import { useMemo, useState } from "react";
import { Award, DollarSign, Flame, Search, Sparkles } from "lucide-react";
import { formatCash } from "../lib/tauri";
import type { EconomyData } from "../types/economy";

export function EconomyPayoutsPanel({ economy }: { economy: EconomyData }) {
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState("All");

  const groups = useMemo(() => {
    const counts = new Map<string, number>();
    for (const a of economy.actions) {
      counts.set(a.group, (counts.get(a.group) ?? 0) + 1);
    }
    return [
      { name: "All", count: economy.actions.length },
      ...Array.from(counts.entries())
        .sort((a, b) => b[1] - a[1])
        .map(([name, count]) => ({ name, count })),
    ];
  }, [economy.actions]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return economy.actions.filter((a) => {
      if (group !== "All" && a.group !== group) return false;
      if (!q) return true;
      return (
        a.player_label.toLowerCase().includes(q) ||
        a.group.toLowerCase().includes(q) ||
        a.family.toLowerCase().includes(q) ||
        a.tag.toLowerCase().includes(q)
      );
    });
  }, [economy.actions, group, query]);

  const placement = economy.placement;

  return (
    <div className="space-y-4">
      {/* Match Placement Bonus Summary */}
      {placement && (
        <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4">
          <div className="flex items-center gap-2 mb-3">
            <Award className="h-4 w-4 text-amber-400" />
            <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
              End-of-Match Placement Bonuses
            </h3>
            {economy.generated_at && (
              <span className="ml-auto text-[10px] font-mono text-zinc-500">
                Updated {economy.generated_at}
              </span>
            )}
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
            {[
              {
                label: "1st Place",
                flat: placement.flatCash?.first,
                cashMult: placement.cashFactors?.first,
                xpMult: placement.xpFactors?.first,
                accent: "border-amber-400/35 bg-amber-500/10 text-amber-300",
              },
              {
                label: "2nd Place",
                flat: placement.flatCash?.second,
                cashMult: placement.cashFactors?.second,
                xpMult: placement.xpFactors?.second,
                accent: "border-sky-400/30 bg-sky-500/10 text-sky-300",
              },
              {
                label: "3rd Place",
                flat: placement.flatCash?.third,
                cashMult: placement.cashFactors?.third,
                xpMult: placement.xpFactors?.third,
                accent: "border-zinc-700 bg-zinc-950/70 text-zinc-300",
              },
            ].map((p) => (
              <div
                key={p.label}
                className={`rounded-lg border px-3.5 py-2.5 flex items-center justify-between ${p.accent}`}
              >
                <div>
                  <div className="text-xs font-bold">{p.label}</div>
                  <div className="text-[11px] text-zinc-400 font-mono mt-0.5">
                    {p.cashMult !== undefined ? `+${Math.round(p.cashMult * 100)}% Cash` : ""}
                    {p.xpMult !== undefined ? ` · ${p.xpMult}× XP` : ""}
                  </div>
                </div>
                <div className="text-sm font-mono font-bold tabular-nums">
                  {p.flat !== undefined ? `+${formatCash(p.flat)}` : "—"}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Search & Group Filters */}
      <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 space-y-3">
        <div className="flex flex-wrap items-center gap-3">
          <div className="relative flex-1 min-w-[220px]">
            <Search className="h-3.5 w-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search 462 actions (e.g. Kill, Revive, Havoc, Blackhawk, Control Zone)..."
              className="w-full pl-9 pr-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-sky-400/60"
            />
          </div>
          <div className="text-xs font-mono text-zinc-400">
            Showing <span className="text-zinc-100 font-semibold">{filtered.length}</span> /{" "}
            {economy.actions.length} rules
          </div>
        </div>

        <div className="flex flex-wrap gap-1.5">
          {groups.map((g) => {
            const active = g.name === group;
            return (
              <button
                key={g.name}
                type="button"
                onClick={() => setGroup(g.name)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-medium border transition-colors cursor-pointer ${
                  active
                    ? "bg-sky-400/20 text-sky-300 border-sky-400/45"
                    : "bg-zinc-950 text-zinc-400 border-zinc-800 hover:text-zinc-200"
                }`}
              >
                {g.name} <span className="font-mono text-[10px] opacity-75">({g.count})</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Payouts Table */}
      <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 overflow-hidden">
        <div className="overflow-x-auto max-h-[540px] overflow-y-auto">
          <table className="w-full text-xs">
            <thead className="sticky top-0 z-10 bg-zinc-950 border-b border-zinc-800 text-[10px] font-mono uppercase text-zinc-500">
              <tr>
                <th className="text-left px-4 py-2.5">Action</th>
                <th className="text-left px-3 py-2.5">Category</th>
                <th className="text-right px-3 py-2.5">
                  <span className="inline-flex items-center gap-1">
                    <DollarSign className="h-3 w-3 text-emerald-400" /> Base
                  </span>
                </th>
                <th className="text-right px-3 py-2.5 text-sky-400">Control Zone</th>
                <th className="text-right px-3 py-2.5 text-amber-400">
                  <span className="inline-flex items-center gap-1">
                    <Flame className="h-3 w-3" /> Hot Zone
                  </span>
                </th>
                <th className="text-right px-3 py-2.5 text-violet-300">
                  <span className="inline-flex items-center gap-1">
                    <Sparkles className="h-3 w-3" /> XP (Base / HZ)
                  </span>
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-800/60">
              {filtered.map((a) => (
                <tr key={a.tag} className="hover:bg-zinc-800/35 align-top">
                  <td className="px-4 py-2.5">
                    <div className="font-medium text-zinc-100">{a.player_label}</div>
                    {(a.bonuses.length > 0 || a.diminish_note) && (
                      <div className="flex flex-wrap gap-1.5 mt-1">
                        {a.bonuses.map((b) => (
                          <span
                            key={b}
                            className="px-1.5 py-0.5 rounded bg-emerald-500/10 border border-emerald-500/25 text-[10px] font-mono text-emerald-300"
                          >
                            {b}
                          </span>
                        ))}
                        {a.diminish_note && (
                          <span className="px-1.5 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-[10px] font-mono text-zinc-400">
                            {a.diminish_note}
                          </span>
                        )}
                      </div>
                    )}
                  </td>
                  <td className="px-3 py-2.5">
                    <span className="px-2 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-[10px] font-mono text-zinc-300 whitespace-nowrap">
                      {a.group}
                    </span>
                  </td>
                  <td className="px-3 py-2.5 text-right font-mono tabular-nums text-zinc-200 whitespace-nowrap">
                    {a.base_cash !== null ? formatCash(a.base_cash) : "—"}
                  </td>
                  <td className="px-3 py-2.5 text-right font-mono font-semibold tabular-nums text-sky-300 whitespace-nowrap">
                    {a.cz_cash !== null ? formatCash(a.cz_cash) : "—"}
                  </td>
                  <td className="px-3 py-2.5 text-right font-mono font-bold tabular-nums text-amber-300 whitespace-nowrap">
                    {a.hz_cash !== null ? formatCash(a.hz_cash) : "—"}
                  </td>
                  <td className="px-3 py-2.5 text-right font-mono tabular-nums text-violet-300 whitespace-nowrap">
                    {a.base_xp !== null
                      ? `${a.base_xp.toLocaleString()} / ${(a.hz_xp ?? a.base_xp).toLocaleString()}`
                      : "—"}
                  </td>
                </tr>
              ))}
              {filtered.length === 0 && (
                <tr>
                  <td colSpan={6} className="px-4 py-8 text-center text-zinc-500">
                    No matching payout actions found.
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
