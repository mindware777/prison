#!/usr/bin/env python3
"""Uniformly rescale a binary glTF (GLB) in place.

Useful for FBX-derived models: FBX files are usually in centimetres, while
glTF requires metres. This scales all spatial data together so the skeleton,
mesh, inverse bind matrices and animation translations stay consistent:

- mesh POSITION accessors (and their min/max)
- node translations (and the translation part of node matrices)
- animation translation sampler outputs
- inverse bind matrix translations

Rotations and scale factors are left alone (only lengths change).

Usage:
    python3 tools/gltf_scale.py model.glb --scale 0.01
    python3 tools/gltf_scale.py model.glb --scale 0.01 -o model_m.glb
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from pathlib import Path

JSON_CHUNK = 0x4E4F534A
BIN_CHUNK = 0x004E4942
FLOAT = 5126


def read_glb(path: Path) -> tuple[dict, bytes]:
    data = path.read_bytes()
    if data[:4] != b"glTF":
        raise SystemExit(f"{path}: not a GLB file")
    version, total = struct.unpack_from("<II", data, 4)
    if version != 2:
        raise SystemExit(f"{path}: glTF version {version}, expected 2")
    offset = 12
    doc = None
    binary = b""
    while offset < total:
        length, kind = struct.unpack_from("<II", data, offset)
        offset += 8
        chunk = data[offset : offset + length]
        offset += length
        if kind == JSON_CHUNK:
            doc = json.loads(chunk)
        elif kind == BIN_CHUNK:
            binary = chunk
    if doc is None:
        raise SystemExit(f"{path}: missing JSON chunk")
    return doc, binary


def write_glb(path: Path, doc: dict, binary: bytes) -> None:
    payload = json.dumps(doc, separators=(",", ":")).encode("utf-8")
    payload += b" " * ((4 - len(payload) % 4) % 4)
    binary = binary + b"\x00" * ((4 - len(binary) % 4) % 4)
    total = 12 + 8 + len(payload) + 8 + len(binary)
    with path.open("wb") as fh:
        fh.write(struct.pack("<4sII", b"glTF", 2, total))
        fh.write(struct.pack("<II", len(payload), JSON_CHUNK))
        fh.write(payload)
        fh.write(struct.pack("<II", len(binary), BIN_CHUNK))
        fh.write(binary)


def accessor_floats(doc: dict, binary: bytearray, index: int, width: int) -> tuple[int, int, int]:
    """Return (absolute offset, element count, stride) for a float accessor."""
    acc = doc["accessors"][index]
    if acc.get("componentType") != FLOAT:
        raise SystemExit(f"accessor {index}: only float data is supported")
    comps = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}.get(acc["type"])
    if comps is None or comps != width:
        raise SystemExit(f"accessor {index}: expected width {width}, got {acc['type']}")
    view = doc["bufferViews"][acc["bufferView"]]
    base = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = view.get("byteStride") or width * 4
    return base, acc["count"], stride


def scale_accessor(doc: dict, binary: bytearray, index: int, width: int, scale: float, used: set[int]) -> None:
    if index in used:
        return
    used.add(index)
    base, count, stride = accessor_floats(doc, binary, index, width)
    for i in range(count):
        at = base + i * stride
        for c in range(width):
            value = struct.unpack_from("<f", binary, at + c * 4)[0]
            struct.pack_into("<f", binary, at + c * 4, value * scale)
    acc = doc["accessors"][index]
    if "min" in acc and width == 3:
        acc["min"] = [v * scale for v in acc["min"]]
    if "max" in acc and width == 3:
        acc["max"] = [v * scale for v in acc["max"]]


def scale_document(doc: dict, binary: bytearray, scale: float) -> None:
    used: set[int] = set()

    for mesh in doc.get("meshes", []):
        for prim in mesh.get("primitives", []):
            pos = prim.get("attributes", {}).get("POSITION")
            if pos is not None:
                scale_accessor(doc, binary, pos, 3, scale, used)

    for node in doc.get("nodes", []):
        if "translation" in node:
            node["translation"] = [v * scale for v in node["translation"]]
        if "matrix" in node:
            matrix = node["matrix"]
            # column-major 4x4: translation lives in entries 12..14
            for k in (12, 13, 14):
                matrix[k] *= scale

    for anim in doc.get("animations", []):
        for channel in anim.get("channels", []):
            target = channel.get("target", {})
            if target.get("path") != "translation":
                continue
            sampler = anim["samplers"][channel["sampler"]]
            out = sampler.get("output")
            if out is not None:
                scale_accessor(doc, binary, out, 3, scale, used)

    for skin in doc.get("skins", []):
        ibm = skin.get("inverseBindMatrices")
        if ibm is None:
            continue
        if ibm in used:
            continue
        used.add(ibm)
        base, count, stride = accessor_floats(doc, binary, ibm, 16)
        for i in range(count):
            at = base + i * stride
            # Keep the rotation/scale block; scale only the translation.
            for k in (12, 13, 14):
                value = struct.unpack_from("<f", binary, at + k * 4)[0]
                struct.pack_into("<f", binary, at + k * 4, value * scale)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("--scale", type=float, required=True, help="multiplier, e.g. 0.01 for cm -> m")
    parser.add_argument("-o", "--output", type=Path, help="output GLB (default: overwrite input)")
    args = parser.parse_args()

    if args.input.suffix.lower() != ".glb":
        print("only .glb is supported", file=sys.stderr)
        return 2
    doc, binary = read_glb(args.input)
    binary = bytearray(binary)
    scale_document(doc, binary, args.scale)
    out = args.output or args.input
    write_glb(out, doc, bytes(binary))
    print(f"scaled {args.input} by {args.scale} -> {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
