#!/usr/bin/env python3
"""
Extracts real 3D WARDOGS item, weapon, attachment, armor, consumable, and vehicle
icons from the public-domain (Unlicense) warpuppies/wardogs-data release archive
using HTTP Range requests (only fetching the ~29 MB of icon entries instead of
the full 694 MB archive), resizes them to crisp 128x128 transparent WebP files
in public/game-icons/, and generates src/data/gameIconMap.json.
"""

import concurrent.futures
import hashlib
import io
import json
import os
import struct
import time
import urllib.request
import zlib
from pathlib import Path
from PIL import Image, ImageDraw

ARCHIVE_URL = "https://github.com/warpuppies/wardogs-data/releases/download/build-26615518/wardogs-data-26615518-full.zip"
ITEMS_URL = "https://warpuppies.github.io/wardogs-data/v1/items.json"
VEHICLES_URL = "https://warpuppies.github.io/wardogs-data/v1/vehicles.json"

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "public" / "game-icons"
MAP_PATH = ROOT / "src" / "data" / "gameIconMap.json"
APP_ICONS_DIR = ROOT / "src-tauri" / "icons"

VEHICLE_ICON_BY_NAME = {
    "havoc": "UI/Shared/Icons/Vehicles/3D/T_UI_Vendor_Havoc.png",
    "mh-6": "UI/Shared/Icons/Vehicles/3D/T_UI_Vendor_Littlebird_3.png",
    "ah-6m [miniguns]": "UI/Shared/Icons/Vehicles/3D/T_UI_Vehicle_LittleBird_GUNS_BC.png",
    "ah-6r [rockets]": "UI/Shared/Icons/Vehicles/3D/T_UI_Vehicle_LittleBird_GUNS_BC.png",
    "z20 lakota": "UI/Shared/Icons/Vehicles/T_UI_VendorIcon_ROT_4.png",
    "z20 lakota [miniguns]": "UI/Shared/Icons/Vehicles/T_UI_VendorIcon_ROT_4_MiniGun.png",
    "flakpanzer gepard": "UI/Shared/Icons/Vehicles/3D/T_UI_Vendor_Gepard.png",
    "sph-2": "UI/Shared/Icons/Vehicles/3D/T_UI_Vehicle_PVTank_Temp_512x512.png",
    "l2a6": "UI/Shared/Icons/Vehicles/3D/T_UI_Icon_Vehicle_HVY_Tank_Textured.png",
    "t-72b3": "UI/Shared/Icons/Vehicles/3D/T_UI_Vendor_TNK_04.png",
    "bobcat": "UI/Shared/Icons/Vehicles/3D/T_UI_Icon_Vehicle_WHL_01_Bobcat_Textured_512x512.png",
    "dune buggy": "UI/Shared/Icons/Vehicles/T_UI_Icon_Vehicle_DuneBuggy_512x512.png",
    "humvee": "UI/Shared/Icons/Vehicles/3D/T_UI_Vehicle_transport_Humvee_Temp_512x512.png",
    "humvee [m249]": "UI/Shared/Icons/Vehicles/3D/T_UI_Icon_Vehicle_Humvee_Gun.png",
    "humvee [minigun]": "UI/Shared/Icons/Vehicles/3D/T_UI_Icon_Vehicle_Humvee_Gun.png",
    "kodiak": "UI/Shared/Icons/Vehicles/3D/T_UI_Vehicle_Kodiak_Default.png",
    "kodiak [m249]": "UI/Shared/Icons/Vehicles/3D/T_UI_Vehicle_Kodiak_MachineGun.png",
    "kodiak [pickup]": "UI/Shared/Icons/Vehicles/3D/T_UI_Vehicle_Kodiak_Pickup.png",
    "ural": "UI/Shared/Icons/Vehicles/3D/T_UI_Vehicle_URAL.png",
    "ural defender": "UI/Shared/Icons/Vehicles/3D/T_UI_Vendor_URAL_2.png",
    "ural defender [m249]": "UI/Shared/Icons/Vehicles/3D/T_UI_Vendor_URAL_3.png",
    "wolf-110": "UI/Shared/Icons/Vehicles/3D/T_UI_Vendor_WHL_08.png",
    "wolf-110 [m2 browning]": "UI/Shared/Icons/Vehicles/3D/T_UI_Vendor_WHL_08_Gun.png",
}


def http_get(url: str, headers: dict | None = None, retries: int = 3) -> bytes:
    h = {"User-Agent": "WardogsEconTracker/1.0"}
    if headers:
        h.update(headers)
    for attempt in range(retries):
        try:
            req = urllib.request.Request(url, headers=h)
            with urllib.request.urlopen(req, timeout=30) as resp:
                return resp.read()
        except Exception:
            if attempt == retries - 1:
                raise
            time.sleep(0.6 * (attempt + 1))
    raise RuntimeError("Unreachable")


