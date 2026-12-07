import { useMemo, useState } from "react";
import { Crosshair, Shield, Target, Zap } from "lucide-react";
import { formatCash } from "../lib/tauri";
import type {
  BallisticsArmour,
  BallisticsCalibre,
  BallisticsData,
  BallisticsWeapon,
  CatalogItem,
} from "../types/economy";

function interpolateFalloff(falloff: number[][] | undefined, distance: number): number {
  if (!falloff || falloff.length === 0) return 1.0;
  const sorted = [...falloff]
    .filter((pt) => Array.isArray(pt) && pt.length >= 2)
    .sort((a, b) => a[0] - b[0]);
  if (sorted.length === 0) return 1.0;
  if (distance <= sorted[0][0]) return sorted[0][1];
  const last = sorted[sorted.length - 1];
  if (distance >= last[0]) return last[1];

  for (let i = 0; i < sorted.length - 1; i++) {
    const [d0, m0] = sorted[i];
    const [d1, m1] = sorted[i + 1];
    if (distance >= d0 && distance <= d1) {
      if (d1 === d0) return m0;
      const t = (distance - d0) / (d1 - d0);
      return m0 + t * (m1 - m0);
    }
  }
  return 1.0;
}

function computeZoneShotDamage(
  baseDamage: number,
  falloffMult: number,
  hitboxMult: number,
  calibre: BallisticsCalibre | null,
  roundKey: string,
  coveringArmour: BallisticsArmour | null
): { damage: number; armored: boolean; reductionPct: number } {
  const combat = calibre?.combat?.[roundKey];
  if (!coveringArmour) {
    const bareMult = combat?.bare ?? 1.0;
    return {
      damage: Math.max(0.1, baseDamage * falloffMult * hitboxMult * bareMult),
      armored: false,
      reductionPct: 0,
    };
  }

  const tierMult = combat?.vsTier?.[coveringArmour.tier] ?? 1.0;
  const penScalar = combat?.penScalar ?? 1.0;
  const rawReduction = Math.min(0.95, Math.max(0, (coveringArmour.reduction / 100) * penScalar));
  const dmg = Math.max(0.1, baseDamage * falloffMult * hitboxMult * tierMult * (1 - rawReduction));
  return {
    damage: dmg,
    armored: true,
    reductionPct: Math.round(rawReduction * 100),
  };
}

function findUnitAmmoPrice(
  items: CatalogItem[],
  calibreKey: string,
  roundKey: string
): number | null {
  const calNorm = calibreKey.toLowerCase().replace(/[^a-z0-9]/g, "");
  const roundToken =
    roundKey === "HollowPoint"
      ? "hollowpoint"
      : roundKey === "ArmorPiercing"
        ? "armorpiercing"
        : "fmj";

  const match = items.find((it) => {
    if (it.category.toLowerCase() !== "ammo" || it.price <= 0) return false;
    const idNorm = it.id.toLowerCase().replace(/[^a-z0-9]/g, "");
    const nameNorm = it.name.toLowerCase().replace(/[^a-z0-9]/g, "");
    const calMatches = idNorm.includes(calNorm) || nameNorm.includes(calNorm);
    if (!calMatches) return false;
    if (roundKey === "FMJ") {
      return (
        idNorm.includes("fmj") ||
        nameNorm.includes("fmj") ||
        (!idNorm.includes("hollowpoint") && !idNorm.includes("armorpiercing"))
      );
    }
    return idNorm.includes(roundToken) || nameNorm.includes(roundToken);
  });

  if (!match) return null;
  const stats = (match.stats ?? {}) as Record<string, unknown>;
  const amt = typeof stats.vendorAmount === "number" && stats.vendorAmount > 1 ? stats.vendorAmount : 1;
  return match.price / amt;
}

