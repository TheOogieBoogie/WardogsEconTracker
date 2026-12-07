import { useCallback, useEffect, useState } from "react";
import { AnalyticsView } from "./components/AnalyticsView";
import { CalibratorView } from "./components/CalibratorView";
import { HistoryView } from "./components/HistoryView";
import { LiveSessionView } from "./components/LiveSessionView";
import { SettingsView } from "./components/SettingsView";
import { Sidebar, type AppTab } from "./components/Sidebar";
import { WikiView } from "./components/WikiView";
import { api } from "./lib/tauri";
import { checkForAppUpdate, type UpdateCheckResult } from "./lib/updater";
import type {
  AppSettings,
  CatalogStatus,
  LiveStateSnapshot,
} from "./types/economy";

export function App() {
  const [activeTab, setActiveTab] = useState<AppTab>("live");
  const [liveState, setLiveState] = useState<LiveStateSnapshot | null>(null);
  const [appSettings, setAppSettings] = useState<AppSettings | null>(null);
  const [includeDemo, setIncludeDemo] = useState(false);
  const [hasDemo, setHasDemo] = useState(false);
  const [catalogStatus, setCatalogStatus] = useState<CatalogStatus | null>(null);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(
    null
  );

  const refreshLiveState = useCallback(async () => {
    try {
      const snap = await api.getLiveState();
      setLiveState(snap);
    } catch {
      // Ignore transient startup errors
    }
  }, []);

  const refreshAll = useCallback(async () => {
    await Promise.all([
      refreshLiveState(),
      api
        .hasDemoData()
        .then((exists) => setHasDemo(exists))
        .catch(() => {}),
    ]);
  }, [refreshLiveState]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    let unlistenSettings: (() => void) | null = null;

    Promise.all([
      api.getLiveState().catch(() => null),
      api.getCatalogStatus().catch(() => null),
      api.hasDemoData().catch(() => false),
      api.getAppSettings().catch(() => null),
    ]).then(([snap, catStatus, demoExists, settings]) => {
      if (!active) return;
      if (snap) setLiveState(snap);
      if (settings) setAppSettings(settings);
      if (catStatus) {
        setCatalogStatus(catStatus);
        if (catStatus.item_count === 0) {
          api
            .syncCatalog(false)
            .then((synced) => {
              if (active) setCatalogStatus(synced);
            })
            .catch(() => {});
        }
      }
      setHasDemo(demoExists);
      if (demoExists) {
        setIncludeDemo(true);
      }
    });

    api
      .onLiveState((snap) => {
        if (active) setLiveState(snap);
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => {});

    api
      .onSettingsUpdated((s) => {
        if (active) setAppSettings(s);
      })
      .then((fn) => {
        if (active) {
          unlistenSettings = fn;
        } else {
          fn();
        }
      })
      .catch(() => {});

    return () => {
      active = false;
      if (unlisten) unlisten();
      if (unlistenSettings) unlistenSettings();
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => {
      checkForAppUpdate()
        .then((res) => {
          if (!cancelled && res.status === "available") {
            setUpdateResult(res);
          }
        })
        .catch(() => {});
    }, 3000);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, []);

  // Intercept all external http(s) links and open them in the native In-App Browser Window
  useEffect(() => {
    const handleLinkClick = (ev: MouseEvent) => {
      const target = ev.target as HTMLElement | null;
      const anchor = target?.closest("a[href]") as HTMLAnchorElement | null;
      if (!anchor) return;
      const href = anchor.getAttribute("href");
      if (!href || (!href.startsWith("https://") && !href.startsWith("http://"))) {
        return;
      }
      ev.preventDefault();
      let fallbackHost = "Web";
      try {
        fallbackHost = new URL(href).hostname;
      } catch {
        // Ignore URL parse error
      }
      const rawText = (anchor.getAttribute("title") || anchor.textContent || "").trim();
      const label =
        rawText.length > 0 && rawText.length <= 64 ? rawText : fallbackHost;
      void api.openInAppBrowser(href, label).catch(() => {});
    };

    document.addEventListener("click", handleLinkClick);
    return () => document.removeEventListener("click", handleLinkClick);
  }, []);

  const handleToggleOverlay = useCallback(async () => {
    try {
      const overlay = await api.toggleOverlay();
      setLiveState((prev) =>
        prev
          ? {
              ...prev,
              overlay_visible: overlay.visible,
              overlay_locked: overlay.locked,
            }
          : prev
      );
    } catch {
      // Ignore
    }
  }, []);

  const handleToggleOverlayLock = useCallback(async () => {
    try {
      const nextLocked = !(liveState?.overlay_locked ?? true);
      const overlay = await api.setOverlayLocked(nextLocked);
      setLiveState((prev) =>
        prev
          ? {
              ...prev,
              overlay_visible: overlay.visible,
              overlay_locked: overlay.locked,
            }
          : prev
      );
    } catch {
      // Ignore
    }
  }, [liveState?.overlay_locked]);

  const handleDemoSeeded = useCallback(() => {
    setHasDemo(true);
    setIncludeDemo(true);
    void refreshAll();
  }, [refreshAll]);

  return (
    <div
      className="h-screen w-screen bg-zinc-950 text-zinc-100 flex overflow-hidden"
      data-has-demo={hasDemo ? "true" : "false"}
    >
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        liveState={liveState}
        appSettings={appSettings}
        catalogStatus={catalogStatus}
        onToggleOverlay={handleToggleOverlay}
        onToggleOverlayLock={handleToggleOverlayLock}
        availableUpdateVersion={
          updateResult?.status === "available"
            ? updateResult.version ?? null
            : null
        }
      />

      <main className="flex-1 h-full overflow-y-auto tactical-grid">
        {activeTab === "live" && (
          <LiveSessionView
            liveState={liveState}
            onStateUpdate={setLiveState}
            onRefresh={refreshLiveState}
            onNavigate={setActiveTab}
          />
        )}

        {activeTab === "analytics" && (
          <AnalyticsView
            includeDemo={includeDemo}
            onToggleDemo={setIncludeDemo}
            onDemoSeeded={handleDemoSeeded}
          />
        )}

        {activeTab === "wiki" && (
          <WikiView
            includeDemo={includeDemo}
            catalogStatus={catalogStatus}
            onCatalogSynced={setCatalogStatus}
          />
        )}

        {activeTab === "history" && (
          <HistoryView includeDemo={includeDemo} onDataChanged={refreshAll} />
        )}

        {activeTab === "calibrate" && (
          <CalibratorView onSaved={refreshLiveState} appSettings={appSettings} />
        )}

        {activeTab === "settings" && (
          <SettingsView
            liveState={liveState}
            catalogStatus={catalogStatus}
            includeDemo={includeDemo}
            onToggleDemo={setIncludeDemo}
            onCatalogSynced={setCatalogStatus}
            onToggleOverlay={handleToggleOverlay}
            onToggleOverlayLock={handleToggleOverlayLock}
            onOpenCalibrator={() => setActiveTab("calibrate")}
            onDataChanged={refreshAll}
            initialUpdateResult={updateResult}
            onUpdateResult={setUpdateResult}
          />
        )}
      </main>
    </div>
  );
}

export default App;
