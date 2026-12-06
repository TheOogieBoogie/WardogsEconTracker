import { useEffect, useMemo, useState } from "react";
import {
  Calendar,
  CheckCircle2,
  Clock,
  History,
  ListChecks,
  Receipt,
  Skull,
  Trash2,
  XCircle,
} from "lucide-react";
import { api, formatCash, formatDuration } from "../lib/tauri";
import type { SessionDetail, SessionSummary } from "../types/economy";
import { EventTypeIcon, ItemIcon } from "./ItemIcon";

const EVENT_TYPES = [
  { value: "kit_buy", label: "Gear Buy" },
  { value: "resupply", label: "Resupply" },
  { value: "vehicle", label: "Vehicle" },
  { value: "earning", label: "Earning" },
  { value: "adjustment", label: "Adjustment" },
] as const;

function pnlColor(value: number): string {
  if (value > 0) return "text-emerald-400";
  if (value < 0) return "text-rose-400";
  return "text-zinc-300";
}

function formatDateTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function formatTimeOnly(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleTimeString(undefined, {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export function HistoryView(props: {
  includeDemo: boolean;
  onDataChanged: () => void;
}) {
  const { includeDemo, onDataChanged } = props;

  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<SessionDetail | null>(null);
  const [loadingList, setLoadingList] = useState(true);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [busyLifeId, setBusyLifeId] = useState<string | null>(null);
  const [busyEventId, setBusyEventId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function fetchSessions(keepSelection = true) {
    setLoadingList(true);
    setError(null);
    try {
      const list = await api.getSessionHistory(includeDemo);
      setSessions(list);
      if (list.length === 0) {
        setSelectedId(null);
        setDetail(null);
      } else if (
        !keepSelection ||
        !selectedId ||
        !list.some((s) => s.session.id === selectedId)
      ) {
        setSelectedId(list[0].session.id);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoadingList(false);
    }
  }

  async function fetchDetail(sessionId: string) {
    setLoadingDetail(true);
    setError(null);
    try {
      const res = await api.getSessionDetail(sessionId);
      setDetail(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoadingDetail(false);
    }
  }

  useEffect(() => {
    void fetchSessions(true);
  }, [includeDemo]);

  useEffect(() => {
    if (selectedId) {
      void fetchDetail(selectedId);
    }
  }, [selectedId]);

  const matchMap = useMemo(() => {
    const map = new Map<string, string>();
    if (detail) {
      for (const m of detail.matches) {
        map.set(m.id, m.map_name);
      }
    }
    return map;
  }, [detail]);

  async function handleDeleteLife(lifeId: string) {
    if (!selectedId) return;
    setBusyLifeId(lifeId);
    setError(null);
    try {
      await api.deleteLife(lifeId);
      await Promise.all([fetchSessions(true), fetchDetail(selectedId)]);
      onDataChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyLifeId(null);
    }
  }

  async function handleReclassifyEvent(eventId: string, newType: string) {
    if (!selectedId) return;
    setBusyEventId(eventId);
    setError(null);
    try {
      await api.reclassifyCashEvent(eventId, newType);
      await Promise.all([fetchSessions(true), fetchDetail(selectedId)]);
      onDataChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyEventId(null);
    }
  }

  async function handleDeleteEvent(eventId: string) {
    if (!selectedId) return;
    setBusyEventId(eventId);
    setError(null);
    try {
      await api.deleteCashEvent(eventId);
      await Promise.all([fetchSessions(true), fetchDetail(selectedId)]);
      onDataChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyEventId(null);
    }
  }

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-800 bg-zinc-900/80 px-5 py-4">
        <div>
          <h1 className="flex items-center gap-2 text-lg font-semibold tracking-tight text-zinc-100">
            <History className="h-5 w-5 text-emerald-400" />
            Session History &amp; Ledger Audit
          </h1>
          <p className="mt-0.5 text-xs text-zinc-400">
            Inspect past sessions, remove bad lives, or reclassify individual OCR/manual cash
            events.
          </p>
        </div>
        <div className="text-xs text-zinc-400">
          Showing{" "}
          <span className="font-mono font-semibold text-zinc-200">{sessions.length}</span>{" "}
          {sessions.length === 1 ? "session" : "sessions"}
          {includeDemo ? " (including demo)" : " (live only)"}
        </div>
      </div>

      {error && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/40 px-4 py-3 text-sm text-rose-300">
          {error}
        </div>
      )}

      {/* Split View */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        {/* Left: Sessions List */}
        <section className="flex flex-col rounded-xl border border-zinc-800 bg-zinc-900/80 lg:col-span-4">
          <div className="border-b border-zinc-800 px-4 py-3 text-xs font-semibold uppercase tracking-wider text-zinc-300">
            Sessions
          </div>

          <div className="flex-1 divide-y divide-zinc-800/70 overflow-y-auto max-h-[680px]">
            {loadingList ? (
              <div className="p-6 text-center text-xs text-zinc-500">
                Loading sessions...
              </div>
            ) : sessions.length === 0 ? (
              <div className="p-8 text-center text-xs text-zinc-500">
                No recorded sessions yet. Start tracking a session or load sample data in the
                Analytics tab.
              </div>
            ) : (
              sessions.map((item) => {
                const isSelected = selectedId === item.session.id;
                const kd =
                  item.total_deaths > 0
                    ? item.total_kills / item.total_deaths
                    : item.total_kills;

                return (
                  <button
                    key={item.session.id}
                    type="button"
                    onClick={() => setSelectedId(item.session.id)}
                    className={`w-full p-4 text-left transition ${
                      isSelected
                        ? "bg-emerald-500/10 ring-1 ring-inset ring-emerald-500/30"
                        : "hover:bg-zinc-800/40"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2 text-xs font-medium text-zinc-200">
                        <Calendar className="h-3.5 w-3.5 text-zinc-500" />
                        {formatDateTime(item.session.started_at)}
                      </div>
                      {item.session.is_demo && (
                        <span className="rounded border border-amber-500/35 bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold uppercase text-amber-300">
                          Demo
                        </span>
                      )}
                    </div>

                    <div className="mt-2.5 flex items-baseline justify-between">
                      <span
                        className={`font-mono text-lg font-bold tabular-nums ${pnlColor(
                          item.net_profit
                        )}`}
                      >
                        {formatCash(item.net_profit, true)}
                      </span>
                      <div className="flex items-center gap-3 font-mono text-[11px] tabular-nums text-zinc-400">
                        <span>{item.life_count} lives</span>
                        <span>K/D {kd.toFixed(2)}</span>
                      </div>
                    </div>

                    {item.session.notes && (
                      <div className="mt-1.5 truncate text-[11px] text-zinc-500">
                        {item.session.notes}
                      </div>
                    )}
                  </button>
                );
              })
            )}
          </div>
        </section>

        {/* Right: Session Detail Pane */}
        <section className="space-y-5 lg:col-span-8">
          {!selectedId || loadingDetail ? (
            <div className="flex h-64 items-center justify-center rounded-xl border border-zinc-800 bg-zinc-900/60 text-xs text-zinc-500">
              {loadingDetail
                ? "Loading session details..."
                : "Select a session on the left to inspect its lives and cash ledger."}
            </div>
          ) : !detail ? (
            <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-8 text-center text-xs text-zinc-500">
              Session details unavailable.
            </div>
          ) : (
            <>
              {/* Matches & Lives Table */}
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/80">
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 px-5 py-3.5">
                  <div className="flex items-center gap-2">
                    <ListChecks className="h-4 w-4 text-emerald-400" />
                    <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-200">
                      Matches &amp; Lives ({detail.lives.length})
                    </h2>
                  </div>
                  <div className="flex items-center gap-3 font-mono text-xs tabular-nums text-zinc-400">
                    <span>{detail.matches.length} matches</span>
                    {detail.session.start_bankroll !== null && (
                      <span>
                        Start: {formatCash(detail.session.start_bankroll)}
                      </span>
                    )}
                    {detail.session.current_bankroll !== null && (
                      <span>
                        End: {formatCash(detail.session.current_bankroll)}
                      </span>
                    )}
                  </div>
                </div>

                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-zinc-800 bg-zinc-950/60 text-[11px] uppercase tracking-wider text-zinc-400">
                      <tr>
                        <th className="px-4 py-2.5 font-medium">Loadout / Map</th>
                        <th className="px-2.5 py-2.5 text-right font-medium">Dur.</th>
                        <th className="px-2.5 py-2.5 text-right font-medium">Upfront</th>
                        <th className="px-2.5 py-2.5 text-right font-medium">Resupply</th>
                        <th className="px-2.5 py-2.5 text-right font-medium">Vehicle</th>
                        <th className="px-2.5 py-2.5 text-right font-medium">Earnings</th>
                        <th className="px-2.5 py-2.5 text-right font-medium">Net P/L</th>
                        <th className="px-2.5 py-2.5 text-center font-medium">Broke Even</th>
                        <th className="px-2.5 py-2.5 text-right font-medium">K/A/R/D</th>
                        <th className="px-3 py-2.5 text-right font-medium"></th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-800/70">
                      {detail.lives.length === 0 ? (
                        <tr>
                          <td
                            colSpan={10}
                            className="px-4 py-6 text-center text-xs text-zinc-500"
                          >
                            No lives recorded in this session.
                          </td>
                        </tr>
                      ) : (
                        detail.lives.map((life) => {
                          const totalCost =
                            life.upfront_cost + life.resupply_cost + life.vehicle_cost;
                          const net = life.gross_earnings - totalCost;
                          const brokeEven = net >= 0;
                          const mapName = matchMap.get(life.match_id);

                          return (
                            <tr
                              key={life.id}
                              className="transition hover:bg-zinc-800/35"
                            >
                              <td className="px-4 py-2.5">
                                <div className="font-medium text-zinc-100">
                                  {life.kit_name &&
                                  life.kit_name !== "Custom / Unassigned" &&
                                  life.kit_name !== "Live Deployment"
                                    ? life.kit_name
                                    : life.kit_items?.find(
                                        (i) => i.category.toLowerCase() === "weapon"
                                      )?.name ||
                                      life.kit_items?.find(
                                        (i) => i.category.toLowerCase() === "vehicle"
                                      )?.name ||
                                      life.kit_items?.[0]?.name ||
                                      "General Deployment"}
                                </div>
                                {mapName && (
                                  <div className="text-[10px] text-zinc-500">
                                    {mapName}
                                  </div>
                                )}
                                {life.kit_items && life.kit_items.length > 0 && (
                                  <div className="mt-1.5 flex items-center gap-1">
                                    {life.kit_items.slice(0, 4).map((it) => (
                                      <ItemIcon
                                        key={it.item_id}
                                        size="xs"
                                        itemId={it.item_id}
                                        name={it.name}
                                        category={it.category}
                                        slot={it.slot}
                                      />
                                    ))}
                                    {life.kit_items.length > 4 && (
                                      <span className="inline-flex h-5 items-center rounded border border-zinc-700/80 bg-zinc-800/80 px-1.5 font-mono text-[10px] font-semibold text-zinc-300">
                                        +{life.kit_items.length - 4}
                                      </span>
                                    )}
                                  </div>
                                )}
                              </td>
                              <td className="px-2.5 py-2.5 text-right font-mono tabular-nums text-zinc-400">
                                <span className="inline-flex items-center gap-1">
                                  <Clock className="h-3 w-3 text-zinc-600" />
                                  {formatDuration(life.duration_sec)}
                                </span>
                              </td>
                              <td className="px-2.5 py-2.5 text-right font-mono tabular-nums text-zinc-300">
                                {formatCash(life.upfront_cost)}
                              </td>
                              <td className="px-2.5 py-2.5 text-right font-mono tabular-nums text-zinc-400">
                                {formatCash(life.resupply_cost)}
                              </td>
                              <td className="px-2.5 py-2.5 text-right font-mono tabular-nums text-zinc-400">
                                {formatCash(life.vehicle_cost)}
                              </td>
                              <td className="px-2.5 py-2.5 text-right font-mono tabular-nums text-emerald-400/90">
                                {formatCash(life.gross_earnings)}
                              </td>
                              <td
                                className={`px-2.5 py-2.5 text-right font-mono font-semibold tabular-nums ${pnlColor(
                                  net
                                )}`}
                              >
                                {formatCash(net, true)}
                              </td>
                              <td className="px-2.5 py-2.5 text-center">
                                {brokeEven ? (
                                  <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                                    <CheckCircle2 className="h-3 w-3" />
                                    Yes
                                  </span>
                                ) : (
                                  <span className="inline-flex items-center gap-1 rounded-full border border-rose-500/30 bg-rose-500/15 px-2 py-0.5 text-[10px] font-medium text-rose-300">
                                    <XCircle className="h-3 w-3" />
                                    No
                                  </span>
                                )}
                              </td>
                              <td className="px-2.5 py-2.5 text-right font-mono tabular-nums text-zinc-300">
                                <span className="inline-flex items-center gap-1">
                                  <Skull className="h-3 w-3 text-zinc-500" />
                                  {life.kills}/{life.assists}/{life.revives}/{life.deaths}
                                </span>
                              </td>
                              <td className="px-3 py-2.5 text-right">
                                <button
                                  type="button"
                                  title="Delete life"
                                  disabled={busyLifeId === life.id}
                                  onClick={() => handleDeleteLife(life.id)}
                                  className="rounded p-1.5 text-zinc-500 transition hover:bg-rose-500/15 hover:text-rose-400 disabled:opacity-50"
                                >
                                  <Trash2 className="h-3.5 w-3.5" />
                                </button>
                              </td>
                            </tr>
                          );
                        })
                      )}
                    </tbody>
                  </table>
                </div>
              </div>

              {/* Cash Events Table */}
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/80">
                <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-3.5">
                  <div className="flex items-center gap-2">
                    <Receipt className="h-4 w-4 text-emerald-400" />
                    <h2 className="text-sm font-semibold uppercase tracking-wider text-zinc-200">
                      Cash Events ({detail.events.length})
                    </h2>
                  </div>
                  <span className="text-[11px] text-zinc-500">
                    Reclassify any event inline to update life &amp; analytics totals
                  </span>
                </div>

                <div className="overflow-x-auto max-h-[360px]">
                  <table className="w-full text-left text-xs">
                    <thead className="sticky top-0 border-b border-zinc-800 bg-zinc-950 text-[11px] uppercase tracking-wider text-zinc-400">
                      <tr>
                        <th className="px-4 py-2.5 font-medium">Time</th>
                        <th className="px-3 py-2.5 font-medium">Event Type</th>
                        <th className="px-3 py-2.5 text-right font-medium">Delta</th>
                        <th className="px-3 py-2.5 text-right font-medium">Bankroll After</th>
                        <th className="px-3 py-2.5 font-medium">Source</th>
                        <th className="px-4 py-2.5 font-medium">Note</th>
                        <th className="px-3 py-2.5 text-right font-medium"></th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-800/70">
                      {detail.events.length === 0 ? (
                        <tr>
                          <td
                            colSpan={7}
                            className="px-4 py-6 text-center text-xs text-zinc-500"
                          >
                            No cash events recorded in this session.
                          </td>
                        </tr>
                      ) : (
                        detail.events.map((ev) => (
                          <tr
                            key={ev.id}
                            className="transition hover:bg-zinc-800/35"
                          >
                            <td className="px-4 py-2 font-mono tabular-nums text-zinc-400">
                              {formatTimeOnly(ev.timestamp)}
                            </td>
                            <td className="px-3 py-2">
                              <div className="flex items-center gap-2">
                                <EventTypeIcon eventType={ev.event_type} className="h-3.5 w-3.5 shrink-0" />
                                <select
                                  value={ev.event_type}
                                  disabled={busyEventId === ev.id}
                                  onChange={(e) =>
                                    handleReclassifyEvent(ev.id, e.target.value)
                                  }
                                  className="rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs text-zinc-200 focus:border-emerald-500 focus:outline-none disabled:opacity-50"
                                >
                                  {EVENT_TYPES.map((t) => (
                                    <option key={t.value} value={t.value}>
                                      {t.label}
                                    </option>
                                  ))}
                                </select>
                              </div>
                            </td>
                            <td
                              className={`px-3 py-2 text-right font-mono font-semibold tabular-nums ${pnlColor(
                                ev.delta
                              )}`}
                            >
                              {formatCash(ev.delta, true)}
                            </td>
                            <td className="px-3 py-2 text-right font-mono tabular-nums text-zinc-300">
                              {formatCash(ev.bankroll_after)}
                            </td>
                            <td className="px-3 py-2">
                              <span className="rounded bg-zinc-800 px-1.5 py-0.5 font-mono text-[10px] uppercase text-zinc-400">
                                {ev.source}
                              </span>
                            </td>
                            <td className="px-4 py-2 text-zinc-400">
                              {ev.note ?? "—"}
                            </td>
                            <td className="px-3 py-2 text-right">
                              <button
                                type="button"
                                title="Delete event"
                                disabled={busyEventId === ev.id}
                                onClick={() => handleDeleteEvent(ev.id)}
                                className="rounded p-1.5 text-zinc-500 transition hover:bg-rose-500/15 hover:text-rose-400 disabled:opacity-50 cursor-pointer"
                              >
                                <Trash2 className="h-3.5 w-3.5" />
                              </button>
                            </td>
                          </tr>
                        ))
                      )}
                    </tbody>
                  </table>
                </div>
              </div>
            </>
          )}
        </section>
      </div>
    </div>
  );
}
