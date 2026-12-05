import React, { useEffect, useState } from "react";
import {
  ArrowDownRight,
  ArrowUpRight,
  Crosshair,
  Package,
  SlidersHorizontal,
  Truck,
} from "lucide-react";
import rawGameIconMap from "../data/gameIconMap.json";

interface GameIconManifest {
  gameBuild: string;
  iconCount: number;
  byIconPath: Record<string, string>;
  byItemId: Record<string, string>;
  byName: Record<string, string>;
}

const gameIconMap = rawGameIconMap as GameIconManifest;

export function resolveGameIconUrl(opts: {
  iconPath?: string | null;
  itemId?: string | null;
  name?: string | null;
}): string | null {
  if (opts.iconPath && gameIconMap.byIconPath[opts.iconPath]) {
    return gameIconMap.byIconPath[opts.iconPath];
  }
  if (opts.itemId && gameIconMap.byItemId[opts.itemId]) {
    return gameIconMap.byItemId[opts.itemId];
  }
  if (opts.name) {
    const lower = opts.name.trim().toLowerCase();
    if (gameIconMap.byName[lower]) {
      return gameIconMap.byName[lower];
    }
    const base = lower.split("[")[0]?.trim();
    if (base && gameIconMap.byName[base]) {
      return gameIconMap.byName[base];
    }
  }
  return null;
}

export type ItemIconSize = "xs" | "sm" | "md" | "lg";

interface ItemIconProps {
  name?: string | null;
  itemId?: string | null;
  iconPath?: string | null;
  category?: string | null;
  slot?: string | null;
  size?: ItemIconSize;
  showFrame?: boolean;
  className?: string;
}

const SIZE_MAP: Record<ItemIconSize, { box: string; svg: string }> = {
  xs: { box: "w-5 h-5 rounded", svg: "w-3.5 h-3.5" },
  sm: { box: "w-7 h-7 rounded-md", svg: "w-4 h-4" },
  md: { box: "w-9 h-9 rounded-lg", svg: "w-5 h-5" },
  lg: { box: "w-12 h-12 rounded-xl", svg: "w-7 h-7" },
};

interface CategoryStyle {
  frame: string;
  text: string;
  pill: string;
  label: string;
}

const CATEGORY_STYLES: Record<string, CategoryStyle> = {
  weapon: {
    frame: "bg-amber-500/12 border-amber-500/30 shadow-[inset_0_1px_0_rgba(245,158,11,0.2)]",
    text: "text-amber-400",
    pill: "bg-amber-500/15 text-amber-300 border-amber-500/30",
    label: "Weapon",
  },
  vehicle: {
    frame: "bg-sky-500/12 border-sky-500/30 shadow-[inset_0_1px_0_rgba(14,165,233,0.2)]",
    text: "text-sky-400",
    pill: "bg-sky-500/15 text-sky-300 border-sky-500/30",
    label: "Vehicle",
  },
  attachment: {
    frame: "bg-violet-500/12 border-violet-500/30 shadow-[inset_0_1px_0_rgba(139,92,246,0.2)]",
    text: "text-violet-400",
    pill: "bg-violet-500/15 text-violet-300 border-violet-500/30",
    label: "Attachment",
  },
  armor: {
    frame: "bg-indigo-500/12 border-indigo-500/30 shadow-[inset_0_1px_0_rgba(99,102,241,0.2)]",
    text: "text-indigo-400",
    pill: "bg-indigo-500/15 text-indigo-300 border-indigo-500/30",
    label: "Armor",
  },
  medical: {
    frame: "bg-emerald-500/12 border-emerald-500/30 shadow-[inset_0_1px_0_rgba(16,185,129,0.2)]",
    text: "text-emerald-400",
    pill: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
    label: "Medical",
  },
  throwable: {
    frame: "bg-rose-500/12 border-rose-500/30 shadow-[inset_0_1px_0_rgba(244,63,94,0.2)]",
    text: "text-rose-400",
    pill: "bg-rose-500/15 text-rose-300 border-rose-500/30",
    label: "Throwable",
  },
  ammo: {
    frame: "bg-yellow-500/12 border-yellow-500/30 shadow-[inset_0_1px_0_rgba(234,179,8,0.2)]",
    text: "text-yellow-400",
    pill: "bg-yellow-500/15 text-yellow-300 border-yellow-500/30",
    label: "Ammo",
  },
  utility: {
    frame: "bg-teal-500/12 border-teal-500/30 shadow-[inset_0_1px_0_rgba(20,184,166,0.2)]",
    text: "text-teal-400",
    pill: "bg-teal-500/15 text-teal-300 border-teal-500/30",
    label: "Utility",
  },
};

