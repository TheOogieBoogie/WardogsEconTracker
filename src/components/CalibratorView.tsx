import { useEffect, useRef, useState, type ChangeEvent, type MouseEvent } from "react";
import {
  BookOpen,
  Camera,
  CheckCircle2,
  Crosshair,
  Download,
  Eye,
  Gamepad2,
  ImageUp,
  Monitor,
  RefreshCw,
  Save,
  ScanText,
  Sliders,
  Sparkles,
  Trash2,
  Truck,
  Wand2,
  X,
} from "lucide-react";
import { api, formatCash } from "../lib/tauri";
import type {
  AppSettings,
  AutoCalibrateResult,
  GameWindowInfo,
  MonitorInfo,
  OcrConfig,
  OcrEngineMode,
  OcrTestResult,
  RoiRect,
  SceneOcrStatus,
} from "../types/economy";
import { ItemIcon } from "./ItemIcon";

type DrawMode = "cash" | "feed" | "gear" | "loadout";

interface DragState {
  startX: number;
  startY: number;
  currentX: number;
  currentY: number;
}

const DEFAULT_CONFIG: OcrConfig = {
  monitor_index: 0,
  cash_roi: null,
  cash_feed_roi: null,
  gear_hud_roi: null,
  loadout_roi: null,
  invert_for_light_text: true,
  poll_interval_ms: 400,
  stability_ticks: 2,
  auto_start_with_game: true,
  ocr_engine: "scene_text",
};

function rectFromDrag(drag: DragState): RoiRect {
  const x = Math.round(Math.min(drag.startX, drag.currentX));
  const y = Math.round(Math.min(drag.startY, drag.currentY));
  const width = Math.round(Math.abs(drag.currentX - drag.startX));
  const height = Math.round(Math.abs(drag.currentY - drag.startY));
  return { x, y, width, height };
}