def parse_zip_central_directory(url: str):
    req = urllib.request.Request(url, method="HEAD", headers={"User-Agent": "WardogsEconTracker/1.0"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        total_size = int(resp.headers["Content-Length"])
        final_url = resp.geturl()

    tail_len = min(total_size, 512 * 1024)
    tail = http_get(final_url, {"Range": f"bytes={total_size - tail_len}-{total_size - 1}"})
    eocd = tail.rfind(b"PK\x05\x06")
    if eocd < 0:
        raise RuntimeError("Could not locate ZIP EOCD")

    cd_size, cd_offset = struct.unpack_from("<II", tail, eocd + 12)
    cd = http_get(final_url, {"Range": f"bytes={cd_offset}-{cd_offset + cd_size - 1}"})

    entries = {}
    pos = 0
    while pos < len(cd):
        if cd[pos : pos + 4] != b"PK\x01\x02":
            break
        method = struct.unpack_from("<H", cd, pos + 10)[0]
        csize, usize, fnlen, exlen, cmlen = struct.unpack_from("<IIHHH", cd, pos + 20)
        local_offset = struct.unpack_from("<I", cd, pos + 42)[0]
        filename = cd[pos + 46 : pos + 46 + fnlen].decode("utf-8", "ignore")
        pos += 46 + fnlen + exlen + cmlen
        entries[filename] = (method, csize, usize, local_offset)

    return final_url, entries


def slug_for_icon(rel_path: str) -> str:
    stem = Path(rel_path).stem.lower()
    clean = "".join(c if c.isalnum() or c in "-_" else "_" for c in stem)[:48]
    h = hashlib.sha1(rel_path.encode("utf-8")).hexdigest()[:8]
    return f"{clean}_{h}.webp"


def extract_and_convert(final_url: str, rel_path: str, entry_meta, out_file: Path) -> bool:
    if out_file.exists() and out_file.stat().st_size > 100:
        return True
    method, csize, _usize, local_offset = entry_meta
    # Fetch local header + compressed payload (+ small padding for extra field)
    fetch_len = 30 + len(rel_path.encode("utf-8")) + 256 + csize
    blob = http_get(final_url, {"Range": f"bytes={local_offset}-{local_offset + fetch_len - 1}"})
    if blob[:4] != b"PK\x03\x04":
        return False
    l_fnlen, l_exlen = struct.unpack_from("<HH", blob, 26)
    data_start = 30 + l_fnlen + l_exlen
    comp_data = blob[data_start : data_start + csize]
    if method == 0:
        raw_png = comp_data
    elif method == 8:
        raw_png = zlib.decompress(comp_data, -15)
    else:
        return False

    img = Image.open(io.BytesIO(raw_png)).convert("RGBA")
    # Trim transparent padding slightly so icons look crisp and sizable
    bbox = img.getbbox()
    if bbox:
        img = img.crop(bbox)
    img.thumbnail((128, 128), Image.Resampling.LANCZOS)
    img.save(out_file, format="WEBP", quality=85, method=4)
    return True


def generate_upgraded_app_icons():
    APP_ICONS_DIR.mkdir(parents=True, exist_ok=True)
    # 4x supersampled 1024x1024 -> crisp downscale to 256/128/32
    S = 1024
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Rounded dark tactical slate badge
    d.rounded_rectangle([32, 32, S - 32, S - 32], radius=210, fill=(14, 16, 20, 255), outline=(16, 185, 129, 255), width=26)
    # Inner subtle ring
    d.rounded_rectangle([78, 78, S - 78, S - 78], radius=170, fill=(22, 25, 31, 255), outline=(39, 39, 46, 255), width=10)

    # Tactical shield silhouette
    cx, cy = S // 2, S // 2
    shield = [
        (cx, 175),
        (cx + 265, 255),
        (cx + 245, 555),
        (cx, 845),
        (cx - 245, 555),
        (cx - 265, 255),
    ]
    d.polygon(shield, fill=(16, 185, 129, 36), outline=(16, 185, 129, 255))
    # Thicker shield outline
    for i in range(len(shield)):
        p1 = shield[i]
        p2 = shield[(i + 1) % len(shield)]
        d.line([p1, p2], fill=(16, 185, 129, 255), width=26, joint="curve")

    # Crosshair ticks
    d.ellipse([cx - 145, cy - 145, cx + 145, cy + 145], outline=(245, 158, 11, 255), width=22)
    d.line([cx, cy - 220, cx, cy - 110], fill=(245, 158, 11, 255), width=22)
    d.line([cx, cy + 110, cx, cy + 220], fill=(245, 158, 11, 255), width=22)
    d.line([cx - 220, cy, cx - 110, cy], fill=(245, 158, 11, 255), width=22)
    d.line([cx + 110, cy, cx + 220, cy], fill=(245, 158, 11, 255), width=22)

    # Center amber diamond core
    core = [(cx, cy - 58), (cx + 58, cy), (cx, cy + 58), (cx - 58, cy)]
    d.polygon(core, fill=(245, 158, 11, 255))

    p256 = img.resize((256, 256), Image.Resampling.LANCZOS)
    p128 = img.resize((128, 128), Image.Resampling.LANCZOS)
    p32 = img.resize((32, 32), Image.Resampling.LANCZOS)

    p32.save(APP_ICONS_DIR / "32x32.png")
    p128.save(APP_ICONS_DIR / "128x128.png")
    p256.save(APP_ICONS_DIR / "128x128@2x.png")
    p256.save(APP_ICONS_DIR / "icon.png")
    img.save(APP_ICONS_DIR / "icon.ico", format="ICO", sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    print("Upgraded app icons in src-tauri/icons/")


def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    MAP_PATH.parent.mkdir(parents=True, exist_ok=True)

    generate_upgraded_app_icons()

    print("Fetching items.json & vehicles.json...")
    items = json.loads(http_get(ITEMS_URL))["items"]
    vehicles = json.loads(http_get(VEHICLES_URL))["vehicles"]

    print("Reading ZIP central directory via HTTP Range...")
    final_url, entries = parse_zip_central_directory(ARCHIVE_URL)

    # Index all ZIP icon entries by their relative path after 'assets/icons/'
    zip_by_rel = {}
    for full_fn, meta in entries.items():
        marker = "assets/icons/"
        idx = full_fn.find(marker)
        if idx >= 0 and full_fn.lower().endswith(".png"):
            rel = full_fn[idx + len(marker) :]
            zip_by_rel[rel] = meta

    print(f"Found {len(zip_by_rel)} PNG icons in archive.")

    # Collect all unique icon paths referenced by items.json + explicit vehicle icons
    needed_rel_paths = set()
    for it in items:
        if it.get("developer") is True:
            continue
        icon = it.get("icon")
        if icon and icon in zip_by_rel:
            needed_rel_paths.add(icon)

    for rel in VEHICLE_ICON_BY_NAME.values():
        if rel in zip_by_rel:
            needed_rel_paths.add(rel)

    print(f"Extracting & converting {len(needed_rel_paths)} unique game icons to 128x128 WebP...")

    tasks = []
    rel_to_web_url = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        for rel in sorted(needed_rel_paths):
            slug = slug_for_icon(rel)
            out_file = OUT_DIR / slug
            fut = pool.submit(extract_and_convert, final_url, rel, zip_by_rel[rel], out_file)
            tasks.append((rel, slug, fut))

        ok_count = 0
        fail_count = 0
        for rel, slug, fut in tasks:
            try:
                if fut.result():
                    rel_to_web_url[rel] = f"/game-icons/{slug}"
                    ok_count += 1
                else:
                    fail_count += 1
            except Exception as e:
                print(f"  WARN failed {rel}: {e}")
                fail_count += 1

    print(f"Converted {ok_count} icons ({fail_count} failed).")

    by_icon_path = dict(rel_to_web_url)
    by_item_id = {}
    by_name = {}

    for it in items:
        if it.get("developer") is True:
            continue
        icon = it.get("icon")
        if not icon or icon not in rel_to_web_url:
            continue
        web_url = rel_to_web_url[icon]
        by_item_id[it["id"]] = web_url
        name = (it.get("name") or "").strip().lower()
        if name and name not in by_name:
            by_name[name] = web_url

    # Add all 23 vehicles explicitly
    for v in vehicles:
        vname = (v.get("name") or "").strip().lower()
        vid = v.get("id")
        rel = VEHICLE_ICON_BY_NAME.get(vname)
        if rel and rel in rel_to_web_url:
            web_url = rel_to_web_url[rel]
            by_name[vname] = web_url
            if vid:
                by_item_id[vid] = web_url

    # Helpful aliases for demo kit items so sample data shows real 3D icons too
    demo_aliases = {
        "m4a1 carbine": "m4",
        "holo red dot": "holo sight",
        "4x hybrid scope": "4x hybrid",
        "m24 marksman": "mosin nagant",
        "mp5a3": "amp-9",
        "5.56mm mags": "5.56",
        "frag grenade": "frag",
        "smoke grenade": "smoke",
        "trauma kit": "med",
        "medium plate carrier": "armor",
        "heavy juggernaut rig": "heavy",
    }
    for alias, needle in demo_aliases.items():
        if alias in by_name:
            continue
        if needle in by_name:
            by_name[alias] = by_name[needle]
        else:
            for k, url in by_name.items():
                if needle in k:
                    by_name[alias] = url
                    break

    manifest = {
        "gameBuild": "26615518",
        "iconCount": len(rel_to_web_url),
        "byIconPath": by_icon_path,
        "byItemId": by_item_id,
        "byName": by_name,
    }
    MAP_PATH.write_text(json.dumps(manifest, indent=2), encoding="utf-8")

    total_bytes = sum(p.stat().st_size for p in OUT_DIR.glob("*.webp"))
    print(f"Wrote {MAP_PATH} ({len(by_item_id)} item IDs, {len(by_name)} names). Total icon size: {total_bytes / 1024 / 1024:.2f} MB")


if __name__ == "__main__":
    main()
