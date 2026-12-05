#!/usr/bin/env python3
"""Build a compact embedded RGBA visual icon atlas for Rust loadout scanning.

Reads `src/data/gameIconMap.json` (`byIconPath`) and the corresponding WebP files
under `public/game-icons/`, resizes each icon preserving its exact aspect ratio
to `max(width, height) <= 24`, and writes `src-tauri/src/capture/icon_atlas.bin`.

Binary format (little-endian):
  - 4 bytes magic: b"WIA1"
  - u16 icon_count
  - For each icon:
      - u16 path_len
      - [u8; path_len] UTF-8 catalog icon_path
      - u8 width
      - u8 height
      - [u8; width * height * 4] RGBA pixels
"""

from __future__ import annotations

import json
import os
import struct
from pathlib import Path
from PIL import Image

MAX_SIDE = 24


def main() -> None:
    repo_root = Path(__file__).resolve().parent.parent
    map_path = repo_root / "src" / "data" / "gameIconMap.json"
    public_dir = repo_root / "public"
    out_path = repo_root / "src-tauri" / "src" / "capture" / "icon_atlas.bin"

    with map_path.open("r", encoding="utf-8") as f:
        by_icon_path: dict[str, str] = json.load(f)["byIconPath"]

    entries: list[tuple[str, int, int, bytes]] = []
    for catalog_icon_path, webp_rel in sorted(by_icon_path.items()):
        full_path = public_dir / webp_rel.lstrip("/")
        if not full_path.exists():
            continue
        im = Image.open(full_path).convert("RGBA")
        # Crop any stray transparent border so aspect ratio is exact
        bbox = im.getchannel("A").getbbox()
        if bbox:
            im = im.crop(bbox)
        w, h = im.size
        if w <= 0 or h <= 0:
            continue
        if w >= h:
            nw = MAX_SIDE
            nh = max(4, round(MAX_SIDE * h / w))
        else:
            nh = MAX_SIDE
            nw = max(4, round(MAX_SIDE * w / h))
        resized = im.resize((nw, nh), Image.Resampling.LANCZOS)
        rgba = resized.tobytes("raw", "RGBA")
        entries.append((catalog_icon_path, nw, nh, rgba))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    with out_path.open("wb") as out:
        out.write(b"WIA1")
        out.write(struct.pack("<H", len(entries)))
        for path_str, nw, nh, rgba in entries:
            path_bytes = path_str.encode("utf-8")
            out.write(struct.pack("<H", len(path_bytes)))
            out.write(path_bytes)
            out.write(struct.pack("<BB", nw, nh))
            out.write(rgba)

    size_kb = os.path.getsize(out_path) / 1024.0
    print(f"Wrote {len(entries)} icons to {out_path} ({size_kb:.1f} KB)")


if __name__ == "__main__":
    main()