export function RecoilPatternSvg({
  points,
  className = "w-full h-36",
}: {
  points: { x: number; y: number }[];
  className?: string;
}) {
  if (!points || points.length < 2) return null;

  // Build cumulative recoil path (degrees of pitch/yaw)
  const cumulative: { x: number; y: number }[] = [{ x: 0, y: 0 }];
  let cx = 0;
  let cy = 0;
  for (const pt of points) {
    cx += pt.x;
    cy += pt.y;
    cumulative.push({ x: cx, y: cy });
  }

  const xs = cumulative.map((p) => p.x);
  const ys = cumulative.map((p) => p.y);
  const maxAbsX = Math.max(...xs.map((v) => Math.abs(v)), 0.1);
  const minY = Math.min(...ys, 0);
  const maxY = Math.max(...ys, 0.1);

  // True 1:1 isotropic scaling with a minimum 4° angular window so ultra-flat
  // weapons (like the Super-45 at 1.5° climb) render at realistic proportions
  // instead of zooming 15× and stretching horizontal micro-jitter.
  const pad = 14;
  const w = 240;
  const h = 150;
  const minSpan = 4.0;
  const rawSpanX = maxAbsX * 2;
  const rawSpanY = maxY - minY;
  const degPerPx = Math.max(
    Math.max(rawSpanX, minSpan) / (w - pad * 2),
    Math.max(rawSpanY, minSpan) / (h - pad * 2)
  );
  const scale = 1 / degPerPx;

  const cx0 = w / 2;
  const mapX = (x: number) => cx0 + x * scale;
  const mapY = (y: number) => h - pad - (y - minY) * scale;

  const poly = cumulative
    .map((p) => `${mapX(p.x).toFixed(1)},${mapY(p.y).toFixed(1)}`)
    .join(" ");
  const firstPt = cumulative[0];
  const lastPt = cumulative[cumulative.length - 1];

  return (
    <svg viewBox={`0 0 ${w} ${h}`} className={className}>
      {/* Vertical center axis (x = 0°) */}
      <line
        x1={mapX(0)}
        y1={pad}
        x2={mapX(0)}
        y2={h - pad}
        stroke="#27272a"
        strokeDasharray="3 3"
        strokeWidth="1"
      />
      {/* Horizontal baseline (y = 0°) */}
      <line
        x1={pad}
        y1={mapY(0)}
        x2={w - pad}
        y2={mapY(0)}
        stroke="#27272a"
        strokeDasharray="3 3"
        strokeWidth="1"
      />
      {/* Scale telemetry label */}
      <text
        x={w - 6}
        y={11}
        textAnchor="end"
        fill="#71717a"
        fontSize="8.5"
        fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace"
      >
        {`Climb ${maxY.toFixed(1)}° · Drift ±${maxAbsX.toFixed(1)}° (1:1)`}
      </text>
      <polyline
        fill="none"
        stroke="#38bdf8"
        strokeWidth="1.75"
        strokeLinejoin="round"
        strokeLinecap="round"
        points={poly}
      />
      {cumulative.slice(1, -1).map((p, i) => (
        <circle
          key={i + 1}
          cx={mapX(p.x)}
          cy={mapY(p.y)}
          r={1.5}
          fill="#7dd3fc"
          fillOpacity={0.85}
        />
      ))}
      <circle cx={mapX(firstPt.x)} cy={mapY(firstPt.y)} r={3.5} fill="#10b981" />
      <circle cx={mapX(lastPt.x)} cy={mapY(lastPt.y)} r={3} fill="#f43f5e" />
    </svg>
  );
}

