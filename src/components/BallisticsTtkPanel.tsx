import { useEffect, useId, useMemo, useState } from "react";
import { Crosshair, RotateCcw, Shield, Sliders, Target, User, Zap } from "lucide-react";
import { formatCash } from "../lib/tauri";
import type {
  BallisticsArmour,
  BallisticsCalibre,
  BallisticsData,
  BallisticsWeapon,
  CatalogItem,
} from "../types/economy";

type RecoilStance = "standing" | "crouch" | "prone";
type RecoilViewMode = "target" | "full";

interface AttachmentModSummary {
  vMult: number;
  hMult: number;
  spreadMult: number;
  adsMult: number;
  equipMult: number;
  zoomMult: number;
}

const SLOT_ORDER: string[] = [
  "Muzzle",
  "Underbarrel",
  "Barrel",
  "Grip",
  "Stock",
  "Handguard",
  "Pistolgrip",
  "Sight",
  "CantedSight",
  "Magazine",
  "DustCover",
];

function formatSlotLabel(slot: string): string {
  switch (slot) {
    case "CantedSight":
      return "Canted Sight";
    case "Pistolgrip":
      return "Pistol Grip";
    case "DustCover":
      return "Dust Cover";
    default:
      return slot || "Other";
  }
}

function parseAttachmentModifiers(item: CatalogItem): AttachmentModSummary {
  const out: AttachmentModSummary = {
    vMult: 1,
    hMult: 1,
    spreadMult: 1,
    adsMult: 1,
    equipMult: 1,
    zoomMult: 1,
  };
  const stats = (item.stats ?? {}) as Record<string, unknown>;
  const mods = stats.modifiers;
  if (!Array.isArray(mods)) return out;
  for (const entry of mods) {
    if (!entry || typeof entry !== "object") continue;
    const obj = entry as Record<string, unknown>;
    const attr = typeof obj.attribute === "string" ? obj.attribute : "";
    const op = typeof obj.op === "string" ? obj.op.toLowerCase() : "multiply";
    const val = typeof obj.value === "number" && Number.isFinite(obj.value) ? obj.value : null;
    if (val === null || !op.includes("mul")) continue;
    if (attr === "VerticalRecoilMultiplier") out.vMult *= val;
    else if (attr === "HorizontalRecoilMultiplier") out.hMult *= val;
    else if (attr === "SpreadMultiplier") out.spreadMult *= val;
    else if (attr === "AimTime") out.adsMult *= val;
    else if (attr === "EquipSpeedMultiplier") out.equipMult *= val;
    else if (attr === "AdsZoomMultiplier") out.zoomMult *= val;
  }
  return out;
}

function formatModOptionSummary(item: CatalogItem, mods: AttachmentModSummary): string {
  const parts: string[] = [];
  const pct = (m: number) => `${m < 1 ? "" : "+"}${Math.round((m - 1) * 100)}%`;
  if (Math.abs(mods.vMult - 1) >= 0.005) parts.push(`${pct(mods.vMult)} V`);
  if (Math.abs(mods.hMult - 1) >= 0.005) parts.push(`${pct(mods.hMult)} H`);
  if (Math.abs(mods.spreadMult - 1) >= 0.005) parts.push(`${pct(mods.spreadMult)} Spr`);
  if (Math.abs(mods.adsMult - 1) >= 0.005) parts.push(`${pct(mods.adsMult)} ADS`);
  const priceTag = item.price > 0 ? formatCash(item.price) : "";
  if (parts.length > 0 && priceTag) return `${item.name} (${parts.join(", ")} · ${priceTag})`;
  if (parts.length > 0) return `${item.name} (${parts.join(", ")})`;
  if (priceTag) return `${item.name} (${priceTag})`;
  return item.name;
}

function resolveStanceRecoil(
  weapon: BallisticsWeapon | null,
  stanceTable: BallisticsData["stanceRecoil"],
  stance: RecoilStance
): { v: number; h: number } {
  if (!weapon || !stanceTable) {
    if (stance === "crouch") return { v: 0.85, h: 0.85 };
    if (stance === "prone") return { v: 0.7, h: 0.7 };
    return { v: 1, h: 1 };
  }
  const cls = (weapon.weaponClass ?? weapon.subcategory ?? "").toLowerCase();
  const key = cls.includes("submachine") || cls.includes("smg")
    ? "SMG"
    : cls.includes("light machine") || cls.includes("lmg")
      ? "LMG"
      : cls.includes("marksman") || cls.includes("dmr")
        ? "DMR"
        : cls.includes("sniper")
          ? "SR"
          : cls.includes("shotgun")
            ? "Shotgun"
            : cls.includes("pistol") || cls.includes("sidearm")
              ? "Pistol"
              : "AR";
  const row = stanceTable[key]?.[stance] ?? stanceTable.AR?.[stance];
  return row ? { v: row.v, h: row.h } : { v: 1, h: 1 };
}

