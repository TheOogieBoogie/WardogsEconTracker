import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export interface UpdateCheckResult {
  status: "available" | "up_to_date" | "no_releases" | "error";
  version?: string;
  currentVersion?: string;
  date?: string;
  body?: string;
  message?: string;
}

let cachedUpdate: Update | null = null;

export async function checkForAppUpdate(): Promise<UpdateCheckResult> {
  try {
    const update = await check();
    if (update) {
      cachedUpdate = update;
      return {
        status: "available",
        version: update.version,
        currentVersion: update.currentVersion,
        date: update.date,
        body: update.body,
      };
    }
    cachedUpdate = null;
    return {
      status: "up_to_date",
      message: "You are on the latest version.",
    };
  } catch (err) {
    cachedUpdate = null;
    const msg = err instanceof Error ? err.message : String(err);
    const lower = msg.toLowerCase();
    if (
      lower.includes("404") ||
      lower.includes("not found") ||
      lower.includes("valid release json") ||
      lower.includes("release json")
    ) {
      return {
        status: "no_releases",
        message:
          "No published GitHub releases found yet. Tag and publish a release on GitHub to enable live auto-updates.",
      };
    }
    return {
      status: "error",
      message: msg,
    };
  }
}

export async function downloadAndInstallUpdate(
  onProgress?: (percent: number, stage: string) => void
): Promise<void> {
  const update = cachedUpdate ?? (await check());
  if (!update) {
    throw new Error("No update available to install.");
  }

  let downloaded = 0;
  let contentLength = 0;

  await update.downloadAndInstall((event) => {
    switch (event.event) {
      case "Started":
        contentLength = event.data.contentLength ?? 0;
        onProgress?.(0, "Downloading update...");
        break;
      case "Progress":
        downloaded += event.data.chunkLength;
        if (contentLength > 0) {
          const pct = Math.min(100, Math.round((downloaded / contentLength) * 100));
          onProgress?.(pct, `Downloading (${pct}%)...`);
        } else {
          onProgress?.(50, "Downloading...");
        }
        break;
      case "Finished":
        onProgress?.(100, "Installing & restarting...");
        break;
    }
  });

  await relaunch();
}
