#!/usr/bin/env python3
"""
Generates a Tauri v2 updater `latest.json` manifest from the signed NSIS bundle
produced by `npm.cmd run tauri build` for GitLab Releases.

Usage:
  python scripts/generate-latest-json.py --notes "Release notes here"
"""

import argparse
import datetime
import json
from pathlib import Path
from urllib.parse import quote

ROOT = Path(__file__).resolve().parent.parent
TAURI_CONF = ROOT / "src-tauri" / "tauri.conf.json"
NSIS_DIR = ROOT / "src-tauri" / "target" / "release" / "bundle" / "nsis"
DEFAULT_REPO_URL = "https://github.com/TheOogieBoogie/WardogsEconTracker"


def main():
    parser = argparse.ArgumentParser(description="Generate Tauri v2 latest.json for GitLab Releases")
    parser.add_argument("--repo-url", default=DEFAULT_REPO_URL)
    parser.add_argument("--notes", default="Bug fixes and improvements.")
    parser.add_argument("--out", default=str(ROOT / "src-tauri" / "target" / "release" / "bundle" / "latest.json"))
    args = parser.parse_args()

    conf = json.loads(TAURI_CONF.read_text(encoding="utf-8"))
    version = conf["version"]

    sig_files = sorted(NSIS_DIR.glob("*.exe.sig"))
    if not sig_files:
        raise SystemExit(
            f"No signed NSIS .exe.sig file found in {NSIS_DIR}. "
            "Build with TAURI_SIGNING_PRIVATE_KEY set first."
        )

    sig_path = sig_files[0]
    installer_name = sig_path.name[:-4]  # strip .sig
    signature = sig_path.read_text(encoding="utf-8").strip()

    download_url = f"{args.repo_url.rstrip('/')}/releases/download/v{version}/{quote(installer_name)}"

    manifest = {
        "version": version,
        "notes": args.notes,
        "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {
            "windows-x86_64": {
                "signature": signature,
                "url": download_url,
            }
        },
    }

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    print(f"Generated {out_path} for v{version}")
    print(f"  Installer: {installer_name}")
    print(f"  Download URL: {download_url}")


if __name__ == "__main__":
    main()