function metersToDeg(meters: number, distanceM: number): number {
  return (Math.atan2(meters, Math.max(3, distanceM)) * 180) / Math.PI;
}

function pickNiceGridStep(spanDeg: number): number {
  if (spanDeg <= 3) return 0.5;
  if (spanDeg <= 7) return 1;
  if (spanDeg <= 16) return 2;
  if (spanDeg <= 38) return 5;
  return 10;
}

export interface ComputedRecoilShot {
  shot: number;
  x: number;
  y: number;
  dx: number;
  dy: number;
  sigmaX: number;
  sigmaY: number;
}

function computeRecoilSeries(
  points: { x: number; y: number }[],
  hMult: number,
  vMult: number,
  spreadMult: number,
  randomDeviation: number,
  accuracyMoa: number
): ComputedRecoilShot[] {
  const dev = Math.max(0, randomDeviation) / 100;
  const moaDeg = (Math.max(0, accuracyMoa) / 60) * Math.max(0.1, spreadMult);
  const out: ComputedRecoilShot[] = [
    { shot: 1, x: 0, y: 0, dx: 0, dy: 0, sigmaX: moaDeg, sigmaY: moaDeg },
  ];
  let cx = 0;
  let cy = 0;
  let sumVarX2 = 0;
  let sumVarY2 = 0;
  for (let i = 0; i < points.length; i++) {
    const dx = points[i].x * hMult;
    const dy = points[i].y * vMult;
    cx += dx;
    cy += dy;
    const stepMag = Math.hypot(dx, dy);
    const stepVarX = Math.max(Math.abs(dx), 0.35 * stepMag) * dev;
    const stepVarY = Math.max(Math.abs(dy), 0.35 * stepMag) * dev;
    sumVarX2 += stepVarX * stepVarX;
    sumVarY2 += stepVarY * stepVarY;
    out.push({
      shot: i + 2,
      x: cx,
      y: cy,
      dx,
      dy,
      sigmaX: Math.sqrt(sumVarX2 + moaDeg * moaDeg),
      sigmaY: Math.sqrt(sumVarY2 + moaDeg * moaDeg),
    });
  }
  return out;
}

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
  className = "w-full h-56",
  randomDeviation = 15,
  accuracyMoa = 1.5,
  vMult = 1,
  hMult = 1,
  spreadMult = 1,
  showBaseGhost = false,
  showVariance = true,
  showTarget = false,
  targetDistanceM = 25,
  viewMode = "full",
  hoveredShot = null,
  onHoverShot,
}: {
  points: { x: number; y: number }[];
  className?: string;
  randomDeviation?: number;
  accuracyMoa?: number;
  vMult?: number;
  hMult?: number;
  spreadMult?: number;
  showBaseGhost?: boolean;
  showVariance?: boolean;
  showTarget?: boolean;
  targetDistanceM?: number;
  viewMode?: RecoilViewMode;
  hoveredShot?: number | null;
  onHoverShot?: (shot: ComputedRecoilShot | null) => void;
}) {
  const clipId = useId();
  if (!points || points.length < 2) return null;

  const modSeries = computeRecoilSeries(
    points,
    hMult,
    vMult,
    spreadMult,
    randomDeviation,
    accuracyMoa
  );
  const baseSeries = showBaseGhost
    ? computeRecoilSeries(points, 1, 1, 1, randomDeviation, accuracyMoa)
    : null;

  const w = 280;
  const h = 240;
  const padL = 26;
  const padR = 14;
  const padT = 20;
  const padB = 16;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;

  const allSeries = baseSeries ? [...modSeries, ...baseSeries] : modSeries;
  const maxAbsX = Math.max(
    ...allSeries.map((p) => Math.abs(p.x) + (showVariance ? p.sigmaX : 0)),
    0.4
  );
  const minYData = Math.min(...allSeries.map((p) => p.y), 0);
  const maxYData = Math.max(
    ...allSeries.map((p) => p.y + (showVariance ? p.sigmaY : 0)),
    0.5
  );
  const modMaxY = Math.max(...modSeries.map((p) => p.y), 0);
  const modMaxAbsX = Math.max(...modSeries.map((p) => Math.abs(p.x)), 0);

  const safeDist = Math.max(5, targetDistanceM);
  const headTopDeg = metersToDeg(0.5, safeDist);
  const bodyBottomDeg = metersToDeg(-0.78, safeDist);
  const shoulderHalfDeg = metersToDeg(0.28, safeDist);

  let scaleX: number;
  let scaleY: number;
  let viewMinY: number;
  let viewMaxY: number;
  let xBoostLabel = "1:1";

  if (viewMode === "target") {
    // True 1:1 physical angular scale framed around the 1.80m operator target
    viewMinY = Math.min(bodyBottomDeg, minYData - 0.25);
    const idealTop = Math.max(
      headTopDeg * 2.4,
      Math.min(maxYData + 0.5, Math.max(headTopDeg * 5.2, 6.0))
    );
    viewMaxY = idealTop;
    const spanY = Math.max(viewMaxY - viewMinY, 2.0);
    const spanX = Math.max(
      Math.max(shoulderHalfDeg * 3.8, Math.min(maxAbsX * 2.2, spanY * 1.15)),
      2.0
    );
    const degPerPx = Math.max(spanX / plotW, spanY / plotH);
    scaleX = 1 / degPerPx;
    scaleY = 1 / degPerPx;
    xBoostLabel = `1:1 @ ${safeDist}m`;
  } else {
    // Full Spray mode: fit all shots, with gentle horizontal clarity boost on tall AR curves
    viewMinY = Math.min(minYData, showTarget ? Math.max(bodyBottomDeg, -maxYData * 0.18) : 0);
    viewMaxY = Math.max(maxYData, showTarget ? headTopDeg * 1.25 : 1.0);
    const spanY = Math.max(viewMaxY - viewMinY, 2.5);
    const rawSpanX = Math.max(maxAbsX * 2.2, showTarget ? shoulderHalfDeg * 2.8 : 1.0);
    scaleY = plotH / spanY;
    const naturalScaleX = plotW / rawSpanX;
    const maxBoost = 3.2;
    const targetScaleX = Math.min(naturalScaleX, scaleY * maxBoost);
    scaleX = Math.max(Math.min(naturalScaleX, scaleY), targetScaleX);
    const ratio = scaleX / scaleY;
    xBoostLabel = ratio > 1.15 ? `X ×${ratio.toFixed(1)}` : "1:1";
  }

  const cx0 = padL + plotW / 2;
  const mapX = (x: number) => cx0 + x * scaleX;
  const mapY = (y: number) => padT + plotH - (y - viewMinY) * scaleY;

  const yStep = pickNiceGridStep(viewMaxY - viewMinY);
  const yTicks: number[] = [];
  const startTick = Math.ceil(viewMinY / yStep) * yStep;
  for (let v = startTick; v <= viewMaxY + 0.001; v += yStep) {
    yTicks.push(Number(v.toFixed(2)));
  }

  const shotsAboveFrame =
    viewMode === "target" ? modSeries.filter((p) => p.y > viewMaxY).length : 0;

  // Build to-scale 1.80m tactical operator silhouette (Shot 1 = center chest @ 1.30m)
  const renderPlayerSilhouette = () => {
    if (!showTarget) return null;
    const px = (m: number) => mapX(metersToDeg(m, safeDist));
    const py = (m: number) => mapY(metersToDeg(m, safeDist));
    const headCx = px(0);
    const headCy = py(0.38);
    const headRx = Math.max(1.2, Math.abs(px(0.095) - px(0)));
    const headRy = Math.max(1.5, Math.abs(py(0.5) - py(0.38)));

    const torsoPath = [
      `M ${px(-0.06).toFixed(1)} ${py(0.26).toFixed(1)}`,
      `L ${px(0.06).toFixed(1)} ${py(0.26).toFixed(1)}`,
      `L ${px(0.08).toFixed(1)} ${py(0.18).toFixed(1)}`,
      `L ${px(0.24).toFixed(1)} ${py(0.14).toFixed(1)}`,
      `L ${px(0.29).toFixed(1)} ${py(-0.36).toFixed(1)}`,
      `L ${px(0.21).toFixed(1)} ${py(-0.36).toFixed(1)}`,
      `L ${px(0.17).toFixed(1)} ${py(-0.08).toFixed(1)}`,
      `L ${px(0.16).toFixed(1)} ${py(-0.44).toFixed(1)}`,
      `L ${px(0.14).toFixed(1)} ${py(-1.28).toFixed(1)}`,
      `L ${px(0.04).toFixed(1)} ${py(-1.28).toFixed(1)}`,
      `L ${px(0.02).toFixed(1)} ${py(-0.52).toFixed(1)}`,
      `L ${px(-0.02).toFixed(1)} ${py(-0.52).toFixed(1)}`,
      `L ${px(-0.04).toFixed(1)} ${py(-1.28).toFixed(1)}`,
      `L ${px(-0.14).toFixed(1)} ${py(-1.28).toFixed(1)}`,
      `L ${px(-0.16).toFixed(1)} ${py(-0.44).toFixed(1)}`,
      `L ${px(-0.17).toFixed(1)} ${py(-0.08).toFixed(1)}`,
      `L ${px(-0.21).toFixed(1)} ${py(-0.36).toFixed(1)}`,
      `L ${px(-0.29).toFixed(1)} ${py(-0.36).toFixed(1)}`,
      `L ${px(-0.24).toFixed(1)} ${py(0.14).toFixed(1)}`,
      `L ${px(-0.08).toFixed(1)} ${py(0.18).toFixed(1)}`,
      "Z",
    ].join(" ");

    return (
      <g className="pointer-events-none">
        <path
          d={torsoPath}
          fill="rgba(148, 163, 184, 0.13)"
          stroke="rgba(148, 163, 184, 0.34)"
          strokeWidth="1"
          strokeLinejoin="round"
        />
        <ellipse
          cx={headCx}
          cy={headCy}
          rx={headRx}
          ry={headRy}
          fill="rgba(244, 63, 94, 0.14)"
          stroke="rgba(244, 63, 94, 0.45)"
          strokeWidth="1"
        />
        {/* Chest plate reference box */}
        <rect
          x={px(-0.13)}
          y={py(0.12)}
          width={Math.max(2, px(0.13) - px(-0.13))}
          height={Math.max(2, py(-0.22) - py(0.12))}
          rx="2"
          fill="none"
          stroke="rgba(16, 185, 129, 0.28)"
          strokeDasharray="2 2"
          strokeWidth="0.9"
        />
      </g>
    );
  };

  const modPoly = modSeries
    .map((p) => `${mapX(p.x).toFixed(1)},${mapY(p.y).toFixed(1)}`)
    .join(" ");
  const basePoly = baseSeries
    ? baseSeries.map((p) => `${mapX(p.x).toFixed(1)},${mapY(p.y).toFixed(1)}`).join(" ")
    : null;

  const firstPt = modSeries[0];
  const lastPt = modSeries[modSeries.length - 1];

  return (
    <svg
      viewBox={`0 0 ${w} ${h}`}
      className={className}
      onMouseLeave={() => onHoverShot?.(null)}
    >
      <defs>
        <clipPath id={clipId}>
          <rect x={padL} y={padT} width={plotW} height={plotH} />
        </clipPath>
      </defs>

      {/* Degree Gridlines & Y-Axis Labels */}
      {yTicks.map((tick) => {
        const ty = mapY(tick);
        if (ty < padT - 1 || ty > padT + plotH + 1) return null;
        return (
          <g key={tick}>
            <line
              x1={padL}
              y1={ty}
              x2={w - padR}
              y2={ty}
              stroke={tick === 0 ? "#3f3f46" : "#1f2430"}
              strokeDasharray={tick === 0 ? "3 3" : "2 3"}
              strokeWidth={tick === 0 ? "1" : "0.75"}
            />
            <text
              x={padL - 4}
              y={ty + 3}
              textAnchor="end"
              fill="#71717a"
              fontSize="7.5"
              fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace"
            >
              {tick === 0 ? "0°" : `${tick > 0 ? "+" : ""}${tick}°`}
            </text>
          </g>
        );
      })}

      {/* Vertical center axis (x = 0°) */}
      <line
        x1={mapX(0)}
        y1={padT}
        x2={mapX(0)}
        y2={padT + plotH}
        stroke="#27272a"
        strokeDasharray="3 3"
        strokeWidth="1"
      />

      {/* Top Scale & Telemetry Caption */}
      <text
        x={padL}
        y={12}
        textAnchor="start"
        fill="#a1a1aa"
        fontSize="8"
        fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace"
      >
        {`Climb ${modMaxY.toFixed(1)}° · Drift ±${modMaxAbsX.toFixed(1)}°`}
      </text>
      <text
        x={w - padR}
        y={12}
        textAnchor="end"
        fill="#71717a"
        fontSize="8"
        fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace"
      >
        {xBoostLabel}
      </text>

      {/* Clipped Plot Area */}
      <g clipPath={`url(#${clipId})`}>
        {renderPlayerSilhouette()}

        {/* Unmodified Base Recoil Ghost */}
        {basePoly && (
          <polyline
            fill="none"
            stroke="#52525b"
            strokeWidth="1.4"
            strokeDasharray="3 3"
            strokeLinejoin="round"
            strokeLinecap="round"
            points={basePoly}
          />
        )}

        {/* Per-Shot Variance Ellipses */}
        {showVariance &&
          modSeries.slice(1).map((p) => {
            const rx = Math.max(1.2, p.sigmaX * scaleX);
            const ry = Math.max(1.2, p.sigmaY * scaleY);
            const isHovered = hoveredShot === p.shot;
            return (
              <ellipse
                key={`var-${p.shot}`}
                cx={mapX(p.x)}
                cy={mapY(p.y)}
                rx={rx}
                ry={ry}
                fill={
                  isHovered ? "rgba(251, 191, 36, 0.22)" : "rgba(56, 189, 248, 0.08)"
                }
                stroke={
                  isHovered ? "rgba(251, 191, 36, 0.85)" : "rgba(56, 189, 248, 0.24)"
                }
                strokeWidth={isHovered ? "1.1" : "0.65"}
                className="pointer-events-none"
              />
            );
          })}

        {/* Active Modified Recoil Polyline */}
        <polyline
          fill="none"
          stroke="#38bdf8"
          strokeWidth="1.75"
          strokeLinejoin="round"
          strokeLinecap="round"
          points={modPoly}
        />

        {/* Intermediate Shot Dots + Hover Targets */}
        {modSeries.slice(1, -1).map((p) => {
          const isHovered = hoveredShot === p.shot;
          return (
            <g
              key={`pt-${p.shot}`}
              onMouseEnter={() => onHoverShot?.(p)}
              className="cursor-crosshair"
            >
              <circle
                cx={mapX(p.x)}
                cy={mapY(p.y)}
                r={isHovered ? 3.2 : 1.6}
                fill={isHovered ? "#fbbf24" : "#7dd3fc"}
                fillOpacity={isHovered ? 1 : 0.9}
              />
              {onHoverShot && (
                <circle cx={mapX(p.x)} cy={mapY(p.y)} r={6} fill="transparent" />
              )}
            </g>
          );
        })}

        {/* Shot 1 (Start) & End of Pattern */}
        <g
          onMouseEnter={() => onHoverShot?.(firstPt)}
          className="cursor-crosshair"
        >
          <circle cx={mapX(firstPt.x)} cy={mapY(firstPt.y)} r={3.5} fill="#10b981" />
          {onHoverShot && (
            <circle cx={mapX(firstPt.x)} cy={mapY(firstPt.y)} r={7} fill="transparent" />
          )}
        </g>
        <g
          onMouseEnter={() => onHoverShot?.(lastPt)}
          className="cursor-crosshair"
        >
          <circle
            cx={mapX(lastPt.x)}
            cy={mapY(lastPt.y)}
            r={hoveredShot === lastPt.shot ? 4 : 3}
            fill={hoveredShot === lastPt.shot ? "#fbbf24" : "#f43f5e"}
          />
          {onHoverShot && (
            <circle cx={mapX(lastPt.x)} cy={mapY(lastPt.y)} r={7} fill="transparent" />
          )}
        </g>
      </g>

      {/* Overflow Hint in Target Scale Mode */}
      {shotsAboveFrame > 0 && (
        <text
          x={w / 2}
          y={h - 4}
          textAnchor="middle"
          fill="#fbbf24"
          fontSize="7.5"
          fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace"
        >
          {`+${shotsAboveFrame} shots climb above frame · switch to Full Spray`}
        </text>
      )}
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
  const [distance, setDistance] = useState<number>(25);

  // Interactive Recoil Lab & Attachment Builder state
  const [selectedAttachments, setSelectedAttachments] = useState<Record<string, string>>({});
  const [stance, setStance] = useState<RecoilStance>("standing");
  const [focusActive, setFocusActive] = useState<boolean>(false);
  const [recoilViewMode, setRecoilViewMode] = useState<RecoilViewMode>("target");
  const [showVariance, setShowVariance] = useState<boolean>(true);
  const [showTarget, setShowTarget] = useState<boolean>(true);
  const [hoveredShot, setHoveredShot] = useState<ComputedRecoilShot | null>(null);

  const weapon: BallisticsWeapon | null =
    weapons.find((w) => w.id === weaponId) ?? weapons[0] ?? null;

  useEffect(() => {
    setSelectedAttachments({});
    setHoveredShot(null);
  }, [weapon?.id]);

  // Compatible attachments grouped by slot for the active weapon
  const compatibleSlots = useMemo(() => {
    if (!weapon) return [];
    const slugLower = weapon.slug.toLowerCase();
    const bySlot = new Map<string, { item: CatalogItem; mods: AttachmentModSummary }[]>();

    for (const item of catalogItems) {
      if (item.category.toLowerCase() !== "attachment") continue;
      const stats = (item.stats ?? {}) as Record<string, unknown>;
      const fits = stats.fits;
      if (!Array.isArray(fits)) continue;
      const matches = fits.some(
        (f) => typeof f === "string" && f.toLowerCase() === slugLower
      );
      if (!matches) continue;
      const slot = item.slot || "Other";
      const list = bySlot.get(slot) ?? [];
      list.push({ item, mods: parseAttachmentModifiers(item) });
      bySlot.set(slot, list);
    }

    const entries = Array.from(bySlot.entries()).map(([slot, list]) => {
      list.sort((a, b) => a.item.name.localeCompare(b.item.name));
      return { slot, label: formatSlotLabel(slot), items: list };
    });

    entries.sort((a, b) => {
      const ia = SLOT_ORDER.indexOf(a.slot);
      const ib = SLOT_ORDER.indexOf(b.slot);
      const ra = ia === -1 ? 999 : ia;
      const rb = ib === -1 ? 999 : ib;
      return ra - rb || a.label.localeCompare(b.label);
    });
    return entries;
  }, [weapon, catalogItems]);

  const weaponCatalogItem = useMemo(() => {
    if (!weapon) return null;
    return (
      catalogItems.find(
        (it) =>
          it.id.toLowerCase() === weapon.id.toLowerCase() ||
          ((it.stats as Record<string, unknown> | undefined)?.metaforgeSlug as string | undefined)
            ?.toLowerCase() === weapon.slug.toLowerCase()
      ) ?? null
    );
  }, [weapon, catalogItems]);

  const buildStats = useMemo(() => {
    let attV = 1;
    let attH = 1;
    let attSpread = 1;
    let attAds = 1;
    let attCost = 0;
    let equippedCount = 0;

    for (const slotEntry of compatibleSlots) {
      const chosenId = selectedAttachments[slotEntry.slot];
      if (!chosenId) continue;
      const found = slotEntry.items.find((x) => x.item.id === chosenId);
      if (!found) continue;
      equippedCount += 1;
      attV *= found.mods.vMult;
      attH *= found.mods.hMult;
      attSpread *= found.mods.spreadMult;
      attAds *= found.mods.adsMult;
      if (found.item.price > 0) attCost += found.item.price;
    }

    const stanceMult = resolveStanceRecoil(weapon, ballistics.stanceRecoil, stance);
    const focusMult = focusActive
      ? Math.max(0.1, 1 - (weapon?.focusRecoilReduction ?? 15) / 100)
      : 1;

    const totalVMult = attV * stanceMult.v * focusMult;
    const totalHMult = attH * stanceMult.h * focusMult;
    const totalSpreadMult = attSpread;
    const totalAdsMult = attAds;

    const baseAttrs = (weaponCatalogItem?.stats as Record<string, unknown> | undefined)
      ?.attributes as Record<string, unknown> | undefined;
    const baseAdsSec =
      typeof baseAttrs?.AimTime === "number" && Number.isFinite(baseAttrs.AimTime)
        ? baseAttrs.AimTime
        : null;

    return {
      totalVMult,
      totalHMult,
      totalSpreadMult,
      totalAdsMult,
      attCost,
      equippedCount,
      baseWeaponPrice: weaponCatalogItem?.price ?? 0,
      baseAdsSec,
      effectiveAdsSec: baseAdsSec !== null ? baseAdsSec * totalAdsMult : null,
      hasAnyModifier: equippedCount > 0 || stance !== "standing" || focusActive,
    };
  }, [
    compatibleSlots,
    selectedAttachments,
    weapon,
    ballistics.stanceRecoil,
    stance,
    focusActive,
    weaponCatalogItem,
  ]);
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

      {/* Weapon Attachments & Stance Recoil Lab Bar */}
      <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Sliders className="h-3.5 w-3.5 text-sky-400" />
            <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
              Attachments &amp; Stance (Live Recoil Preview)
            </h3>
            {buildStats.equippedCount > 0 && (
              <span className="px-2 py-0.5 rounded-full bg-sky-400/15 border border-sky-400/40 text-[10px] font-mono font-semibold text-sky-300">
                {buildStats.equippedCount} equipped · +{formatCash(buildStats.attCost)}
              </span>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {/* Stance Switcher */}
            <div className="inline-flex rounded-lg border border-zinc-800 bg-zinc-950 p-0.5 text-[11px] font-mono">
              {(["standing", "crouch", "prone"] as RecoilStance[]).map((st) => (
                <button
                  key={st}
                  type="button"
                  onClick={() => setStance(st)}
                  className={`px-2 py-1 rounded-md capitalize transition-colors cursor-pointer ${
                    stance === st
                      ? "bg-sky-400/20 text-sky-300 font-semibold"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {st === "standing" ? "Stand" : st === "crouch" ? "Crouch" : "Prone"}
                </button>
              ))}
            </div>

            {/* Focus Toggle */}
            <button
              type="button"
              onClick={() => setFocusActive((v) => !v)}
              className={`px-2.5 py-1 rounded-lg border text-[11px] font-mono font-semibold transition-colors cursor-pointer ${
                focusActive
                  ? "bg-emerald-500/15 border-emerald-500/40 text-emerald-300"
                  : "bg-zinc-950 border-zinc-800 text-zinc-400 hover:text-zinc-200"
              }`}
              title={`Apply focus recoil reduction (-${weapon.focusRecoilReduction ?? 15}%)`}
            >
              Focus (-{weapon.focusRecoilReduction ?? 15}%)
            </button>

            {buildStats.hasAnyModifier && (
              <button
                type="button"
                onClick={() => {
                  setSelectedAttachments({});
                  setStance("standing");
                  setFocusActive(false);
                }}
                className="inline-flex items-center gap-1 px-2 py-1 rounded-lg border border-zinc-800 bg-zinc-950 hover:bg-zinc-800 text-[11px] font-mono text-zinc-300 transition-colors cursor-pointer"
              >
                <RotateCcw className="h-3 w-3" />
                <span>Reset</span>
              </button>
            )}
          </div>
        </div>

        {/* Compatible Attachment Slot Selectors */}
        {compatibleSlots.length > 0 ? (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-2.5">
            {compatibleSlots.map((slotEntry) => (
              <div key={slotEntry.slot}>
                <label className="block text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-1">
                  {slotEntry.label} ({slotEntry.items.length})
                </label>
                <select
                  value={selectedAttachments[slotEntry.slot] ?? ""}
                  onChange={(e) => {
                    const val = e.target.value;
                    setSelectedAttachments((prev) => {
                      const next = { ...prev };
                      if (!val) delete next[slotEntry.slot];
                      else next[slotEntry.slot] = val;
                      return next;
                    });
                  }}
                  className="w-full px-2 py-1.5 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-200 focus:outline-none focus:border-sky-400/60"
                >
                  <option value="">None (Stock)</option>
                  {slotEntry.items.map(({ item, mods }) => (
                    <option key={item.id} value={item.id}>
                      {formatModOptionSummary(item, mods)}
                    </option>
                  ))}
                </select>
              </div>
            ))}
          </div>
        ) : (
          <div className="text-[11px] text-zinc-500">
            No compatible attachments listed for {weapon.name} (click{" "}
            <span className="text-zinc-300">Sync Patch Stats</span> to refresh attachment compatibility).
          </div>
        )}

        {/* Live Combined Modifier Readout */}
        <div className="flex flex-wrap items-center gap-2 pt-1 border-t border-zinc-800/70 text-[11px] font-mono">
          {[
            { label: "Vert Recoil", mult: buildStats.totalVMult },
            { label: "Horiz Recoil", mult: buildStats.totalHMult },
            { label: "Spread / MOA", mult: buildStats.totalSpreadMult },
            { label: "ADS Time", mult: buildStats.totalAdsMult },
          ].map((stat) => {
            const deltaPct = Math.round((stat.mult - 1) * 100);
            const tone =
              deltaPct < 0
                ? "bg-emerald-500/12 border-emerald-500/35 text-emerald-300"
                : deltaPct > 0
                  ? "bg-rose-500/12 border-rose-500/35 text-rose-300"
                  : "bg-zinc-950 border-zinc-800 text-zinc-400";
            return (
              <span
                key={stat.label}
                className={`px-2 py-0.5 rounded border ${tone}`}
              >
                {stat.label}: {deltaPct === 0 ? "Base" : `${deltaPct > 0 ? "+" : ""}${deltaPct}%`}
              </span>
            );
          })}
          {buildStats.effectiveAdsSec !== null && (
            <span className="px-2 py-0.5 rounded border border-zinc-800 bg-zinc-950 text-zinc-300">
              ADS: {Math.round(buildStats.effectiveAdsSec * 1000)} ms
            </span>
          )}
          {buildStats.baseWeaponPrice > 0 && buildStats.attCost > 0 && (
            <span className="ml-auto px-2 py-0.5 rounded border border-amber-500/35 bg-amber-500/10 text-amber-300">
              Build Total: {formatCash(buildStats.baseWeaponPrice + buildStats.attCost)}
            </span>
          )}
        </div>
      </div>

      {/* Main Split: 12-Zone Hitbox Table + Interactive Recoil Lab */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
        <div className="xl:col-span-7 rounded-xl bg-zinc-900/85 border border-zinc-800 overflow-hidden">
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

        {/* Right Side: Interactive Recoil Lab & Weapon Telemetry */}
        <div className="xl:col-span-5 space-y-4">
          <div className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h3 className="text-xs font-mono font-semibold uppercase tracking-wider text-zinc-200">
                  Spray / Recoil Pattern
                </h3>
                <div className="text-[10px] font-mono text-zinc-500">
                  {weapon.recoilPattern?.length ?? 0} shots · ±
                  {weapon.randomDeviation ?? 15}% random deviation
                </div>
              </div>

              {/* View Mode + Overlay Toggles */}
              <div className="flex flex-wrap items-center gap-1.5">
                <div className="inline-flex rounded-lg border border-zinc-800 bg-zinc-950 p-0.5 text-[10px] font-mono">
                  <button
                    type="button"
                    onClick={() => setRecoilViewMode("target")}
                    className={`px-2 py-0.5 rounded transition-colors cursor-pointer ${
                      recoilViewMode === "target"
                        ? "bg-sky-400/20 text-sky-300 font-semibold"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    Target Scale
                  </button>
                  <button
                    type="button"
                    onClick={() => setRecoilViewMode("full")}
                    className={`px-2 py-0.5 rounded transition-colors cursor-pointer ${
                      recoilViewMode === "full"
                        ? "bg-sky-400/20 text-sky-300 font-semibold"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    Full Spray
                  </button>
                </div>

                <button
                  type="button"
                  onClick={() => setShowVariance((v) => !v)}
                  className={`px-2 py-1 rounded-md border text-[10px] font-mono transition-colors cursor-pointer ${
                    showVariance
                      ? "bg-sky-400/15 border-sky-400/40 text-sky-300"
                      : "bg-zinc-950 border-zinc-800 text-zinc-500 hover:text-zinc-300"
                  }`}
                >
                  Variance
                </button>

                <button
                  type="button"
                  onClick={() => setShowTarget((v) => !v)}
                  className={`inline-flex items-center gap-1 px-2 py-1 rounded-md border text-[10px] font-mono transition-colors cursor-pointer ${
                    showTarget
                      ? "bg-emerald-500/15 border-emerald-500/40 text-emerald-300"
                      : "bg-zinc-950 border-zinc-800 text-zinc-500 hover:text-zinc-300"
                  }`}
                >
                  <User className="h-3 w-3" />
                  <span>Target</span>
                </button>
              </div>
            </div>

            {/* Quick Target Distance Presets (synced with Engagement Range) */}
            {showTarget && (
              <div className="flex items-center justify-between gap-2 text-[10px] font-mono">
                <span className="text-zinc-500">
                  1.80m Operator @ <span className="text-zinc-200">{distance}m</span> (Shot 1 = Chest)
                </span>
                <div className="flex items-center gap-1">
                  {[10, 25, 50, 100].map((m) => (
                    <button
                      key={m}
                      type="button"
                      onClick={() => setDistance(m)}
                      className={`px-1.5 py-0.5 rounded border transition-colors cursor-pointer ${
                        distance === m
                          ? "bg-sky-400/20 border-sky-400/50 text-sky-300 font-semibold"
                          : "bg-zinc-950 border-zinc-800 text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      {m}m
                    </button>
                  ))}
                </div>
              </div>
            )}

            {weapon.recoilPattern && weapon.recoilPattern.length >= 2 ? (
              <div className="rounded-lg bg-zinc-950/80 border border-zinc-800/80 p-2 space-y-1.5">
                <RecoilPatternSvg
                  points={weapon.recoilPattern}
                  className="w-full h-64"
                  randomDeviation={weapon.randomDeviation ?? 15}
                  accuracyMoa={weapon.accuracyMoa ?? 1.5}
                  vMult={buildStats.totalVMult}
                  hMult={buildStats.totalHMult}
                  spreadMult={buildStats.totalSpreadMult}
                  showBaseGhost={buildStats.hasAnyModifier}
                  showVariance={showVariance}
                  showTarget={showTarget}
                  targetDistanceM={distance}
                  viewMode={recoilViewMode}
                  hoveredShot={hoveredShot?.shot ?? null}
                  onHoverShot={setHoveredShot}
                />

                {/* Interactive Shot Hover Telemetry / Legend */}
                <div className="flex flex-wrap items-center justify-between gap-1.5 text-[10px] font-mono text-zinc-500 px-1 pt-1 border-t border-zinc-800/70">
                  {hoveredShot ? (
                    <span className="text-amber-300">
                      Shot #{hoveredShot.shot} · Pitch +{hoveredShot.y.toFixed(2)}° · Yaw{" "}
                      {hoveredShot.x >= 0 ? "+" : ""}
                      {hoveredShot.x.toFixed(2)}° · Var ±{hoveredShot.sigmaX.toFixed(2)}° / ±
                      {hoveredShot.sigmaY.toFixed(2)}°
                    </span>
                  ) : (
                    <>
                      <div className="flex items-center gap-2.5">
                        <span className="text-emerald-400">● Shot 1</span>
                        <span className="text-rose-400">● End</span>
                        {buildStats.hasAnyModifier && (
                          <span className="text-zinc-400">--- Base</span>
                        )}
                      </div>
                      <span>Hover any shot for variance</span>
                    </>
                  )}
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
