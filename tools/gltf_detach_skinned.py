#!/usr/bin/env python3
"""Move skinned mesh nodes to the scene root with an identity transform.

The glTF 2.0 spec says a skinned mesh node's own transform is ignored for
skinning: the vertices are driven by joint global transforms times inverse
bind matrices. Blender therefore attaches skinned mesh nodes to the armature
object node. A viewer that does not implement skinning yet (such as ATLAS's
current bind-pose renderer) still applies that node transform and draws the
mesh rotated or displaced.

Detaching the skinned mesh nodes to the scene root with no transform is
spec-equivalent for skinning engines and makes the static bind pose render
correctly too.

Usage:
    python3 tools/gltf_detach_skinned.py model.glb [-o out.glb]
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from pathlib import Path

JSON_CHUNK = 0x4E4F534A
BIN_CHUNK = 0x004E4942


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


def detach(doc: dict) -> list[int]:
    nodes = doc.get("nodes", [])
    moved: list[int] = []
    for i, node in enumerate(nodes):
        if "mesh" not in node or "skin" not in node:
            continue
        for key in ("translation", "rotation", "scale", "matrix"):
            node.pop(key, None)
        moved.append(i)
    if not moved:
        return moved
    moved_set = set(moved)
    for parent in nodes:
        children = parent.get("children")
        if children:
            parent["children"] = [c for c in children if c not in moved_set]
            if not parent["children"]:
                parent.pop("children")
    for scene in doc.get("scenes", []):
        roots = scene.setdefault("nodes", [])
        for i in moved:
            if i not in roots:
                roots.append(i)
    return moved


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("-o", "--output", type=Path, help="output GLB (default: overwrite input)")
    args = parser.parse_args()

    if args.input.suffix.lower() != ".glb":
        print("only .glb is supported", file=sys.stderr)
        return 2
    doc, binary = read_glb(args.input)
    moved = detach(doc)
    out = args.output or args.input
    write_glb(out, doc, binary)
    print(f"detached {len(moved)} skinned mesh node(s) in {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
