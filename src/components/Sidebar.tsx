import {
  Activity,
  BarChart3,
  BookOpen,
  Crosshair,
  Download,
  Eye,
  EyeOff,
  History,
  Lock,
  ScanLine,
  Settings,
  Shield,
  Unlock,
} from "lucide-react";
import type { CatalogStatus, LiveStateSnapshot } from "../types/economy";

export type AppTab =
  | "live"
  | "analytics"
  | "kits"
  | "wiki"
  | "history"
  | "calibrate"
  | "settings";

interface SidebarProps {
  activeTab: AppTab;
  onSelectTab: (tab: AppTab) => void;
  liveState: LiveStateSnapshot | null;
  catalogStatus: CatalogStatus | null;
  onToggleOverlay: () => void;
  onToggleOverlayLock: () => void;
  availableUpdateVersion?: string | null;
}

const NAV_ITEMS: { id: AppTab; label: string; icon: typeof Activity }[] = [
  { id: "live", label: "Live Session", icon: Activity },
  { id: "analytics", label: "Analytics", icon: BarChart3 },
  { id: "kits", label: "Kit Builder", icon: Crosshair },
  { id: "wiki", label: "Wiki & Stats", icon: BookOpen },
  { id: "history", label: "History", icon: History },
  { id: "calibrate", label: "OCR Calibrator", icon: ScanLine },
  { id: "settings", label: "Settings", icon: Settings },
];

const HOTKEYS: { keys: string; label: string }[] = [
  { keys: "Ctrl+Shift+O", label: "Overlay" },
  { keys: "Ctrl+Shift+L", label: "Lock" },
  { keys: "Ctrl+Shift+N", label: "New Life" },
  { keys: "Ctrl+Shift+D", label: "Died" },
  { keys: "Ctrl+Shift+1-5", label: "Kits" },
];