function getCategoryStyle(category?: string | null): CategoryStyle {
  const key = (category ?? "utility").toLowerCase();
  return CATEGORY_STYLES[key] ?? CATEGORY_STYLES.utility;
}

type SilhouetteKind =
  | "rifle"
  | "sniper"
  | "shotgun"
  | "smg"
  | "lmg"
  | "pistol"
  | "launcher"
  | "bow"
  | "optic"
  | "suppressor"
  | "magazine"
  | "grip"
  | "barrel"
  | "rail"
  | "ghillie"
  | "heavy_armor"
  | "armor"
  | "attack_heli"
  | "heli"
  | "tank"
  | "aa_ifv"
  | "humvee"
  | "pickup"
  | "buggy"
  | "shell"
  | "ammo"
  | "defib"
  | "medkit"
  | "smoke"
  | "frag"
  | "fuel"
  | "utility";

function classifySilhouette(
  name?: string | null,
  category?: string | null,
  slot?: string | null
): SilhouetteKind {
  const n = (name ?? "").toLowerCase();
  const c = (category ?? "").toLowerCase();
  const s = (slot ?? "").toLowerCase();

  // Vehicles
  if (c === "vehicle" || s === "vehicle") {
    if (n.includes("havoc") || n.includes("ah-6") || n.includes("rocket") || n.includes("minigun") && n.includes("ah")) {
      return "attack_heli";
    }
    if (n.includes("mh-6") || n.includes("lakota") || n.includes("heli") || n.includes("chopper")) {
      return "heli";
    }
    if (n.includes("l2a6") || n.includes("t-72") || n.includes("t72") || n.includes("sph-2") || n.includes("tank") || n.includes("abrams")) {
      return "tank";
    }
    if (n.includes("gepard") || n.includes("bobcat") || n.includes("flak") || n.includes("ifv") || n.includes("apc")) {
      return "aa_ifv";
    }
    if (n.includes("buggy") || n.includes("dune")) {
      return "buggy";
    }
    if (n.includes("humvee") || n.includes("wolf")) {
      return "humvee";
    }
    return "pickup"; // Kodiak, Ural, transport trucks
  }

  // Weapons
  if (c === "weapon" || s === "primary" || s === "secondary" || s === "launcher") {
    if (n.includes("bow")) return "bow";
    if (
      s === "launcher" ||
      n.includes("maaws") ||
      n.includes("verba") ||
      n.includes("mgl") ||
      n.includes("rpg") ||
      n.includes("launcher") ||
      n.includes("at4") ||
      n.includes("javelin")
    ) {
      return "launcher";
    }
    if (
      s === "secondary" ||
      n.includes("ggx") ||
      n.includes("mk22") ||
      n.includes("pistol") ||
      n.includes("glock") ||
      n.includes("1911") ||
      n.includes("p226") ||
      n.includes("sidearm")
    ) {
      return "pistol";
    }
    if (
      n.includes("m500") ||
      n.includes("mp43") ||
      n.includes("judge") ||
      n.includes("shotgun") ||
      n.includes("12g") ||
      n.includes("benelli") ||
      n.includes("spas")
    ) {
      return "shotgun";
    }
    if (
      n.includes("m249") ||
      n.includes("pkm") ||
      n.includes("saw") ||
      n.includes("lmg") ||
      n.includes("mg") && !n.includes("mgl")
    ) {
      return "lmg";
    }
    if (
      n.includes("m24") ||
      n.includes("mosin") ||
      n.includes("bmr") ||
      n.includes("sniper") ||
      n.includes("marksman") ||
      n.includes("dmr") ||
      n.includes("svd") ||
      n.includes("awm") ||
      n.includes("308")
    ) {
      return "sniper";
    }
    if (
      n.includes("mp5") ||
      n.includes("amp-9") ||
      n.includes("smg") ||
      n.includes("ump") ||
      n.includes("vector") ||
      n.includes("p90") ||
      n.includes("mp7")
    ) {
      return "smg";
    }
    return "rifle";
  }

  // Attachments
  if (c === "attachment") {
    if (s === "sight" || n.includes("scope") || n.includes("optic") || n.includes("red dot") || n.includes("holo") || n.includes("acog") || n.includes("sight")) {
      return "optic";
    }
    if (s === "muzzle" || n.includes("suppressor") || n.includes("silencer") || n.includes("brake") || n.includes("flash hider") || n.includes("muzzle")) {
      return "suppressor";
    }
    if (s === "magazine" || n.includes("mag") || n.includes("drum")) {
      return "magazine";
    }
    if (s === "underbarrel" || n.includes("grip") || n.includes("bipod") || n.includes("laser")) {
      return "grip";
    }
    if (s === "barrel" || n.includes("barrel")) {
      return "barrel";
    }
    return "rail";
  }

  // Armor
  if (c === "armor" || s === "armor") {
    if (n.includes("ghillie")) return "ghillie";
    if (n.includes("heavy") || n.includes("juggernaut") || n.includes("t3") || n.includes("tier 3")) {
      return "heavy_armor";
    }
    return "armor";
  }

  // Ammo
  if (c === "ammo" || s === "ammo") {
    if (n.includes("120") || n.includes("122") || n.includes("125") || n.includes("shell") || n.includes("heat") || n.includes("rocket")) {
      return "shell";
    }
    return "ammo";
  }

  // Medical
  if (c === "medical" || s === "medical") {
    if (n.includes("defib")) return "defib";
    return "medkit";
  }

  // Throwables
  if (c === "throwable" || s === "throwable") {
    if (n.includes("smoke") || n.includes("flash") || n.includes("stun") || n.includes("flare")) {
      return "smoke";
    }
    return "frag";
  }

  // Utility
  if (n.includes("fuel") || n.includes("gas") || n.includes("canister")) {
    return "fuel";
  }
  return "utility";
}

