import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Database,
  Flame,
  Keyboard,
  Layers,
  Minus,
  PackagePlus,
  Pencil,
  Plus,
  RefreshCw,
  Save,
  ScanLine,
  Search,
  ShieldCheck,
  Target,
  Trash2,
  Upload,
  Wrench,
} from "lucide-react";
import { api, formatCash } from "../lib/tauri";
import type {
  CatalogItem,
  CatalogStatus,
  KitItemEntry,
  KitPreset,
  KitProfitability,
  LoadoutScanResult,
  RewardRates,
} from "../types/economy";
import { CategoryBadge, ItemIcon } from "./ItemIcon";

const ROLES = [
  "Assault",
  "Medic",
  "Recon",
  "Engineer",
  "Support",
  "Pilot",
] as const;

const CATALOG_CATEGORIES = [
  "All",
  "weapon",
  "attachment",
  "armor",
  "ammo",
  "medical",
  "throwable",
  "vehicle",
  "utility",
] as const;

const HIDDEN_STAT_KEYS = new Set([
  "wikiVerified",
  "wikiTitle",
  "wikiUrl",
  "description",
]);

function formatStatsSummary(stats: Record<string, unknown>): string[] {
  const entries = Object.entries(stats).filter(
    ([key, val]) =>
      !HIDDEN_STAT_KEYS.has(key) &&
      val !== null &&
      val !== undefined &&
      (typeof val === "number" || typeof val === "string") &&
      String(val).length <= 16
  );
  return entries.slice(0, 3).map(([k, v]) => `${k.replace(/_/g, " ")}: ${v}`);
}

