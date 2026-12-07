# First-Time Setup Guide: OCR Calibration & Live Session Capture

This guide walks you through calibrating **WARDOGS Economy Tracker** for the first time and capturing your first live session. Setup takes about **2 minutes** and only needs to be done once (unless you change monitor resolution or HUD scale).

---

## Before You Start

1. **Set WARDOGS to Borderless Windowed mode**
   - In WARDOGS **Settings → Video**, set Display Mode to **Borderless Windowed**.
   - *Why?* Exclusive Fullscreen blocks Windows screen capture and hides the transparent in-game HUD overlay.
2. **Keep HUD corners unobstructed**
   - Make sure Steam FPS counters, NVIDIA/AMD overlays, or Discord overlays aren't sitting directly on top of your top-right **Cash Bankroll** (`$15,481`) or bottom-right **Weapon/Vehicle** readout.
3. **Built-in PP-OCRv4 CPU OCR (Default)**
   - The app defaults to embedded **PP-OCRv4 CPU** neural scene-text OCR (100% local pure Rust — no Python or third-party runtimes required). On first launch, it automatically downloads the one-time **11.8 MB** ONNX models in the background. **Hybrid** and native **Windows 10/11 Media OCR** are also available anytime in **Settings** or **OCR Calibrator**.

---

## Step 1: Sync the Game Database (One-Time)

1. Launch **WARDOGS Economy Tracker**.
2. Open **Wiki & Stats** (or **Settings**) and click **Sync Patch Stats** / **Sync Latest Patch Data**.
3. Wait a few seconds while it downloads and caches the latest item catalog, prices, attachment modifiers, ballistics, 462 economy payout rules, progression tables, and patch diffs locally in SQLite.

---

## Step 2: Calibrate Your OCR Boxes

1. Load into a WARDOGS match (or Training / Deployment screen where your HUD is visible).
2. In WARDOGS Economy Tracker, open the **OCR Calibrator** tab.

### Option A — 1-Click Auto-Calibrate (Recommended for 16:9 & Ultrawide)
Click the green **Auto-Calibrate** button. In one step it automatically:
1. Detects the monitor WARDOGS is running on (or uses your loaded screenshot if calibrating offline) and captures a screenshot.
2. Places all three live HUD boxes (**Cash HUD**, **Balance Change Feed**, and **Active Weapon / Vehicle HUD**) and runs **smart HUD snapping** to lock onto your exact bankroll & gear coordinates on 16:9, 16:10, or Ultrawide screens.
3. Runs OCR test reads on all three boxes and opens the **Auto-Calibration Test Results** review dialog showing cropped previews and parsed readouts.
4. Click **Save Calibration** if the readings look clean, **Adjust Manually** to drag-tweak any box on the canvas, or **Discard** to revert to your previous boxes.

### Option B — Manual Box Drawing / Fine-Tuning
If you prefer to draw or fine-tune boxes manually, click **Capture Monitor** (or **Load Screenshot**), pick each tab at the top of the canvas, and click-and-drag a box directly on the screenshot:

| Box Tab | Color | Required? | Where to Draw & Tips |
| :--- | :---: | :---: | :--- |
| **Cash HUD** | Green | **Yes** | Draw a **tight** box around your top-right bankroll (e.g., `$15,481`). **Include the `$` sign** and leave a small 4–8px margin around the digits. **Do not** include the adjacent `-$10,600` transaction delta or any FPS counter. |
| **Balance Change Feed** | Red | Recommended | Draw around the scrolling cash/reason feed area just to the left of / below your bankroll where lines like `+$600 Control Zone`, `+$300 Revive`, or `-$120 Vehicle Refuelling` appear. This lets the tracker auto-label earnings and vehicle expenses. |
| **Active Weapon / Vehicle HUD** | Amber | Recommended | Draw around the bottom-right weapon/vehicle name readout (e.g., `M500 // 12G`, `Z20 Lakota`, `Kodiak`). This attributes your earnings and kills to the exact weapon or vehicle you're using. |
| **Loadout Screen** | Blue | Optional | Only needed if you use the inventory/loadout scanner. |