export function Sidebar({
  activeTab,
  onSelectTab,
  liveState,
  catalogStatus,
  onToggleOverlay,
  onToggleOverlayLock,
  availableUpdateVersion,
}: SidebarProps) {
  const wardogsDetected = liveState?.wardogs_detected ?? false;
  const captureRunning = liveState?.capture_running ?? false;
  const overlayVisible = liveState?.overlay_visible ?? false;
  const overlayLocked = liveState?.overlay_locked ?? true;

  return (
    <aside className="w-64 shrink-0 bg-zinc-950 border-r border-zinc-800/90 flex flex-col justify-between p-4 select-none">
      {/* Top Section: Brand + Navigation */}
      <div className="space-y-6">
        <div className="flex items-center gap-3 px-1">
          <div className="relative h-10 w-10 rounded-xl bg-gradient-to-br from-emerald-500/20 via-zinc-900 to-amber-500/15 border border-emerald-500/40 shadow-[inset_0_1px_0_rgba(52,211,153,0.25),0_0_18px_-4px_rgba(16,185,129,0.35)] flex items-center justify-center text-emerald-400">
            <Shield className="h-5 w-5 drop-shadow-[0_0_6px_rgba(52,211,153,0.45)]" />
            <span className="absolute -top-0.5 -right-0.5 h-2 w-2 rounded-full bg-amber-400 ring-2 ring-zinc-950" />
          </div>
          <div>
            <div className="text-base font-bold tracking-wider text-zinc-100 leading-tight">
              WARDOGS
            </div>
            <div className="text-[10px] font-mono font-semibold tracking-[0.22em] text-emerald-400 uppercase">
              ECON TRACKER
            </div>
          </div>
        </div>

        <nav className="space-y-1">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onSelectTab(item.id)}
                className={`relative overflow-hidden w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-medium transition-all duration-150 cursor-pointer ${
                  isActive
                    ? "bg-zinc-900/95 text-zinc-100 border border-zinc-700/80 shadow-sm"
                    : "text-zinc-400 hover:text-zinc-100 hover:bg-zinc-900/60 hover:border-zinc-800/80 border border-transparent"
                }`}
              >
                {isActive && (
                  <span className="absolute left-0 top-1.5 bottom-1.5 w-1 rounded-r-full bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.8)]" />
                )}
                <Icon
                  className={`h-4 w-4 transition-colors duration-150 ${
                    isActive ? "text-emerald-400" : "text-zinc-500"
                  }`}
                />
                <span>{item.label}</span>
                {item.id === "live" && liveState?.session && (
                  <span className="ml-auto h-2 w-2 rounded-full bg-emerald-400 animate-pulse shadow-[0_0_8px_rgba(52,211,153,0.8)]" />
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Bottom Section: Live Status + Overlay Controls + Hotkeys */}
      <div className="space-y-3">
        {availableUpdateVersion && (
          <button
            type="button"
            onClick={() => onSelectTab("settings")}
            className="w-full flex items-center justify-between gap-2 px-3 py-2 rounded-full bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/40 text-emerald-300 text-xs font-semibold shadow-[0_0_14px_-4px_rgba(16,185,129,0.55)] transition-colors cursor-pointer"
            title={`Update v${availableUpdateVersion} available — open Settings to install`}
          >
            <span className="inline-flex items-center gap-2 min-w-0">
              <Download className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
              <span className="truncate font-mono">
                Update v{availableUpdateVersion}
              </span>
            </span>
            <span className="h-2 w-2 rounded-full bg-emerald-400 animate-pulse shrink-0" />
          </button>
        )}

        {/* Live Process & OCR Badges */}
        <div className="rounded-xl bg-zinc-900/85 border border-zinc-800/90 p-3 space-y-2">
          <div className="flex items-center justify-between text-xs">
            <span className="text-zinc-400 font-medium">Process</span>
            <span
              className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[10px] font-mono font-semibold border transition-colors ${
                wardogsDetected
                  ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/35 shadow-[0_0_10px_-3px_rgba(16,185,129,0.5)]"
                  : "bg-zinc-800/80 text-zinc-400 border-zinc-700/70"
              }`}
            >
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  wardogsDetected
                    ? "bg-emerald-400 animate-pulse shadow-[0_0_6px_rgba(52,211,153,0.9)]"
                    : "bg-zinc-500"
                }`}
              />
              {wardogsDetected ? "WARDOGS LIVE" : "OFFLINE"}
            </span>
          </div>

          <div className="flex items-center justify-between text-xs">
            <span className="text-zinc-400 font-medium">OCR Capture</span>
            <span
              className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[10px] font-mono font-semibold border transition-colors ${
                captureRunning
                  ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/35 shadow-[0_0_10px_-3px_rgba(16,185,129,0.5)]"
                  : "bg-zinc-800/80 text-zinc-500 border-zinc-700/60"
              }`}
            >
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  captureRunning
                    ? "bg-emerald-400 animate-pulse shadow-[0_0_6px_rgba(52,211,153,0.9)]"
                    : "bg-zinc-600"
                }`}
              />
              {captureRunning ? "ACTIVE" : "IDLE"}
            </span>
          </div>

          {catalogStatus && (
            <div className="flex items-center justify-between text-[11px] pt-1 border-t border-zinc-800/80 text-zinc-500">
              <span>Gear Catalog</span>
              <span className="font-mono tabular-nums text-zinc-400">
                {catalogStatus.item_count} items
              </span>
            </div>
          )}
        </div>

        {/* Overlay Quick Controls */}
        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            onClick={onToggleOverlay}
            className={`flex items-center justify-center gap-1.5 px-2.5 py-2 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
              overlayVisible
                ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/40 hover:bg-emerald-500/20"
                : "bg-zinc-900/80 text-zinc-300 border-zinc-800 hover:bg-zinc-800"
            }`}
            title="Toggle HUD Overlay (Ctrl+Shift+O)"
          >
            {overlayVisible ? (
              <Eye className="h-3.5 w-3.5" />
            ) : (
              <EyeOff className="h-3.5 w-3.5" />
            )}
            <span>{overlayVisible ? "Overlay On" : "Overlay"}</span>
          </button>

          <button
            type="button"
            onClick={onToggleOverlayLock}
            className={`flex items-center justify-center gap-1.5 px-2.5 py-2 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
              !overlayLocked
                ? "bg-amber-500/15 text-amber-300 border-amber-500/40 hover:bg-amber-500/20"
                : "bg-zinc-900/80 text-zinc-300 border-zinc-800 hover:bg-zinc-800"
            }`}
            title="Lock/Unlock Overlay Dragging (Ctrl+Shift+L)"
          >
            {overlayLocked ? (
              <Lock className="h-3.5 w-3.5" />
            ) : (
              <Unlock className="h-3.5 w-3.5" />
            )}
            <span>{overlayLocked ? "Locked" : "Unlocked"}</span>
          </button>
        </div>

        {/* Compact Hotkey Cheat-Sheet */}
        <div className="rounded-xl bg-zinc-900/60 border border-zinc-800/80 p-3">
          <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500 mb-2">
            Global Hotkeys
          </div>
          <div className="space-y-1">
            {HOTKEYS.map((hk) => (
              <div
                key={hk.keys}
                className="flex items-center justify-between text-[11px]"
              >
                <span className="text-zinc-400">{hk.label}</span>
                <kbd className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-zinc-950 border border-zinc-800 text-zinc-300">
                  {hk.keys}
                </kbd>
              </div>
            ))}
          </div>
        </div>
      </div>
    </aside>
  );
}
