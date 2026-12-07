import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  Database,
  Download,
  Eye,
  EyeOff,
  FileJson,
  FileSpreadsheet,
  Info,
  Keyboard,
  Layers,
  Lock,
  RefreshCw,
  RotateCcw,
  ScanLine,
  Settings,
  Sparkles,
  Trash2,
  Unlock,
} from "lucide-react";
import { api } from "../lib/tauri";
import {
  checkForAppUpdate,
  downloadAndInstallUpdate,
  type UpdateCheckResult,
} from "../lib/updater";
import type {
  AppDataSummary,
  AppSettings,
  CatalogStatus,
  HotkeyStatus,
  LiveStateSnapshot,
  OcrConfig,
  OcrEngineMode,
  SceneOcrStatus,
} from "../types/economy";

const DEFAULT_HOTKEYS = {
  hotkey_toggle_overlay: "Ctrl+Shift+O",
  hotkey_toggle_lock: "Ctrl+Shift+L",
  hotkey_respawn: "Ctrl+Shift+N",
} as const;

type HotkeyField = keyof typeof DEFAULT_HOTKEYS;

const DEFAULT_APP_SETTINGS: AppSettings = {
  overlay_opacity: 0.9,
  overlay_compact: false,
  overlay_show_gear: true,
  overlay_show_break_even: true,
  overlay_show_goal: true,
  overlay_show_last_delta: true,
  overlay_x: null,
  overlay_y: null,
  pause_ocr_when_unfocused: true,
  default_include_demo: false,
  discord_rpc_enabled: true,
  ...DEFAULT_HOTKEYS,
};

const OCR_ENGINE_OPTIONS: {
  id: OcrEngineMode;
  label: string;
  sub: string;
}[] = [
  { id: "scene_text", label: "PP-OCRv4 CPU", sub: "Default · Max Accuracy" },
  { id: "hybrid", label: "Hybrid", sub: "Fast + PP-OCRv4" },
  { id: "windows", label: "Windows OCR", sub: "Standard · Fast" },
];

const POLL_OPTIONS: { ms: number; label: string; sub: string }[] = [
  { ms: 250, label: "250ms", sub: "Fast" },
  { ms: 500, label: "500ms", sub: "Balanced" },
  { ms: 1000, label: "1000ms", sub: "Low CPU" },
];

const HOTKEY_CONFIG_ROWS: { field: HotkeyField; action: string }[] = [
  { field: "hotkey_toggle_overlay", action: "Toggle In-Game HUD Overlay" },
  { field: "hotkey_toggle_lock", action: "Lock / Unlock Overlay Dragging" },
  { field: "hotkey_respawn", action: "Respawned (End Life & Start Fresh)" },
];

function formatRecordedHotkey(e: KeyboardEvent): { shortcut: string | null; error?: string } {
  const code = e.code;
  if (
    code === "ControlLeft" ||
    code === "ControlRight" ||
    code === "ShiftLeft" ||
    code === "ShiftRight" ||
    code === "AltLeft" ||
    code === "AltRight" ||
    code === "MetaLeft" ||
    code === "MetaRight"
  ) {
    return { shortcut: null };
  }

  let keyName: string | null = null;
  let allowBare = false;

  if (/^Key[A-Z]$/.test(code)) {
    keyName = code.slice(3);
  } else if (/^Digit[0-9]$/.test(code)) {
    keyName = code.slice(5);
  } else if (/^F([1-9]|1[0-2])$/.test(code)) {
    keyName = code;
    allowBare = true;
  } else if (/^Numpad[0-9]$/.test(code)) {
    keyName = code;
    allowBare = true;
  } else if (
    code === "Insert" ||
    code === "Delete" ||
    code === "Home" ||
    code === "End" ||
    code === "PageUp" ||
    code === "PageDown" ||
    code === "Pause"
  ) {
    keyName = code;
    allowBare = true;
  } else if (
    code === "Backquote" ||
    code === "Minus" ||
    code === "Equal" ||
    code === "BracketLeft" ||
    code === "BracketRight" ||
    code === "Backslash" ||
    code === "Semicolon" ||
    code === "Quote" ||
    code === "Comma" ||
    code === "Period" ||
    code === "Slash" ||
    code === "Space" ||
    code === "Tab"
  ) {
    keyName = code;
  }

  if (!keyName) {
    return { shortcut: null, error: `Unsupported key "${code}".` };
  }

  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");

  if (mods.length === 0 && !allowBare) {
    return {
      shortcut: null,
      error: `Add Ctrl, Alt, or Shift with "${keyName}", or use F1–F12 / Numpad.`,
    };
  }

  return { shortcut: [...mods, keyName].join("+") };
}

