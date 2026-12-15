#!/usr/bin/env python3
"""Rewrite non-PNG images inside GLB files as PNG.

ATLAS's glTF importer only decodes PNG (``crates/atlas-asset/src/png.rs``), while
many Fab assets embed JPEG or WebP base-colour textures. This tool appends a
PNG copy of each non-PNG image to the GLB binary chunk, points the image at the
new bufferView, and leaves the original geometry/accessors untouched.

Usage:
    python3 tools/glb_png.py --check assets/fab/free_prison_cell_sampler
    python3 tools/glb_png.py --in-place assets/fab/free_prison_cell_sampler
    python3 tools/glb_png.py input.glb output.glb
    python3 tools/glb_png.py assets/fab assets/fab_png
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import shutil
import struct
import sys
from io import BytesIO
from pathlib import Path

from PIL import Image

GLB_MAGIC = 0x46546C67
JSON_CHUNK = 0x4E4F534A
BIN_CHUNK = 0x004E4942
PNG_MIME = "image/png"


def parse_glb(data: bytes) -> tuple[dict, bytearray]:
    magic, version, length = struct.unpack_from("<III", data, 0)
    if magic != GLB_MAGIC or version != 2:
        raise ValueError("not a glTF 2.0 binary")
    offset = 12
    doc = None
    binary = bytearray()
    while offset < length:
        chunk_len, chunk_type = struct.unpack_from("<II", data, offset)
        offset += 8
        chunk = data[offset : offset + chunk_len]
        offset += chunk_len
        if chunk_type == JSON_CHUNK:
            doc = json.loads(chunk)
        elif chunk_type == BIN_CHUNK:
            binary = bytearray(chunk)
    if doc is None:
        raise ValueError("missing JSON chunk")
    return doc, binary


def encode_png(payload: bytes) -> bytes:
    with Image.open(BytesIO(payload)) as image:
        if image.mode not in ("RGB", "RGBA", "L", "LA"):
            has_alpha = "A" in image.getbands() or image.mode in ("P", "LA")
            image = image.convert("RGBA" if has_alpha else "RGB")
        out = BytesIO()
        image.save(out, format="PNG", optimize=True)
        return out.getvalue()


def pad4(data: bytearray, fill: int = 0) -> None:
    while len(data) % 4:
        data.append(fill)


def convert(path: Path, dest: Path | None, in_place: bool) -> tuple[int, int]:
    """Convert one GLB. Returns (converted_images, total_images)."""
    raw = path.read_bytes()
    doc, binary = parse_glb(raw)
    images = doc.get("images") or []
    total = len(images)
    converted = 0

    buffers = doc.get("buffers") or []
    if images and (not buffers or buffers[0].get("uri")):
        raise ValueError("GLB with external buffers is not supported")

    for image in images:
        mime = (image.get("mimeType") or "").lower()
        if mime == PNG_MIME:
            continue

        if "bufferView" in image:
            view = doc["bufferViews"][image["bufferView"]]
            start = view.get("byteOffset", 0)
            payload = bytes(binary[start : start + view["byteLength"]])
            png = encode_png(payload)
            pad4(binary)
            offset = len(binary)
            binary.extend(png)
            pad4(binary)
            doc["bufferViews"].append(
                {"buffer": 0, "byteOffset": offset, "byteLength": len(png)}
            )
            image["bufferView"] = len(doc["bufferViews"]) - 1
            image["mimeType"] = PNG_MIME
            converted += 1
            continue

        uri = image.get("uri") or ""
        if uri.startswith("data:"):
            header, _, encoded = uri.partition(",")
            payload = base64.b64decode(encoded)
            png = encode_png(payload)
            image["uri"] = "data:image/png;base64," + base64.b64encode(png).decode("ascii")
            image["mimeType"] = PNG_MIME
            converted += 1
            continue

        print(f"  skip external image {uri!r} in {path}")

    if converted == 0:
        if dest and not in_place and dest.resolve() != path.resolve():
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, dest)
        return 0, total

    buffers[0]["byteLength"] = len(binary)
    doc["buffers"] = buffers

    json_bytes = json.dumps(doc, separators=(",", ":")).encode("utf-8")
    while len(json_bytes) % 4:
        json_bytes += b" "
    pad4(binary)

    total_len = 12 + 8 + len(json_bytes) + 8 + len(binary)
    out = bytearray()
    out += struct.pack("<III", GLB_MAGIC, 2, total_len)
    out += struct.pack("<II", len(json_bytes), JSON_CHUNK)
    out += json_bytes
    out += struct.pack("<II", len(binary), BIN_CHUNK)
    out += binary

    target = path if in_place else (dest or path.with_name(path.stem + ".png.glb"))
    target.parent.mkdir(parents=True, exist_ok=True)
    tmp = target.with_name(target.name + ".tmp")
    tmp.write_bytes(out)
    os.replace(tmp, target)
    return converted, total


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", nargs="?", type=Path)
    parser.add_argument("--in-place", action="store_true")
    parser.add_argument("--check", action="store_true", help="only report image types")
    args = parser.parse_args()

    if not args.input.exists():
        print(f"not found: {args.input}", file=sys.stderr)
        return 2

    files = [args.input] if args.input.is_file() else sorted(args.input.rglob("*.glb"))
    if not files:
        print("no .glb files", file=sys.stderr)
        return 2

    failures = 0
    for path in files:
        rel = path.name if args.input.is_file() else path.relative_to(args.input)
        dest = None
        if args.output and not args.in_place:
            dest = args.output / rel if args.input.is_dir() else args.output
        try:
            if args.check:
                doc, _ = parse_glb(path.read_bytes())
                images = doc.get("images") or []
                mimes = sorted({(i.get("mimeType") or "?") for i in images})
                print(f"{rel}: {len(images)} images {mimes}")
                continue
            converted, total = convert(path, dest, args.in_place)
            if converted:
                print(f"{rel}: {converted}/{total} images -> PNG")
            else:
                print(f"{rel}: already PNG ({total})")
        except Exception as exc:  # noqa: BLE001
            failures += 1
            print(f"FAIL {rel}: {exc}", file=sys.stderr)

    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