function SilhouetteSvg({ kind, className }: { kind: SilhouetteKind; className: string }) {
  const props = {
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.75,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    className,
  };

  switch (kind) {
    case "rifle":
      return (
        <svg {...props}>
          <path d="M2 11h13l2-1h5v2h-5l-1 1h-3l1 5h-2.5l-1-4H8l-1.5 3H4.5l1-4H2v-2z" fill="currentColor" fillOpacity="0.2" />
          <path d="M9 8h4v2H9z" />
          <path d="M18 11h4" />
        </svg>
      );
    case "sniper":
      return (
        <svg {...props}>
          <path d="M1.5 12h12.5l1.5-1h7v1.5h-7l-1 1.5h-4l-1.5 3H6.5l1-3.5H1.5V12z" fill="currentColor" fillOpacity="0.2" />
          <path d="M7.5 8.5h6.5v1.8H7.5z" />
          <path d="M10.5 10.3V12" />
          <path d="M16 14l1.5 3.5" />
        </svg>
      );
    case "shotgun":
      return (
        <svg {...props}>
          <path d="M2 14l3-3h16v2H12l-1 1.5H7.5L5 17H2v-3z" fill="currentColor" fillOpacity="0.2" />
          <path d="M11 13h6v1.8h-6z" />
        </svg>
      );
    case "smg":
      return (
        <svg {...props}>
          <path d="M4 10h11l1.5-1H20v2.5h-3.5l-1 1.5H13l.5 5H11l-.5-5H8.5l-1 3H5.5l.5-3.5H4V10z" fill="currentColor" fillOpacity="0.2" />
          <path d="M7 8h4v2H7z" />
        </svg>
      );
    case "lmg":
      return (
        <svg {...props}>
          <path d="M2 11h14l1.5-1H22v2h-4.5l-1 1.5h-3v4H9.5v-4H7l-1.5 3H3.5l.8-3.5H2V11z" fill="currentColor" fillOpacity="0.2" />
          <rect x="9.5" y="13.5" width="4" height="4" rx="0.5" />
          <path d="M17.5 13.5L19 18" />
        </svg>
      );
    case "pistol":
      return (
        <svg {...props}>
          <path d="M4 8h13v3.5h-5.5L9.5 18H6.5l1.5-6.5H4V8z" fill="currentColor" fillOpacity="0.2" />
          <path d="M12 11.5h2.5v2H12" />
        </svg>
      );
    case "launcher":
      return (
        <svg {...props}>
          <rect x="3" y="9" width="16" height="5" rx="1.5" fill="currentColor" fillOpacity="0.2" />
          <path d="M19 8.5l2.5 1v4l-2.5 1" />
          <path d="M3 9.5L1.5 8.5v6L3 13.5" />
          <path d="M9 14l-1 4h2.5l1-4" />
          <path d="M14 14v3" />
        </svg>
      );
    case "bow":
      return (
        <svg {...props}>
          <path d="M8 3c6 3 6 15 0 18" />
          <path d="M8 3v18" strokeDasharray="2 2" />
          <path d="M4 12h16" />
          <path d="M17 9l3 3-3 3" />
        </svg>
      );
    case "optic":
      return (
        <svg {...props}>
          <circle cx="12" cy="12" r="7" fill="currentColor" fillOpacity="0.15" />
          <circle cx="12" cy="12" r="2.5" />
          <path d="M12 2v4M12 18v4M2 12h4M18 12h4" />
        </svg>
      );
    case "suppressor":
      return (
        <svg {...props}>
          <rect x="3" y="9" width="18" height="6" rx="2" fill="currentColor" fillOpacity="0.2" />
          <path d="M7 9v6M17 9v6M10 12h4" />
        </svg>
      );
    case "magazine":
      return (
        <svg {...props}>
          <path d="M7 4h7l1.5 10.5L17 19l-6.5 1-1.5-4.5L7 4z" fill="currentColor" fillOpacity="0.2" />
          <path d="M8 8h6.5M8.8 12h6.2" />
        </svg>
      );
    case "grip":
      return (
        <svg {...props}>
          <path d="M5 7h14v3H5z" fill="currentColor" fillOpacity="0.2" />
          <path d="M10 10h4l-.8 9.5a1 1 0 0 1-1 .9h-.4a1 1 0 0 1-1-.9L10 10z" fill="currentColor" fillOpacity="0.2" />
        </svg>
      );
    case "barrel":
      return (
        <svg {...props}>
          <path d="M2 10.5h15v3H2z" fill="currentColor" fillOpacity="0.2" />
          <path d="M17 9.5h5v5h-5z" />
          <path d="M6 12h7" />
        </svg>
      );
    case "rail":
      return (
        <svg {...props}>
          <rect x="3" y="8" width="18" height="8" rx="1.5" fill="currentColor" fillOpacity="0.18" />
          <path d="M7 8v8M12 8v8M17 8v8" />
        </svg>
      );
    case "ghillie":
      return (
        <svg {...props}>
          <path d="M12 3l6 4v5c0 4.5-3 7.5-6 9-3-1.5-6-4.5-6-9V7l6-4z" fill="currentColor" fillOpacity="0.18" />
          <path d="M9 11c1.5-1.5 4.5-1.5 6 0M8.5 14.5c2-1 5-1 7 0" />
        </svg>
      );
    case "heavy_armor":
      return (
        <svg {...props}>
          <path d="M6 5l3-1.5h6L18 5l2.5 4-2.5 2v8a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19v-8L3.5 9 6 5z" fill="currentColor" fillOpacity="0.22" />
          <path d="M9 9h6v6H9z" />
          <path d="M9 12h6" />
        </svg>
      );
    case "armor":
      return (
        <svg {...props}>
          <path d="M7 4h3l2 2 2-2h3l2 4v11a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 19V8l2-4z" fill="currentColor" fillOpacity="0.18" />
          <path d="M9 11h6M9 15h6" />
        </svg>
      );
    case "attack_heli":
      return (
        <svg {...props}>
          <path d="M3 6h18" />
          <path d="M12 6v3" />
          <path d="M6 12l3-3h6l4 2.5-1.5 2.5H8l-2-2z" fill="currentColor" fillOpacity="0.22" />
          <path d="M6 12H2.5v-2.5" />
          <path d="M9 14v3M15 14v3M7 17h10" />
          <path d="M13 13.5h4.5" />
        </svg>
      );
    case "heli":
      return (
        <svg {...props}>
          <path d="M4 6h16M12 6v3" />
          <rect x="7" y="9" width="10" height="5.5" rx="2.5" fill="currentColor" fillOpacity="0.2" />
          <path d="M7 12H2.5V9.5" />
          <path d="M8 17.5h8M10 14.5v3M14 14.5v3" />
        </svg>
      );
    case "tank":
      return (
        <svg {...props}>
          <path d="M8 9h7l1 3H7l1-3z" fill="currentColor" fillOpacity="0.22" />
          <path d="M15 10h7" />
          <rect x="3" y="12" width="17" height="5" rx="2.5" fill="currentColor" fillOpacity="0.18" />
          <circle cx="6.5" cy="14.5" r="0.8" fill="currentColor" />
          <circle cx="11.5" cy="14.5" r="0.8" fill="currentColor" />
          <circle cx="16.5" cy="14.5" r="0.8" fill="currentColor" />
        </svg>
      );
    case "aa_ifv":
      return (
        <svg {...props}>
          <path d="M7 9.5h7l1 2.5H6l1-2.5z" fill="currentColor" fillOpacity="0.2" />
          <path d="M13 9.5L19 5M14.5 10.5L20.5 6" />
          <rect x="3" y="12" width="17" height="5" rx="2" fill="currentColor" fillOpacity="0.18" />
          <circle cx="7" cy="17.5" r="1.3" />
          <circle cx="12" cy="17.5" r="1.3" />
          <circle cx="17" cy="17.5" r="1.3" />
        </svg>
      );
    case "humvee":
      return (
        <svg {...props}>
          <path d="M3 14v-3l2.5-3.5h9L17 10h3.5a1 1 0 0 1 1 1v3H3z" fill="currentColor" fillOpacity="0.2" />
          <circle cx="7" cy="16" r="2" />
          <circle cx="17.5" cy="16" r="2" />
          <path d="M10 7.5V5.5h3" />
        </svg>
      );
    case "pickup":
      return (
        <svg {...props}>
          <path d="M2.5 14v-2.5h7V8h5.5l2.5 3h3.5a1 1 0 0 1 1 1V14h-19.5z" fill="currentColor" fillOpacity="0.2" />
          <circle cx="7" cy="16" r="2" />
          <circle cx="17.5" cy="16" r="2" />
        </svg>
      );
    case "buggy":
      return (
        <svg {...props}>
          <path d="M4 14l3-5h7l3 2.5h3V14H4z" fill="currentColor" fillOpacity="0.18" />
          <path d="M8.5 9l1.5 5M13.5 9l-.5 5" />
          <circle cx="6.5" cy="16" r="2.2" />
          <circle cx="17.5" cy="16" r="2.2" />
        </svg>
      );
    case "shell":
      return (
        <svg {...props}>
          <path d="M9 19V9.5C9 6.5 12 4 12 4s3 2.5 3 5.5V19H9z" fill="currentColor" fillOpacity="0.22" />
          <path d="M8 19h8M9 13h6" />
        </svg>
      );
    case "ammo":
      return (
        <svg {...props}>
          <path d="M6 19v-8c0-2 1.5-4 1.5-4S9 9 9 11v8H6z" fill="currentColor" fillOpacity="0.2" />
          <path d="M10.5 19v-9c0-2 1.5-4 1.5-4s1.5 2 1.5 4v9h-3z" fill="currentColor" fillOpacity="0.2" />
          <path d="M15 19v-8c0-2 1.5-4 1.5-4S18 9 18 11v8h-3z" fill="currentColor" fillOpacity="0.2" />
        </svg>
      );
    case "defib":
      return (
        <svg {...props}>
          <rect x="3" y="6" width="18" height="13" rx="2.5" fill="currentColor" fillOpacity="0.18" />
          <path d="M13 9l-3 4h4l-3 4" />
        </svg>
      );
    case "medkit":
      return (
        <svg {...props}>
          <rect x="3" y="6" width="18" height="14" rx="2.5" fill="currentColor" fillOpacity="0.18" />
          <path d="M9 6V4.5A1.5 1.5 0 0 1 10.5 3h3A1.5 1.5 0 0 1 15 4.5V6" />
          <path d="M12 9.5v7M8.5 13h7" />
        </svg>
      );
    case "smoke":
      return (
        <svg {...props}>
          <rect x="8" y="8" width="8" height="12" rx="2" fill="currentColor" fillOpacity="0.2" />
          <path d="M10 8V5h4v3M14 6h2.5" />
          <path d="M8 12h8M8 16h8" />
        </svg>
      );
    case "frag":
      return (
        <svg {...props}>
          <rect x="7" y="8" width="10" height="12" rx="4.5" fill="currentColor" fillOpacity="0.22" />
          <path d="M10 8V5h4v3M14 5.5c2 0 3 1 3 2.5" />
          <path d="M7.5 12h9M7.5 16h9M12 8v12" />
        </svg>
      );
    case "fuel":
      return (
        <svg {...props}>
          <path d="M6 7h9l3 3v9a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V7z" fill="currentColor" fillOpacity="0.18" />
          <path d="M8 7V4.5h4V7M10 12l4 4M14 12l-4 4" />
        </svg>
      );
    default:
      return (
        <svg {...props}>
          <rect x="4" y="6" width="16" height="13" rx="2.5" fill="currentColor" fillOpacity="0.18" />
          <path d="M8 6V4.5h8V6M4 11h16M10 11v2.5h4V11" />
        </svg>
      );
  }
}

