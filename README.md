# WARDOGS Economy Tracker

[![CI](https://github.com/TheOogieBoogie/WardogsEconTracker/actions/workflows/ci.yml/badge.svg)](https://github.com/TheOogieBoogie/WardogsEconTracker/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/TheOogieBoogie/WardogsEconTracker?color=10b981&label=Release)](https://github.com/TheOogieBoogie/WardogsEconTracker/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-f59e0b.svg)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows%2010%2F11-0ea5e9.svg)](#installation--quick-start)
[![Built with Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB.svg)](https://v2.tauri.app/)

An **unofficial, fan-made** native Windows desktop companion for **WARDOGS** that tracks your match economy, active weapons & vehicles, break-even progress, and profitability **live as you play** — alongside a full ballistics/TTK calculator, 462-rule payout reference, and progression tracker.

> **New here?** Follow the step-by-step [**First-Time OCR & Session Capture Guide (`docs/SETUP_GUIDE.md`)**](docs/SETUP_GUIDE.md) to get calibrated in ~2 minutes.

---

## Anti-Cheat Safety (100% Elytra-Safe)
WARDOGS Economy Tracker **never** reads game memory, hooks DirectX, modifies game files, or injects DLLs.
- Live HUD reading uses standard **Windows GDI screen capture** on tiny calibrated HUD boxes + **embedded CPU-only PP-OCRv4 neural scene-text OCR** (pure Rust via `rten`, default, 100% local — with **Hybrid** and native **Windows 10/11 Media OCR** also available).
- The in-game HUD overlay is a standard transparent, always-on-top, click-through Windows window that sits cleanly over **Borderless Windowed** mode.
- All your session history, OCR configs, and synced game data stay **100% local on your PC** in SQLite.

---

## Features
- **High-Accuracy Live HUD OCR (PP-OCRv4 CPU Default)**
  - **Embedded PP-OCRv4 Neural OCR (Default):** Runs 100% locally in pure Rust on CPU (zero external DLLs or Python; one-time 11.8 MB ONNX model download happens automatically on first launch), alongside **Hybrid** and **Windows OCR** modes.
  - **1-Click Auto-Calibrate:** Automatically detects your WARDOGS monitor, captures a live screenshot, draws & smart-snaps all 3 HUD boxes (including **Ultrawide** layouts), tests every box in one pass, and opens a visual review dialog to **Save**, **Adjust Manually**, or **Discard**.
  - Reads your top-right **Bankroll**, scrolling **Balance Change Feed** (`Control Zone`, `Hot Zone`, `Revive`, `Kill`, `Vehicle Refuelling`, `Vehicle Repairing`, `Vehicle Transport`), and bottom-right **Active Weapon / Vehicle HUD** (`M500 // 12G`, `Z20 Lakota`, `Kodiak`, etc.).
  - Engineered for noisy game HUDs: Catmull-Rom bicubic upscaling + unsharp masking, HSV Value red-text preservation, multi-pass consensus voting, comma-space stitching (`$15, 481` → `$15,481`), **smart event-label canonicalization & fuzzy deduplication** (automatically merges missing spaces and OCR lookalike typos across live & historical events), inventory/menu occlusion filtering, phantom-spike snap-back auto-rollback, Alt-Tab foreground pause, live **Auto-start with game** process watcher, and instant OCR hot-reload on save.
- **Dual-Window Live Session Tracking & Discord Rich Presence**
  - **2nd-Monitor Tactical Dashboard:** Real-time bankroll curve, current life break-even progress bar, single-click **Respawned** (`Ctrl+Shift+N`) life cycling, live detected weapon/vehicle status, pinned **Unlock Goals** (tracking both cash ETA and required role XP), live **Steam Online** player count, and 1-click event reclassification or deletion.
  - **Transparent In-Game HUD Overlay:** Compact click-through overlay with customizable opacity, compact mode, toggleable widgets, and remembered screen position.
  - **Discord Rich Presence:** Broadcasts your live WARDOGS Session Net P/L (`$/hr`), active weapon/vehicle, and current life P/L on Discord with clickable **GitHub / Download** and **IGY6 Community (`igy6.win`)** buttons (toggleable anytime in **Settings**).
  - **Native In-App Browser:** All external MetaForge, Wiki, and Steam patch links open inside a dark built-in browser window that closes cleanly with the app.
- **Profitability & Vehicle Economics Analytics**
  - Per-life profitability metrics (Net P/L, Avg/Life, Profit/Min, ROI %, Break-Even %, K/D, sample-size confidence, and verdicts: `Printer`, `Solid`, `Break-Even`, `Trap`, `Money Pit`).
  - **K/D vs. Profit/Life Quadrant Chart**, **Marginal Gear Impact**, **Vehicle Sortie Economics** (purchase + refuel + repair vs. transport & combat earnings), and **Top Income Sources & Expense Reasons**.
- **5-Tab Wiki & Stats Compendium**
  - **Items & Gear:** Searchable catalog with **384 bundled 3D WebP icons**, Patch-accurate vendor prices, multi-role unlock tracks, exact numeric attachment modifiers & compatible weapons, vehicle damageable components & ballistic protection, weapon recoil patterns, side-by-side comparison, and your personal tracked P/L record.
  - **Ballistics, TTK & Interactive Recoil Lab:** Pick any weapon, ammo load (`FMJ` / `HP` / `AP`), target armor vest & helmet (`Level 1–4`), and engagement distance (`0–600m`) for exact 12-zone damage, Shots-to-Kill, TTK (ms), FMJ vs. HP vs. AP comparison, and estimated ammo cost per kill — plus an interactive **Recoil Lab** with **per-shot variance ellipses** (`randomDeviation` + MOA), **live compatible attachment builder** + **Stand / Crouch / Prone & Focus** modifiers (comparing dashed Base ghost vs. live Modified spray), and a physically to-scale **1.80 m player target silhouette** (`Target Scale` 1:1 & `Full Spray` modes).
  - **Cash & XP Payouts:** Searchable, group-filterable table of all **462 WARDOGS cash & XP reward rules** (Base / Control Zone / Hot Zone payouts, bonuses, diminishing returns, and match placement bonuses).
  - **Patch Notes & Diffs:** Datamined build-to-build item stat diffs and official Steam patch notes/news.
  - **Progression & Ranks:** Role Lv.1–100 XP curves, searchable role unlock trees, and 1-click **Set Goal**.
- **Settings, Custom Hotkeys, Season Reset & Auto-Updater**
  - Live overlay customization, **configurable global hotkeys** with **Reset Defaults**, Discord Rich Presence toggle, OCR engine & polling tuning, CSV & JSON backup exports, **Season Reset / Wipe Data** (clears match history for a new season while preserving your OCR calibration, settings, and Wiki catalog), and signed automatic updates directly from GitHub Releases.

---

## Installation & Quick Start
1. Download and run the latest `-setup.exe` (or `.msi`) installer from [**GitHub Releases**](https://github.com/TheOogieBoogie/WardogsEconTracker/releases/latest).
2. Set **WARDOGS** to **Borderless Windowed** mode so the transparent overlay can sit cleanly on top.
3. Open **Wiki & Stats** (or **Settings**) and click **Sync Patch Stats** once to download and cache the latest item, ballistics, payout, and progression data. *(PP-OCRv4 neural models download automatically in the background on first launch.)*
4. Open **OCR Calibrator** with your WARDOGS HUD visible → click **Auto-Calibrate** → confirm the cropped bankroll & gear preview in the dialog → click **Save Calibration**.
5. Open **Live Session** → click **Start Live OCR** (or leave **Auto-start with game** enabled), press **`Ctrl+Shift+O`** to show the overlay, and press **`Ctrl+Shift+N`** whenever you respawn.

📖 **Need detailed instructions or troubleshooting?** Read the full [**First-Time OCR & Session Capture Guide**](docs/SETUP_GUIDE.md).

---

## Global Hotkeys (Configurable)
All hotkeys below are defaults and can be rebound (or reset to defaults) anytime in **Settings → Global Hotkeys & About** — changes apply in-game immediately without restarting.

| Default Shortcut | Action |
| :--- | :--- |
| `Ctrl+Shift+O` | Show / Hide in-game HUD overlay |
| `Ctrl+Shift+L` | Lock / Unlock overlay dragging (click-through toggle) |
| `Ctrl+Shift+N` | **Respawned** — end active life as a death & immediately start a fresh life |

---

## Local Development

### Prerequisites
- Windows 10 / 11 (x64) with WebView2 Runtime
- [Node.js 20+](https://nodejs.org/)
- [Rust stable (`x86_64-pc-windows-msvc`)](https://rustup.rs/) + Visual Studio C++ Build Tools

### Commands
```powershell
# Install dependencies
npm.cmd install

# Run in development mode
npm.cmd run tauri dev

# Run all Rust unit tests & frontend type-check/build
cargo test --manifest-path src-tauri/Cargo.toml
npm.cmd run build
```

---

## Publishing Signed Auto-Updating Releases
This repository includes [`.github/workflows/release.yml`](.github/workflows/release.yml) and [`scripts/release.ps1`](scripts/release.ps1):

1. Configure your Ed25519 Tauri signing key in GitHub Repository Secrets (**Settings → Secrets and variables → Actions**):
   - `TAURI_SIGNING_PRIVATE_KEY` — contents of your private `.key` file (never commit this file).
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — your key password (leave blank if generated without one).
2. Run the one-command release script (bumps version files, runs Rust tests & frontend build, commits, tags, and pushes):
   ```powershell
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\release.ps1 -Bump patch
   ```
3. GitHub Actions automatically builds, signs, generates `latest.json`, and publishes a GitHub Release that installed apps auto-detect.

---

## License & Attributions
- **Code:** Released under the [**MIT License**](LICENSE) — Copyright © 2026 OogieBoogie.
- **Game Database, Ballistics, Economy, Progression, Patch Diffs & Steam Stats:** Powered by [**MetaForge**](https://metaforge.app/wardogs) (free public API, cached locally in SQLite).
- **Base Catalog & 3D Game Icons:** Sourced from [`warpuppies/wardogs-data`](https://warpuppies.github.io/wardogs-data/) (Unlicense / Public Domain).
- **Community Wiki Cross-Reference:** [`wardogs.wiki`](https://wardogs.wiki/Main_Page).
- **Fan-Made Disclaimer:** This is an independent, unofficial fan-made community tool created for personal/non-commercial use. It is **not** affiliated with, endorsed by, or sponsored by **BULKHEAD** or **Team17**. WARDOGS and all related names, icons, and assets are trademarks of their respective owners.