export function KitBuilderView(props: {
  presets: KitPreset[];
  onPresetsChanged: () => void;
}) {
  const { presets, onPresetsChanged } = props;

  // Catalog status & browser state
  const [catalogStatus, setCatalogStatus] = useState<CatalogStatus | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [syncMessage, setSyncMessage] = useState<string | null>(null);

  const [searchQuery, setSearchQuery] = useState("");
  const [category, setCategory] = useState<string>("All");
  const [showAllCatalog, setShowAllCatalog] = useState(false);
  const [catalogItems, setCatalogItems] = useState<CatalogItem[]>([]);
  const [catalogLoading, setCatalogLoading] = useState(false);

  // Kit editor state
  const [editingId, setEditingId] = useState<string | null>(null);
  const [kitName, setKitName] = useState("");
  const [kitRole, setKitRole] = useState<string>("Assault");
  const [hotkeySlot, setHotkeySlot] = useState<number | null>(null);
  const [items, setItems] = useState<KitItemEntry[]>([]);
  const [saving, setSaving] = useState(false);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [editorMessage, setEditorMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Break-Even Advisor, Loadout Scanner & Goal state
  const [rewardRates, setRewardRates] = useState<RewardRates | null>(null);
  const [bankroll, setBankroll] = useState<number | null>(null);
  const [kitRankings, setKitRankings] = useState<KitProfitability[]>([]);
  const [scanningLoadout, setScanningLoadout] = useState(false);
  const [importToast, setImportToast] = useState<{
    kind: "success" | "info" | "error";
    text: string;
  } | null>(null);
  const [settingGoalId, setSettingGoalId] = useState<string | null>(null);
  const [goalSetItemId, setGoalSetItemId] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const goalToastTimerRef = useRef<number | null>(null);

  // Load catalog status & economy advisor data on mount
  useEffect(() => {
    api
      .getCatalogStatus()
      .then(setCatalogStatus)
      .catch((err) => setError(err instanceof Error ? err.message : String(err)));

    api
      .getRewardRates()
      .then(setRewardRates)
      .catch(() => {});

    api
      .getLiveState()
      .then((snap) => setBankroll(snap.last_bankroll ?? null))
      .catch(() => {});

    api
      .getAnalytics(true, null)
      .then((rep) => setKitRankings(rep.kit_rankings ?? []))
      .catch(() => {});

    return () => {
      if (goalToastTimerRef.current !== null) {
        window.clearTimeout(goalToastTimerRef.current);
      }
    };
  }, []);

  // Load catalog items when search or category changes
  useEffect(() => {
    let active = true;
    setCatalogLoading(true);
    const catParam = category === "All" ? undefined : category;
    const qParam = searchQuery.trim() ? searchQuery.trim() : undefined;

    api
      .searchCatalogItems(qParam, catParam, 600)
      .then((res) => {
        if (active) setCatalogItems(res);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        if (active) setCatalogLoading(false);
      });

    return () => {
      active = false;
    };
  }, [searchQuery, category, catalogStatus?.synced_at]);

  const hasWikiMetadata = useMemo(
    () =>
      catalogItems.some(
        (item) =>
          item.stats &&
          typeof item.stats === "object" &&
          (item.stats as Record<string, unknown>).wikiVerified === true
      ),
    [catalogItems]
  );

  const displayedCatalogItems = useMemo(() => {
    if (!hasWikiMetadata || showAllCatalog) return catalogItems;
    return catalogItems.filter(
      (item) =>
        item.stats &&
        typeof item.stats === "object" &&
        (item.stats as Record<string, unknown>).wikiVerified === true
    );
  }, [catalogItems, hasWikiMetadata, showAllCatalog]);

  const totalCost = useMemo(
    () => items.reduce((sum, entry) => sum + entry.price * entry.quantity, 0),
    [items]
  );

  const matchedHistory = useMemo(() => {
    const target = kitName.trim().toLowerCase();
    if (!target) return null;
    return (
      kitRankings.find((k) => k.kit_name.trim().toLowerCase() === target) ?? null
    );
  }, [kitName, kitRankings]);

  const riskMetrics = useMemo(() => {
    if (!bankroll || bankroll <= 0 || totalCost <= 0) return null;
    const pct = (totalCost / bankroll) * 100;
    if (pct < 15) {
      return {
        pct,
        label: "Safe",
        textClass: "text-emerald-400",
        badgeClass: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
        barClass: "bg-emerald-400",
      };
    }
    if (pct <= 35) {
      return {
        pct,
        label: "Moderate Risk",
        textClass: "text-amber-400",
        badgeClass: "bg-amber-500/15 text-amber-300 border-amber-500/30",
        barClass: "bg-amber-400",
      };
    }
    return {
      pct,
      label: "High Risk",
      textClass: "text-rose-400",
      badgeClass: "bg-rose-500/15 text-rose-300 border-rose-500/30",
      barClass: "bg-rose-500",
    };
  }, [bankroll, totalCost]);

  function mergeImportedItems(res: LoadoutScanResult, sourceLabel: string) {
    const entries =
      res.detected_entries && res.detected_entries.length > 0
        ? res.detected_entries
        : (res.matched_items ?? []).map((item) => ({
            item,
            quantity: 1,
            slot_label: "OCR",
            confidence: 1,
          }));

    if (entries.length === 0) {
      setImportToast({
        kind: "info",
        text: `No catalog items matched from ${sourceLabel}. Make sure the WARDOGS Inventory screen is visible.`,
      });
      return;
    }

    const byId = new Map<string, KitItemEntry>();
    for (const existing of items) {
      byId.set(existing.item_id, { ...existing });
    }

    let addedCount = 0;
    let updatedCount = 0;
    let detectedTotalCost = 0;
    let detectedUnits = 0;

    for (const det of entries) {
      const qty = Math.max(1, det.quantity || 1);
      detectedTotalCost += det.item.price * qty;
      detectedUnits += qty;

      const prev = byId.get(det.item.id);
      if (prev) {
        const nextQty = Math.max(prev.quantity, qty);
        const nextPrice = det.item.price > 0 ? det.item.price : prev.price;
        if (nextQty !== prev.quantity || nextPrice !== prev.price) {
          byId.set(det.item.id, {
            ...prev,
            quantity: nextQty,
            price: nextPrice,
          });
          updatedCount += 1;
        }
      } else {
        byId.set(det.item.id, {
          item_id: det.item.id,
          name: det.item.name,
          category: det.item.category,
          slot: det.item.slot,
          price: det.item.price,
          quantity: qty,
        });
        addedCount += 1;
      }
    }

    const valueSuffix =
      typeof res.reported_total_value === "number" && res.reported_total_value > 0
        ? ` · In-game Value: ${formatCash(res.reported_total_value)}`
        : "";

    if (addedCount > 0 || updatedCount > 0) {
      setItems(Array.from(byId.values()));
      setImportToast({
        kind: "success",
        text: `Scanned ${entries.length} items (${detectedUnits} units, ${formatCash(
          detectedTotalCost
        )}${valueSuffix}) from ${sourceLabel}.`,
      });
    } else {
      setImportToast({
        kind: "info",
        text: `Matched ${entries.length} items (${formatCash(
          detectedTotalCost
        )}${valueSuffix}) from ${sourceLabel}, all already in your kit.`,
      });
    }
  }

  async function handleScanLoadoutScreen() {
    setScanningLoadout(true);
    setImportToast(null);
    setError(null);
    try {
      const res = await api.scanLoadoutScreen();
      mergeImportedItems(res, "loadout screen");
    } catch (err) {
      setImportToast({
        kind: "error",
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setScanningLoadout(false);
    }
  }

  async function handleLoadoutFileChange(
    e: React.ChangeEvent<HTMLInputElement>
  ) {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;

    setScanningLoadout(true);
    setImportToast(null);
    setError(null);
    try {
      const dataUrl = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result ?? ""));
        reader.onerror = () => reject(new Error("Failed to read image file."));
        reader.readAsDataURL(file);
      });
      const b64 = dataUrl.includes(",") ? dataUrl.split(",")[1] : dataUrl;
      const res = await api.scanLoadoutImage(b64);
      mergeImportedItems(res, "loadout image");
    } catch (err) {
      setImportToast({
        kind: "error",
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setScanningLoadout(false);
    }
  }

  async function handleSetItemGoal(item: CatalogItem) {
    const targetCost =
      item.unlock_cost && item.unlock_cost > 0
        ? item.unlock_cost
        : item.price > 0
          ? item.price
          : 10000;

    setSettingGoalId(item.id);
    setError(null);
    try {
      await api.saveGoal({
        id: "",
        name: item.name,
        item_id: item.id,
        category: item.category,
        slot: item.slot,
        target_cost: targetCost,
        unlock_role: item.unlock_role,
        unlock_level: item.unlock_level,
        is_active: true,
        created_at: "",
      });
      setGoalSetItemId(item.id);
      if (goalToastTimerRef.current !== null) {
        window.clearTimeout(goalToastTimerRef.current);
      }
      goalToastTimerRef.current = window.setTimeout(() => {
        setGoalSetItemId((curr) => (curr === item.id ? null : curr));
      }, 2500);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSettingGoalId(null);
    }
  }

  async function handleSyncCatalog() {
    setSyncing(true);
    setError(null);
    setSyncMessage(null);
    try {
      const status = await api.syncCatalog(true);
      setCatalogStatus(status);
      setSyncMessage(
        `Synced ${status.item_count} items${status.game_build ? ` (${status.game_build})` : ""}.`
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSyncing(false);
    }
  }

  function startNewKit() {
    setEditingId(null);
    setKitName("");
    setKitRole("Assault");
    setHotkeySlot(null);
    setItems([]);
    setEditorMessage(null);
    setError(null);
  }

  function loadPresetIntoEditor(preset: KitPreset) {
    setEditingId(preset.id);
    setKitName(preset.name);
    setKitRole(preset.role ?? "Assault");
    setHotkeySlot(preset.hotkey_slot);
    setItems(preset.items.map((i) => ({ ...i })));
    setEditorMessage(null);
    setError(null);
  }

  function addCatalogItem(catItem: CatalogItem) {
    setItems((prev) => {
      const existingIdx = prev.findIndex((i) => i.item_id === catItem.id);
      if (existingIdx >= 0) {
        return prev.map((entry, idx) =>
          idx === existingIdx ? { ...entry, quantity: entry.quantity + 1 } : entry
        );
      }
      return [
        ...prev,
        {
          item_id: catItem.id,
          name: catItem.name,
          category: catItem.category,
          slot: catItem.slot,
          price: catItem.price,
          quantity: 1,
        },
      ];
    });
  }

  function updateItemQuantity(itemId: string, delta: number) {
    setItems((prev) =>
      prev
        .map((entry) =>
          entry.item_id === itemId
            ? { ...entry, quantity: entry.quantity + delta }
            : entry
        )
        .filter((entry) => entry.quantity > 0)
    );
  }

  function removeItem(itemId: string) {
    setItems((prev) => prev.filter((entry) => entry.item_id !== itemId));
  }

  async function handleSaveKit() {
    if (!kitName.trim()) {
      setError("Please enter a kit name before saving.");
      return;
    }
    setSaving(true);
    setError(null);
    setEditorMessage(null);
    try {
      const saved = await api.saveKitPreset({
        id: editingId,
        name: kitName.trim(),
        role: kitRole,
        hotkeySlot,
        items,
      });
      setEditingId(saved.id);
      setEditorMessage(`Saved "${saved.name}" (${formatCash(saved.total_cost)}).`);
      onPresetsChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleDeletePreset(preset: KitPreset) {
    setDeletingId(preset.id);
    setError(null);
    try {
      await api.deleteKitPreset(preset.id);
      if (editingId === preset.id) {
        startNewKit();
      }
      onPresetsChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setDeletingId(null);
    }
  }

  return (
    <div className="space-y-5">
      {/* Top Catalog Status Bar */}
      <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-zinc-800 bg-zinc-900/80 px-5 py-4">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-lg border border-sky-400/35 bg-sky-400/12 text-sky-400">
            <Wrench className="h-5 w-5" />
          </div>
          <div>
            <h1 className="font-display text-2xl font-extrabold uppercase tracking-wide text-zinc-100 leading-none">
              Kit Builder &amp; Live Catalog
            </h1>
            <div className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-zinc-400">
              <span className="inline-flex items-center gap-1">
                <Database className="h-3.5 w-3.5 text-zinc-500" />
                wardogs-data
              </span>
              <span className="text-zinc-600">•</span>
              <span>
                Build:{" "}
                <span className="font-mono text-zinc-200">
                  {catalogStatus?.game_build ?? "Not synced"}
                </span>
              </span>
              <span className="text-zinc-600">•</span>
              <span>
                Items:{" "}
                <span className="font-mono tabular-nums text-zinc-200">
                  {catalogStatus?.item_count ?? 0}
                </span>
              </span>
              {catalogStatus?.synced_at && (
                <>
                  <span className="text-zinc-600">•</span>
                  <span>
                    Synced:{" "}
                    <span className="text-zinc-300">
                      {new Date(catalogStatus.synced_at).toLocaleString()}
                    </span>
                  </span>
                </>
              )}
            </div>
          </div>
        </div>

        <div className="flex items-center gap-3">
          {syncMessage && (
            <span className="inline-flex items-center gap-1.5 text-xs text-emerald-400">
              <CheckCircle2 className="h-3.5 w-3.5" />
              {syncMessage}
            </span>
          )}
          <button
            type="button"
            disabled={syncing}
            onClick={handleSyncCatalog}
            className="inline-flex items-center gap-2 rounded-lg border border-sky-400/40 bg-sky-400/15 px-3.5 py-2 text-xs font-semibold text-sky-300 transition hover:bg-sky-400/25 disabled:opacity-50 cursor-pointer"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${syncing ? "animate-spin" : ""}`} />
            {syncing ? "Syncing Catalog..." : "Sync Latest Patch Data"}
          </button>
        </div>
      </div>

      {error && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/40 px-4 py-3 text-sm text-rose-300">
          {error}
        </div>
      )}

      {/* 3-Column Workspace */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        {/* Left Column: Saved Kit Presets */}
        <section className="flex flex-col rounded-xl border border-zinc-800 bg-zinc-900/80 lg:col-span-3">
          <div className="flex items-center justify-between border-b border-zinc-800 px-4 py-3">
            <h2 className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-zinc-300">
              <Layers className="h-3.5 w-3.5 text-emerald-400" />
              Saved Kits ({presets.length})
            </h2>
            <button
              type="button"
              onClick={startNewKit}
              className="inline-flex items-center gap-1 rounded-md bg-emerald-500/15 px-2.5 py-1 text-xs font-medium text-emerald-300 ring-1 ring-emerald-500/30 transition hover:bg-emerald-500/25"
            >
              <Plus className="h-3.5 w-3.5" />
              New Kit
            </button>
          </div>

          <div className="flex-1 divide-y divide-zinc-800/70 overflow-y-auto max-h-[640px]">
            {presets.length === 0 ? (
              <div className="p-6 text-center text-xs text-zinc-500">
                No kit presets yet. Build your first loadout in the editor!
              </div>
            ) : (
              presets.map((preset) => {
                const isSelected = editingId === preset.id;
                return (
                  <div
                    key={preset.id}
                    className={`p-3.5 transition ${
                      isSelected
                        ? "bg-emerald-500/10 ring-1 ring-inset ring-emerald-500/30"
                        : "hover:bg-zinc-800/40"
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <button
                        type="button"
                        onClick={() => loadPresetIntoEditor(preset)}
                        className="flex-1 text-left"
                      >
                        <div className="font-semibold text-sm text-zinc-100">
                          {preset.name}
                        </div>
                        <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[11px]">
                          {preset.role && (
                            <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-zinc-300">
                              {preset.role}
                            </span>
                          )}
                          {preset.hotkey_slot && (
                            <span className="inline-flex items-center gap-1 rounded border border-emerald-500/30 bg-emerald-500/10 px-1.5 py-0.5 font-mono text-[10px] text-emerald-300">
                              <Keyboard className="h-2.5 w-2.5" />
                              Ctrl+Shift+{preset.hotkey_slot}
                            </span>
                          )}
                        </div>
                      </button>

                      <div className="flex items-center gap-1">
                        <button
                          type="button"
                          title="Edit kit"
                          onClick={() => loadPresetIntoEditor(preset)}
                          className="rounded p-1.5 text-zinc-400 transition hover:bg-zinc-800 hover:text-zinc-100"
                        >
                          <Pencil className="h-3.5 w-3.5" />
                        </button>
                        <button
                          type="button"
                          title="Delete kit"
                          disabled={deletingId === preset.id}
                          onClick={() => handleDeletePreset(preset)}
                          className="rounded p-1.5 text-zinc-500 transition hover:bg-rose-500/15 hover:text-rose-400 disabled:opacity-50"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>

                    {preset.items.length > 0 && (
                      <div className="mt-2.5 flex items-center gap-1">
                        {preset.items.slice(0, 5).map((entry) => (
                          <ItemIcon
                            key={entry.item_id}
                            size="xs"
                            itemId={entry.item_id}
                            name={entry.name}
                            category={entry.category}
                            slot={entry.slot}
                          />
                        ))}
                        {preset.items.length > 5 && (
                          <span className="inline-flex h-5 items-center rounded border border-zinc-700/80 bg-zinc-800/80 px-1.5 font-mono text-[10px] font-semibold text-zinc-300">
                            +{preset.items.length - 5}
                          </span>
                        )}
                      </div>
                    )}

                    <div className="mt-2 flex items-center justify-between text-xs">
                      <span className="text-zinc-500">
                        {preset.items.reduce((acc, i) => acc + i.quantity, 0)} items
                      </span>
                      <span className="font-mono font-semibold tabular-nums text-emerald-400">
                        {formatCash(preset.total_cost)}
                      </span>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </section>

        {/* Middle Column: Kit Editor */}
        <section className="flex flex-col rounded-xl border border-zinc-800 bg-zinc-900/80 lg:col-span-4">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 px-4 py-3">
            <div className="flex items-center gap-2">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-zinc-300">
                {editingId ? "Edit Kit Preset" : "Create New Kit"}
              </h2>
              {editingId && (
                <span className="rounded bg-zinc-800 px-2 py-0.5 text-[10px] text-zinc-400">
                  Editing
                </span>
              )}
            </div>

            <div className="flex items-center gap-1.5">
              <input
                ref={fileInputRef}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                onChange={handleLoadoutFileChange}
                className="hidden"
              />
              <button
                type="button"
                disabled={scanningLoadout}
                onClick={handleScanLoadoutScreen}
                title="Scan your live WARDOGS loadout screen to import equipped items"
                className="inline-flex items-center gap-1 rounded-md border border-sky-500/35 bg-sky-500/15 px-2 py-1 text-[11px] font-medium text-sky-300 transition hover:bg-sky-500/25 disabled:opacity-50"
              >
                <ScanLine
                  className={`h-3 w-3 ${scanningLoadout ? "animate-pulse" : ""}`}
                />
                {scanningLoadout ? "Scanning..." : "Scan Loadout"}
              </button>
              <button
                type="button"
                disabled={scanningLoadout}
                onClick={() => fileInputRef.current?.click()}
                title="Import equipped items from a saved WARDOGS loadout screenshot"
                className="inline-flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1 text-[11px] font-medium text-zinc-300 transition hover:bg-zinc-800 hover:text-zinc-100 disabled:opacity-50"
              >
                <Upload className="h-3 w-3" />
                From Image
              </button>
            </div>
          </div>

          <div className="flex flex-1 flex-col gap-4 p-4">
            {importToast && (
              <div
                className={`flex items-start justify-between gap-2 rounded-lg border px-3 py-2 text-xs ${
                  importToast.kind === "success"
                    ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-300"
                    : importToast.kind === "error"
                      ? "border-rose-500/35 bg-rose-500/10 text-rose-300"
                      : "border-amber-500/35 bg-amber-500/10 text-amber-300"
                }`}
              >
                <span>{importToast.text}</span>
                <button
                  type="button"
                  onClick={() => setImportToast(null)}
                  className="shrink-0 text-[10px] opacity-75 hover:opacity-100"
                >
                  Dismiss
                </button>
              </div>
            )}
            <div>
              <label className="block text-xs font-medium text-zinc-400">Kit Name</label>
              <input
                type="text"
                value={kitName}
                onChange={(e) => setKitName(e.target.value)}
                placeholder="e.g. Budget AK Farmer, Heavy Tank Buster"
                className="mt-1.5 w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 placeholder-zinc-600 focus:border-emerald-500 focus:outline-none"
              />
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs font-medium text-zinc-400">Role</label>
                <select
                  value={kitRole}
                  onChange={(e) => setKitRole(e.target.value)}
                  className="mt-1.5 w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 focus:border-emerald-500 focus:outline-none"
                >
                  {ROLES.map((role) => (
                    <option key={role} value={role}>
                      {role}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-xs font-medium text-zinc-400">
                  Hotkey Slot
                </label>
                <select
                  value={hotkeySlot ?? ""}
                  onChange={(e) =>
                    setHotkeySlot(e.target.value ? Number(e.target.value) : null)
                  }
                  className="mt-1.5 w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 focus:border-emerald-500 focus:outline-none"
                >
                  <option value="">None</option>
                  {[1, 2, 3, 4, 5].map((slot) => (
                    <option key={slot} value={slot}>
                      Ctrl+Shift+{slot}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            {/* Equipped Items */}
            <div className="flex flex-1 flex-col">
              <div className="flex items-center justify-between">
                <span className="text-xs font-medium text-zinc-400">
                  Equipped Items ({items.reduce((acc, i) => acc + i.quantity, 0)})
                </span>
                {items.length > 0 && (
                  <button
                    type="button"
                    onClick={() => setItems([])}
                    className="text-[11px] text-zinc-500 hover:text-rose-400"
                  >
                    Clear All
                  </button>
                )}
              </div>

              <div className="mt-2 flex-1 space-y-2 overflow-y-auto rounded-lg border border-zinc-800 bg-zinc-950/70 p-2.5 max-h-[340px]">
                {items.length === 0 ? (
                  <div className="flex h-32 flex-col items-center justify-center text-center text-xs text-zinc-500">
                    <PackagePlus className="mb-1.5 h-5 w-5 text-zinc-600" />
                    Click <span className="mx-1 font-semibold text-zinc-300">+ Add</span> in
                    the catalog to equip weapons, armor, and gear.
                  </div>
                ) : (
                  items.map((entry) => (
                    <div
                      key={entry.item_id}
                      className="flex items-center justify-between gap-2.5 rounded-lg border border-zinc-800/90 bg-zinc-900/80 px-2.5 py-2"
                    >
                      <ItemIcon
                        size="sm"
                        itemId={entry.item_id}
                        name={entry.name}
                        category={entry.category}
                        slot={entry.slot}
                      />
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-xs font-semibold text-zinc-100">
                          {entry.name}
                        </div>
                        <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-zinc-500">
                          <span className="capitalize">{entry.category}</span>
                          <span>·</span>
                          <span className="font-mono tabular-nums text-zinc-400">
                            {formatCash(entry.price)} ea
                          </span>
                        </div>
                      </div>

                      <div className="flex items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => updateItemQuantity(entry.item_id, -1)}
                          className="rounded border border-zinc-700 bg-zinc-950 p-1 text-zinc-300 hover:bg-zinc-800"
                        >
                          <Minus className="h-3 w-3" />
                        </button>
                        <span className="w-5 text-center font-mono text-xs tabular-nums text-zinc-100">
                          {entry.quantity}
                        </span>
                        <button
                          type="button"
                          onClick={() => updateItemQuantity(entry.item_id, 1)}
                          className="rounded border border-zinc-700 bg-zinc-950 p-1 text-zinc-300 hover:bg-zinc-800"
                        >
                          <Plus className="h-3 w-3" />
                        </button>
                        <button
                          type="button"
                          title="Remove item"
                          onClick={() => removeItem(entry.item_id)}
                          className="ml-1 rounded p-1 text-zinc-500 hover:bg-rose-500/15 hover:text-rose-400"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                  ))
                )}
              </div>
            </div>

            {/* Footer Total & Save */}
            <div className="border-t border-zinc-800 pt-3">
              <div className="flex items-baseline justify-between">
                <span className="text-xs font-medium uppercase tracking-wider text-zinc-400">
                  Total Rebuy Cost
                </span>
                <span className="font-mono text-2xl font-bold tabular-nums text-emerald-400">
                  {formatCash(totalCost)}
                </span>
              </div>

              {/* Break-Even & Bankroll Risk Advisor */}
              {totalCost > 0 && (
                <div className="mt-3 space-y-2.5 rounded-lg border border-zinc-800 bg-zinc-950/80 p-3">
                  <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                    <span className="inline-flex items-center gap-1.5">
                      <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
                      Break-Even &amp; Risk Advisor
                    </span>
                  </div>

                  {rewardRates && (
                    <div className="space-y-1.5 font-mono text-[11px] tabular-nums">
                      <div className="flex flex-wrap items-center justify-between gap-1 rounded border border-zinc-800/80 bg-zinc-900/70 px-2.5 py-1.5">
                        <span className="font-sans text-[10px] font-semibold uppercase tracking-wider text-sky-400">
                          Control Zone (CZ)
                        </span>
                        <span className="text-zinc-200">
                          {rewardRates.kill_cz > 0
                            ? Math.ceil(totalCost / rewardRates.kill_cz)
                            : 0}{" "}
                          kills ·{" "}
                          {rewardRates.revive_cz > 0
                            ? Math.ceil(totalCost / rewardRates.revive_cz)
                            : 0}{" "}
                          revives ·{" "}
                          {rewardRates.cz_tick > 0
                            ? Math.ceil(totalCost / rewardRates.cz_tick)
                            : 0}{" "}
                          CZ ticks
                        </span>
                      </div>

                      <div className="flex flex-wrap items-center justify-between gap-1 rounded border border-zinc-800/80 bg-zinc-900/70 px-2.5 py-1.5">
                        <span className="inline-flex items-center gap-1 font-sans text-[10px] font-semibold uppercase tracking-wider text-amber-400">
                          <Flame className="h-3 w-3" />
                          Hot Zone (HZ)
                        </span>
                        <span className="text-zinc-200">
                          {rewardRates.kill_hz > 0
                            ? Math.ceil(totalCost / rewardRates.kill_hz)
                            : 0}{" "}
                          kills ·{" "}
                          {rewardRates.revive_hz > 0
                            ? Math.ceil(totalCost / rewardRates.revive_hz)
                            : 0}{" "}
                          revives ·{" "}
                          {rewardRates.hz_tick > 0
                            ? Math.ceil(totalCost / rewardRates.hz_tick)
                            : 0}{" "}
                          HZ ticks
                        </span>
                      </div>
                    </div>
                  )}

                  {riskMetrics && bankroll !== null && (
                    <div className="space-y-1">
                      <div className="flex items-center justify-between text-[11px]">
                        <span className="text-zinc-400">
                          Bankroll Risk{" "}
                          <span className="font-mono tabular-nums text-zinc-300">
                            ({riskMetrics.pct.toFixed(1)}% of {formatCash(bankroll)})
                          </span>
                        </span>
                        <span
                          className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold ${riskMetrics.badgeClass}`}
                        >
                          {riskMetrics.label}
                        </span>
                      </div>
                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                        <div
                          className={`h-full rounded-full transition-all duration-300 ${riskMetrics.barClass}`}
                          style={{ width: `${Math.min(100, riskMetrics.pct)}%` }}
                        />
                      </div>
                    </div>
                  )}

                  {matchedHistory && (
                    <div
                      className={`flex items-start gap-2 rounded-md border px-2.5 py-1.5 text-[11px] ${
                        matchedHistory.roi_pct < -15
                          ? "border-rose-500/35 bg-rose-500/10 text-rose-300"
                          : matchedHistory.roi_pct < 0
                            ? "border-amber-500/35 bg-amber-500/10 text-amber-300"
                            : "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                      }`}
                    >
                      {matchedHistory.roi_pct < 0 ? (
                        <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                      ) : (
                        <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                      )}
                      <span className="font-mono tabular-nums">
                        <span className="font-sans font-medium">Your history:</span>{" "}
                        {Math.round(matchedHistory.break_even_rate_pct)}% break-even ·{" "}
                        {formatCash(matchedHistory.avg_profit_per_life, true)}/life (
                        {matchedHistory.lives}{" "}
                        {matchedHistory.lives === 1 ? "life" : "lives"})
                      </span>
                    </div>
                  )}
                </div>
              )}

              {editorMessage && (
                <div className="mt-2 flex items-center gap-1.5 text-xs text-emerald-400">
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  {editorMessage}
                </div>
              )}

              <button
                type="button"
                disabled={saving}
                onClick={handleSaveKit}
                className="mt-3 flex w-full items-center justify-center gap-2 rounded-lg bg-[#61d5ff] px-4 py-2.5 text-sm font-bold text-[#06172b] transition hover:bg-[#9de6ff] shadow-[0_0_20px_-6px_rgba(97,213,255,0.65)] disabled:opacity-50 cursor-pointer"
              >
                <Save className="h-4 w-4" />
                {saving ? "Saving Kit..." : editingId ? "Update Kit Preset" : "Save Kit Preset"}
              </button>
            </div>
          </div>
        </section>

        {/* Right Column: Live Catalog Browser */}
        <section className="flex flex-col rounded-xl border border-zinc-800 bg-zinc-900/80 lg:col-span-5">
          <div className="border-b border-zinc-800 p-4 space-y-3">
            <div className="relative">
              <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-zinc-500" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search weapons, optics, plates, vehicles..."
                className="w-full rounded-lg border border-zinc-700 bg-zinc-950 py-2 pl-9 pr-3 text-sm text-zinc-100 placeholder-zinc-500 focus:border-emerald-500 focus:outline-none"
              />
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap gap-1.5">
                {CATALOG_CATEGORIES.map((cat) => (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => setCategory(cat)}
                    className={`rounded-md px-2.5 py-1 text-[11px] font-medium capitalize transition cursor-pointer ${
                      category === cat
                        ? "bg-sky-400/20 text-sky-300 ring-1 ring-sky-400/45"
                        : "bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    {cat}
                  </button>
                ))}
              </div>

              {hasWikiMetadata && (
                <button
                  type="button"
                  onClick={() => setShowAllCatalog((v) => !v)}
                  title="Switch between wardogs.wiki verified in-game items and all datamined catalog entries"
                  className={`shrink-0 rounded-md px-2 py-1 text-[10px] font-mono font-semibold border transition cursor-pointer ${
                    showAllCatalog
                      ? "bg-amber-500/15 text-amber-300 border-amber-500/40"
                      : "bg-emerald-500/15 text-emerald-300 border-emerald-500/35"
                  }`}
                >
                  {showAllCatalog ? "All Items" : "In-Game Only"}
                </button>
              )}
            </div>
          </div>

          <div className="flex-1 divide-y divide-zinc-800/70 overflow-y-auto max-h-[540px]">
            {catalogLoading ? (
              <div className="p-6 text-center text-xs text-zinc-500">
                Loading catalog items...
              </div>
            ) : displayedCatalogItems.length === 0 ? (
              <div className="p-8 text-center text-xs text-zinc-500">
                No items match your filter. Try clicking &ldquo;Sync Latest Patch Data&rdquo;
                above if the catalog is empty.
              </div>
            ) : (
              displayedCatalogItems.map((item) => {
                const statPills = formatStatsSummary(item.stats);
                const equippedQty =
                  items.find((e) => e.item_id === item.id)?.quantity ?? 0;

                return (
                  <div
                    key={item.id}
                    className="flex items-center justify-between gap-3 px-4 py-3 transition hover:bg-zinc-800/35"
                  >
                    <ItemIcon
                      size="md"
                      itemId={item.id}
                      iconPath={item.icon_path}
                      name={item.name}
                      category={item.category}
                      slot={item.slot}
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="truncate text-sm font-medium text-zinc-100">
                          {item.name}
                        </span>
                        {equippedQty > 0 && (
                          <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-emerald-300 ring-1 ring-emerald-500/30">
                            ×{equippedQty}
                          </span>
                        )}
                      </div>
                      <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[11px] text-zinc-500">
                        <CategoryBadge category={item.category} />
                        <span className="rounded bg-zinc-800/80 px-1.5 py-0.5 text-[10px] text-zinc-400">
                          {item.slot}
                        </span>
                        {item.subtitle && (
                          <span className="truncate text-zinc-500">{item.subtitle}</span>
                        )}
                      </div>
                      {statPills.length > 0 && (
                        <div className="mt-1.5 flex flex-wrap gap-1.5">
                          {statPills.map((st) => (
                            <span
                              key={st}
                              className="rounded border border-zinc-800 bg-zinc-950/90 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400"
                            >
                              {st}
                            </span>
                          ))}
                        </div>
                      )}
                    </div>

                    <div className="flex shrink-0 items-center gap-2">
                      <span className="rounded-md border border-zinc-800 bg-zinc-950/90 px-2 py-1 font-mono text-xs font-semibold tabular-nums text-zinc-100">
                        {formatCash(item.price)}
                      </span>
                      <button
                        type="button"
                        disabled={settingGoalId === item.id}
                        onClick={() => handleSetItemGoal(item)}
                        title={`Pin as cash/unlock goal (${formatCash(
                          item.unlock_cost && item.unlock_cost > 0
                            ? item.unlock_cost
                            : item.price > 0
                              ? item.price
                              : 10000
                        )})`}
                        className={`inline-flex items-center gap-1 rounded-lg border px-2 py-1.5 text-xs font-semibold transition disabled:opacity-50 ${
                          goalSetItemId === item.id
                            ? "border-emerald-500/40 bg-emerald-500/20 text-emerald-300"
                            : "border-amber-500/30 bg-amber-500/10 text-amber-300 hover:bg-amber-500/20"
                        }`}
                      >
                        <Target className="h-3.5 w-3.5" />
                        {goalSetItemId === item.id ? "Goal Set!" : "Set Goal"}
                      </button>
                      <button
                        type="button"
                        onClick={() => addCatalogItem(item)}
                        className="inline-flex items-center gap-1 rounded-lg border border-emerald-500/35 bg-emerald-500/15 px-2.5 py-1.5 text-xs font-semibold text-emerald-300 transition hover:bg-emerald-500/25"
                      >
                        <Plus className="h-3.5 w-3.5" />
                        Add
                      </button>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
