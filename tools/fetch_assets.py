#!/usr/bin/env python3
"""Fetch the freely licensed asset set for the prison project.

Everything this script downloads is CC0 (public domain) and safe for
commercial use.  Assets land in ``assets/`` which is git-ignored; the
sources and licenses are documented in ``ASSETS.md``.

Sources
-------
- Poly Haven  https://polyhaven.com  (CC0)  models / PBR textures / HDRIs
- ambientCG   https://ambientcg.com  (CC0)  materials and decal atlases
- KinemIQ     https://kinemiq.itch.io/free-game-animations  (CC0)  animations

Not handled here (manual download, see ASSETS.md):
- Quixel Megascans via Fab (free, Fab Standard License - NOT CC0)
- Mixamo animations (free, Adobe license)
- VitruvianGodot character (CC0, cloned separately)
- Kenney blockout kits (CC0, copied from the libreworld checkout)

Usage
-----
    python3 tools/fetch_assets.py                # fetch everything missing
    python3 tools/fetch_assets.py --only models  # one group
    python3 tools/fetch_assets.py --list         # show the manifest
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
import time
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"

USER_AGENT = "prison-asset-fetch/1.0 (+https://github.com/mindware777/prison)"
CHUNK = 1 << 20  # 1 MiB

# ---------------------------------------------------------------------------
# Manifest
# ---------------------------------------------------------------------------

# Poly Haven models: (id, resolution).  Architecture gets 4k, props 2k.
PH_MODELS_4K = [
    "modular_chainlink_fence",
    "large_iron_gate",
    "large_castle_door",
    "modular_factory_facade",
    "modular_urban_apartments_facade",
    "concrete_road_barrier",
    "concrete_road_barrier_02",
    "modular_fire_escape",
    "modular_electricity_poles",
    "street_lamp_01",
    "street_lamp_02",
    "security_camera_01",
    "security_camera_02",
    "rollershutter_door",
    "modular_metal_gutter",
    "modular_airduct_circular_01",
    "modular_pipes",
    "modular_industrial_pipes_01",
]

PH_MODELS_2K = [
    "food_apple_01",  # mess trays (tools/blender/props.py)
    "hamburger_buns",
    "exterior_aircon_unit",
    "metal_trash_can",
    "utility_box_01",
    "utility_box_02",
    "water_manhole_cover",
    "fire_hydrant",
    "barrel_stove",
    "baseball_bat",
    "boombox",
    "old_tyre",
    "rusted_wheel_rim_01",
    "rusted_wheel_rim_02",
    "covered_car",
    "street_rat",
    "pull_chain_light_socket",
    "spray_paint_bottles_02",
    "pipe_wrench",
    "modular_street_seating",
    "security_light",
    "rollershutter_window_01",
    "rollershutter_window_02",
    "rollershutter_window_03",
    "old_bed_frame",
    "korean_public_payphone_01",
    "Megaphone_01",
    "signal_flashlight",
    "metal_toolbox",
    "plastic_broom",
    "wooden_broom",
    "wooden_bucket_01",
    "WetFloorSign_01",
    "SchoolChair_01",
    "SchoolDesk_01",
    "metal_office_desk",
    "wall_clock",
    "alarm_clock_01",
    "ceiling_fan",
    "Barrel_01",
    "Barrel_02",
    "barrel_03",
    "wooden_crate_01",
    "wooden_crate_02",
    "plastic_crate_01",
    "plastic_crate_02",
    "plastic_crate_03",
    "wooden_military_crate",
    "old_military_crate",
    "ladder_sectioned_01",
    "wooden_ladder",
    "painted_wooden_bench",
    "gate_latch_01",
    "drawer_cabinet",
    "Shelf_01",
]

PH_MODELS = [(m, "4k") for m in PH_MODELS_4K] + [(m, "2k") for m in PH_MODELS_2K]

# PBR texture sets, downloaded as 4k JPGs.
PH_TEXTURES = [
    "asphalt_01",
    "concrete",
    "concrete_floor",
    "concrete_block_wall",
    "brick_4",
    "blue_plaster_weathered",
    "rusty_metal",
    "painted_metal_shutter",
    "metal_grate_rusty",
    "peeling_painted_wall",
    "gravel_concrete",
    "dirty_concrete",
]

# Map keys used by Poly Haven.  "arm" is sometimes called "me_arm".
PH_TEXTURE_MAPS = ["Diffuse", "nor_gl", "Rough", "AO", "arm", "Displacement"]

# 4k HDRs for the yard / night alley / surroundings.
PH_HDRIS = [
    "courtyard",
    "courtyard_night",
    "cobblestone_street_night",
    "factory_yard",
    "abandoned_parking",
]

# ambientCG: (asset id, resolution)
AMBIENTCG = [
    ("Fence003", "2K"),        # wire mesh - prison windows / cages
    ("Fence007A", "2K"),       # metal grate
    ("Fence008A", "2K"),       # metal grate
    ("MetalWalkway013", "2K"), # catwalk floor
    ("GraffitiSet001", "2K"),  # decal atlas
    ("Ground050", "2K"),       # mud puddle
    ("Concrete046", "2K"),     # smooth concrete wall
    ("Gravel043", "2K"),       # yard gravel
]

KINEMIQ_FILES = [
    (
        "KinemIQ_Free_Animations_CC0_GLB.zip",
        "glb",
        "https://huggingface.co/datasets/Kinemiq/free-game-animations/resolve/main/KinemIQ_Free_Animations_CC0_GLB.zip",
    ),
    (
        "KinemIQ_Free_Animations_CC0_FBX.zip",
        "fbx",
        "https://huggingface.co/datasets/Kinemiq/free-game-animations/resolve/main/KinemIQ_Free_Animations_CC0_FBX.zip",
    ),
]


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

def api_json(url: str) -> dict:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.load(resp)


def md5sum(path: Path) -> str:
    digest = hashlib.md5()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(CHUNK), b""):
            digest.update(chunk)
    return digest.hexdigest()


def download(url: str, dest: Path, *, md5: str | None = None,
             size: int | None = None, retries: int = 3) -> bool:
    """Download ``url`` to ``dest`` unless a verified copy already exists.

    Returns True when bytes were written, False when the file was skipped.
    """
    if dest.exists():
        if md5 and md5sum(dest) == md5:
            return False
        if not md5 and size is not None and dest.stat().st_size == size:
            return False
        if not md5 and size is None and dest.stat().st_size > 0:
            return False
        dest.unlink()

    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_name(dest.name + ".part")
    rel = dest.relative_to(ROOT)

    for attempt in range(1, retries + 1):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=120) as resp:
                total = int(resp.headers.get("Content-Length") or 0)
                done = 0
                with tmp.open("wb") as out:
                    while True:
                        chunk = resp.read(CHUNK)
                        if not chunk:
                            break
                        out.write(chunk)
                        done += len(chunk)
                print(f"  ↓ {rel}  ({done / 1e6:.1f} MB)"
                      + (f" / {total / 1e6:.1f} MB" if total and done != total else ""))

            if md5 and md5sum(tmp) != md5:
                raise IOError("md5 mismatch")
            if size is not None and tmp.stat().st_size != size:
                raise IOError("size mismatch")

            os.replace(tmp, dest)
            return True
        except (urllib.error.URLError, IOError, TimeoutError) as exc:
            tmp.unlink(missing_ok=True)
            if attempt == retries:
                raise
            wait = 2 * attempt
            print(f"  ! {rel}: {exc} - retry {attempt}/{retries - 1} in {wait}s")
            time.sleep(wait)

    return False


def extract_zip(zip_path: Path, dest: Path) -> None:
    """Extract ``zip_path`` into ``dest`` atomically (via a temp folder)."""
    if dest.exists() and any(dest.iterdir()):
        return
    tmp = dest.with_name(dest.name + ".tmp")
    if tmp.exists():
        shutil.rmtree(tmp)
    tmp.mkdir(parents=True)
    with zipfile.ZipFile(zip_path) as zf:
        zf.extractall(tmp)
    if dest.exists():
        shutil.rmtree(dest)
    tmp.rename(dest)


# ---------------------------------------------------------------------------
# Fetchers
# ---------------------------------------------------------------------------

def fetch_ph_model(model_id: str, res: str) -> None:
    data = api_json(f"https://api.polyhaven.com/files/{model_id}")
    node = data["gltf"][res]["gltf"]
    base = ASSETS / "polyhaven" / "models" / model_id
    download(node["url"], base / f"{model_id}_{res}.gltf",
             md5=node["md5"], size=node["size"])
    for rel_path, info in node["include"].items():
        download(info["url"], base / rel_path,
                 md5=info["md5"], size=info["size"])


def fetch_ph_texture(texture_id: str) -> None:
    data = api_json(f"https://api.polyhaven.com/files/{texture_id}")
    dest_dir = ASSETS / "polyhaven" / "textures" / texture_id
    for map_name in PH_TEXTURE_MAPS:
        node = data.get(map_name)
        if node is None and map_name == "arm":
            node = data.get("me_arm")
        if node is None:
            continue
        jpg = node.get("4k", {}).get("jpg")
        if jpg is None:
            continue
        filename = jpg["url"].rsplit("/", 1)[-1]
        download(jpg["url"], dest_dir / filename,
                 md5=jpg["md5"], size=jpg["size"])


def fetch_ph_hdri(hdri_id: str) -> None:
    data = api_json(f"https://api.polyhaven.com/files/{hdri_id}")
    node = data["hdri"]["4k"]["hdr"]
    filename = node["url"].rsplit("/", 1)[-1]
    download(node["url"], ASSETS / "polyhaven" / "hdris" / filename,
             md5=node["md5"], size=node["size"])


def fetch_ambientcg(asset_id: str, res: str) -> None:
    dest = ASSETS / "ambientcg" / asset_id
    if dest.exists() and any(dest.iterdir()):
        return
    filename = f"{asset_id}_{res}-JPG.zip"
    zip_path = ASSETS / "ambientcg" / "_zips" / filename
    download(f"https://ambientcg.com/get?file={filename}", zip_path)
    extract_zip(zip_path, dest)
    zip_path.unlink(missing_ok=True)


def fetch_kinemiq(filename: str, folder: str, url: str) -> None:
    zip_path = ASSETS / "animations" / "kinemiq" / "_zips" / filename
    dest = ASSETS / "animations" / "kinemiq" / folder
    if dest.exists() and any(dest.iterdir()):
        return
    download(url, zip_path)
    extract_zip(zip_path, dest)
    zip_path.unlink(missing_ok=True)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------

def run(groups: set[str]) -> None:
    if "models" in groups:
        print(f"Poly Haven models ({len(PH_MODELS)})")
        for model_id, res in PH_MODELS:
            print(f"- {model_id} [{res}]")
            fetch_ph_model(model_id, res)

    if "textures" in groups:
        print(f"Poly Haven textures ({len(PH_TEXTURES)})")
        for texture_id in PH_TEXTURES:
            print(f"- {texture_id}")
            fetch_ph_texture(texture_id)

    if "hdris" in groups:
        print(f"Poly Haven HDRIs ({len(PH_HDRIS)})")
        for hdri_id in PH_HDRIS:
            print(f"- {hdri_id}")
            fetch_ph_hdri(hdri_id)

    if "ambientcg" in groups:
        print(f"ambientCG materials ({len(AMBIENTCG)})")
        for asset_id, res in AMBIENTCG:
            print(f"- {asset_id} [{res}]")
            fetch_ambientcg(asset_id, res)

    if "animations" in groups:
        print(f"KinemIQ animations ({len(KINEMIQ_FILES)})")
        for filename, folder, url in KINEMIQ_FILES:
            print(f"- {filename}")
            fetch_kinemiq(filename, folder, url)


def show_manifest() -> None:
    print(f"Poly Haven models : {len(PH_MODELS):3d}  "
          f"({len(PH_MODELS_4K)} x 4k, {len(PH_MODELS_2K)} x 2k)")
    print(f"Poly Haven textures: {len(PH_TEXTURES):3d}  (4k JPG sets)")
    print(f"Poly Haven HDRIs  : {len(PH_HDRIS):3d}  (4k HDR)")
    print(f"ambientCG         : {len(AMBIENTCG):3d}  (2k JPG zips)")
    print(f"KinemIQ           : {len(KINEMIQ_FILES):3d}  (GLB + FBX zips)")
    print(f"Target            : {ASSETS}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--only", default="all",
                        help="comma separated: models,textures,hdris,ambientcg,animations")
    parser.add_argument("--list", action="store_true", help="print the manifest and exit")
    args = parser.parse_args()

    if args.list:
        show_manifest()
        return 0

    groups = {g.strip() for g in args.only.split(",") if g.strip()}
    if "all" in groups:
        groups = {"models", "textures", "hdris", "ambientcg", "animations"}
    unknown = groups - {"models", "textures", "hdris", "ambientcg", "animations"}
    if unknown:
        parser.error(f"unknown group(s): {', '.join(sorted(unknown))}")

    ASSETS.mkdir(parents=True, exist_ok=True)
    run(groups)
    print("done.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