export function CalibratorView(props: {
  onSaved?: () => void;
  appSettings?: AppSettings | null;
}) {
  const { onSaved, appSettings } = props;

  const [config, setConfig] = useState<OcrConfig>(DEFAULT_CONFIG);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [gameWindow, setGameWindow] = useState<GameWindowInfo | null>(null);

  const [drawMode, setDrawMode] = useState<DrawMode>("cash");
  const [imageBase64, setImageBase64] = useState<string | null>(null);
  const [imageMimeType, setImageMimeType] = useState<string>("image/png");
  const [imageSource, setImageSource] = useState<"monitor" | "file" | null>(null);
  const [naturalSize, setNaturalSize] = useState<{ w: number; h: number }>({
    w: 1920,
    h: 1080,
  });

  const [drag, setDrag] = useState<DragState | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const [capturing, setCapturing] = useState(false);
  const [autoCalibrating, setAutoCalibrating] = useState(false);
  const [testing, setTesting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [detectingGame, setDetectingGame] = useState(false);

  const [ocrResult, setOcrResult] = useState<OcrTestResult | null>(null);
  const [autoCalResult, setAutoCalResult] = useState<AutoCalibrateResult | null>(null);
  const prevBeforeAutoCalRef = useRef<{
    monitor_index: number;
    cash_roi: RoiRect | null;
    cash_feed_roi: RoiRect | null;
    gear_hud_roi: RoiRect | null;
  } | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showGuide, setShowGuide] = useState<boolean>(false);
  const [sceneOcrStatus, setSceneOcrStatus] = useState<SceneOcrStatus | null>(null);
  const [downloadingModels, setDownloadingModels] = useState<boolean>(false);

  useEffect(() => {
    let active = true;
    let unlistenScene: (() => void) | null = null;

    Promise.all([
      api.getOcrConfig(),
      api.listMonitors(),
      api.detectGameWindow(),
      api.getSceneOcrStatus().catch(() => null),
    ])
      .then(([cfg, mons, gw, scStatus]) => {
        if (!active) return;
        setConfig(cfg);
        setMonitors(mons);
        setGameWindow(gw);
        if (scStatus) setSceneOcrStatus(scStatus);
        if (!cfg.cash_roi) {
          setShowGuide(true);
        }
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : String(err));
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

    return () => {
      active = false;
      if (unlistenScene) unlistenScene();
    };
  }, []);

  async function handleDownloadSceneModels() {
    setDownloadingModels(true);
    setError(null);
    setStatusMessage(null);
    try {
      const status = await api.downloadSceneOcrModels();
      setSceneOcrStatus(status);
      setStatusMessage("PP-OCRv4 CPU models downloaded & ready!");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setDownloadingModels(false);
    }
  }

  async function handleRefreshGameWindow() {
    setDetectingGame(true);
    try {
      const gw = await api.detectGameWindow();
      setGameWindow(gw);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setDetectingGame(false);
    }
  }

  async function handleCaptureMonitor() {
    setCapturing(true);
    setError(null);
    setStatusMessage(null);
    try {
      const shot = await api.captureMonitorScreenshot(config.monitor_index);
      setImageBase64(shot.png_base64);
      setImageMimeType("image/png");
      setImageSource("monitor");
      setNaturalSize({ w: shot.monitor.width, h: shot.monitor.height });
      setOcrResult(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setCapturing(false);
    }
  }

  function handleLoadFile(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    setError(null);
    setStatusMessage(null);
    const reader = new FileReader();
    reader.onload = () => {
      const dataUrl = typeof reader.result === "string" ? reader.result : "";
      const commaIdx = dataUrl.indexOf(",");
      const rawBase64 = commaIdx >= 0 ? dataUrl.slice(commaIdx + 1) : dataUrl;
      setImageBase64(rawBase64);
      setImageMimeType(file.type || "image/png");
      setImageSource("file");
      setOcrResult(null);
    };
    reader.onerror = () => {
      setError("Failed to read screenshot file.");
    };
    reader.readAsDataURL(file);
    e.target.value = "";
  }

  function clientToImageCoords(e: MouseEvent<HTMLDivElement>): { x: number; y: number } {
    const el = containerRef.current;
    if (!el) return { x: 0, y: 0 };
    const rect = el.getBoundingClientRect();
    const scaleX = naturalSize.w / rect.width;
    const scaleY = naturalSize.h / rect.height;
    const x = Math.max(0, Math.min(naturalSize.w, (e.clientX - rect.left) * scaleX));
    const y = Math.max(0, Math.min(naturalSize.h, (e.clientY - rect.top) * scaleY));
    return { x, y };
  }

  function handleMouseDown(e: MouseEvent<HTMLDivElement>) {
    if (!imageBase64) return;
    e.preventDefault();
    const pt = clientToImageCoords(e);
    setDrag({ startX: pt.x, startY: pt.y, currentX: pt.x, currentY: pt.y });
  }

  function handleMouseMove(e: MouseEvent<HTMLDivElement>) {
    if (!drag) return;
    const pt = clientToImageCoords(e);
    setDrag((prev) => (prev ? { ...prev, currentX: pt.x, currentY: pt.y } : null));
  }

  const selectedMonitor =
    monitors.find((m) => m.index === config.monitor_index) ?? monitors[0] ?? null;
  const canAutoFill = Boolean(imageBase64) || selectedMonitor !== null;

  function finishDrag() {
    if (!drag) return;
    const rawRoi = rectFromDrag(drag);
    setDrag(null);
    if (rawRoi.width < 8 || rawRoi.height < 8) return;
    const offsetX = imageSource === "monitor" ? (selectedMonitor?.x ?? 0) : 0;
    const offsetY = imageSource === "monitor" ? (selectedMonitor?.y ?? 0) : 0;
    const roi: RoiRect = {
      x: rawRoi.x + offsetX,
      y: rawRoi.y + offsetY,
      width: rawRoi.width,
      height: rawRoi.height,
    };
    setConfig((prev) => ({
      ...prev,
      cash_roi: drawMode === "cash" ? roi : prev.cash_roi,
      cash_feed_roi: drawMode === "feed" ? roi : prev.cash_feed_roi,
      gear_hud_roi: drawMode === "gear" ? roi : prev.gear_hud_roi,
      loadout_roi: drawMode === "loadout" ? roi : prev.loadout_roi,
    }));
  }

  function handleAutoFillWardogsHud() {
    if (!canAutoFill) return;
    const isFile = imageSource === "file" && Boolean(imageBase64);
    const w = imageBase64 ? naturalSize.w : (selectedMonitor?.width ?? 1920);
    const h = imageBase64 ? naturalSize.h : (selectedMonitor?.height ?? 1080);
    const offsetX = isFile ? 0 : (selectedMonitor?.x ?? 0);
    const offsetY = isFile ? 0 : (selectedMonitor?.y ?? 0);

    const cash_roi: RoiRect = {
      x: offsetX + Math.round(w * 0.93),
      y: offsetY + Math.round(h * 0.01),
      width: Math.round(w * 0.068),
      height: Math.round(h * 0.045),
    };
    const cash_feed_roi: RoiRect = {
      x: offsetX + Math.round(w * 0.865),
      y: offsetY + Math.round(h * 0.048),
      width: Math.round(w * 0.13),
      height: Math.round(h * 0.145),
    };
    const gear_hud_roi: RoiRect = {
      x: offsetX + Math.round(w * 0.855),
      y: offsetY + Math.round(h * 0.82),
      width: Math.round(w * 0.14),
      height: Math.round(h * 0.075),
    };

    setConfig((prev) => ({
      ...prev,
      cash_roi,
      cash_feed_roi,
      gear_hud_roi,
    }));
    setError(null);
    setStatusMessage(
      `Auto-filled WARDOGS 16:9 HUD boxes (Cash, Feed, Gear) for ${w}×${h}${
        !isFile && (offsetX !== 0 || offsetY !== 0) ? ` @ (${offsetX}, ${offsetY})` : ""
      }.`
    );
  }

  const activeRoi =
    drawMode === "cash"
      ? config.cash_roi
      : drawMode === "feed"
        ? config.cash_feed_roi
        : drawMode === "gear"
          ? config.gear_hud_roi
          : config.loadout_roi;

  const activeModeLabel =
    drawMode === "cash"
      ? "Cash HUD"
      : drawMode === "feed"
        ? "Balance Change Feed"
        : drawMode === "gear"
          ? "Weapon / Vehicle HUD"
          : "Loadout Screen";

  async function handleTestOcr() {
    if (!activeRoi) {
      setError(`Draw a ${activeModeLabel} box on the screenshot first.`);
      return;
    }
    setTesting(true);
    setError(null);
    setStatusMessage(null);
    try {
      let res: OcrTestResult;
      if (imageSource === "file" && imageBase64) {
        res = await api.testOcrImageRoi(
          imageBase64,
          activeRoi,
          config.invert_for_light_text,
          config.ocr_engine
        );
      } else {
        res = await api.testOcrRoi(
          activeRoi,
          config.invert_for_light_text,
          config.ocr_engine
        );
      }
      setOcrResult(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setTesting(false);
    }
  }

  async function handleSaveCalibration(overrideConfig?: OcrConfig) {
    const targetCfg = overrideConfig ?? config;
    setSaving(true);
    setError(null);
    setStatusMessage(null);
    try {
      await api.saveOcrConfig(targetCfg);
      setAutoCalResult(null);
      prevBeforeAutoCalRef.current = null;
      setStatusMessage("OCR calibration saved.");
      onSaved?.();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleAutoCalibrate() {
    setAutoCalibrating(true);
    setError(null);
    setStatusMessage(null);
    prevBeforeAutoCalRef.current = {
      monitor_index: config.monitor_index,
      cash_roi: config.cash_roi,
      cash_feed_roi: config.cash_feed_roi,
      gear_hud_roi: config.gear_hud_roi,
    };
    try {
      const res = await api.autoCalibrateHud({
        monitorIndex: config.monitor_index,
        pngBase64: imageSource === "file" && imageBase64 ? imageBase64 : null,
        invertForLightText: config.invert_for_light_text,
        ocrEngine: config.ocr_engine ?? "scene_text",
      });
      if (res.screenshot_png_base64) {
        setImageBase64(res.screenshot_png_base64);
        setImageMimeType("image/png");
        setImageSource("monitor");
        setNaturalSize({ w: res.image_width, h: res.image_height });
      }
      setConfig((prev) => ({
        ...prev,
        monitor_index: res.monitor_index,
        cash_roi: res.cash_roi,
        cash_feed_roi: res.cash_feed_roi,
        gear_hud_roi: res.gear_hud_roi,
      }));
      setOcrResult(res.cash_test);
      setAutoCalResult(res);
      if (res.models_auto_downloaded) {
        api.getSceneOcrStatus().then(setSceneOcrStatus).catch(() => {});
      }
    } catch (err) {
      prevBeforeAutoCalRef.current = null;
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setAutoCalibrating(false);
    }
  }

  function handleDiscardAutoCalibrate() {
    const prev = prevBeforeAutoCalRef.current;
    if (prev) {
      setConfig((curr) => ({
        ...curr,
        monitor_index: prev.monitor_index,
        cash_roi: prev.cash_roi,
        cash_feed_roi: prev.cash_feed_roi,
        gear_hud_roi: prev.gear_hud_roi,
      }));
    }
    prevBeforeAutoCalRef.current = null;
    setAutoCalResult(null);
    setStatusMessage("Auto-calibration discarded.");
  }

  function roiBoxStyle(roi: RoiRect, isDraft = false) {
    const offsetX = !isDraft && imageSource === "monitor" ? (selectedMonitor?.x ?? 0) : 0;
    const offsetY = !isDraft && imageSource === "monitor" ? (selectedMonitor?.y ?? 0) : 0;
    return {
      left: `${((roi.x - offsetX) / naturalSize.w) * 100}%`,
      top: `${((roi.y - offsetY) / naturalSize.h) * 100}%`,
      width: `${(roi.width / naturalSize.w) * 100}%`,
      height: `${(roi.height / naturalSize.h) * 100}%`,
    };
  }

  const draftRect = drag ? rectFromDrag(drag) : null;

  return (
    <div className="space-y-5">
      {/* Top Controls Bar */}
      <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-zinc-800 bg-zinc-900/80 px-5 py-4">
        <div>
          <h1 className="flex items-center gap-2 text-lg font-semibold tracking-tight text-zinc-100">
            <ScanText className="h-5 w-5 text-emerald-400" />
            HUD &amp; OCR Calibrator
          </h1>
          <p className="mt-0.5 text-xs text-zinc-400">
            Capture your game monitor or load a WARDOGS screenshot, drag boxes over the Cash HUD
            and Loadout area, then test &amp; save.
          </p>
        </div>

        {/* Game Window Detection Status */}
        <div className="flex items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-xs">
          <Gamepad2
            className={`h-4 w-4 ${
              gameWindow?.running ? "text-emerald-400" : "text-zinc-500"
            }`}
          />
          <div>
            <div className="font-medium text-zinc-200">
              {gameWindow?.running
                ? `WARDOGS Detected${gameWindow.title ? ` (${gameWindow.title})` : ""}`
                : "WARDOGS Window Not Detected"}
            </div>
            {gameWindow?.running && (
              <div className="font-mono text-[10px] tabular-nums text-zinc-500">
                {gameWindow.width}×{gameWindow.height} @ ({gameWindow.x}, {gameWindow.y})
              </div>
            )}
          </div>
          <button
            type="button"
            disabled={detectingGame}
            onClick={handleRefreshGameWindow}
            title="Re-check WARDOGS window"
            className="ml-1 rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${detectingGame ? "animate-spin" : ""}`} />
          </button>
          <button
            type="button"
            onClick={() => setShowGuide((v) => !v)}
            className={`ml-1 inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-medium transition cursor-pointer ${
              showGuide
                ? "border-sky-400/45 bg-sky-400/15 text-sky-300"
                : "border-zinc-700 bg-zinc-950 text-zinc-300 hover:border-sky-400/40 hover:text-sky-300"
            }`}
          >
            <BookOpen className="h-3.5 w-3.5" />
            <span>Setup Guide</span>
          </button>
        </div>
      </div>

      {/* Collapsible First-Time OCR & Session Capture Quick Guide */}
      {showGuide && (
        <div className="rounded-xl border border-sky-400/30 bg-sky-950/20 p-4 space-y-3">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <BookOpen className="h-4 w-4 text-sky-400" />
              <h2 className="text-xs font-mono font-semibold uppercase tracking-wider text-sky-300">
                First-Time OCR &amp; Session Setup Guide
              </h2>
            </div>
            <button
              type="button"
              onClick={() => setShowGuide(false)}
              className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100 cursor-pointer"
              title="Dismiss guide"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3 text-xs">
            <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/90 p-3 space-y-1">
              <div className="font-mono text-[10px] font-bold uppercase text-emerald-400">
                1. 1-Click Auto-Calibrate
              </div>
              <p className="text-zinc-300 leading-relaxed">
                Run WARDOGS in <strong className="text-zinc-100">Borderless Windowed</strong>{" "}
                mode with your HUD visible, then click{" "}
                <strong className="text-emerald-300">Auto-Calibrate</strong>. It captures your
                screen, auto-draws &amp; smart-snaps all 3 HUD boxes (including Ultrawide),
                and tests them in one step.
              </p>
            </div>

            <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/90 p-3 space-y-1">
              <div className="font-mono text-[10px] font-bold uppercase text-amber-400">
                2. Review &amp; Save
              </div>
              <p className="text-zinc-300 leading-relaxed">
                Confirm your bankroll (<code className="font-mono text-zinc-200">$</code>) reads
                cleanly in the preview dialog, then click{" "}
                <strong className="text-emerald-300">Save Calibration</strong> — or click{" "}
                <strong className="text-zinc-100">Adjust Manually</strong> to drag-tweak any box.
              </p>
            </div>

            <div className="rounded-lg bg-zinc-950/75 border border-zinc-800/90 p-3 space-y-1">
              <div className="font-mono text-[10px] font-bold uppercase text-violet-400">
                3. Play &amp; Hotkeys
              </div>
              <p className="text-zinc-300 leading-relaxed">
                Enable <strong className="text-zinc-100">Auto-start with game</strong> or click{" "}
                <strong className="text-zinc-100">Start Live OCR</strong>. Press{" "}
                <kbd className="font-mono px-1 rounded bg-zinc-900 border border-zinc-700 text-sky-300">
                  {appSettings?.hotkey_toggle_overlay || "Ctrl+Shift+O"}
                </kbd>{" "}
                for the overlay,{" "}
                <kbd className="font-mono px-1 rounded bg-zinc-900 border border-zinc-700 text-sky-300">
                  {appSettings?.hotkey_toggle_lock || "Ctrl+Shift+L"}
                </kbd>{" "}
                to move/lock it, and{" "}
                <kbd className="font-mono px-1 rounded bg-zinc-900 border border-zinc-700 text-sky-300">
                  {appSettings?.hotkey_respawn || "Ctrl+Shift+N"}
                </kbd>{" "}
                when you respawn.
              </p>
            </div>
          </div>
        </div>
      )}

      {/* Action Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-800 bg-zinc-900/80 px-4 py-3">
        <div className="flex flex-wrap items-center gap-2.5">
          {/* Monitor Selector */}
          <div className="flex items-center gap-2">
            <Monitor className="h-4 w-4 text-zinc-500" />
            <select
              value={config.monitor_index}
              onChange={(e) =>
                setConfig((prev) => ({
                  ...prev,
                  monitor_index: Number(e.target.value),
                }))
              }
              className="rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200 focus:border-emerald-500 focus:outline-none"
            >
              {monitors.length === 0 ? (
                <option value={0}>Monitor 0 (Default)</option>
              ) : (
                monitors.map((m) => (
                  <option key={m.index} value={m.index}>
                    #{m.index + 1} {m.name} ({m.width}×{m.height}
                    {m.is_primary ? " · Primary" : ""})
                  </option>
                ))
              )}
            </select>
          </div>

          <button
            type="button"
            disabled={autoCalibrating || capturing}
            onClick={handleAutoCalibrate}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3.5 py-1.5 text-xs font-bold text-zinc-950 shadow-[0_0_16px_-4px_rgba(16,185,129,0.65)] transition hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
          >
            <Wand2 className={`h-3.5 w-3.5 ${autoCalibrating ? "animate-spin" : ""}`} />
            {autoCalibrating ? "Auto-Calibrating..." : "Auto-Calibrate"}
          </button>

          <button
            type="button"
            disabled={capturing || autoCalibrating}
            onClick={handleCaptureMonitor}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-800 disabled:opacity-50 cursor-pointer"
          >
            <Camera className="h-3.5 w-3.5 text-emerald-400" />
            {capturing ? "Capturing..." : "Capture Monitor"}
          </button>

          <input
            ref={fileInputRef}
            type="file"
            accept="image/png,image/jpeg,image/webp"
            onChange={handleLoadFile}
            className="hidden"
          />
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-800 cursor-pointer"
          >
            <ImageUp className="h-3.5 w-3.5 text-zinc-400" />
            Load Screenshot
          </button>

          <button
            type="button"
            disabled={!canAutoFill || autoCalibrating}
            onClick={handleAutoFillWardogsHud}
            title="Place 16:9 default boxes without running test shots"
            className="inline-flex items-center gap-1.5 rounded-lg border border-amber-500/35 bg-amber-500/10 px-2.5 py-1.5 text-xs font-medium text-amber-300 transition hover:bg-amber-500/20 disabled:opacity-40 cursor-pointer"
          >
            <Sparkles className="h-3.5 w-3.5" />
            16:9 Preset
          </button>
        </div>

        {/* Mode Toggle: Cash HUD vs Balance Change Feed vs Weapon/Vehicle HUD vs Loadout */}
        <div className="flex items-center gap-2">
          <div className="flex flex-wrap items-center rounded-lg border border-zinc-800 bg-zinc-950 p-1 text-xs">
            <button
              type="button"
              onClick={() => setDrawMode("cash")}
              className={`rounded-md px-2.5 py-1 font-medium transition ${
                drawMode === "cash"
                  ? "bg-emerald-500/20 text-emerald-300 ring-1 ring-emerald-500/40"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Cash HUD
            </button>
            <button
              type="button"
              onClick={() => setDrawMode("feed")}
              className={`rounded-md px-2.5 py-1 font-medium transition ${
                drawMode === "feed"
                  ? "bg-rose-500/20 text-rose-300 ring-1 ring-rose-500/40"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Balance Change Feed
            </button>
            <button
              type="button"
              onClick={() => setDrawMode("gear")}
              className={`rounded-md px-2.5 py-1 font-medium transition ${
                drawMode === "gear"
                  ? "bg-amber-500/20 text-amber-300 ring-1 ring-amber-500/40"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Active Weapon / Vehicle HUD
            </button>
            <button
              type="button"
              onClick={() => setDrawMode("loadout")}
              className={`rounded-md px-2.5 py-1 font-medium transition ${
                drawMode === "loadout"
                  ? "bg-sky-500/20 text-sky-300 ring-1 ring-sky-500/40"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Loadout Screen
            </button>
          </div>

          {activeRoi && (
            <button
              type="button"
              title="Clear active ROI box"
              onClick={() =>
                setConfig((prev) => ({
                  ...prev,
                  cash_roi: drawMode === "cash" ? null : prev.cash_roi,
                  cash_feed_roi: drawMode === "feed" ? null : prev.cash_feed_roi,
                  gear_hud_roi: drawMode === "gear" ? null : prev.gear_hud_roi,
                  loadout_roi: drawMode === "loadout" ? null : prev.loadout_roi,
                }))
              }
              className="rounded-lg border border-zinc-800 bg-zinc-950 p-1.5 text-zinc-400 hover:text-rose-400"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      {error && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/40 px-4 py-3 text-sm text-rose-300">
          {error}
        </div>
      )}

      {/* Main Split: Interactive Screenshot Canvas + Settings & Test Results */}
      <div className="grid grid-cols-1 gap-5 xl:grid-cols-12">
        {/* Interactive Canvas Area */}
        <section className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4 xl:col-span-8">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2 text-xs text-zinc-400">
            <span className="inline-flex items-center gap-1.5">
              <Crosshair
                className={`h-3.5 w-3.5 ${
                  drawMode === "cash"
                    ? "text-emerald-400"
                    : drawMode === "feed"
                      ? "text-rose-400"
                      : drawMode === "gear"
                        ? "text-amber-400"
                        : "text-sky-400"
                }`}
              />
              Drag on the image to draw the{" "}
              <strong
                className={
                  drawMode === "cash"
                    ? "text-emerald-300"
                    : drawMode === "feed"
                      ? "text-rose-300"
                      : drawMode === "gear"
                        ? "text-amber-300"
                        : "text-sky-300"
                }
              >
                {activeModeLabel}
              </strong>{" "}
              region.
            </span>
            {imageBase64 && (
              <span className="font-mono text-[11px] tabular-nums text-zinc-500">
                Natural: {naturalSize.w}×{naturalSize.h}px (
                {imageSource === "file" ? "Loaded Image" : "Live Monitor"})
              </span>
            )}
          </div>

          {!imageBase64 ? (
            <div className="flex aspect-video w-full flex-col items-center justify-center rounded-lg border border-dashed border-zinc-700 bg-zinc-950/70 p-8 text-center">
              <Camera className="h-8 w-8 text-zinc-600" />
              <p className="mt-3 text-sm font-medium text-zinc-300">
                No Screenshot Loaded
              </p>
              <p className="mt-1 max-w-md text-xs text-zinc-500">
                Click <span className="text-emerald-400">Capture Monitor</span> to grab your
                live display, or click <span className="text-zinc-300">Load Screenshot PNG</span>{" "}
                to calibrate offline from a saved WARDOGS screenshot.
              </p>
            </div>
          ) : (
            <div
              ref={containerRef}
              onMouseDown={handleMouseDown}
              onMouseMove={handleMouseMove}
              onMouseUp={finishDrag}
              onMouseLeave={finishDrag}
              className="relative w-full cursor-crosshair select-none overflow-hidden rounded-lg border border-zinc-700 bg-black"
            >
              <img
                src={`data:${imageMimeType};base64,${imageBase64}`}
                alt="Calibration screenshot"
                draggable={false}
                onLoad={(e) => {
                  const img = e.currentTarget;
                  if (img.naturalWidth > 0 && img.naturalHeight > 0) {
                    setNaturalSize({ w: img.naturalWidth, h: img.naturalHeight });
                  }
                }}
                className="block h-auto w-full select-none"
              />

              {/* Saved Cash ROI Box */}
              {config.cash_roi && (
                <div
                  style={roiBoxStyle(config.cash_roi)}
                  className="pointer-events-none absolute border-2 border-emerald-400 bg-emerald-400/15"
                >
                  <span className="absolute -top-5 left-0 whitespace-nowrap rounded bg-emerald-500 px-1.5 py-0.5 font-mono text-[10px] font-bold text-zinc-950">
                    CASH
                  </span>
                </div>
              )}

              {/* Saved Balance Change Feed ROI Box */}
              {config.cash_feed_roi && (
                <div
                  style={roiBoxStyle(config.cash_feed_roi)}
                  className="pointer-events-none absolute border-2 border-[#f43f5e] bg-rose-500/15"
                >
                  <span className="absolute -top-5 left-0 whitespace-nowrap rounded bg-[#f43f5e] px-1.5 py-0.5 font-mono text-[10px] font-bold text-white">
                    CASH FEED
                  </span>
                </div>
              )}

              {/* Saved Active Weapon / Vehicle HUD ROI Box */}
              {config.gear_hud_roi && (
                <div
                  style={roiBoxStyle(config.gear_hud_roi)}
                  className="pointer-events-none absolute border-2 border-amber-500 bg-amber-500/15"
                >
                  <span className="absolute -top-5 left-0 whitespace-nowrap rounded bg-amber-500 px-1.5 py-0.5 font-mono text-[10px] font-bold text-zinc-950">
                    WEAPON / VEHICLE
                  </span>
                </div>
              )}

              {/* Saved Loadout ROI Box */}
              {config.loadout_roi && (
                <div
                  style={roiBoxStyle(config.loadout_roi)}
                  className="pointer-events-none absolute border-2 border-sky-400 bg-sky-400/15"
                >
                  <span className="absolute -top-5 left-0 whitespace-nowrap rounded bg-sky-400 px-1.5 py-0.5 font-mono text-[10px] font-bold text-zinc-950">
                    LOADOUT
                  </span>
                </div>
              )}

              {/* Live Drag Preview */}
              {draftRect && draftRect.width > 2 && draftRect.height > 2 && (
                <div
                  style={roiBoxStyle(draftRect, true)}
                  className={`pointer-events-none absolute border-2 border-dashed ${
                    drawMode === "cash"
                      ? "border-emerald-300 bg-emerald-400/20"
                      : drawMode === "feed"
                        ? "border-rose-400 bg-rose-500/20"
                        : drawMode === "gear"
                          ? "border-amber-400 bg-amber-500/20"
                          : "border-sky-300 bg-sky-400/20"
                  }`}
                />
              )}
            </div>
          )}

          {/* Coordinate Readout Strip */}
          <div className="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="rounded-lg border border-emerald-500/25 bg-zinc-950/70 px-3 py-2 font-mono text-xs tabular-nums">
              <div className="font-sans text-[10px] font-semibold uppercase tracking-wider text-emerald-400">
                Cash HUD ROI
              </div>
              <div className="mt-0.5 text-zinc-300">
                {config.cash_roi
                  ? `x:${config.cash_roi.x} y:${config.cash_roi.y} · ${config.cash_roi.width}×${config.cash_roi.height}px`
                  : "Not set"}
              </div>
            </div>
            <div className="rounded-lg border border-rose-500/25 bg-zinc-950/70 px-3 py-2 font-mono text-xs tabular-nums">
              <div className="font-sans text-[10px] font-semibold uppercase tracking-wider text-rose-400">
                Balance Change Feed ROI
              </div>
              <div className="mt-0.5 text-zinc-300">
                {config.cash_feed_roi
                  ? `x:${config.cash_feed_roi.x} y:${config.cash_feed_roi.y} · ${config.cash_feed_roi.width}×${config.cash_feed_roi.height}px`
                  : "Not set"}
              </div>
            </div>
            <div className="rounded-lg border border-amber-500/25 bg-zinc-950/70 px-3 py-2 font-mono text-xs tabular-nums">
              <div className="font-sans text-[10px] font-semibold uppercase tracking-wider text-amber-400">
                Weapon / Vehicle HUD ROI
              </div>
              <div className="mt-0.5 text-zinc-300">
                {config.gear_hud_roi
                  ? `x:${config.gear_hud_roi.x} y:${config.gear_hud_roi.y} · ${config.gear_hud_roi.width}×${config.gear_hud_roi.height}px`
                  : "Not set"}
              </div>
            </div>
            <div className="rounded-lg border border-sky-500/25 bg-zinc-950/70 px-3 py-2 font-mono text-xs tabular-nums">
              <div className="font-sans text-[10px] font-semibold uppercase tracking-wider text-sky-400">
                Loadout Screen ROI
              </div>
              <div className="mt-0.5 text-zinc-300">
                {config.loadout_roi
                  ? `x:${config.loadout_roi.x} y:${config.loadout_roi.y} · ${config.loadout_roi.width}×${config.loadout_roi.height}px`
                  : "Not set"}
              </div>
            </div>
          </div>
        </section>

        {/* Right Panel: Settings + OCR Test Result + Save */}
        <section className="space-y-4 xl:col-span-4">
          {/* OCR Settings Card */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4 space-y-4">
            <h2 className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-zinc-300">
              <Sliders className="h-3.5 w-3.5 text-emerald-400" />
              OCR Engine Settings
            </h2>

            {/* Engine Mode Selector */}
            <div className="space-y-2">
              <div className="text-[11px] text-zinc-400">OCR Engine</div>
              <div className="grid grid-cols-3 gap-1.5">
                {(
                  [
                    { id: "scene_text", label: "PP-OCRv4" },
                    { id: "hybrid", label: "Hybrid" },
                    { id: "windows", label: "Windows" },
                  ] as { id: OcrEngineMode; label: string }[]
                ).map((opt) => {
                  const active = (config.ocr_engine ?? "scene_text") === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() =>
                        setConfig((prev) => ({ ...prev, ocr_engine: opt.id }))
                      }
                      className={`rounded-lg border px-2 py-1.5 text-xs font-semibold transition cursor-pointer ${
                        active
                          ? "border-sky-400/50 bg-sky-400/15 text-sky-300"
                          : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>

              {(config.ocr_engine === "scene_text" ||
                config.ocr_engine === "hybrid" ||
                !config.ocr_engine) &&
                !sceneOcrStatus?.models_ready && (
                  <button
                    type="button"
                    disabled={downloadingModels || Boolean(sceneOcrStatus?.downloading)}
                    onClick={handleDownloadSceneModels}
                    className="w-full inline-flex items-center justify-center gap-1.5 rounded-lg border border-sky-400/40 bg-sky-400/15 px-3 py-1.5 text-xs font-semibold text-sky-300 transition hover:bg-sky-400/25 disabled:opacity-50 cursor-pointer"
                  >
                    <Download
                      className={`h-3.5 w-3.5 ${
                        downloadingModels || sceneOcrStatus?.downloading ? "animate-bounce" : ""
                      }`}
                    />
                    {downloadingModels || sceneOcrStatus?.downloading
                      ? "Downloading PP-OCRv4 Models..."
                      : "Download PP-OCRv4 Models (11.8 MB)"}
                  </button>
                )}

              {(config.ocr_engine === "scene_text" ||
                config.ocr_engine === "hybrid" ||
                !config.ocr_engine) &&
                sceneOcrStatus?.models_ready && (
                  <div className="flex items-center gap-1.5 text-[11px] text-emerald-400">
                    <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
                    <span>PP-OCRv4 CPU models ready</span>
                  </div>
                )}
            </div>

            <label className="flex cursor-pointer items-center justify-between gap-2 rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2.5 text-xs text-zinc-200">
              <span>Invert for light HUD text</span>
              <input
                type="checkbox"
                checked={config.invert_for_light_text}
                onChange={(e) =>
                  setConfig((prev) => ({
                    ...prev,
                    invert_for_light_text: e.target.checked,
                  }))
                }
                className="h-4 w-4 rounded border-zinc-700 accent-emerald-500"
              />
            </label>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs text-zinc-400">Poll Interval (ms)</label>
                <input
                  type="number"
                  min={100}
                  max={5000}
                  step={50}
                  value={config.poll_interval_ms}
                  onChange={(e) =>
                    setConfig((prev) => ({
                      ...prev,
                      poll_interval_ms: Math.max(100, Number(e.target.value) || 400),
                    }))
                  }
                  className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 font-mono text-xs tabular-nums text-zinc-100 focus:border-emerald-500 focus:outline-none"
                />
              </div>
              <div>
                <label className="block text-xs text-zinc-400">Stability Ticks</label>
                <input
                  type="number"
                  min={1}
                  max={10}
                  step={1}
                  value={config.stability_ticks}
                  onChange={(e) =>
                    setConfig((prev) => ({
                      ...prev,
                      stability_ticks: Math.max(1, Number(e.target.value) || 2),
                    }))
                  }
                  className="mt-1 w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 font-mono text-xs tabular-nums text-zinc-100 focus:border-emerald-500 focus:outline-none"
                />
              </div>
            </div>

            <label className="flex cursor-pointer items-center justify-between gap-2 rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2.5 text-xs text-zinc-200">
              <span>Auto-start with game</span>
              <input
                type="checkbox"
                checked={config.auto_start_with_game}
                onChange={(e) =>
                  setConfig((prev) => ({
                    ...prev,
                    auto_start_with_game: e.target.checked,
                  }))
                }
                className="h-4 w-4 rounded border-zinc-700 accent-emerald-500"
              />
            </label>

            <div className="flex gap-2.5 pt-1">
              <button
                type="button"
                disabled={testing || !activeRoi}
                onClick={handleTestOcr}
                className="flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-amber-500/35 bg-amber-500/15 px-3 py-2 text-xs font-semibold text-amber-300 transition hover:bg-amber-500/25 disabled:opacity-40"
              >
                <Eye className="h-3.5 w-3.5" />
                {testing ? "Testing OCR..." : "Test OCR Now"}
              </button>

              <button
                type="button"
                disabled={saving}
                onClick={() => void handleSaveCalibration()}
                className="flex flex-1 items-center justify-center gap-1.5 rounded-lg bg-emerald-500 px-3 py-2 text-xs font-semibold text-zinc-950 transition hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
              >
                <Save className="h-3.5 w-3.5" />
                {saving ? "Saving..." : "Save Calibration"}
              </button>
            </div>

            {statusMessage && (
              <div className="flex items-center gap-1.5 text-xs text-emerald-400">
                <CheckCircle2 className="h-3.5 w-3.5" />
                {statusMessage}
              </div>
            )}
          </div>

          {/* OCR Test Output Card */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4 space-y-3">
            <h2 className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-zinc-300">
              <ScanText className="h-3.5 w-3.5 text-amber-400" />
              OCR Test Output ({activeModeLabel})
            </h2>

            {!ocrResult ? (
              <div className="rounded-lg border border-dashed border-zinc-800 bg-zinc-950/60 p-5 text-center text-xs text-zinc-500">
                Draw a box (or click <span className="text-amber-300">Auto-Fill</span>) and click{" "}
                <span className="text-amber-300">Test OCR Now</span> to inspect the preprocessed
                crop, raw text, parsed bankroll, and detected weapon/vehicle.
              </div>
            ) : (
              <div className="space-y-3">
                {/* Preprocessed Crop Preview */}
                {ocrResult.preview_png_base64 && (
                  <div>
                    <div className="mb-1 text-[10px] uppercase tracking-wider text-zinc-500">
                      Preprocessed Crop
                    </div>
                    <div className="flex items-center justify-center rounded-lg border border-zinc-800 bg-black p-2">
                      <img
                        src={`data:image/png;base64,${ocrResult.preview_png_base64}`}
                        alt="Preprocessed OCR crop"
                        className="max-h-28 w-auto object-contain"
                      />
                    </div>
                  </div>
                )}

                {/* Detected Weapon / Vehicle HUD */}
                {ocrResult.detected_gear && (
                  <div className="rounded-lg border border-amber-500/30 bg-amber-950/20 px-3 py-2.5 space-y-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[10px] font-semibold uppercase tracking-wider text-zinc-400">
                        Detected HUD Gear
                      </span>
                      {ocrResult.detected_gear.mode === "in_vehicle" ? (
                        <span className="inline-flex items-center gap-1 rounded-full border border-sky-500/40 bg-sky-500/15 px-2 py-0.5 font-mono text-[10px] font-bold text-sky-300">
                          <Truck className="h-3 w-3" />
                          IN VEHICLE
                        </span>
                      ) : ocrResult.detected_gear.mode === "on_foot" ? (
                        <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/40 bg-emerald-500/15 px-2 py-0.5 font-mono text-[10px] font-bold text-emerald-300">
                          <Crosshair className="h-3 w-3" />
                          ON FOOT
                        </span>
                      ) : (
                        <span className="inline-flex items-center rounded-full border border-zinc-700 bg-zinc-800 px-2 py-0.5 font-mono text-[10px] font-semibold text-zinc-400">
                          UNKNOWN
                        </span>
                      )}
                    </div>

                    <div className="flex items-center justify-between gap-2.5">
                      <div className="flex min-w-0 items-center gap-2.5">
                        <ItemIcon
                          size="md"
                          itemId={ocrResult.detected_gear.item_id}
                          name={ocrResult.detected_gear.name}
                          category={
                            ocrResult.detected_gear.mode === "in_vehicle"
                              ? "vehicle"
                              : (ocrResult.detected_gear.category ?? "weapon")
                          }
                        />
                        <div className="min-w-0 font-mono text-sm font-bold text-zinc-100 truncate">
                          {ocrResult.detected_gear.name}
                          {ocrResult.detected_gear.caliber ? (
                            <span className="font-normal text-amber-300">
                              {" "}
                              // {ocrResult.detected_gear.caliber}
                            </span>
                          ) : ocrResult.detected_gear.category ? (
                            <span className="ml-1.5 text-xs font-normal text-sky-300">
                              [{ocrResult.detected_gear.category}]
                            </span>
                          ) : null}
                        </div>
                      </div>
                      {ocrResult.detected_gear.price !== null && (
                        <span className="shrink-0 font-mono text-xs font-semibold tabular-nums text-emerald-400">
                          {formatCash(ocrResult.detected_gear.price)}
                        </span>
                      )}
                    </div>
                  </div>
                )}

                {/* Parsed Balance Change Feed Entries */}
                {ocrResult.feed_entries && ocrResult.feed_entries.length > 0 && (
                  <div className="rounded-lg border border-rose-500/30 bg-rose-950/20 px-3 py-2.5 space-y-2">
                    <div className="flex items-center justify-between">
                      <span className="text-[10px] font-semibold uppercase tracking-wider text-rose-300">
                        Parsed Balance Change Feed ({ocrResult.feed_entries.length})
                      </span>
                    </div>
                    <div className="space-y-1.5">
                      {ocrResult.feed_entries.map((entry, idx) => (
                        <div
                          key={`${entry.raw_line}-${idx}`}
                          className="flex items-center justify-between gap-2 rounded-md border border-zinc-800/90 bg-zinc-950/80 px-2.5 py-1.5 text-xs"
                        >
                          <div className="flex min-w-0 items-center gap-2">
                            <span className="truncate font-medium text-zinc-100">
                              {entry.label}
                            </span>
                            <span
                              className={`shrink-0 rounded-full border px-1.5 py-0.5 font-mono text-[10px] uppercase ${
                                entry.inferred_type === "earning"
                                  ? "border-emerald-500/35 bg-emerald-500/15 text-emerald-300"
                                  : entry.inferred_type === "resupply"
                                    ? "border-amber-500/35 bg-amber-500/15 text-amber-300"
                                    : entry.inferred_type === "vehicle"
                                      ? "border-sky-500/35 bg-sky-500/15 text-sky-300"
                                      : entry.inferred_type === "kit_buy"
                                        ? "border-rose-500/35 bg-rose-500/15 text-rose-300"
                                        : "border-zinc-700 bg-zinc-800 text-zinc-300"
                              }`}
                            >
                              {entry.inferred_type}
                            </span>
                          </div>
                          <span
                            className={`shrink-0 font-mono font-bold tabular-nums ${
                              entry.delta > 0
                                ? "text-emerald-400"
                                : entry.delta < 0
                                  ? "text-rose-400"
                                  : "text-zinc-300"
                            }`}
                          >
                            {formatCash(entry.delta, true)}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {/* Parsed Bankroll */}
                <div className="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2">
                  <span className="text-xs text-zinc-400">Parsed Bankroll</span>
                  <span
                    className={`font-mono text-base font-bold tabular-nums ${
                      ocrResult.parsed_cash !== null
                        ? "text-emerald-400"
                        : "text-amber-400"
                    }`}
                  >
                    {ocrResult.parsed_cash !== null
                      ? formatCash(ocrResult.parsed_cash)
                      : "No $ detected"}
                  </span>
                </div>

                {/* Raw OCR Text */}
                <div>
                  <div className="mb-1 text-[10px] uppercase tracking-wider text-zinc-500">
                    Raw OCR Text
                  </div>
                  <pre className="max-h-24 overflow-auto rounded-lg border border-zinc-800 bg-zinc-950 p-2.5 font-mono text-xs text-zinc-200 whitespace-pre-wrap">
                    {ocrResult.raw_text || "(empty)"}
                  </pre>
                </div>

                {/* Matched Catalog Items */}
                {ocrResult.matched_items.length > 0 && (
                  <div>
                    <div className="mb-1.5 text-[10px] uppercase tracking-wider text-zinc-500">
                      Matched Catalog Items ({ocrResult.matched_items.length})
                    </div>
                    <div className="space-y-1.5">
                      {ocrResult.matched_items.map((item) => (
                        <div
                          key={item.id}
                          className="flex items-center justify-between gap-2 rounded-md border border-sky-500/25 bg-sky-950/25 px-2.5 py-1.5 text-xs"
                        >
                          <div className="flex min-w-0 items-center gap-2">
                            <ItemIcon
                              size="xs"
                              itemId={item.id}
                              iconPath={item.icon_path}
                              name={item.name}
                              category={item.category}
                              slot={item.slot}
                            />
                            <span className="truncate font-medium text-sky-200">{item.name}</span>
                          </div>
                          <span className="shrink-0 font-mono tabular-nums text-sky-300">
                            {formatCash(item.price)}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            )}
          </div>
        </section>
      </div>

      {/* Auto-Calibration Test Results Review Dialog */}
      {autoCalResult && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
          <div className="w-full max-w-3xl rounded-2xl border border-zinc-700/90 bg-zinc-900 shadow-2xl overflow-hidden">
            {/* Dialog Header */}
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800 bg-zinc-950/80 px-5 py-4">
              <div>
                <h2 className="flex items-center gap-2 text-base font-semibold text-zinc-100">
                  <Wand2 className="h-4 w-4 text-emerald-400" />
                  Auto-Calibration Test Results
                </h2>
                <p className="mt-0.5 text-xs text-zinc-400">
                  Captured {autoCalResult.image_width}×{autoCalResult.image_height}
                  {autoCalResult.monitor ? ` (${autoCalResult.monitor.name})` : " (Loaded Image)"} ·
                  Review the test crops below and save or discard.
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="rounded-full border border-sky-400/40 bg-sky-400/15 px-2.5 py-0.5 font-mono text-[10px] font-semibold uppercase text-sky-300">
                  {autoCalResult.used_engine === "scene_text"
                    ? "PP-OCRv4 CPU"
                    : autoCalResult.used_engine === "hybrid"
                      ? "Hybrid OCR"
                      : "Windows OCR"}
                </span>
                {(autoCalResult.snapped_cash || autoCalResult.snapped_gear) && (
                  <span className="rounded-full border border-emerald-400/40 bg-emerald-400/15 px-2.5 py-0.5 font-mono text-[10px] font-semibold text-emerald-300">
                    Smart-Snapped to HUD
                  </span>
                )}
                {autoCalResult.models_auto_downloaded && (
                  <span className="rounded-full border border-violet-400/40 bg-violet-400/15 px-2.5 py-0.5 font-mono text-[10px] font-semibold text-violet-300">
                    PP-OCRv4 Models Downloaded
                  </span>
                )}
              </div>
            </div>

            {/* 3 Test Result Cards */}
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3 p-5 max-h-[70vh] overflow-y-auto">
              {/* Cash HUD Test */}
              <div className="rounded-xl border border-emerald-500/30 bg-zinc-950/80 p-3.5 space-y-2.5 flex flex-col justify-between">
                <div className="space-y-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] font-mono font-bold uppercase tracking-wider text-emerald-400">
                      Cash HUD
                    </span>
                    <span
                      className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                        autoCalResult.cash_test.parsed_cash !== null
                          ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/35"
                          : "bg-amber-500/15 text-amber-300 border border-amber-500/35"
                      }`}
                    >
                      {autoCalResult.cash_test.parsed_cash !== null ? "LOCKED" : "NOT SEEN"}
                    </span>
                  </div>

                  {autoCalResult.cash_test.preview_png_base64 && (
                    <div className="flex h-20 items-center justify-center rounded-lg border border-zinc-800 bg-black p-1.5">
                      <img
                        src={`data:image/png;base64,${autoCalResult.cash_test.preview_png_base64}`}
                        alt="Cash HUD crop"
                        className="max-h-full max-w-full object-contain"
                      />
                    </div>
                  )}

                  <div className="rounded-lg border border-zinc-800 bg-zinc-900/70 px-2.5 py-2">
                    <div className="text-[10px] uppercase text-zinc-500">Parsed Bankroll</div>
                    <div
                      className={`font-mono text-base font-bold tabular-nums ${
                        autoCalResult.cash_test.parsed_cash !== null
                          ? "text-emerald-400"
                          : "text-amber-400"
                      }`}
                    >
                      {autoCalResult.cash_test.parsed_cash !== null
                        ? formatCash(autoCalResult.cash_test.parsed_cash)
                        : "No $ detected"}
                    </div>
                  </div>
                </div>
                <div className="font-mono text-[10px] text-zinc-500 truncate">
                  Raw: {autoCalResult.cash_test.raw_text.trim() || "(empty)"}
                </div>
              </div>

              {/* Balance Change Feed Test */}
              <div className="rounded-xl border border-rose-500/30 bg-zinc-950/80 p-3.5 space-y-2.5 flex flex-col justify-between">
                <div className="space-y-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] font-mono font-bold uppercase tracking-wider text-rose-400">
                      Balance Feed
                    </span>
                    <span className="rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold bg-zinc-800 text-zinc-300 border border-zinc-700">
                      {autoCalResult.feed_test.feed_entries.length > 0
                        ? `${autoCalResult.feed_test.feed_entries.length} ENTRY`
                        : "READY"}
                    </span>
                  </div>

                  {autoCalResult.feed_test.preview_png_base64 && (
                    <div className="flex h-20 items-center justify-center rounded-lg border border-zinc-800 bg-black p-1.5">
                      <img
                        src={`data:image/png;base64,${autoCalResult.feed_test.preview_png_base64}`}
                        alt="Cash Feed crop"
                        className="max-h-full max-w-full object-contain"
                      />
                    </div>
                  )}

                  <div className="rounded-lg border border-zinc-800 bg-zinc-900/70 px-2.5 py-2 min-h-[54px]">
                    <div className="text-[10px] uppercase text-zinc-500">Detected Popups</div>
                    {autoCalResult.feed_test.feed_entries.length > 0 ? (
                      <div className="mt-0.5 space-y-0.5">
                        {autoCalResult.feed_test.feed_entries.slice(0, 2).map((e, i) => (
                          <div
                            key={`${e.raw_line}-${i}`}
                            className="flex items-center justify-between gap-1 text-[11px]"
                          >
                            <span className="truncate text-zinc-200">{e.label}</span>
                            <span
                              className={`font-mono font-bold ${
                                e.delta >= 0 ? "text-emerald-400" : "text-rose-400"
                              }`}
                            >
                              {formatCash(e.delta, true)}
                            </span>
                          </div>
                        ))}
                      </div>
                    ) : (
                      <div className="text-[11px] text-zinc-400 mt-0.5">
                        No popup active right now (normal when idle)
                      </div>
                    )}
                  </div>
                </div>
                <div className="font-mono text-[10px] text-zinc-500 truncate">
                  Raw: {autoCalResult.feed_test.raw_text.trim() || "(empty)"}
                </div>
              </div>

              {/* Weapon / Vehicle HUD Test */}
              <div className="rounded-xl border border-amber-500/30 bg-zinc-950/80 p-3.5 space-y-2.5 flex flex-col justify-between">
                <div className="space-y-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] font-mono font-bold uppercase tracking-wider text-amber-400">
                      Weapon / Vehicle
                    </span>
                    <span
                      className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                        autoCalResult.gear_test.detected_gear
                          ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/35"
                          : "bg-zinc-800 text-zinc-300 border border-zinc-700"
                      }`}
                    >
                      {autoCalResult.gear_test.detected_gear ? "LOCKED" : "READY"}
                    </span>
                  </div>

                  {autoCalResult.gear_test.preview_png_base64 && (
                    <div className="flex h-20 items-center justify-center rounded-lg border border-zinc-800 bg-black p-1.5">
                      <img
                        src={`data:image/png;base64,${autoCalResult.gear_test.preview_png_base64}`}
                        alt="Gear HUD crop"
                        className="max-h-full max-w-full object-contain"
                      />
                    </div>
                  )}

                  <div className="rounded-lg border border-zinc-800 bg-zinc-900/70 px-2.5 py-2 min-h-[54px]">
                    <div className="text-[10px] uppercase text-zinc-500">Detected Gear</div>
                    {autoCalResult.gear_test.detected_gear ? (
                      <div className="mt-1 flex items-center gap-2">
                        <ItemIcon
                          size="xs"
                          itemId={autoCalResult.gear_test.detected_gear.item_id}
                          name={autoCalResult.gear_test.detected_gear.name}
                          category={
                            autoCalResult.gear_test.detected_gear.mode === "in_vehicle"
                              ? "vehicle"
                              : (autoCalResult.gear_test.detected_gear.category ?? "weapon")
                          }
                        />
                        <span className="truncate font-mono text-xs font-bold text-zinc-100">
                          {autoCalResult.gear_test.detected_gear.name}
                        </span>
                      </div>
                    ) : (
                      <div className="text-[11px] text-zinc-400 mt-0.5">
                        No weapon/vehicle HUD visible
                      </div>
                    )}
                  </div>
                </div>
                <div className="font-mono text-[10px] text-zinc-500 truncate">
                  Raw: {autoCalResult.gear_test.raw_text.trim() || "(empty)"}
                </div>
              </div>
            </div>

            {/* Dialog Footer */}
            <div className="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800 bg-zinc-950/80 px-5 py-3.5">
              <button
                type="button"
                onClick={handleDiscardAutoCalibrate}
                className="inline-flex items-center gap-1.5 rounded-lg border border-rose-500/35 bg-rose-500/10 px-3.5 py-2 text-xs font-semibold text-rose-300 transition hover:bg-rose-500/20 cursor-pointer"
              >
                <X className="h-3.5 w-3.5" />
                Discard
              </button>

              <div className="flex items-center gap-2.5">
                <button
                  type="button"
                  onClick={() => {
                    prevBeforeAutoCalRef.current = null;
                    setAutoCalResult(null);
                    setStatusMessage("Boxes placed on canvas — drag to fine-tune, then click Save Calibration.");
                  }}
                  className="rounded-lg border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-xs font-medium text-zinc-200 transition hover:bg-zinc-800 cursor-pointer"
                >
                  Adjust Manually
                </button>
                <button
                  type="button"
                  disabled={saving}
                  onClick={() => void handleSaveCalibration()}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-4 py-2 text-xs font-bold text-zinc-950 shadow-[0_0_16px_-4px_rgba(16,185,129,0.65)] transition hover:bg-emerald-400 disabled:opacity-50 cursor-pointer"
                >
                  <Save className="h-3.5 w-3.5" />
                  {saving ? "Saving..." : "Save Calibration"}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
