"""Rebind V7 at the cervical spine and shoulder girdle. No edits to the motion library."""

import math
import shutil
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "assets/custom/block09/v7"
OUT = SOURCE.parent / "v8"
PARTS = ("face", "body", "eye", "hair", "shirt", "pants", "trim", "snaps", "shoes")
HEAD = "mixamorig:Head"
BACK = 0.014
SHOULDER = 0.004


def ramp(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def share_neck_weight(ob, xyz):
    # The base of the neck is anchored to the rib cage. Avoid dragging
    # the trapezius through the yoke when the neck counter-rotates in a jog.
    x, y, z = xyz.T
    rear = (
        ramp((y - 0.059) / 0.043) * ramp((1.535 - z) / 0.052) * (0.57 + 0.32 * ramp((abs(x) - 0.012) / 0.052))
    )
    side = 0.78 * ramp((abs(x) - 0.042) / 0.05) * ramp((1.535 - z) / 0.057)
    neck = ob.vertex_groups["mixamorig:Neck"].index
    spine = ob.vertex_groups["mixamorig:Spine2"].index
    for v, t in zip(ob.data.vertices, np.maximum(rear, side)):
        if t <= 0:
            continue
        weights = {g.group: g.weight for g in v.groups if g.weight > 0}
        if neck not in weights:
            continue
        shift = weights[neck] * t
        weights[neck] -= shift
        weights[spine] = weights.get(spine, 0) + shift
        keep = sorted(weights, key=weights.get, reverse=True)[:4]
        total = sum(weights[k] for k in keep)
        for k, value in weights.items():
            group = ob.vertex_groups[k]
            if k in keep:
                group.add([v.index], value / total, "REPLACE")
            else:
                group.remove([v.index])


def shape(ob):
    """Same continuous displacement on the body and neckline, including split UV vertices."""
    m = ob.data
    xyz = np.empty((len(m.vertices), 3), np.float32)
    m.vertices.foreach_get("co", xyz.ravel())
    x, y, z = xyz.copy().T
    a = abs(x)
    if ob.name in ("eye", "hair"):
        xyz[:, 1] += BACK
    else:
        # Recover the rear cervical contour without moving the sternum or forearms.
        skull = ramp((z - 1.438) / 0.088)
        nape = ramp((y - 0.05) / 0.06) * ramp((z - 1.385) / 0.11)
        center = 1 - ramp((a - 0.092) / 0.09)
        delta = BACK * center * (skull + 0.27 * nape * (1 - skull))
        # Move the shoulder socket forward with the clavicle and slope the
        # yoke up toward the neck. All offsets vanish before the elbow.
        shoulder = ramp((a - 0.098) / 0.072) * ramp((0.321 - a) / 0.103) * ramp((z - 1.24) / 0.14)
        trap = np.exp(-(((a - 0.117) / 0.066) ** 2)) * ramp((z - 1.39) / 0.087) * (1 - ramp((z - 1.48) / 0.041))
        xyz[:, 1] += delta - SHOULDER * shoulder
        xyz[:, 2] += 0.006 * trap
        if ob.name in ("face", "Atlas • full body"):
            share_neck_weight(ob, xyz)
            xyz[:, 0] += x * 0.034 * ramp((z - 1.39) / 0.078) * (1 - ramp((z - 1.465) / 0.05))
        if ob.name in ("shirt", "trim"):
            # Add room on the upper yoke rather than widening the V at the chest.
            side = (
                ramp((z - 1.411) / 0.07)
                * ramp((a - 0.04) / 0.05)
                * (1 - ramp((a - 0.099) / 0.06))
                * (1 - ramp((y - 0.052) / 0.052))
            )
            back = ramp((y - 0.079) / 0.048) * ramp((z - 1.408) / 0.065) * (1 - ramp((a - 0.075) / 0.073))
            xyz[:, 0] += 0.002 * np.sign(x) * side
            xyz[:, 1] += 0.004 * back - 0.003 * side
            xyz[:, 2] += 0.006 * side + 0.004 * back
    m.vertices.foreach_set("co", xyz.ravel())
    m.update()
    return xyz


def rebind(rig):
    rig.data.pose_position = "REST"
    bpy.context.view_layer.update()
    bpy.ops.object.select_all(action="DESELECT")
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
    groom = {o: o.matrix_world.copy() for o in bpy.data.objects if o.type == "CURVES" and o.parent == rig}
    bpy.ops.object.mode_set(mode="EDIT")
    bones = rig.data.edit_bones
    # ATLAS aligns each parent to its first mapped child. Translate the
    # two ends together so that the neck's rest direction stays consistent.
    bones["mixamorig:Neck"].translate(Vector((0, 0.004, 0)))
    bones[HEAD].translate(Vector((0, 0.004, 0)))
    bones["mixamorig:Spine2"].tail = bones["mixamorig:Neck"].head
    for side in ("Left", "Right"):
        clav = bones["mixamorig:" + side + "Shoulder"]
        clav.translate(Vector((0, -SHOULDER, 0)))
        bones["mixamorig:" + side + "Arm"].head = clav.tail
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.context.view_layer.update()
    for ob, mat in groom.items():
        ob.matrix_world = Matrix.Translation((0, BACK if ob.parent_bone == HEAD else 0, 0)) @ mat
    bpy.context.view_layer.update()


def sit(rig):
    """Open the upper torso in the seated study. Recover the two wrist targets analytically."""
    rig.data.pose_position = "POSE"
    update = bpy.context.view_layer.update
    update()

    def bone(key):
        return rig.pose.bones["mixamorig:" + key]

    def rotate(b, rotation):
        b.matrix = Matrix.Translation(b.head) @ rotation @ Matrix.Translation(-b.head) @ b.matrix
        update()

    def aim(b, goal):
        rot = (b.tail - b.head).rotation_difference(goal - b.head)
        rotate(b, rot.to_matrix().to_4x4())

    hands = {s: bone(s + "Hand").matrix.copy() for s in ("Left", "Right")}
    for key, deg in [("Spine", -3), ("Spine1", -5), ("Neck", 5), ("Head", 3)]:
        rotate(bone(key), Matrix.Rotation(math.radians(deg), 4, "X"))
    for side, target in hands.items():
        arm, fore = bone(side + "Arm"), bone(side + "ForeArm")
        origin = arm.head.copy()
        ray = target.translation - origin
        direction = ray.normalized()
        d = min(ray.length, arm.length + fore.length - 0.0001)
        pole = fore.head - origin
        pole = (pole - direction * direction.dot(pole)).normalized()
        along = (d * d + arm.length**2 - fore.length**2) / (2 * d)
        elbow = origin + direction * along + pole * math.sqrt(max(0, arm.length**2 - along**2))
        aim(arm, elbow)
        aim(fore, origin + direction * d)
        hand = bone(side + "Hand")
        location = hand.head.copy()
        print(side, "wrist error mm", 1000 * (target.translation - location).length, flush=True)
        target.translation = location
        hand.matrix = target
        update()


def run(game):
    OUT.mkdir(exist_ok=True)
    if game:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=str(SOURCE / "hero.glb"), disable_bone_shape=True)
    else:
        bpy.ops.wm.open_mainfile(filepath=str(SOURCE / "Block09_Inmate_v7.blend"), load_ui=False)
    objects = bpy.data.objects
    rig = objects["Block09_Rig"]
    rebind(rig)
    for name in PARTS:
        if name in objects and name not in ("shoes", "pants"):
            shape(objects[name])
    if game:
        for f in SOURCE.glob("*.png"):
            shutil.copyfile(f, OUT / f.name)
        bpy.ops.object.select_all(action="DESELECT")
        for name in PARTS:
            objects[name].select_set(True)
        rig.select_set(True)
        bpy.ops.export_scene.gltf(
            filepath=str(OUT / "hero.glb"),
            export_format="GLB",
            use_selection=True,
            export_materials="NONE",
            export_animations=False,
            export_yup=True,
            export_morph=False,
            export_skins=True,
        )
        return
    data = OUT / "pattern"
    data.mkdir(exist_ok=True)
    shutil.copyfile(SOURCE / "pattern" / "panels.npz", data / "panels.npz")
    v = shape(objects["Atlas • full body"])
    form = objects["Atlas • full body"]
    joints = np.zeros((len(v), 4), dtype=int)
    weights = np.zeros_like(joints, dtype=float)
    for vertex in form.data.vertices:
        for k, g in enumerate(vertex.groups):
            joints[vertex.index, k] = g.group
            weights[vertex.index, k] = g.weight
    np.savez_compressed(data / "bind.npz", j=joints, w=weights, names=form.vertex_groups.keys())
    np.savez_compressed(data / "form.npz", v=v.astype(float), f=np.load(SOURCE / "pattern/form.npz")["f"])
    np.save(data / "tailored.npy", np.array([p.co[:] for p in objects["shirt"].data.vertices]))
    sit(rig)
    scene = bpy.context.scene
    scene.camera = objects["Block 09 • seated"]
    scene.render.filepath = str(ROOT / "arts/renders/Block09_Uniform_v8.png")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.data.texts.new("V8 • Posture").write(
        "Derived from V7. See tools/blender/wardrobe/posture.py. The seated camera uses a more upright thoracic spine. Motion clips remain external."
    )
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "Block09_Inmate_v8.blend"), compress=True)
    if "preview" in sys.argv:
        scene.render.resolution_percentage = 56
        scene.cycles.samples = 4
        scene.render.filepath = str(Path(sys.argv[-1]).resolve())
    if "source" not in sys.argv:
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    run("game" in sys.argv)