export function BallisticsTtkPanel({
  ballistics,
  catalogItems,
}: {
  ballistics: BallisticsData;
  catalogItems: CatalogItem[];
}) {
  const weapons = useMemo(() => {
    return [...(ballistics.weapons ?? [])]
      .filter((w) => (w.roundsPerMinute ?? 0) > 0 && ballistics.calibres[w.calibre])
      .sort((a, b) => a.name.localeCompare(b.name));
  }, [ballistics]);

  const vests = useMemo(
    () => (ballistics.armour ?? []).filter((a) => a.slot === "armor"),
    [ballistics.armour]
  );
  const helmets = useMemo(
    () => (ballistics.armour ?? []).filter((a) => a.slot === "helmet"),
    [ballistics.armour]
  );

  const [weaponId, setWeaponId] = useState<string>(() => weapons[0]?.id ?? "");
  const [roundKey, setRoundKey] = useState<string>("FMJ");
  const [vestId, setVestId] = useState<string>(() => vests[1]?.id ?? "none");
  const [helmetId, setHelmetId] = useState<string>(() => helmets[1]?.id ?? "none");
  const [distance, setDistance] = useState<number>(50);

  const weapon: BallisticsWeapon | null =
    weapons.find((w) => w.id === weaponId) ?? weapons[0] ?? null;
  const calibre: BallisticsCalibre | null = weapon
    ? ballistics.calibres[weapon.calibre] ?? null
    : null;

  const availableRounds = useMemo(() => {
    const loads = calibre?.loads ?? ["FMJ"];
    return (ballistics.rounds ?? []).filter((r) => loads.includes(r.key));
  }, [ballistics.rounds, calibre]);

  const activeRoundKey = availableRounds.some((r) => r.key === roundKey)
    ? roundKey
    : availableRounds[0]?.key ?? "FMJ";

  const selectedVest = vests.find((v) => v.id === vestId) ?? null;
  const selectedHelmet = helmets.find((h) => h.id === helmetId) ?? null;

  const falloffMult = weapon ? interpolateFalloff(weapon.falloff, distance) : 1.0;
  const assumedHealth = ballistics.assumedHealth || 100;
  const rpm = weapon?.roundsPerMinute || 600;
  const baseDamage = calibre?.baseDamage ?? 25;
  const unitAmmoPrice = weapon
    ? findUnitAmmoPrice(catalogItems, weapon.calibre, activeRoundKey)
    : null;

  const zoneRows = useMemo(() => {
    if (!weapon) return [];
    const hitboxMap =
      ballistics.hitboxes[weapon.weaponClass ?? weapon.subcategory] ??
      ballistics.hitboxes["Assault Rifle"] ??
      {};

    return (ballistics.hitLocations ?? []).map((loc) => {
      const mult = hitboxMap[loc.key] ?? 1.0;
      const covering =
        selectedHelmet?.covers?.includes(loc.key)
          ? selectedHelmet
          : selectedVest?.covers?.includes(loc.key)
            ? selectedVest
            : null;

      const calc = (rKey: string) => {
        const res = computeZoneShotDamage(
          baseDamage,
          falloffMult,
          mult,
          calibre,
          rKey,
          covering
        );
        const stk = Math.ceil(assumedHealth / res.damage);
        const ttkMs = stk <= 1 ? 0 : Math.round(((stk - 1) * 60000) / rpm);
        return { ...res, stk, ttkMs };
      };

      const active = calc(activeRoundKey);
      const fmj = availableRounds.some((r) => r.key === "FMJ") ? calc("FMJ") : null;
      const hp = availableRounds.some((r) => r.key === "HollowPoint") ? calc("HollowPoint") : null;
      const ap = availableRounds.some((r) => r.key === "ArmorPiercing") ? calc("ArmorPiercing") : null;

      return {
        loc,
        mult,
        covering,
        active,
        fmj,
        hp,
        ap,
        costPerKill:
          unitAmmoPrice !== null ? Math.max(1, Math.round(active.stk * unitAmmoPrice)) : null,
      };
    });
  }, [
    weapon,
    ballistics.hitboxes,
    ballistics.hitLocations,
    selectedHelmet,
    selectedVest,
    baseDamage,
    falloffMult,
    calibre,
    activeRoundKey,
    assumedHealth,
    rpm,
    availableRounds,
    unitAmmoPrice,
  ]);

  const headRow = zoneRows.find((r) => r.loc.key === "head");
  const chestRow = zoneRows.find((r) => r.loc.key === "torso_upper") ?? zoneRows[0];

  if (!weapon) {
    return (
      <div className="rounded-xl bg-zinc-900/70 border border-zinc-800 p-8 text-center text-xs text-zinc-400">
        No ballistics weapon profiles found in the synced dataset.
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {/* Control Bar */}
      <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-5 gap-3">
        <div>
          <label className="block text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1">
            Weapon ({weapons.length})
          </label>
          <select
            value={weapon.id}
            onChange={(e) => setWeaponId(e.target.value)}
            className="w-full px-2.5 py-2 rounded-lg bg-zinc-950 border border-zinc-700 text-xs text-zinc-100 focus:outline-none focus:border-sky-400/60"
          >
            {weapons.map((w) => (
              <option key={w.id} value={w.id}>
                {w.name} ({w.subcategory})
              </option>
            ))}
          </select>
        </div>

        <div>
          <label className="block text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1">
            Ammo Load ({calibre?.label ?? weapon.calibre})
          </label>
          <div className="flex gap-1">
            {availableRounds.map((r) => {
              const active = r.key === activeRoundKey;
              const short =
                r.key === "HollowPoint" ? "HP" : r.key === "ArmorPiercing" ? "AP" : "FMJ";
              return (
                <button
                  key={r.key}
                  type="button"
                  onClick={() => setRoundKey(r.key)}
                  className={`flex-1 py-2 rounded-lg border text-xs font-mono font-semibold transition-colors cursor-pointer ${
                    active
                      ? "bg-sky-400/20 border-sky-400/50 text-sky-300"
                      : "bg-zinc-950 border-zinc-800 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {short}
                </button>
              );
            })}
          </div>
        </div>

        <div>
          <label className="block text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1">
            Target Body Armor
          </label>
          <select
            value={vestId}
            onChange={(e) => setVestId(e.target.value)}
            className="w-full px-2.5 py-2 rounded-lg bg-zinc-950 border border-zinc-700 text-xs text-zinc-100 focus:outline-none focus:border-sky-400/60"
          >
            <option value="none">No Body Armor (0%)</option>
            {vests.map((v) => (
              <option key={v.id} value={v.id}>
                {v.name} (-{v.reduction}%)
              </option>
            ))}
          </select>
        </div>

        <div>
          <label className="block text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1">
            Target Helmet
          </label>
          <select
            value={helmetId}
            onChange={(e) => setHelmetId(e.target.value)}
            className="w-full px-2.5 py-2 rounded-lg bg-zinc-950 border border-zinc-700 text-xs text-zinc-100 focus:outline-none focus:border-sky-400/60"
          >
            <option value="none">No Helmet (0%)</option>
            {helmets.map((h) => (
              <option key={h.id} value={h.id}>
                {h.name} (-{h.reduction}%)
              </option>
            ))}
          </select>
        </div>

        <div>
          <div className="flex items-center justify-between text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1">
            <span>Engagement Range</span>
            <span className="text-sky-300 font-bold">{distance}m ({Math.round(falloffMult * 100)}%)</span>
          </div>
          <input
            type="range"
            min={0}
            max={600}
            step={10}
            value={distance}
            onChange={(e) => setDistance(Number(e.target.value))}
            className="w-full accent-sky-400 mt-1.5 cursor-pointer"
          />
        </div>
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4">
          <div className="flex items-center gap-1.5 text-[11px] font-mono uppercase tracking-wider text-zinc-500">
            <Target className="h-3.5 w-3.5 text-rose-400" />
            <span>Headshot Kill</span>
          </div>
          <div className="mt-1.5 flex items-baseline gap-2">
            <span className="text-2xl font-mono font-bold tabular-nums text-zinc-100">
              {headRow ? `${headRow.active.stk} shots` : "—"}
            </span>
            <span className="text-xs font-mono text-emerald-400">
              {headRow ? `${headRow.active.ttkMs} ms` : ""}
            </span>
          </div>
          <div className="text-[11px] text-zinc-500 mt-0.5 font-mono">
            {headRow ? `${headRow.active.damage.toFixed(1)} dmg / shot` : ""}
          </div>
        </div>

        <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4">
          <div className="flex items-center gap-1.5 text-[11px] font-mono uppercase tracking-wider text-zinc-500">
            <Shield className="h-3.5 w-3.5 text-sky-400" />
            <span>Upper Torso Kill</span>
          </div>
          <div className="mt-1.5 flex items-baseline gap-2">
            <span className="text-2xl font-mono font-bold tabular-nums text-zinc-100">
              {chestRow ? `${chestRow.active.stk} shots` : "—"}
            </span>
            <span className="text-xs font-mono text-sky-300">
              {chestRow ? `${chestRow.active.ttkMs} ms` : ""}
            </span>
          </div>
          <div className="text-[11px] text-zinc-500 mt-0.5 font-mono">
            {chestRow ? `${chestRow.active.damage.toFixed(1)} dmg / shot` : ""}
          </div>
        </div>

        <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4">
          <div className="flex items-center gap-1.5 text-[11px] font-mono uppercase tracking-wider text-zinc-500">
            <Zap className="h-3.5 w-3.5 text-amber-400" />
            <span>Weapon Output</span>
          </div>
          <div className="mt-1.5 flex items-baseline gap-2">
            <span className="text-2xl font-mono font-bold tabular-nums text-zinc-100">
              {rpm} RPM
            </span>
            <span className="text-xs font-mono text-zinc-400">
              {weapon.muzzleVelocity ? `${weapon.muzzleVelocity} m/s` : ""}
            </span>
          </div>
          <div className="text-[11px] text-zinc-500 mt-0.5 font-mono">
            Base {baseDamage} dmg · Mag {weapon.magSize ?? "—"}
          </div>
        </div>

        <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4">
          <div className="flex items-center gap-1.5 text-[11px] font-mono uppercase tracking-wider text-zinc-500">
            <Crosshair className="h-3.5 w-3.5 text-emerald-400" />
            <span>Ammo Cost / Chest Kill</span>
          </div>
          <div className="mt-1.5 flex items-baseline gap-2">
            <span className="text-2xl font-mono font-bold tabular-nums text-amber-300">
              {chestRow?.costPerKill !== null && chestRow?.costPerKill !== undefined
                ? formatCash(chestRow.costPerKill)
                : "N/A"}
            </span>
          </div>
          <div className="text-[11px] text-zinc-500 mt-0.5 font-mono">
            {unitAmmoPrice !== null
              ? `~${formatCash(Math.max(1, Math.round(unitAmmoPrice)))} / round`
              : "Sync catalog for ammo pricing"}
          </div>
        </div>
      </div>

      {/* Main Split: 12-Zone Hitbox Table + Recoil Pattern */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
        <div className="xl:col-span-8 rounded-xl bg-zinc-900/85 border border-zinc-800 overflow-hidden">
          <div className="px-4 py-3 border-b border-zinc-800 flex items-center justify-between">
            <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
              12-Zone Hitbox Breakdown (100 HP Target @ {distance}m)
            </h3>
            <span className="text-[11px] font-mono text-zinc-500">
              Class: {weapon.weaponClass ?? weapon.subcategory}
            </span>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-xs">
              <thead>
                <tr className="border-b border-zinc-800/80 text-[10px] font-mono uppercase text-zinc-500 bg-zinc-950/60">
                  <th className="text-left px-4 py-2">Zone</th>
                  <th className="text-right px-3 py-2">Mult</th>
                  <th className="text-left px-3 py-2">Protection</th>
                  <th className="text-right px-3 py-2">Dmg</th>
                  <th className="text-right px-3 py-2">STK</th>
                  <th className="text-right px-3 py-2">TTK</th>
                  <th className="text-right px-4 py-2">FMJ / HP / AP (STK)</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-800/60">
                {zoneRows.map((row) => (
                  <tr key={row.loc.key} className="hover:bg-zinc-800/35">
                    <td className="px-4 py-2 font-medium text-zinc-200">
                      {row.loc.label}
                    </td>
                    <td className="px-3 py-2 text-right font-mono tabular-nums text-zinc-400">
                      {row.mult.toFixed(2)}×
                    </td>
                    <td className="px-3 py-2">
                      {row.covering ? (
                        <span className="inline-flex items-center px-1.5 py-0.5 rounded text-[10px] font-mono bg-sky-500/15 text-sky-300 border border-sky-500/30">
                          {row.covering.name} (-{row.active.reductionPct}%)
                        </span>
                      ) : (
                        <span className="text-[10px] font-mono text-zinc-500">Unarmored</span>
                      )}
                    </td>
                    <td className="px-3 py-2 text-right font-mono font-semibold tabular-nums text-zinc-100">
                      {row.active.damage.toFixed(1)}
                    </td>
                    <td className="px-3 py-2 text-right font-mono font-bold tabular-nums text-emerald-400">
                      {row.active.stk}
                    </td>
                    <td className="px-3 py-2 text-right font-mono tabular-nums text-sky-300">
                      {row.active.ttkMs} ms
                    </td>
                    <td className="px-4 py-2 text-right font-mono tabular-nums text-[11px] text-zinc-400">
                      <span>{row.fmj ? row.fmj.stk : "—"}</span>
                      <span className="text-zinc-600"> / </span>
                      <span className="text-amber-300">{row.hp ? row.hp.stk : "—"}</span>
                      <span className="text-zinc-600"> / </span>
                      <span className="text-sky-300">{row.ap ? row.ap.stk : "—"}</span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>

        {/* Right Side: Recoil Pattern & Weapon Telemetry */}
        <div className="xl:col-span-4 space-y-4">
          <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
                Spray / Recoil Pattern
              </h3>
              <span className="text-[10px] font-mono text-zinc-500">
                {weapon.recoilPattern?.length ?? 0} shots
              </span>
            </div>
            {weapon.recoilPattern && weapon.recoilPattern.length >= 2 ? (
              <div className="rounded-lg bg-zinc-950/80 border border-zinc-800/80 p-2">
                <RecoilPatternSvg points={weapon.recoilPattern} className="w-full h-44" />
                <div className="flex items-center justify-between text-[10px] font-mono text-zinc-500 px-1 pt-1">
                  <span className="text-emerald-400">● Shot 1</span>
                  <span className="text-rose-400">● End of Pattern</span>
                </div>
              </div>
            ) : (
              <div className="text-xs text-zinc-500 py-6 text-center">
                No recoil pattern curve for this weapon.
              </div>
            )}
          </div>

          <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 space-y-2.5 text-xs">
            <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
              Ballistic Profile
            </h3>
            <div className="grid grid-cols-2 gap-2">
              <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 p-2.5">
                <div className="text-[10px] text-zinc-500 font-mono">Calibre</div>
                <div className="font-mono font-semibold text-zinc-100 mt-0.5">
                  {calibre?.label ?? weapon.calibre}
                </div>
              </div>
              <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 p-2.5">
                <div className="text-[10px] text-zinc-500 font-mono">Effective Range</div>
                <div className="font-mono font-semibold text-zinc-100 mt-0.5">
                  {weapon.effectiveRange ? `${weapon.effectiveRange}m` : "—"}
                </div>
              </div>
              <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 p-2.5">
                <div className="text-[10px] text-zinc-500 font-mono">Accuracy</div>
                <div className="font-mono font-semibold text-zinc-100 mt-0.5">
                  {weapon.accuracyMoa !== undefined ? `${weapon.accuracyMoa} MOA` : "—"}
                </div>
              </div>
              <div className="rounded-lg bg-zinc-950/70 border border-zinc-800/80 p-2.5">
                <div className="text-[10px] text-zinc-500 font-mono">Drag Model</div>
                <div className="font-mono font-semibold text-zinc-100 mt-0.5 truncate">
                  {calibre?.dragModel ?? "—"}
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