function triggerDownload(filename: string, content: string, mimeType: string) {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

function ToggleRow({
  label,
  description,
  checked,
  onChange,
}: {
  label: string;
  description?: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className="w-full flex items-center justify-between gap-3 py-2 px-2.5 rounded-lg hover:bg-zinc-800/50 transition-colors text-left cursor-pointer"
    >
      <div className="min-w-0">
        <div className="text-xs font-medium text-zinc-200">{label}</div>
        {description && (
          <div className="text-[11px] text-zinc-500 mt-0.5">{description}</div>
        )}
      </div>
      <span
        className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors ${
          checked
            ? "bg-sky-400/25 border-sky-400/55"
            : "bg-zinc-950 border-zinc-700"
        }`}
      >
        <span
          className={`inline-block h-3.5 w-3.5 rounded-full transition-transform ${
            checked
              ? "translate-x-4 bg-sky-400 shadow-[0_0_8px_rgba(97,213,255,0.85)]"
              : "translate-x-0.5 bg-zinc-500"
          }`}
        />
      </span>
    </button>
  );
}

export function SettingsView(props: {
  liveState: LiveStateSnapshot | null;
  catalogStatus: CatalogStatus | null;
  includeDemo: boolean;
  onToggleDemo: (v: boolean) => void;
  onCatalogSynced: (status: CatalogStatus) => void;
  onToggleOverlay: () => void;
  onToggleOverlayLock: () => void;
  onOpenCalibrator: () => void;
  onDataChanged: () => void;
  initialUpdateResult?: UpdateCheckResult | null;
  onUpdateResult?: (res: UpdateCheckResult) => void;
}) {
  const {
    liveState,
    catalogStatus,
    includeDemo,
    onToggleDemo,
    onCatalogSynced,
    onToggleOverlay,
    onToggleOverlayLock,
    onOpenCalibrator,
    onDataChanged,
    initialUpdateResult,
    onUpdateResult,
  } = props;

  const [settings, setSettings] = useState<AppSettings>(DEFAULT_APP_SETTINGS);
  const [ocrConfig, setOcrConfig] = useState<OcrConfig | null>(null);
  const [sceneOcrStatus, setSceneOcrStatus] = useState<SceneOcrStatus | null>(null);
  const [downloadingModels, setDownloadingModels] = useState(false);
  const [dataSummary, setDataSummary] = useState<AppDataSummary | null>(null);
  const [hasDemo, setHasDemo] = useState(false);

  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  const [errorNotice, setErrorNotice] = useState<string | null>(null);
  const [syncingCatalog, setSyncingCatalog] = useState(false);
  const [exportingCsv, setExportingCsv] = useState(false);
  const [exportingJson, setExportingJson] = useState(false);
  const [demoBusy, setDemoBusy] = useState(false);
  const [confirmWipe, setConfirmWipe] = useState(false);
  const [wipingData, setWipingData] = useState(false);
  const [recordingHotkey, setRecordingHotkey] = useState<HotkeyField | null>(null);
  const [hotkeyStatus, setHotkeyStatus] = useState<HotkeyStatus | null>(null);

  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(
    initialUpdateResult ?? null
  );
  const [appVersion, setAppVersion] = useState("0.1.8");
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [installProgress, setInstallProgress] = useState(0);
  const [installStage, setInstallStage] = useState("");

  useEffect(() => {
    if (initialUpdateResult) {
      setUpdateResult(initialUpdateResult);
    }
  }, [initialUpdateResult]);

  const flashSaved = (msg = "Saved") => {
    setErrorNotice(null);
    setSavedNotice(msg);
    window.setTimeout(() => {
      setSavedNotice((curr) => (curr === msg ? null : curr));
    }, 2200);
  };

  const flashError = (msg: string) => {
    setErrorNotice(msg);
    window.setTimeout(() => {
      setErrorNotice((curr) => (curr === msg ? null : curr));
    }, 4000);
  };

  const refreshSummary = async () => {
    const [summary, demo] = await Promise.all([
      api.getAppDataSummary().catch(() => null),
      api.hasDemoData().catch(() => false),
    ]);
    if (summary) setDataSummary(summary);
    setHasDemo(demo);
  };

  useEffect(() => {
    let active = true;
    let unlistenScene: (() => void) | null = null;
    let unlistenHotkeys: (() => void) | null = null;
    Promise.all([
      api.getAppSettings().catch(() => DEFAULT_APP_SETTINGS),
      api.getOcrConfig().catch(() => null),
      api.getAppDataSummary().catch(() => null),
      api.hasDemoData().catch(() => false),
      getVersion().catch(() => "0.1.9"),
      api.getSceneOcrStatus().catch(() => null),
      api.getHotkeyStatus().catch(() => null),
    ]).then(([appSet, ocr, summary, demo, ver, sceneStatus, hkStatus]) => {
      if (!active) return;
      setSettings(appSet);
      if (ocr) setOcrConfig(ocr);
      if (summary) setDataSummary(summary);
      setHasDemo(demo);
      if (ver) setAppVersion(ver);
      if (sceneStatus) setSceneOcrStatus(sceneStatus);
      if (hkStatus) setHotkeyStatus(hkStatus);
    });

    api
      .onSceneOcrStatus((st) => {
        if (active) setSceneOcrStatus(st);
      })
      .then((fn) => {
        if (active) unlistenScene = fn;
        else fn();
      })
      .catch(() => {});

    api
      .onHotkeyStatus((st) => {
        if (active) setHotkeyStatus(st);
      })
      .then((fn) => {
        if (active) unlistenHotkeys = fn;
        else fn();
      })
      .catch(() => {});

    return () => {
      active = false;
      if (unlistenScene) unlistenScene();
      if (unlistenHotkeys) unlistenHotkeys();
    };
  }, []);

  useEffect(() => {
    if (!recordingHotkey) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setRecordingHotkey(null);
        return;
      }
      const { shortcut, error } = formatRecordedHotkey(e);
      if (error) {
        flashError(error);
        return;
      }
      if (!shortcut) return;
      const targetField = recordingHotkey;
      setRecordingHotkey(null);
      void updateAppSettings(
        { [targetField]: shortcut } as Partial<AppSettings>,
        `Hotkey updated to ${shortcut}`
      );
    };
    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [recordingHotkey, settings]);

  const updateAppSettings = async (patch: Partial<AppSettings>, label = "Saved") => {
    const prev = settings;
    const next: AppSettings = { ...settings, ...patch };
    setSettings(next);
    try {
      const persisted = await api.saveAppSettings(next);
      setSettings(persisted);
      flashSaved(label);
    } catch (err) {
      setSettings(prev);
      flashError(`Failed to save settings: ${String(err)}`);
    }
  };

  const updateOcrConfig = async (patch: Partial<OcrConfig>, label = "Saved") => {
    if (!ocrConfig) return;
    const next: OcrConfig = { ...ocrConfig, ...patch };
    setOcrConfig(next);
    try {
      await api.saveOcrConfig(next);
      flashSaved(label);
    } catch (err) {
      flashError(`Failed to save OCR config: ${String(err)}`);
    }
  };

  const handleResetOverlayPosition = async () => {
    try {
      const updated = await api.resetOverlayPosition();
      setSettings(updated);
      flashSaved("Overlay position reset");
    } catch (err) {
      flashError(`Reset failed: ${String(err)}`);
    }
  };

  const handleClearRois = async () => {
    if (!ocrConfig) return;
    await updateOcrConfig(
      {
        cash_roi: null,
        cash_feed_roi: null,
        gear_hud_roi: null,
        loadout_roi: null,
      },
      "Cleared all ROI boxes"
    );
  };

  const handleDownloadSceneModels = async () => {
    setDownloadingModels(true);
    try {
      const status = await api.downloadSceneOcrModels();
      setSceneOcrStatus(status);
      flashSaved("PP-OCRv4 models downloaded & ready!");
    } catch (err) {
      flashError(`Model download failed: ${String(err)}`);
    } finally {
      setDownloadingModels(false);
    }
  };

  const handleSyncCatalog = async () => {
    setSyncingCatalog(true);
    try {
      const status = await api.syncCatalog(true);
      onCatalogSynced(status);
      await refreshSummary();
      flashSaved(`Synced ${status.item_count} items`);
    } catch (err) {
      flashError(`Catalog sync failed: ${String(err)}`);
    } finally {
      setSyncingCatalog(false);
    }
  };

  const handleExportCsv = async () => {
    setExportingCsv(true);
    try {
      const csv = await api.exportLivesCsv(includeDemo);
      triggerDownload("wardogs-lives.csv", csv, "text/csv;charset=utf-8;");
      flashSaved("Exported wardogs-lives.csv");
    } catch (err) {
      flashError(`CSV export failed: ${String(err)}`);
    } finally {
      setExportingCsv(false);
    }
  };

  const handleExportJson = async () => {
    setExportingJson(true);
    try {
      const json = await api.exportDataJson();
      triggerDownload(
        "wardogs-backup.json",
        json,
        "application/json;charset=utf-8;"
      );
      flashSaved("Exported wardogs-backup.json");
    } catch (err) {
      flashError(`JSON export failed: ${String(err)}`);
    } finally {
      setExportingJson(false);
    }
  };

  const handleSeedDemo = async () => {
    setDemoBusy(true);
    try {
      await api.seedDemoData();
      onToggleDemo(true);
      await refreshSummary();
      onDataChanged();
      flashSaved("Sample demo data loaded");
    } catch (err) {
      flashError(`Failed to load demo data: ${String(err)}`);
    } finally {
      setDemoBusy(false);
    }
  };

  const handleClearDemo = async () => {
    setDemoBusy(true);
    try {
      await api.clearDemoData();
      onToggleDemo(false);
      await refreshSummary();
      onDataChanged();
      flashSaved("Sample demo data cleared");
    } catch (err) {
      flashError(`Failed to clear demo data: ${String(err)}`);
    } finally {
      setDemoBusy(false);
    }
  };

  const handleWipeAllData = async () => {
    setWipingData(true);
    try {
      await api.wipeAllTrackingData();
      onToggleDemo(false);
      setConfirmWipe(false);
      await refreshSummary();
      onDataChanged();
      flashSaved("Season data wiped — ready for a fresh start!");
    } catch (err) {
      flashError(`Failed to wipe data: ${String(err)}`);
    } finally {
      setWipingData(false);
    }
  };

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    try {
      const res = await checkForAppUpdate();
      setUpdateResult(res);
      onUpdateResult?.(res);
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleDownloadAndInstall = async () => {
    setInstallingUpdate(true);
    setInstallProgress(0);
    setInstallStage("Preparing download...");
    try {
      await downloadAndInstallUpdate((pct, stage) => {
        setInstallProgress(pct);
        setInstallStage(stage);
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      const errResult: UpdateCheckResult = {
        status: "error",
        message: msg,
      };
      setUpdateResult(errResult);
      onUpdateResult?.(errResult);
      setInstallingUpdate(false);
    }
  };

  const overlayVisible = liveState?.overlay_visible ?? false;
  const overlayLocked = liveState?.overlay_locked ?? true;
  const calibratedRoiCount = ocrConfig
    ? [
        ocrConfig.cash_roi,
        ocrConfig.cash_feed_roi,
        ocrConfig.gear_hud_roi,
        ocrConfig.loadout_roi,
      ].filter(Boolean).length
    : 0;

  return (
    <div className="p-6 max-w-[1440px] mx-auto space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2.5">
            <Settings className="h-5 w-5 text-sky-400" />
            <h1 className="font-display text-2xl font-extrabold uppercase tracking-wide text-zinc-100">
              Settings &amp; Preferences
            </h1>
          </div>
          <p className="text-xs text-zinc-400 mt-0.5">
            Configure the live in-game HUD overlay, OCR capture behavior, game data sync, and backups.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {savedNotice && (
            <span className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500/15 border border-emerald-500/35 text-xs font-medium text-emerald-300">
              <Check className="h-3.5 w-3.5" />
              {savedNotice}
            </span>
          )}
          {errorNotice && (
            <span className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-rose-500/15 border border-rose-500/35 text-xs font-medium text-rose-300">
              {errorNotice}
            </span>
          )}
        </div>
      </div>

      {/* Software Updates Card */}
      <section className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="h-9 w-9 rounded-lg bg-sky-400/15 border border-sky-400/40 flex items-center justify-center text-sky-400">
              <Download className="h-4 w-4" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-sm font-semibold text-zinc-100">
                  Software Updates
                </h2>
                <span className="px-2 py-0.5 rounded bg-zinc-950 border border-zinc-700 text-[10px] font-mono font-semibold text-zinc-300">
                  v{appVersion}
                </span>
              </div>
              <p className="text-[11px] text-zinc-400 mt-0.5">
                GitHub Releases source:{" "}
                <span className="font-mono text-zinc-300">
                  github.com/TheOogieBoogie/WardogsEconTracker
                </span>
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={handleCheckUpdate}
            disabled={checkingUpdate || installingUpdate}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-zinc-950 hover:bg-zinc-800 border border-zinc-700/80 text-xs font-semibold text-zinc-200 transition-colors disabled:opacity-50 cursor-pointer"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 text-sky-400 ${
                checkingUpdate ? "animate-spin" : ""
              }`}
            />
            <span>
              {checkingUpdate ? "Checking..." : "Check for Updates"}
            </span>
          </button>
        </div>

        {updateResult?.status === "available" && (
          <div className="rounded-xl bg-emerald-500/10 border border-emerald-500/35 p-4 space-y-3">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="space-y-1 min-w-0">
                <div className="flex items-center gap-2">
                  <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-emerald-300">
                    <Sparkles className="h-3.5 w-3.5 text-emerald-400" />
                    <span>
                      v{updateResult.version} available
                    </span>
                  </span>
                  {updateResult.date && (
                    <span className="text-[11px] font-mono text-emerald-300/70">
                      {new Date(updateResult.date).toLocaleDateString()}
                    </span>
                  )}
                </div>
                {updateResult.body && (
                  <p className="text-xs text-zinc-300 whitespace-pre-line leading-relaxed">
                    {updateResult.body}
                  </p>
                )}
              </div>

              <button
                type="button"
                onClick={handleDownloadAndInstall}
                disabled={installingUpdate}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-500/50 text-xs font-semibold text-emerald-200 transition-colors disabled:opacity-60 cursor-pointer shrink-0"
              >
                <Download className="h-3.5 w-3.5" />
                <span>
                  {installingUpdate
                    ? "Installing..."
                    : "Download & Install Update"}
                </span>
              </button>
            </div>

            {installingUpdate && (
              <div className="space-y-1.5 pt-1">
                <div className="flex items-center justify-between text-[11px] font-mono">
                  <span className="text-emerald-300">{installStage}</span>
                  <span className="tabular-nums text-emerald-200">
                    {installProgress}%
                  </span>
                </div>
                <div className="h-2 w-full rounded-full bg-zinc-950/90 border border-emerald-500/30 overflow-hidden">
                  <div
                    className="h-full bg-emerald-400 transition-all duration-150"
                    style={{ width: `${installProgress}%` }}
                  />
                </div>
              </div>
            )}
          </div>
        )}

        {updateResult?.status === "up_to_date" && (
          <div className="flex items-center gap-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 px-3.5 py-2.5 text-xs text-emerald-300">
            <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
            <span>
              {updateResult.message || "You are on the latest version."}
            </span>
          </div>
        )}

        {updateResult?.status === "no_releases" && (
          <div className="flex items-center gap-2 rounded-lg bg-sky-500/10 border border-sky-500/25 px-3.5 py-2.5 text-xs text-sky-200/90">
            <Info className="h-4 w-4 shrink-0 text-sky-400" />
            <span>
              {updateResult.message ||
                "No published GitHub releases found yet. Tag and publish a release on GitHub to enable live updates."}
            </span>
          </div>
        )}

        {updateResult?.status === "error" && (
          <div className="flex items-center gap-2 rounded-lg bg-rose-500/10 border border-rose-500/30 px-3.5 py-2.5 text-xs text-rose-300">
            <AlertCircle className="h-4 w-4 shrink-0 text-rose-400" />
            <span>
              {updateResult.message || "Failed to check for updates."}
            </span>
          </div>
        )}
      </section>

      {/* 4 Tactical Cards */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-5">
        {/* Card 1: In-Game HUD Overlay */}
        <section className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-5 flex flex-col justify-between gap-4">
          <div className="space-y-4">
            <div className="flex items-center justify-between pb-3 border-b border-zinc-800/80">
              <div className="flex items-center gap-2">
                <Layers className="h-4 w-4 text-sky-400" />
                <h2 className="text-sm font-semibold text-zinc-100">
                  In-Game HUD Overlay
                </h2>
              </div>
              <span
                className={`px-2 py-0.5 rounded-full text-[10px] font-mono font-semibold border ${
                  overlayVisible
                    ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/35"
                    : "bg-zinc-950 text-zinc-500 border-zinc-800"
                }`}
              >
                {overlayVisible ? "VISIBLE" : "HIDDEN"}
              </span>
            </div>

            {/* Opacity Slider */}
            <div className="space-y-2 px-1">
              <div className="flex items-center justify-between text-xs">
                <span className="font-medium text-zinc-200">
                  HUD Background Opacity
                </span>
                <span className="font-mono font-semibold tabular-nums text-sky-400">
                  {Math.round(settings.overlay_opacity * 100)}%
                </span>
              </div>
              <input
                type="range"
                min={50}
                max={100}
                step={2}
                value={Math.round(settings.overlay_opacity * 100)}
                onChange={(e) => {
                  const pct = Number(e.target.value);
                  void updateAppSettings({ overlay_opacity: pct / 100 });
                }}
                className="w-full accent-sky-400 cursor-pointer"
              />
              <div className="flex justify-between text-[10px] font-mono text-zinc-500">
                <span>50% Translucent</span>
                <span>100% Solid</span>
              </div>
            </div>

            {/* Toggles */}
            <div className="space-y-0.5 border-t border-zinc-800/70 pt-2">
              <ToggleRow
                label="Compact Mode"
                description="Tighter padding and streamlined layout for smaller screens."
                checked={settings.overlay_compact}
                onChange={(v) => void updateAppSettings({ overlay_compact: v })}
              />
              <ToggleRow
                label="Show Active Weapon / Vehicle"
                description="Display OCR-detected weapon or vehicle badge on the overlay."
                checked={settings.overlay_show_gear}
                onChange={(v) => void updateAppSettings({ overlay_show_gear: v })}
              />
              <ToggleRow
                label="Show Break-Even Progress Bar"
                description="Track current life earnings against total kit & resupply cost."
                checked={settings.overlay_show_break_even}
                onChange={(v) =>
                  void updateAppSettings({ overlay_show_break_even: v })
                }
              />
              <ToggleRow
                label="Show Active Unlock Goal"
                description="Show progress pill toward your active unlock goal."
                checked={settings.overlay_show_goal}
                onChange={(v) => void updateAppSettings({ overlay_show_goal: v })}
              />
              <ToggleRow
                label="Show Last Balance Reason"
                description="Display the latest cash delta & inferred event reason."
                checked={settings.overlay_show_last_delta}
                onChange={(v) =>
                  void updateAppSettings({ overlay_show_last_delta: v })
                }
              />
            </div>
          </div>

          {/* Quick Buttons */}
          <div className="grid grid-cols-3 gap-2 pt-3 border-t border-zinc-800/80">
            <button
              type="button"
              onClick={onToggleOverlay}
              className={`flex items-center justify-center gap-1.5 px-2.5 py-2 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
                overlayVisible
                  ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/40 hover:bg-emerald-500/20"
                  : "bg-zinc-950 text-zinc-300 border-zinc-800 hover:bg-zinc-800"
              }`}
            >
              {overlayVisible ? (
                <Eye className="h-3.5 w-3.5" />
              ) : (
                <EyeOff className="h-3.5 w-3.5" />
              )}
              <span>{overlayVisible ? "Hide Overlay" : "Show Overlay"}</span>
            </button>

            <button
              type="button"
              onClick={onToggleOverlayLock}
              className={`flex items-center justify-center gap-1.5 px-2.5 py-2 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
                !overlayLocked
                  ? "bg-amber-500/15 text-amber-300 border-amber-500/40 hover:bg-amber-500/20"
                  : "bg-zinc-950 text-zinc-300 border-zinc-800 hover:bg-zinc-800"
              }`}
            >
              {overlayLocked ? (
                <Lock className="h-3.5 w-3.5" />
              ) : (
                <Unlock className="h-3.5 w-3.5" />
              )}
              <span>{overlayLocked ? "Unlock Drag" : "Lock Drag"}</span>
            </button>

            <button
              type="button"
              onClick={handleResetOverlayPosition}
              className="flex items-center justify-center gap-1.5 px-2.5 py-2 rounded-lg text-xs font-medium bg-zinc-950 text-zinc-300 border border-zinc-800 hover:bg-zinc-800 transition-colors cursor-pointer"
            >
              <RotateCcw className="h-3.5 w-3.5 text-zinc-400" />
              <span>Reset Pos</span>
            </button>
          </div>
        </section>

        {/* Card 2: Live OCR & Capture */}
        <section className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-5 flex flex-col justify-between gap-4">
          <div className="space-y-4">
            <div className="flex items-center justify-between pb-3 border-b border-zinc-800/80">
              <div className="flex items-center gap-2">
                <ScanLine className="h-4 w-4 text-amber-400" />
                <h2 className="text-sm font-semibold text-zinc-100">
                  Live OCR &amp; Capture
                </h2>
              </div>
              <span className="px-2 py-0.5 rounded-full text-[10px] font-mono bg-zinc-950 border border-zinc-800 text-zinc-400">
                {calibratedRoiCount} / 4 ROIs calibrated
              </span>
            </div>

            {/* OCR Engine Mode */}
            <div className="space-y-2 px-1">
              <div className="flex items-center justify-between text-xs">
                <span className="font-medium text-zinc-200">OCR Engine</span>
                <span className="text-[11px] text-zinc-500">
                  Embedded CPU PP-OCRv4 neural scene-text or Windows OCR
                </span>
              </div>
              <div className="grid grid-cols-3 gap-2">
                {OCR_ENGINE_OPTIONS.map((opt) => {
                  const active = (ocrConfig?.ocr_engine ?? "scene_text") === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      disabled={!ocrConfig}
                      onClick={() =>
                        void updateOcrConfig(
                          { ocr_engine: opt.id },
                          `OCR engine set to ${opt.label}`
                        )
                      }
                      className={`px-2.5 py-2 rounded-lg border text-center transition-colors cursor-pointer disabled:opacity-50 ${
                        active
                          ? "bg-sky-400/15 border-sky-400/45 text-sky-300"
                          : "bg-zinc-950 border-zinc-800 text-zinc-400 hover:text-zinc-200 hover:border-zinc-700"
                      }`}
                    >
                      <div className="text-xs font-semibold">{opt.label}</div>
                      <div className="text-[10px] opacity-80">{opt.sub}</div>
                    </button>
                  );
                })}
              </div>

              {/* Embedded PP-OCRv4 Model Status / Downloader */}
              <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 px-3 py-2 flex flex-wrap items-center justify-between gap-2 text-[11px]">
                {sceneOcrStatus?.models_ready ? (
                  <span className="inline-flex items-center gap-1.5 text-emerald-400 font-medium">
                    <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
                    <span>
                      PP-OCRv4 CPU models ready (
                      {(
                        (sceneOcrStatus.detection_bytes +
                          sceneOcrStatus.recognition_bytes) /
                        (1024 * 1024)
                      ).toFixed(1)}{" "}
                      MB cached locally)
                    </span>
                  </span>
                ) : (
                  <>
                    <span className="text-zinc-400">
                      {downloadingModels || sceneOcrStatus?.downloading
                        ? "Downloading PP-OCRv4 neural models (11.8 MB) in background..."
                        : "PP-OCRv4 neural models not downloaded yet (11.8 MB, runs 100% locally on CPU)"}
                    </span>
                    <button
                      type="button"
                      disabled={downloadingModels || Boolean(sceneOcrStatus?.downloading)}
                      onClick={handleDownloadSceneModels}
                      className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-sky-400/15 hover:bg-sky-400/25 border border-sky-400/40 text-sky-300 font-semibold transition-colors disabled:opacity-50 cursor-pointer"
                    >
                      <Download
                        className={`h-3 w-3 ${
                          downloadingModels || sceneOcrStatus?.downloading ? "animate-bounce" : ""
                        }`}
                      />
                      <span>
                        {downloadingModels || sceneOcrStatus?.downloading
                          ? "Downloading..."
                          : "Download PP-OCRv4 Models (11.8 MB)"}
                      </span>
                    </button>
                  </>
                )}
              </div>
            </div>

            {/* Poll Interval Pills */}
            <div className="space-y-2 px-1">
              <div className="text-xs font-medium text-zinc-200">
                OCR Poll Interval
              </div>
              <div className="grid grid-cols-3 gap-2">
                {POLL_OPTIONS.map((opt) => {
                  const active = (ocrConfig?.poll_interval_ms ?? 500) === opt.ms;
                  return (
                    <button
                      key={opt.ms}
                      type="button"
                      disabled={!ocrConfig}
                      onClick={() =>
                        void updateOcrConfig({ poll_interval_ms: opt.ms })
                      }
                      className={`px-3 py-2 rounded-lg border text-center transition-colors cursor-pointer disabled:opacity-50 ${
                        active
                          ? "bg-sky-400/15 border-sky-400/45 text-sky-300"
                          : "bg-zinc-950 border-zinc-800 text-zinc-400 hover:text-zinc-200 hover:border-zinc-700"
                      }`}
                    >
                      <div className="text-xs font-mono font-bold">
                        {opt.label}
                      </div>
                      <div className="text-[10px] opacity-80">{opt.sub}</div>
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Stability Ticks */}
            <div className="space-y-2 px-1">
              <div className="flex items-center justify-between text-xs">
                <span className="font-medium text-zinc-200">
                  Stability Ticks
                </span>
                <span className="text-[11px] text-zinc-500">
                  Consecutive identical reads before committing a cash delta
                </span>
              </div>
              <div className="grid grid-cols-5 gap-2">
                {[1, 2, 3, 4, 5].map((ticks) => {
                  const active = (ocrConfig?.stability_ticks ?? 2) === ticks;
                  return (
                    <button
                      key={ticks}
                      type="button"
                      disabled={!ocrConfig}
                      onClick={() =>
                        void updateOcrConfig({ stability_ticks: ticks })
                      }
                      className={`py-1.5 rounded-lg border text-xs font-mono font-bold transition-colors cursor-pointer disabled:opacity-50 ${
                        active
                          ? "bg-amber-500/15 border-amber-500/40 text-amber-300"
                          : "bg-zinc-950 border-zinc-800 text-zinc-400 hover:text-zinc-200 hover:border-zinc-700"
                      }`}
                    >
                      {ticks}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* OCR Toggles */}
            <div className="space-y-0.5 border-t border-zinc-800/70 pt-2">
              <ToggleRow
                label="Invert Light Text on Dark HUD"
                description="Improves Windows OCR accuracy on white/bright HUD numbers."
                checked={ocrConfig?.invert_for_light_text ?? true}
                onChange={(v) =>
                  void updateOcrConfig({ invert_for_light_text: v })
                }
              />
              <ToggleRow
                label="Pause OCR When WARDOGS Unfocused (Alt-Tab Guard)"
                description="Prevents false readings while browsing or alt-tabbed."
                checked={settings.pause_ocr_when_unfocused}
                onChange={(v) =>
                  void updateAppSettings({ pause_ocr_when_unfocused: v })
                }
              />
              <ToggleRow
                label="Auto-Start OCR With Game"
                description="Automatically start live capture when WARDOGS is detected."
                checked={ocrConfig?.auto_start_with_game ?? false}
                onChange={(v) =>
                  void updateOcrConfig({ auto_start_with_game: v })
                }
              />
            </div>
          </div>

          {/* Quick Buttons */}
          <div className="grid grid-cols-2 gap-2 pt-3 border-t border-zinc-800/80">
            <button
              type="button"
              onClick={onOpenCalibrator}
              className="flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-sky-400/15 text-sky-300 border border-sky-400/40 hover:bg-sky-400/25 transition-colors cursor-pointer"
            >
              <ScanLine className="h-3.5 w-3.5" />
              <span>Open OCR Calibrator</span>
            </button>
            <button
              type="button"
              onClick={handleClearRois}
              disabled={!ocrConfig || calibratedRoiCount === 0}
              className="flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium bg-zinc-950 text-rose-300 border border-rose-500/30 hover:bg-rose-500/15 transition-colors disabled:opacity-40 cursor-pointer"
            >
              <Trash2 className="h-3.5 w-3.5" />
              <span>Clear All ROI Boxes</span>
            </button>
          </div>
        </section>

        {/* Card 3: Game Data, Storage & Export */}
        <section className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-5 space-y-4">
          <div className="flex items-center justify-between pb-3 border-b border-zinc-800/80">
            <div className="flex items-center gap-2">
              <Database className="h-4 w-4 text-sky-400" />
              <h2 className="text-sm font-semibold text-zinc-100">
                Game Data, Storage &amp; Export
              </h2>
            </div>
            <button
              type="button"
              onClick={handleSyncCatalog}
              disabled={syncingCatalog}
              className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-sky-500/15 hover:bg-sky-500/25 border border-sky-500/35 text-xs font-semibold text-sky-300 transition-colors disabled:opacity-50 cursor-pointer"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${syncingCatalog ? "animate-spin" : ""}`}
              />
              <span>
                {syncingCatalog ? "Syncing..." : "Sync Latest Patch Data"}
              </span>
            </button>
          </div>

          {/* Catalog Status */}
          <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 p-3 flex flex-wrap items-center justify-between gap-2 text-xs">
            <div>
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                wardogs-data Build
              </div>
              <div className="font-mono font-semibold text-zinc-200 mt-0.5">
                {catalogStatus?.game_build ?? "Not synced"}
              </div>
            </div>
            <div>
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                Catalog Items
              </div>
              <div className="font-mono font-semibold tabular-nums text-emerald-400 mt-0.5">
                {catalogStatus?.item_count ?? dataSummary?.catalog_count ?? 0}
              </div>
            </div>
            <div>
              <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                Last Synced
              </div>
              <div className="font-mono text-zinc-400 mt-0.5">
                {catalogStatus?.synced_at
                  ? new Date(catalogStatus.synced_at).toLocaleString()
                  : "Never"}
              </div>
            </div>
          </div>

          {/* Local DB Summary */}
          {dataSummary && (
            <div className="space-y-2">
              <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 px-3 py-2">
                <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                  Local SQLite Database
                </div>
                <div
                  className="text-[11px] font-mono text-zinc-300 truncate mt-0.5"
                  title={dataSummary.db_path}
                >
                  {dataSummary.db_path}
                </div>
              </div>

              <div className="grid grid-cols-4 gap-1.5">
                {[
                  { label: "Catalog", val: dataSummary.catalog_count },
                  { label: "Sessions", val: dataSummary.session_count },
                  { label: "Lives", val: dataSummary.life_count },
                  { label: "Events", val: dataSummary.event_count },
                ].map((stat) => (
                  <div
                    key={stat.label}
                    className="rounded-lg bg-zinc-950/75 border border-zinc-800/80 px-2 py-2 text-center"
                  >
                    <div className="text-xs font-mono font-bold tabular-nums text-zinc-100">
                      {stat.val}
                    </div>
                    <div className="text-[10px] text-zinc-500">{stat.label}</div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Export Buttons */}
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={handleExportCsv}
              disabled={exportingCsv}
              className="flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-zinc-950 hover:bg-zinc-800 text-zinc-200 border border-zinc-700/80 transition-colors disabled:opacity-50 cursor-pointer"
            >
              <FileSpreadsheet className="h-3.5 w-3.5 text-emerald-400" />
              <span>{exportingCsv ? "Exporting..." : "Export Lives CSV"}</span>
              <Download className="h-3 w-3 text-zinc-500" />
            </button>

            <button
              type="button"
              onClick={handleExportJson}
              disabled={exportingJson}
              className="flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-zinc-950 hover:bg-zinc-800 text-zinc-200 border border-zinc-700/80 transition-colors disabled:opacity-50 cursor-pointer"
            >
              <FileJson className="h-3.5 w-3.5 text-amber-400" />
              <span>
                {exportingJson ? "Exporting..." : "Export Full JSON Backup"}
              </span>
              <Download className="h-3 w-3 text-zinc-500" />
            </button>
          </div>

          {/* Sample Demo Data Controls */}
          <div className="rounded-lg bg-zinc-950/60 border border-zinc-800/80 p-3 space-y-2.5">
            <ToggleRow
              label="Include Sample Demo Data"
              description="Include synthetic demo sessions in Analytics, Wiki P/L, and CSV exports."
              checked={includeDemo}
              onChange={(v) => onToggleDemo(v)}
            />
            <div className="grid grid-cols-2 gap-2 pt-1">
              <button
                type="button"
                onClick={handleSeedDemo}
                disabled={demoBusy}
                className="flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium bg-emerald-500/12 hover:bg-emerald-500/20 text-emerald-300 border border-emerald-500/30 transition-colors disabled:opacity-50 cursor-pointer"
              >
                <Sparkles className="h-3.5 w-3.5" />
                <span>Load Sample Data</span>
              </button>
              <button
                type="button"
                onClick={handleClearDemo}
                disabled={demoBusy || !hasDemo}
                className="flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium bg-zinc-900 hover:bg-rose-500/15 text-zinc-300 hover:text-rose-300 border border-zinc-800 hover:border-rose-500/30 transition-colors disabled:opacity-40 cursor-pointer"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>Clear Sample Data</span>
              </button>
            </div>
          </div>

          {/* Season Reset / Wipe Data */}
          <div className="rounded-lg bg-rose-950/20 border border-rose-500/30 p-3 space-y-2.5">
            <div className="flex items-start justify-between gap-2">
              <div className="min-w-0">
                <div className="text-xs font-semibold text-rose-300">
                  Season Reset / Wipe Data
                </div>
                <div className="text-[11px] text-zinc-400 mt-0.5 leading-relaxed">
                  Deletes all tracked sessions, matches, lives, and cash history
                  for a new season. Keeps your OCR calibration boxes, app
                  settings, and synced Wiki catalog intact.
                </div>
              </div>
            </div>

            {!confirmWipe ? (
              <button
                type="button"
                disabled={
                  wipingData ||
                  (dataSummary !== null &&
                    dataSummary.session_count === 0 &&
                    dataSummary.life_count === 0 &&
                    dataSummary.event_count === 0)
                }
                onClick={() => setConfirmWipe(true)}
                className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg text-xs font-semibold bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 border border-rose-500/40 transition-colors disabled:opacity-40 cursor-pointer"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>Wipe Season Data</span>
              </button>
            ) : (
              <div className="rounded-lg bg-zinc-950/85 border border-rose-500/40 p-2.5 space-y-2">
                <div className="text-[11px] text-rose-200 leading-relaxed">
                  Permanently delete{" "}
                  <span className="font-mono font-bold text-rose-300">
                    {dataSummary?.session_count ?? 0} sessions
                  </span>
                  ,{" "}
                  <span className="font-mono font-bold text-rose-300">
                    {dataSummary?.life_count ?? 0} lives
                  </span>
                  , and{" "}
                  <span className="font-mono font-bold text-rose-300">
                    {dataSummary?.event_count ?? 0} cash events
                  </span>
                  ? This cannot be undone (export a JSON backup first if needed).
                </div>
                <div className="grid grid-cols-2 gap-2">
                  <button
                    type="button"
                    disabled={wipingData}
                    onClick={() => setConfirmWipe(false)}
                    className="px-3 py-1.5 rounded-lg text-xs font-medium bg-zinc-900 hover:bg-zinc-800 text-zinc-300 border border-zinc-700 transition-colors disabled:opacity-50 cursor-pointer"
                  >
                    Cancel
                  </button>
                  <button
                    type="button"
                    disabled={wipingData}
                    onClick={handleWipeAllData}
                    className="flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-rose-600 hover:bg-rose-500 text-white border border-rose-400/50 transition-colors disabled:opacity-50 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    <span>
                      {wipingData ? "Wiping..." : "Confirm Wipe All"}
                    </span>
                  </button>
                </div>
              </div>
            )}
          </div>
        </section>

        {/* Card 4: Global Hotkeys & About */}
        <section className="rounded-xl bg-zinc-900/85 border border-zinc-800 p-5 flex flex-col justify-between gap-4">
          <div className="space-y-4">
            <div className="flex items-center justify-between pb-3 border-b border-zinc-800/80">
              <div className="flex items-center gap-2">
                <Keyboard className="h-4 w-4 text-violet-400" />
                <h2 className="text-sm font-semibold text-zinc-100">
                  Global Hotkeys &amp; About
                </h2>
              </div>
              <button
                type="button"
                disabled={
                  (settings.hotkey_toggle_overlay ?? DEFAULT_HOTKEYS.hotkey_toggle_overlay) ===
                    DEFAULT_HOTKEYS.hotkey_toggle_overlay &&
                  (settings.hotkey_toggle_lock ?? DEFAULT_HOTKEYS.hotkey_toggle_lock) ===
                    DEFAULT_HOTKEYS.hotkey_toggle_lock &&
                  (settings.hotkey_respawn ?? DEFAULT_HOTKEYS.hotkey_respawn) ===
                    DEFAULT_HOTKEYS.hotkey_respawn
                }
                onClick={() => {
                  setRecordingHotkey(null);
                  void updateAppSettings(
                    { ...DEFAULT_HOTKEYS },
                    "Hotkeys reset to defaults"
                  );
                }}
                className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-zinc-950 hover:bg-zinc-800 border border-zinc-800 text-[10px] font-mono text-zinc-300 transition-colors disabled:opacity-40 cursor-pointer"
                title="Reset all global hotkeys to default bindings"
              >
                <RotateCcw className="h-2.5 w-2.5" />
                <span>Reset Defaults</span>
              </button>
            </div>

            <div className="rounded-lg border border-zinc-800/80 bg-zinc-950/60 overflow-hidden divide-y divide-zinc-800/70">
              {HOTKEY_CONFIG_ROWS.map((row) => {
                const isRecording = recordingHotkey === row.field;
                const currentBinding =
                  settings[row.field] || DEFAULT_HOTKEYS[row.field];
                const regOk =
                  hotkeyStatus === null
                    ? null
                    : row.field === "hotkey_toggle_overlay"
                      ? hotkeyStatus.toggle_overlay_ok
                      : row.field === "hotkey_toggle_lock"
                        ? hotkeyStatus.toggle_lock_ok
                        : hotkeyStatus.respawn_ok;
                const regErr =
                  hotkeyStatus === null
                    ? null
                    : row.field === "hotkey_toggle_overlay"
                      ? hotkeyStatus.toggle_overlay_error
                      : row.field === "hotkey_toggle_lock"
                        ? hotkeyStatus.toggle_lock_error
                        : hotkeyStatus.respawn_error;
                return (
                  <div
                    key={row.field}
                    className="grid grid-cols-12 items-center gap-2 px-3.5 py-2.5 text-xs"
                  >
                    <div className="col-span-5 flex items-center gap-1.5 min-w-0">
                      <button
                        type="button"
                        onClick={() =>
                          setRecordingHotkey(isRecording ? null : row.field)
                        }
                        title="Click and press a new key combination (Esc to cancel)"
                        className={`font-mono text-[11px] font-semibold px-2 py-1 rounded border transition-colors cursor-pointer truncate ${
                          isRecording
                            ? "bg-amber-500/20 border-amber-400/60 text-amber-300 animate-pulse"
                            : regOk === false
                              ? "bg-amber-950/40 border-amber-500/50 text-amber-300 hover:border-sky-400/60"
                              : "bg-zinc-900 border-zinc-700 text-emerald-300 hover:border-sky-400/60 hover:text-sky-200"
                        }`}
                      >
                        {isRecording ? "Press keys… (Esc)" : currentBinding}
                      </button>
                      {regOk === true && (
                        <span
                          className="h-2 w-2 rounded-full bg-emerald-400 shrink-0"
                          title="Registered and active in-game"
                        />
                      )}
                    </div>
                    <div className="col-span-7 flex items-center justify-between gap-2 min-w-0">
                      <span className="text-zinc-300 truncate">{row.action}</span>
                      {regOk === false && (
                        <span
                          title={regErr ?? "Shortcut is in use by another app"}
                          className="shrink-0 rounded-full border border-amber-500/40 bg-amber-500/15 px-1.5 py-0.5 font-mono text-[9px] font-semibold text-amber-300"
                        >
                          In use
                        </span>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
            <div className="text-[11px] text-zinc-500 px-1 -mt-2">
              Click any shortcut above to rebind it (active in-game immediately).
            </div>

            <div className="rounded-lg border border-zinc-800/80 bg-zinc-950/60 px-3.5 py-2.5">
              <ToggleRow
                label="Discord Rich Presence"
                description="Display live WARDOGS session P/L & active gear on Discord with links to GitHub and igy6.win."
                checked={settings.discord_rpc_enabled ?? true}
                onChange={(v) =>
                  void updateAppSettings(
                    { discord_rpc_enabled: v },
                    v
                      ? "Discord Rich Presence enabled"
                      : "Discord Rich Presence disabled"
                  )
                }
              />
            </div>
          </div>

          <div className="rounded-xl bg-zinc-950/75 border border-zinc-800/80 p-4 space-y-2.5">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <div className="h-8 w-8 rounded-lg bg-zinc-900 border border-sky-400/40 overflow-hidden shrink-0">
                  <img
                    src="/app-icon.png"
                    alt="WARDOGS Economy Tracker"
                    className="h-full w-full object-cover"
                  />
                </div>
                <div>
                  <div className="text-xs font-bold tracking-wider text-zinc-100">
                    WARDOGS ECONOMY TRACKER
                  </div>
                  <div className="text-[11px] text-zinc-500">
                    Local-first economy companion &amp; ballistics compendium
                  </div>
                </div>
              </div>
              <span className="px-2 py-0.5 rounded bg-zinc-900 border border-zinc-700 text-[11px] font-mono font-semibold text-zinc-300">
                v{appVersion}
              </span>
            </div>

            <div className="text-[11px] text-zinc-400 pt-2 border-t border-zinc-800/80 leading-relaxed">
              Game database, ballistics, economy rules, progression &amp; patch diffs powered by{" "}
              <a
                href="https://metaforge.app/wardogs"
                target="_blank"
                rel="noreferrer"
                className="font-mono text-sky-400 hover:underline"
              >
                MetaForge
              </a>{" "}
              and{" "}
              <span className="font-mono text-zinc-200">
                warpuppies/wardogs-data
              </span>{" "}
              (Unlicense). Optional embedded CPU scene-text OCR powered by{" "}
              <span className="font-mono text-zinc-200">
                PP-OCRv4 (RapidOCR / PaddleOCR) on rten
              </span>{" "}
              (Apache-2.0 / MIT). All session history and OCR configs are stored
              locally on your PC in SQLite.
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