export function ItemIcon({
  name,
  itemId,
  iconPath,
  category,
  slot,
  size = "md",
  showFrame = true,
  className = "",
}: ItemIconProps) {
  const style = getCategoryStyle(category);
  const sz = SIZE_MAP[size];
  const kind = classifySilhouette(name, category, slot);
  const gameUrl = resolveGameIconUrl({ iconPath, itemId, name });
  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    setImgFailed(false);
  }, [gameUrl]);

  const showImg = Boolean(gameUrl) && !imgFailed;

  if (!showFrame) {
    return (
      <span className={`inline-flex items-center justify-center shrink-0 ${style.text} ${className}`}>
        {showImg ? (
          <img
            src={gameUrl!}
            alt={name ?? style.label}
            className={`${sz.svg} object-contain drop-shadow-[0_1px_3px_rgba(0,0,0,0.85)]`}
            loading="lazy"
            onError={() => setImgFailed(true)}
          />
        ) : (
          <SilhouetteSvg kind={kind} className={sz.svg} />
        )}
      </span>
    );
  }

  return (
    <span
      className={`inline-flex items-center justify-center shrink-0 border overflow-hidden ${style.frame} ${style.text} ${sz.box} ${className}`}
      title={name ?? style.label}
    >
      {showImg ? (
        <img
          src={gameUrl!}
          alt={name ?? style.label}
          className="w-full h-full object-contain p-0.5 drop-shadow-[0_2px_4px_rgba(0,0,0,0.8)]"
          loading="lazy"
          onError={() => setImgFailed(true)}
        />
      ) : (
        <SilhouetteSvg kind={kind} className={sz.svg} />
      )}
    </span>
  );
}

export function CategoryBadge({ category }: { category?: string | null }) {
  const style = getCategoryStyle(category);
  return (
    <span
      className={`inline-flex items-center px-1.5 py-0.5 rounded border text-[10px] font-semibold uppercase tracking-wider ${style.pill}`}
    >
      {style.label}
    </span>
  );
}

export function EventTypeIcon({ eventType, className = "w-3.5 h-3.5" }: { eventType: string; className?: string }) {
  switch (eventType) {
    case "earning":
      return <ArrowUpRight className={`${className} text-emerald-400`} />;
    case "kit_buy":
      return <Crosshair className={`${className} text-amber-400`} />;
    case "vehicle":
      return <Truck className={`${className} text-sky-400`} />;
    case "resupply":
      return <Package className={`${className} text-orange-400`} />;
    case "adjustment":
      return <SlidersHorizontal className={`${className} text-zinc-400`} />;
    default:
      return <ArrowDownRight className={`${className} text-rose-400`} />;
  }
}
