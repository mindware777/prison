#!/usr/bin/env python3
"""Download free Fab assets into ``assets/fab/`` without an Epic login.

Fab's public ``download-info`` endpoint issues short-lived signed URLs for
free listings, so the files can be fetched directly. This script only touches
listings that Fab already serves for free; it does not bypass a paywall or a
login-only asset.

Each asset is downloaded as the original zip (or single GLB), extracted in
place, and tagged with a ``_fab.json`` record containing the title, seller,
license and source URL. The record is what ``THIRD_PARTY_ASSETS.md`` and future
automation read.

Usage:
    python3 tools/fetch_fab.py --list
    python3 tools/fetch_fab.py                 # all entries
    python3 tools/fetch_fab.py --only cell     # key/category/note substring
    python3 tools/fetch_fab.py --force         # re-download and re-extract
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tarfile
import urllib.error
import urllib.request
import zipfile
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEST = ROOT / "assets" / "fab"
API = "https://www.fab.com/i"
UA = {
    "User-Agent": (
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 "
        "(KHTML, like Gecko) Chrome/126 Safari/537.36"
    )
}

# key -> listing uid, preferred formats (first available wins), optional
# ``pick`` substring to choose one file inside a format, category, note.
#
# ``pick`` is needed when a format contains several deliverables (Fab's
# ``converted-files`` often holds a .gltf zip, a .glb and a .usdz). Choosing
# the .glb avoids downloading all three.
MANIFEST: dict[str, dict] = {
    # --- cell / corridor -------------------------------------------------
    "free_prison_cell_sampler": {
        "uid": "80019141-882a-4015-95de-660b36e051fb",
        "formats": ["glb"],
        "category": "cell",
        "note": "15 realistic props, baked PBR, real-world scale; Fab Standard License",
    },
    "psx_prison_cell_block": {
        "uid": "2f67f093-6906-4980-9b9a-9736c565fb32",
        "formats": ["glb"],
        "category": "cell",
        "note": "PS1-style cell block sampler, CC BY 4.0, AI-assisted",
    },
    "abandoned_prison_props": {
        "uid": "fd932a37-34be-4f65-8672-ef037b1db30a",
        "formats": ["glb"],
        "category": "cell",
        "note": "24 modular props: cell doors, bunks, mess tables, fence; CC BY 4.0",
    },
    # --- guard room / police --------------------------------------------
    "psx_police_station": {
        "uid": "f3bc6ce2-5ac6-47b7-be7a-2138ada8c22c",
        "formats": ["glb"],
        "category": "guardroom",
        "note": "PS1-style precinct sampler, CC BY 4.0",
    },
    "police_station": {
        "uid": "967d0cd9-2682-4317-9f7d-dd3776bfe309",
        "formats": ["converted-files", "glb"],
        "pick": ".glb",
        "category": "guardroom",
        "note": "Police station interior, CC BY 4.0",
    },
    "police_offices": {
        "uid": "d50c5a79-350c-4c3e-8e53-e2c44583b8b4",
        "formats": ["converted-files", "glb"],
        "pick": ".glb",
        "category": "guardroom",
        "note": "Police office extension, CC BY 4.0",
    },
    "security_camera": {
        "uid": "781d85f7-274c-49d8-bd05-adef7a1bbe66",
        "formats": ["glb"],
        "category": "guardroom",
        "note": "Free security camera, CC BY 4.0, AI-generated geometry",
    },
    # --- yard ------------------------------------------------------------
    "dome_jungle_gym": {
        "uid": "532e08da-d972-4d1b-83c9-771dd28573c4",
        "formats": ["glb"],
        "category": "yard",
        "note": "Scanned vintage dome jungle gym, CC BY 4.0; heavy scan",
    },
    # --- cafeteria / laundry --------------------------------------------
    "metal_food_tray": {
        "uid": "fbebe61b-eb0a-4d69-8f5c-6f3394928f69",
        "formats": ["converted-files", "fbx"],
        "pick": ".glb",
        "category": "cafeteria",
        "note": "Metal food tray, CC BY 4.0",
    },
    "laundry": {
        "uid": "fa515cdd-9f75-443c-8e79-d90cbc433568",
        "formats": ["converted-files", "fbx"],
        "pick": ".glb",
        "category": "laundry",
        "note": "Retro laundry room scene, CC BY 4.0",
    },
    "washing_machine": {
        "uid": "804dff83-39c8-4511-ad2b-248ced2a3be6",
        "formats": ["converted-files", "blender"],
        "pick": ".glb",
        "category": "laundry",
        "note": "Washing machine, 4K textures, CC BY 4.0",
    },
    "wash_basin": {
        "uid": "c151750e-dfb3-4065-b615-8416efefeabf",
        "formats": ["converted-files", "fbx"],
        "pick": ".glb",
        "category": "laundry",
        "note": "Title says CC0, Fab license field says CC-BY; treat as CC BY 4.0",
    },
    # --- characters / animation test ------------------------------------
    "free_nomad": {
        "uid": "a0074d85-ecdc-4459-b8dc-d4cc8eae179f",
        "formats": ["unity"],
        "category": "characters",
        "note": "Realistic scavenger, 20,922 tris, 4K PBR, UE5 Manny rig; Unity package only (FBX+textures); CC BY 4.0",
    },
    "mall_cop_animated": {
        "uid": "c83c5052-990e-4ceb-a1e9-93dfc15f4ae6",
        "formats": ["converted-files", "glb"],
        "pick": ".glb",
        "category": "characters",
        "note": "Animated GLB; ATLAS needs skinning support before it can play",
    },
    "zombie_6_animated": {
        "uid": "e651e65f-3b10-4e0c-b363-b1e72c6204f8",
        "formats": ["converted-files", "glb"],
        "pick": ".glb",
        "category": "characters",
        "note": "Animated GLB; ATLAS needs skinning support before it can play",
    },
    "ninja_6_animated": {
        "uid": "0241f17c-5b2c-4163-8467-14cb0ba5ee41",
        "formats": ["converted-files", "glb"],
        "pick": ".glb",
        "category": "characters",
        "note": "Animated GLB; ATLAS needs skinning support before it can play",
    },
    "survival_character": {
        "uid": "11d20d01-b764-4936-8163-cb20d05c369e",
        "formats": ["fbx"],
        "pick": ".fbx",
        "category": "characters",
        "note": "Skinned FBX; textures separate (609MB); ATLAS skinning unsupported",
    },
    # --- city / validation ----------------------------------------------
    "tokyo_takeshiba": {
        "uid": "a0430014-6808-4291-9199-0e4f49051e9c",
        "formats": ["additional-files"],
        "pick": "v2_0",
        "category": "city",
        "note": "600m Tokyo block, FBX/BLEND only; convert to GLB before ATLAS",
    },
    "testing_chamber": {
        "uid": "36a8e613-e2ff-43ad-9158-c0f5ad40272f",
        "formats": ["converted-files", "fbx"],
        "pick": ".glb",
        "category": "validation",
        "note": "Renderer test room; no floor, glass or textures",
    },
}


def api_json(path: str) -> dict:
    req = urllib.request.Request(API + path, headers=UA)
    with urllib.request.urlopen(req, timeout=60) as response:
        return json.load(response)


def choose_files(files: list[dict], pick: str | None) -> list[dict]:
    ready = [f for f in files if f.get("status") == "ready"]
    if not pick:
        return ready
    matched = [f for f in ready if pick.lower() in (f.get("name") or "").lower()]
    return matched or ready


def resolve(entry: dict) -> tuple[dict, str | None, list[dict]]:
    """Return (listing, format_code, files) for the first available format."""
    uid = entry["uid"]
    listing = api_json(f"/listings/{uid}")
    for code in entry["formats"]:
        try:
            fmt = api_json(f"/listings/{uid}/asset-formats/{code}")
        except urllib.error.HTTPError as exc:
            if exc.code in (403, 404):
                continue
            raise
        files = choose_files(fmt.get("files") or [], entry.get("pick"))
        if files:
            return listing, code, files
    return listing, None, []


def download_parts(entry: dict, code: str, file: dict, out: Path) -> list[Path]:
    uid = entry["uid"]
    # A previous run may have finished the bytes but failed before writing
    # metadata (a single .glb is not a zip). Reuse it when the size matches.
    single = out / (file.get("name") or f"{code}.zip")
    expected = file.get("size") or 0
    if expected and single.is_file() and single.stat().st_size == expected:
        print(f"  reuse {single.name} ({expected / 1e6:.1f} MB)")
        return [single]

    info = api_json(
        f"/listings/{uid}/asset-formats/{code}/files/{file['uid']}/download-info"
    )
    parts = info.get("downloadInfo") or []
    if not parts:
        raise RuntimeError(f"{entry['uid']}: download-info returned no parts")

    written: list[Path] = []
    for index, part in enumerate(parts):
        suffix = Path(file.get("name") or f"{code}.zip").suffix or ".zip"
        if len(parts) == 1:
            name = file.get("name") or f"{code}{suffix}"
        else:
            name = f"{Path(file.get('name') or code).stem}.part{index}{suffix}"
        path = out / name
        print(f"  {name}  {part.get('type', 'binary')}")
        req = urllib.request.Request(part["downloadUrl"], headers=UA)
        with urllib.request.urlopen(req, timeout=300) as response, open(path, "wb") as handle:
            while True:
                chunk = response.read(1 << 20)
                if not chunk:
                    break
                handle.write(chunk)
        written.append(path)
    return written


def safe_extract(archive: Path, out: Path) -> None:
    root = out.resolve()
    with zipfile.ZipFile(archive) as zf:
        for member in zf.infolist():
            target = (out / member.filename).resolve()
            if not (target == root or str(target).startswith(str(root) + os.sep)):
                raise RuntimeError(f"unsafe path in {archive.name}: {member.filename}")
        zf.extractall(out)


def extract_unitypackage(archive: Path, out: Path) -> None:
    """Reconstruct the asset tree from a .unitypackage (gzipped tar).

    Each GUID directory holds ``pathname`` (the target path) and ``asset``
    (the payload); ``preview.png`` and ``asset.meta`` are skipped.
    """
    root = out.resolve()
    paths: dict[str, str] = {}
    payloads: dict[str, bytes] = {}
    with tarfile.open(archive, "r:gz") as tf:
        for member in tf.getmembers():
            if not member.isfile():
                continue
            guid, _, leaf = member.name.partition("/")
            handle = tf.extractfile(member)
            if handle is None:
                continue
            if leaf == "pathname":
                paths[guid] = handle.read().decode("utf-8", "replace").strip()
            elif leaf == "asset":
                payloads[guid] = handle.read()
    for guid, data in payloads.items():
        rel = paths.get(guid)
        if not rel:
            continue
        if rel.startswith("Assets/"):
            rel = rel[len("Assets/") :]
        target = (out / rel).resolve()
        if not (target == root or str(target).startswith(str(root) + os.sep)):
            raise RuntimeError(f"unsafe path in {archive.name}: {rel}")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)


def fetch(key: str, entry: dict, force: bool, keep_zip: bool, png: bool) -> bool:
    out = DEST / key
    record = out / "_fab.json"
    if record.exists() and not force:
        print(f"skip {key}: already fetched")
        return True

    listing, code, files = resolve(entry)
    if code is None:
        print(f"MISS {key}: no format among {entry['formats']}")
        return False

    out.mkdir(parents=True, exist_ok=True)
    print(f"fetch {key} [{code}] {listing.get('title')}")

    archives: list[Path] = []
    for file in files:
        archives.extend(download_parts(entry, code, file, out))

    expected = sum(f.get("size") or 0 for f in files)
    actual = sum(p.stat().st_size for p in archives)
    if expected and actual < expected:
        raise RuntimeError(f"{key}: expected {expected} bytes, got {actual}")

    for archive in archives:
        if zipfile.is_zipfile(archive):
            safe_extract(archive, out)
            if not keep_zip:
                archive.unlink()
        elif archive.suffix == ".unitypackage":
            extract_unitypackage(archive, out)
            if not keep_zip:
                archive.unlink()
        # A single .glb/.fbx stays as-is; no extraction needed.

    if png:
        converter = ROOT / "tools" / "glb_png.py"
        result = subprocess.run(
            [sys.executable, str(converter), "--in-place", str(out)],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            print(f"  png conversion skipped/failed for {key}: {result.stderr.strip()}")

    licenses = [
        {"name": lic.get("name"), "slug": lic.get("slug"), "is_cc": lic.get("isCc")}
        for lic in listing.get("licenses") or []
    ]
    meta = {
        "key": key,
        "title": listing.get("title"),
        "seller": (listing.get("user") or {}).get("sellerName"),
        "seller_url": (listing.get("user") or {}).get("profileUrl"),
        "fab_url": f"https://www.fab.com/listings/{entry['uid']}",
        "listing_uid": entry["uid"],
        "format": code,
        "files": [f.get("name") for f in files],
        "size_bytes": actual,
        "licenses": licenses,
        "category": entry.get("category"),
        "note": entry.get("note"),
        "ai_generated": listing.get("isAiGenerated"),
        "fetched_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
    }
    record.write_text(json.dumps(meta, indent=1, ensure_ascii=False) + "\n")
    print(f"  ok {key}: {actual / 1e6:.1f} MB")
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true", help="print the manifest and exit")
    parser.add_argument("--only", help="comma-separated key/category/note substrings")
    parser.add_argument("--force", action="store_true", help="re-download existing entries")
    parser.add_argument("--keep-zip", action="store_true", help="keep the downloaded archive")
    parser.add_argument(
        "--png",
        action="store_true",
        help="rewrite embedded JPEG/WebP textures as PNG (needed by ATLAS)",
    )
    args = parser.parse_args()

    if args.list:
        for key, entry in MANIFEST.items():
            print(
                f"{key:28s} {entry['category']:12s} "
                f"{','.join(entry['formats']):26s} {entry['uid']}"
            )
        return 0

    wanted: list[str] = []
    for key, entry in MANIFEST.items():
        if args.only:
            needles = [n.strip().lower() for n in args.only.split(",") if n.strip()]
            haystack = f"{key} {entry.get('category', '')} {entry.get('note', '')}".lower()
            if not any(n in haystack for n in needles):
                continue
        wanted.append(key)

    ok = 0
    for key in wanted:
        try:
            if fetch(key, MANIFEST[key], args.force, args.keep_zip, args.png):
                ok += 1
        except Exception as exc:  # noqa: BLE001 - report and continue
            print(f"FAIL {key}: {exc}")
    print(f"\n{ok}/{len(wanted)} assets ready under {DEST}")
    return 0 if ok == len(wanted) else 1


if __name__ == "__main__":
    sys.exit(main())
