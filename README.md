# WARDOGS Economy Tracker

[![CI](https://github.com/TheOogieBoogie/WardogsEconTracker/actions/workflows/ci.yml/badge.svg)](https://github.com/TheOogieBoogie/WardogsEconTracker/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/TheOogieBoogie/WardogsEconTracker?color=10b981&label=Release)](https://github.com/TheOogieBoogie/WardogsEconTracker/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-f59e0b.svg)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows%2010%2F11-0ea5e9.svg)](#installation)
[![Built with Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB.svg)](https://v2.tauri.app/)

A native Windows desktop companion for **WARDOGS** that tracks your match economy, held weapons/equipment, vehicles, and kit profitability **live as you play** — helping you double down on cash-printing loadouts and cut money-pit gear.

---

## Anti-Cheat Safety (100% Elytra-Safe)
WARDOGS Economy Tracker **never** reads game memory, hooks DirectX, or injects DLLs.
- Live HUD reading uses standard **Windows GDI screen capture** on tiny calibrated HUD boxes + **native Windows 10/11 Media OCR** (`Windows.Media.Ocr`).
- The in-game HUD overlay is a standard transparent, always-on-top, click-through Windows window that sits cleanly over **Borderless Windowed** mode.

---

## Features
- **Live Bankroll, Balance Feed & Gear OCR**
  - Reads your top-right bankroll, scrolling balance-change feed (`Vehicle Refuelling`, `Vehicle Repairing`, `Control Zone`, `Revive`, `Kill`, `Vehicle Transport`), and bottom-right active weapon/vehicle HUD (`M500 // 12G`, `Z20 Lakota`, `Kodiak [Pickup]`, `Emergency Resuscitator`, etc.).
  - Built-in inventory/menu occlusion protection (strict `$`-required bankroll parser, phantom dip & snap-back auto-rollback, and Alt-Tab foreground pause).
  - Strictly matches detected weapons/equipment/vehicles against the synced game database so teammate names and clan tags never pollute your gear list.
- **Dual-Window Experience**
  - **2nd-Monitor Tactical Dashboard:** Live session curve, current life break-even bar, active weapon/vehicle detection, unlock goal progress, and 1-click event reclassification/deletion.
  - **Transparent In-Game HUD Overlay:** Compact `380×156` click-through pill with customizable opacity, compact mode, toggleable widgets, and remembered screen position.
- **Profitability & Money-Pit Analytics**
  - Per-life **Kit Profitability Leaderboard** (Net P/L, Avg/Life, Profit/Min, ROI %, Break-Even %, K/D, sample-size confidence, and verdicts: `Printer`, `Solid`, `Break-Even`, `Trap`, `Money Pit`).
  - **K/D vs. Profit/Life Quadrant Chart**, **Marginal Gear Impact** (*is that scope/armor upgrade actually making or losing you money?*), **Vehicle Sortie Economics** (purchase + refuel + repair vs. transport + combat earnings), and **Top Income Sources & Expense Reasons**.
- **Kit Builder, Break-Even Advisor & Loadout Scanner**
  - Syncs live from `warpuppies/wardogs-data` (`items`, `weapons`, `attachments`, `ammo`, `equipment`, `vehicles`, `rewards`) with **384 bundled 3D WebP game icons**.
  - Live **Control Zone (CZ) & Hot Zone (HZ) Break-Even Targets**, **Bankroll Risk Meter**, **Unlock & Cash Goal Tracker** with live ETA, and **1-Click Loadout-Screen OCR Importer**.
- **Wiki & Stats Compendium**
  - Searchable stats for every weapon, attachment, armor, ammo type, and vehicle — including **weapon damage-falloff curves**, attachment/armor modifiers, ammo ballistics & penetration, **Side-by-Side Comparison**, and **Your Personal Tracked Record** on every item.
- **Settings, Exports & Built-In Auto-Updater**
  - Live overlay customization, OCR tuning, CSV & JSON backup exports, and signed automatic updates directly from GitHub Releases.

---

## Installation & Quick Start
1. Download the latest `-setup.exe` (or `.msi`) installer from [**GitHub Releases**](https://github.com/TheOogieBoogie/WardogsEconTracker/releases/latest).
2. Run **WARDOGS** in **Borderless Windowed** mode so the transparent overlay can sit on top.
3. Open **Kit Builder** (or **Settings**) and click **Sync Latest Patch Data** once to populate the full item & stats database.
4. Open **OCR Calibrator** → capture your game monitor → click **Auto-Fill WARDOGS 16:9 HUD** (places Bankroll, Balance Change Feed, and Active Weapon/Vehicle HUD boxes automatically) → **Save Calibration**.
5. Open **Live Session** → click **Start Live OCR** and press `Ctrl+Shift+O` to toggle the in-game HUD overlay.

---

## Global Hotkeys
| Shortcut | Action |
| :--- | :--- |
| `Ctrl+Shift+O` | Show / Hide in-game overlay |
| `Ctrl+Shift+L` | Lock / Unlock overlay drag (click-through toggle) |
| `Ctrl+Shift+N` | Start new life (respawn) |
| `Ctrl+Shift+D` | End current life (died) |
| `Ctrl+Shift+1..5` | Quick-select saved kit preset 1–5 |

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

## Publishing Signed Auto-Updating Releases (GitHub Actions)
This repository includes [`.github/workflows/release.yml`](.github/workflows/release.yml) powered by `tauri-apps/tauri-action`:

1. Add your Ed25519 private signing key as a GitHub Repository Secret (**Settings → Secrets and variables → Actions**):
   - `TAURI_SIGNING_PRIVATE_KEY` — contents of your private `.key` file (never commit this file).
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — your key password (leave blank if generated without one).
2. Bump `"version"` in `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml`.
3. Commit and push a version tag:
   ```powershell
   git tag v0.2.0
   git push origin main --tags
   ```
4. GitHub Actions automatically builds, signs, generates `latest.json`, and publishes a GitHub Release. Installed apps detect and install the update automatically.

---

## License & Attributions
- **Code:** Released under the [**MIT License**](LICENSE) — Copyright © 2026 OogieBoogie.
- **Game Data & 3D Icons:** Sourced from [`warpuppies/wardogs-data`](https://warpuppies.github.io/wardogs-data/) (Unlicense / Public Domain).
- **Disclaimer:** This is an independent, unofficial fan-made companion tool and is not affiliated with, endorsed by, or sponsored by **BULKHEAD** or **Team17**. WARDOGS and all related assets are trademarks of their respective owners.