### Recommended OCR Settings (Already Set by Default)
- **OCR Engine:** `PP-OCRv4` (maximum HUD accuracy; switchable to `Hybrid` or `Windows` anytime — changes hot-reload automatically even while Live OCR is running)
- **Invert Light Text on Dark HUD:** `ON` (best for WARDOGS' white/bright HUD font)
- **Poll Interval:** `500ms` (balanced CPU & responsiveness; use `250ms` for fast capture or `1000ms` for ultra-low CPU)
- **Stability Ticks:** `2` (requires 2 matching readings in a row before logging a cash change — prevents transient HUD glitches)
- **Auto-start with game:** `ON` (automatically starts Live OCR when WARDOGS launches and stops it when WARDOGS closes)
- **Pause OCR When WARDOGS Unfocused (Alt-Tab Guard):** `ON` (in **Settings**)

If you drew or adjusted boxes manually, click **Test OCR Now** to verify, then click **Save Calibration**.

---

## Step 3: Capture Your First Live Session

1. Open the **Live Session** tab and click **Start Live OCR** (or let **Auto-start with game** start capture automatically as soon as WARDOGS launches).
2. **Automatic Session Start:** As soon as OCR reads your first stable bankroll in-game, the tracker automatically opens a **Session**, **Match**, and **Active Life** — no manual bankroll typing needed!
3. **Position Your In-Game Overlay:**
   - Press **`Ctrl+Shift+O`** to show or hide the transparent HUD overlay.
   - Press **`Ctrl+Shift+L`** to unlock dragging, drag the overlay to your preferred screen corner, then press **`Ctrl+Shift+L`** again to lock it click-through.
   - Customize overlay opacity, compact mode, visible widgets, **custom global hotkeys** (with **Reset Defaults**), and **Discord Rich Presence** anytime in **Settings**.
4. **Track Each Life & Respawn:**
   - As you buy gear, refuel/repair vehicles, or earn cash from kills/revives/zones, your **Break-Even Progress Bar**, **Life Net P/L**, and **Real-Time Bankroll Curve** update live.
   - Whenever you die and respawn, press **`Ctrl+Shift+N`** (or your custom Respawned hotkey / dashboard button). This records the death on your finished life and immediately starts a fresh life.
5. **Quick Fixes & Manual Controls (Optional):**
   - **Stray or mislabeled OCR event?** In the **Live Cash Event Feed**, use the dropdown on any event to reclassify it (`Earning`, `Gear Buy`, `Resupply`, `Vehicle`, `Adjustment`) or click the trash icon to delete it — totals recalculate immediately.
   - **Manual combat stats / cash:** Use `+Kill`, `+Assist`, `+Revive` or the **Manual Cash** row if you ever want to log something manually.
   - **Pin an Unlock Goal:** Click **Set Goal** on any item in **Wiki & Stats → Items & Gear** or **Progression & Ranks** to track live cash ETA and required role XP right on your Live Session banner and overlay.
6. **Finishing Up:**
   - When you're done playing, click **Stop OCR** / **End Session** (or simply close WARDOGS if **Auto-start with game** is active). Your full session is saved locally and immediately available in **Analytics** and **History**.

---

## Step 4: Backups & Season Resets

- **Export Backups:** Go to **Settings → Game Data, Storage & Export** to download a **Lives CSV** (for spreadsheets) or a **Full JSON Backup**.
- **New WARDOGS Season?** Click **Wipe Season Data** (with two-step confirmation) in **Settings → Game Data, Storage & Export**. This clears all past sessions, matches, lives, and cash events for a clean slate while **keeping your OCR calibration boxes, app settings, and synced Wiki catalog intact**.

---

## Troubleshooting

| Symptom | Likely Cause & Fix |
| :--- | :--- |
| **OCR reads nothing / blank preview** | Make sure WARDOGS is in **Borderless Windowed** mode (not Exclusive Fullscreen), and verify you selected the right **Monitor** in **OCR Calibrator**. |
| **Cash reads wrong digits or ignores `$`** | Redraw the **Cash HUD** box tightly around the bankroll so the `$` sign is cleanly inside the box and no neighboring numbers (`-$10,600`, FPS, ping) touch the edges. Keep **Invert Light Text** `ON`. |
| **Overlay won't appear over the game** | Switch WARDOGS from Fullscreen to **Borderless Windowed**, then toggle **`Ctrl+Shift+O`**. If it's off-screen after changing monitors, click **Reset Overlay Position** in **Settings**. |
| **Numbers jump when opening Inventory or Alt-Tabbing** | Ensure **Pause OCR When WARDOGS Unfocused (Alt-Tab Guard)** is `ON` in **Settings** and **Stability Ticks** is set to `2` or `3`. Built-in snap-back rollback also auto-reverts brief menu occlusions. |
| **Ultrawide boxes don't line up** | Click **Auto-Calibrate** while your HUD is visible — it scans the HUD corners with PP-OCRv4 and smart-snaps automatically. If a box still needs a nudge, click **Adjust Manually** in the review dialog and drag-tweak it. |
| **PP-OCRv4 models didn't download (offline / firewall)** | Click **Download PP-OCRv4 Models (11.8 MB)** in **Settings → Live OCR & Capture** once online, or switch the OCR Engine to **Windows OCR** for instant offline use. |
| **HDR makes captured screenshots washed out** | Windows GDI capture can wash out bright HUD text when Windows Auto-HDR / HDR is active. If OCR struggles under HDR, try toggling **Invert Light Text** or disabling HDR for WARDOGS. |
| **Windows OCR engine error** | Switch to the default **PP-OCRv4** engine (which doesn't depend on Windows language packs), or install a Windows display language pack in **Windows Settings → Time & language → Language & region**. |
