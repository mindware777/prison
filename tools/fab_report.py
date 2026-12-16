#!/usr/bin/env python3
"""Report ATLAS-readiness of every GLB under ``assets/fab``.

ATLAS's glTF importer is intentionally small: PNG textures only, no skins,
no morph targets, no sparse accessors and no mesh-compression extensions.
A GLB that cooks without warnings can still be unusable (a skinned character
cooks as a static bind pose), so this report lists the features each file
actually uses.

Usage:
    python3 tools/fab_report.py                 # all assets
    python3 tools/fab_report.py --only cell     # key substring
    python3 tools/fab_report.py --markdown      # markdown table
    python3 tools/fab_report.py --problems      # only files ATLAS cannot use
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FAB = ROOT / "assets" / "fab"

GLB_MAGIC = 0x46546C67
JSON_CHUNK = 0x4E4F534A

# Extensions that change geometry/material data in a way the importer does
# not understand. KHR_texture_transform and similar are only noted.
HARD_UNSUPPORTED = {
    "KHR_draco_mesh_compression",
    "EXT_meshopt_compression",
    "KHR_mesh_quantization",
    "KHR_texture_basisu",
    "EXT_texture_webp",
    "EXT_texture_avif",
    "KHR_materials_variants",
}
SOFT_UNSUPPORTED = {
    "KHR_texture_transform",
    "KHR_materials_unlit",  # supported, listed for visibility
}


@dataclass
class GlbInfo:
    path: Path
    size: int
    meshes: int = 0
    primitives: int = 0
    vertices: int = 0
    triangles: int = 0
    materials: int = 0
    images: int = 0
    non_png: int = 0
    mime_types: set[str] = field(default_factory=set)
    skins: int = 0
    animations: int = 0
    morph_targets: int = 0
    sparse: int = 0
    extensions: set[str] = field(default_factory=set)
    error: str | None = None


def parse_glb(path: Path) -> GlbInfo:
    info = GlbInfo(path=path, size=path.stat().st_size)
    raw = path.read_bytes()
    if len(raw) < 12:
        info.error = "too short"
        return info
    magic, version, length = struct.unpack_from("<III", raw, 0)
    if magic != GLB_MAGIC or version != 2:
        info.error = "not a GLB v2"
        return info
    doc = None
    offset = 12
    while offset < min(length, len(raw)):
        chunk_len, chunk_type = struct.unpack_from("<II", raw, offset)
        offset += 8
        chunk = raw[offset : offset + chunk_len]
        offset += chunk_len
        if chunk_type == JSON_CHUNK:
            doc = json.loads(chunk)
            break
    if doc is None:
        info.error = "missing JSON"
        return info

    info.extensions = set(doc.get("extensionsUsed") or [])
    info.meshes = len(doc.get("meshes") or [])
    info.materials = len(doc.get("materials") or [])
    info.skins = len(doc.get("skins") or [])
    info.animations = len(doc.get("animations") or [])
    info.images = len(doc.get("images") or [])
    accessors = doc.get("accessors") or []

    for image in doc.get("images") or []:
        mime = image.get("mimeType")
        if mime:
            info.mime_types.add(mime)
            if mime != "image/png":
                info.non_png += 1
        else:
            info.mime_types.add("external")

    for mesh in doc.get("meshes") or []:
        for prim in mesh.get("primitives") or []:
            info.primitives += 1
            attrs = prim.get("attributes") or {}
            pos = attrs.get("POSITION")
            if pos is not None and pos < len(accessors):
                info.vertices += accessors[pos].get("count") or 0
            idx = prim.get("indices")
            if idx is not None and idx < len(accessors):
                info.triangles += (accessors[idx].get("count") or 0) // 3
            else:
                mode = prim.get("mode", 4)
                if mode == 4 and pos is not None and pos < len(accessors):
                    info.triangles += (accessors[pos].get("count") or 0) // 3
            if prim.get("targets"):
                info.morph_targets += len(prim["targets"])

    for accessor in accessors:
        if accessor.get("sparse"):
            info.sparse += 1

    return info


def atlas_issues(info: GlbInfo) -> list[str]:
    issues: list[str] = []
    if info.error:
        issues.append(info.error)
        return issues
    if info.non_png:
        issues.append(f"{info.non_png} non-PNG texture(s)")
    bad_ext = info.extensions & HARD_UNSUPPORTED
    if bad_ext:
        issues.append("ext " + ",".join(sorted(bad_ext)))
    if info.skins:
        issues.append(f"{info.skins} skin(s) ignored")
    if info.morph_targets:
        issues.append(f"{info.morph_targets} morph target(s) ignored")
    if info.sparse:
        issues.append(f"{info.sparse} sparse accessor(s)")
    return issues


def scan(only: str | None) -> tuple[dict[str, list[GlbInfo]], list[str]]:
    assets: dict[str, list[GlbInfo]] = {}
    for glb in sorted(FAB.rglob("*.glb")):
        # macOS resource forks (`._name.glb`) are AppleDouble files, not GLB.
        if glb.name.startswith("._"):
            continue
        rel = glb.relative_to(FAB)
        key = rel.parts[0]
        if only and only.lower() not in key.lower():
            continue
        assets.setdefault(key, []).append(parse_glb(glb))
    missing = [k for k in assets if not (FAB / k / "_fab.json").exists()]
    return assets, missing


def fmt_int(value: int) -> str:
    return f"{value:,}" if value else "-"


def print_text(assets: dict[str, list[GlbInfo]], problems_only: bool) -> None:
    for key, files in assets.items():
        fine = [f for f in files if not atlas_issues(f)]
        print(f"\n## {key}: {len(files)} GLB, {len(fine)} ATLAS-clean")
        for f in files:
            issues = atlas_issues(f)
            if problems_only and not issues:
                continue
            bits = [
                f"{f.vertices:,}v",
                f"{f.triangles:,}t",
                f"{f.materials}m",
            ]
            if f.animations:
                bits.append(f"{f.animations}anim")
            line = f"  {f.path.name:52s} {' '.join(bits):32s} {f.size / 1e6:7.1f}MB"
            if issues:
                line += "  !! " + "; ".join(issues)
            print(line)


def print_markdown(assets: dict[str, list[GlbInfo]]) -> None:
    print("| Asset | GLB | Vertices | Triangles | Textures | Skin | Anims | Status |")
    print("|---|---:|---:|---:|---|---:|---:|---|")
    for key, files in assets.items():
        vertices = sum(f.vertices for f in files)
        triangles = sum(f.triangles for f in files)
        images = sum(f.images for f in files)
        non_png = sum(f.non_png for f in files)
        skins = sum(f.skins for f in files)
        anims = sum(f.animations for f in files)
        problems = sum(1 for f in files if atlas_issues(f))
        state = "OK" if problems == 0 else f"{len(files) - problems}/{len(files)} OK"
        tex = f"{images} (PNG)" if non_png == 0 else f"{images} ({non_png} need converting)"
        print(
            f"| {key} | {len(files)} | {vertices:,} | {triangles:,} | {tex} "
            f"| {skins or '-'} | {anims or '-'} | {state} |"
        )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", help="asset key substring")
    parser.add_argument("--markdown", action="store_true")
    parser.add_argument("--problems", action="store_true", help="only unusable files")
    args = parser.parse_args()

    if not FAB.exists():
        print(f"nothing to scan: {FAB} does not exist", file=sys.stderr)
        return 2

    assets, missing = scan(args.only)
    if not assets:
        print("no GLB files found", file=sys.stderr)
        return 2

    if args.markdown:
        print_markdown(assets)
    else:
        print_text(assets, args.problems)

    total = sum(len(v) for v in assets.values())
    unusable = sum(1 for v in assets.values() for f in v if atlas_issues(f))
    print(f"\n{len(assets)} assets, {total} GLB, {unusable} with ATLAS issues")
    if missing:
        print("no _fab.json: " + ", ".join(missing))
    return 0


if __name__ == "__main__":
    sys.exit(main())
