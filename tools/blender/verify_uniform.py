"""Reopen the V6, V7 or V8 scene and its GLB separately. Run via Blender in background mode."""

import math
import sys
from pathlib import Path

import bpy
import numpy as np

VERSION = next((v for v in ("v7", "v8") if v in sys.argv), "v6")
BASE = Path(__file__).resolve().parents[2] / "assets/custom/block09" / VERSION
PARTS = {"body", "eye", "face", "hair", "shirt", "trim", "snaps", "pants", "shoes"}
PBR = {"body", "face", "pants", "shirt", "trim"}
HEM = {f"Hem.{i:02d}" for i in range(12)}


def check_textures():
    for part in PBR | {"hair", "eye"}:
        sizes = set()
        for suffix in ("color", "normal", "orm") if part in PBR else ("color",):
            filename = BASE / f"{part}_{suffix}.png"
            image = bpy.data.images.load(str(filename))
            sizes.add(tuple(image.size))
            assert min(image.size) >= 512, filename
            if part == "hair":
                assert image.depth == 32, "Hair texture has lost its alpha channel"
        assert len(sizes) == 1, (part, sizes)


def check_seated_pose():
    """Catch isolated long spikes hidden by the rest pose."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    for name in ("body", "shirt"):
        obj = bpy.data.objects[name]
        rest = obj.data.vertices
        posed = obj.evaluated_get(depsgraph).data.vertices
        ratios = []
        for edge in obj.data.edges:
            i, j = edge.vertices
            if name == "body" and abs(rest[i].co.x) < 0.54:
                continue
            if name == "shirt" and max(rest[i].co.z, rest[j].co.z) > 1.14:
                continue
            initial = (rest[i].co - rest[j].co).length
            if initial > 1e-5:
                ratios.append((posed[i].co - posed[j].co).length / initial)
        peak = max(ratios)
        print(f"Pose | {name} peak edge length ratio {peak:.3f}", flush=True)
        if name == "body":
            assert peak < 3, "Check for cross-finger skin weights"


def check_source():
    bpy.ops.wm.open_mainfile(filepath=str(BASE / f"Block09_Inmate_{VERSION}.blend"), load_ui=False)
    files = [im for im in bpy.data.images if im.users and im.source == "FILE"]
    missing = [im.name for im in files if not im.packed_file]
    assert files and not missing, missing
    rig = bpy.data.objects["Block09_Rig"]
    assert HEM.issubset(rig.data.bones.keys())
    assert {"Block 09 • seated", "Fold • cotton"}.issubset(bpy.data.objects.keys())
    curves = [o for o in bpy.context.scene.objects if o.type == "CURVES"]
    assert len(curves) == 6 and all(o.parent == rig and o.parent_type == "BONE" for o in curves)
    if VERSION != "v6":
        form = bpy.data.objects["Atlas • full body"]
        assert len(form.data.vertices) == 10582 and form.find_armature() == rig
        assert form.hide_render and form.data.uv_layers.active
        assert all(abs(sum(g.weight for g in v.groups) - 1) < 1e-4 for v in form.data.vertices)
        with np.load(BASE / "pattern/panels.npz") as panels:
            assert len(bpy.data.objects["shirt"].data.polygons) == len(panels["f"])
    check_seated_pose()
    print(f"Scene | {len(files)} packed textures, {len(curves)} curve groups", flush=True)


def check_export():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(BASE / "hero.glb"), disable_bone_shape=True)
    meshes = {o.name: o for o in bpy.context.scene.objects if o.type == "MESH"}
    assert meshes.keys() == PARTS, list(meshes)
    rigs = [o for o in bpy.context.scene.objects if o.type == "ARMATURE"]
    assert len(rigs) == 1
    bones = set(rigs[0].data.bones.keys())
    assert HEM.issubset(bones)
    weighted = set()
    shoe_joints = set()
    counts = {"shirt": 0, "snaps": 0, "trim": 0}
    for part, ob in meshes.items():
        assert ob.find_armature() == rigs[0], part
        assert ob.data.polygons and not ob.data.validate(verbose=True), part
        if part in PBR | {"eye", "hair"}:
            assert ob.data.uv_layers.active, part
        groups = [g.name for g in ob.vertex_groups]
        for v in ob.data.vertices:
            influences = [g for g in v.groups if g.weight > 0]
            assert 1 <= len(influences) <= 4, (part, v.index)
            assert all(math.isfinite(x) for x in v.co), (part, v.index)
            assert abs(sum(g.weight for g in influences) - 1) < 1e-4, (part, v.index)
            names = {groups[g.group] for g in influences}
            assert names.issubset(bones), names - bones
            if part == "pants" and v.co.z >= 0.988:
                assert names == {"mixamorig:Hips"}, ("Loose waistband", v.index, names)
            if part == "shoes":
                shoe_joints.update(names)
            if part in counts:
                assert not any(name.endswith("UpLeg") for name in names), (part, v.index)
            if names & HEM:
                # The hem includes the bottom snap and the part of the
                # placket stitched over the moving region of the shirt.
                assert part in counts and v.co.z < 1.09, (part, v.index, v.co.z)
                if part == "shirt":
                    weighted.update(names & HEM)
                counts[part] += 1
        print(f"{part} | {len(ob.data.vertices)} vertices", flush=True)
    assert weighted == HEM and counts["shirt"] and counts["trim"], HEM - weighted
    # V7 has only two snaps, both high on the chest.
    assert (counts["snaps"] > 0) == (VERSION == "v6")
    expected = {
        "mixamorig:" + side + joint for side in ("Left", "Right") for joint in ("Foot", "ToeBase", "Leg")
    }
    assert shoe_joints == expected, shoe_joints
    assert max(v.co.z for v in meshes["pants"].data.vertices) > 1.04, "Check waistband overlap"
    check_textures()
    print(f"GLB | {len(meshes)} parts, {len(weighted)} hem joints influence {counts}", flush=True)


check_source()
check_export()
