# WARDOGS Economy Tracker

A native Windows desktop companion (**Tauri v2 + Rust + React/TypeScript**) for **WARDOGS** that tracks your match economy, held weapons/equipment, vehicles, and kit profitability live as you play — 100% anti-cheat safe (zero memory reading or DLL injection).

## Features
- **Live Economy & Balance-Change OCR:** Native Windows 10/11 Media OCR reads your top-right bankroll, balance-change feed (`Vehicle Refuelling`, `Vehicle Repairing`, `Control Zone`, `Revive`, `Kill`), and bottom-right active weapon/vehicle HUD (`M500 // 12G`, `Z20 Lakota`, `Kodiak [Pickup]`).
- **Dual-Window UX:** Full 2nd-monitor tactical dashboard + transparent, always-on-top, click-through in-game HUD overlay (with customizable opacity, compact mode, widget toggles, and saved position).
- **Profitability & Money-Pit Analytics:** Per-life kit ROI, break-even %, K/D vs. profit quadrant, marginal gear impact, vehicle sortie economics, and top income/expense reasons.
- **Kit Builder & Loadout Scanner:** Live `wardogs-data` catalog with 384 bundled 3D WebP icons, CZ/HZ break-even advisor, bankroll risk meter, unlock goal tracker, and 1-click loadout-screen OCR import.
- **Wiki & Stats Compendium:** Searchable weapon ballistics & damage falloff charts, attachment/armor modifiers, ammo specs, vehicle stats, side-by-side comparison, and your personal tracked ROI per item.
- **Built-In Auto-Updater:** Signed Tauri v2 updates served directly from GitLab Releases.

## Global Hotkeys
| Shortcut | Action |
| :--- | :--- |
| `Ctrl+Shift+O` | Show / Hide in-game overlay |
| `Ctrl+Shift+L` | Lock / Unlock overlay drag (click-through) |
| `Ctrl+Shift+N` | Start new life (respawn) |
| `Ctrl+Shift+D` | End current life (died) |
| `Ctrl+Shift+1..5` | Quick-select saved kit preset 1–5 |

## Local Development & Building
```powershell
npm.cmd install
npm.cmd run tauri dev
```

### Building a Signed Release Locally
```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$env:USERPROFILE\.tauri\wardogs-econ-tracker.key" -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
npm.cmd run tauri build
python scripts/generate-latest-json.py --notes "Release notes"
```

### Publishing an Auto-Updating GitLab Release
1. Bump `"version"` in `src-tauri/tauri.conf.json`, `package.json`, and `src-tauri/Cargo.toml`.
2. Either push a version tag (`git tag v0.2.0 && git push origin v0.2.0`) with `TAURI_SIGNING_PRIVATE_KEY` configured in GitLab CI/CD Variables, **or** build locally and upload the NSIS `.exe`, `.exe.sig`, and generated `latest.json` as Release Assets with download links `/<installer>.exe` and `/latest.json` on `https://gitlab.com/korefury/wardogsecontracker/-/releases`.

## Data Attribution
Static game data and 3D icons are sourced from [`warpuppies/wardogs-data`](https://warpuppies.github.io/wardogs-data/) (Unlicense / Public Domain).
