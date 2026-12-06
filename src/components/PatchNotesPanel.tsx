import { ExternalLink, FileDiff, GitCommit, Newspaper } from "lucide-react";
import type { ChangelogData, PatchNotesData } from "../types/economy";

function formatDiffVal(v: unknown): string {
  if (v === null || v === undefined) return "—";
  if (typeof v === "string" || typeof v === "number" || typeof v === "boolean") {
    return String(v);
  }
  try {
    const json = JSON.stringify(v);
    return json.length > 140 ? `${json.slice(0, 140)}…` : json;
  } catch {
    return String(v);
  }
}

export function PatchNotesPanel({
  changelog,
  patchNotes,
}: {
  changelog: ChangelogData | null;
  patchNotes: PatchNotesData | null;
}) {
  const builds = changelog?.builds ?? [];
  const current = changelog?.current;
  const notes = patchNotes?.notes ?? [];
  const posts = patchNotes?.posts ?? [];

  return (
    <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
      {/* Left: Structured Data Changelog */}
      <div className="xl:col-span-7 space-y-4">
        <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 space-y-3">
          <div className="flex items-center justify-between border-b border-zinc-800/80 pb-2.5">
            <div className="flex items-center gap-2">
              <FileDiff className="h-4 w-4 text-sky-400" />
              <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
                Datamined Build History
              </h3>
            </div>
            {current?.title && (
              <span className="px-2 py-0.5 rounded bg-sky-400/15 border border-sky-400/35 text-[10px] font-mono font-semibold text-sky-300">
                Latest: {current.title} ({current.build ?? "current"})
              </span>
            )}
          </div>

          {builds.length > 0 ? (
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              {builds.map((b) => (
                <div
                  key={b.slug || b.build}
                  className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 p-3 flex items-center justify-between gap-2"
                >
                  <div className="min-w-0">
                    <div className="text-xs font-bold text-zinc-100 truncate">
                      {b.title}
                    </div>
                    <div className="text-[10px] font-mono text-zinc-500 mt-0.5">
                      {b.build} · {b.date}
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0 font-mono text-[10px]">
                    {b.added > 0 && (
                      <span className="px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
                        +{b.added}
                      </span>
                    )}
                    {b.changed > 0 && (
                      <span className="px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300 border border-amber-500/30">
                        ~{b.changed}
                      </span>
                    )}
                    {b.removed > 0 && (
                      <span className="px-1.5 py-0.5 rounded bg-rose-500/15 text-rose-300 border border-rose-500/30">
                        -{b.removed}
                      </span>
                    )}
                  </div>
                </div>
              ))}
            </div>
          ) : (
            <div className="text-xs text-zinc-500 py-4 text-center">
              No build changelog entries synced yet.
            </div>
          )}
        </div>

        {/* Detailed Item Changes in Current Patch */}
        {current && (
          <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 space-y-3">
            <div className="flex items-center justify-between border-b border-zinc-800/80 pb-2.5">
              <div className="flex items-center gap-2">
                <GitCommit className="h-4 w-4 text-amber-400" />
                <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
                  What Changed in {current.title ?? current.build ?? "Latest Patch"}
                </h3>
              </div>
              <span className="text-[10px] font-mono text-zinc-500">
                {current.date ?? ""}
              </span>
            </div>

            {(current.added?.length ?? 0) === 0 &&
            (current.changed?.length ?? 0) === 0 &&
            (current.removed?.length ?? 0) === 0 ? (
              <div className="text-xs text-zinc-500 py-4 text-center">
                No item stat diffs recorded in this build.
              </div>
            ) : (
              <div className="space-y-2.5 max-h-[420px] overflow-y-auto pr-1">
                {current.added?.map((item) => (
                  <div
                    key={`add-${item.id}`}
                    className="rounded-lg bg-emerald-500/8 border border-emerald-500/25 p-3"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-xs font-semibold text-emerald-300">
                        + {item.name}
                      </span>
                      <span className="text-[10px] font-mono text-zinc-400">
                        {item.subcategory ?? item.tab ?? "Added"}
                      </span>
                    </div>
                  </div>
                ))}

                {current.changed?.map((item) => (
                  <div
                    key={`chg-${item.id}`}
                    className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 p-3 space-y-2"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-xs font-semibold text-zinc-100">
                        {item.name}
                      </span>
                      <span className="px-1.5 py-0.5 rounded bg-amber-500/15 border border-amber-500/30 text-[10px] font-mono text-amber-300">
                        {item.subcategory ?? item.tab ?? "Modified"}
                      </span>
                    </div>
                    {item.changes && item.changes.length > 0 && (
                      <div className="space-y-1.5">
                        {item.changes.map((c, idx) => (
                          <div
                            key={`${c.path}-${idx}`}
                            className="rounded bg-zinc-900/90 border border-zinc-800/70 px-2.5 py-1.5 text-[11px] font-mono"
                          >
                            <div className="text-sky-300 font-semibold">{c.path}</div>
                            <div className="text-rose-300/85 break-all mt-0.5">
                              − {formatDiffVal(c.from)}
                            </div>
                            <div className="text-emerald-300/90 break-all">
                              + {formatDiffVal(c.to)}
                            </div>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                ))}

                {current.removed?.map((item) => (
                  <div
                    key={`rem-${item.id}`}
                    className="rounded-lg bg-rose-500/8 border border-rose-500/25 p-3"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-xs font-semibold text-rose-300">
                        − {item.name}
                      </span>
                      <span className="text-[10px] font-mono text-zinc-400">Removed</span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </div>

      {/* Right: Official Patch Notes & Steam News */}
      <div className="xl:col-span-5 space-y-4">
        <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 space-y-3">
          <div className="flex items-center gap-2 border-b border-zinc-800/80 pb-2.5">
            <Newspaper className="h-4 w-4 text-emerald-400" />
            <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
              Official Patch Notes &amp; News
            </h3>
          </div>

          <div className="space-y-2 max-h-[540px] overflow-y-auto pr-1">
            {[...notes, ...posts].map((entry, idx) => (
              <a
                key={`${entry.url}-${idx}`}
                href={entry.url}
                target="_blank"
                rel="noreferrer"
                className="block rounded-lg bg-zinc-950/75 hover:bg-zinc-800/70 border border-zinc-800/80 hover:border-sky-400/40 p-3 transition-colors"
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5 mb-1">
                      <span
                        className={`px-1.5 py-0.5 rounded text-[9px] font-mono font-bold uppercase border ${
                          entry.kind === "patch"
                            ? "bg-sky-400/15 text-sky-300 border-sky-400/35"
                            : "bg-zinc-900 text-zinc-400 border-zinc-700"
                        }`}
                      >
                        {entry.kind === "patch" ? "Patch" : "News"}
                      </span>
                      {entry.postedAt && (
                        <span className="text-[10px] font-mono text-zinc-500">
                          {new Date(entry.postedAt).toLocaleDateString()}
                        </span>
                      )}
                    </div>
                    <div className="text-xs font-semibold text-zinc-100 leading-snug">
                      {entry.title}
                    </div>
                  </div>
                  <ExternalLink className="h-3.5 w-3.5 text-zinc-500 shrink-0 mt-0.5" />
                </div>
              </a>
            ))}
            {notes.length === 0 && posts.length === 0 && (
              <div className="text-xs text-zinc-500 py-6 text-center">
                No official patch notes synced yet.
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
