"""Block 09 • build a clothed, skinned character from the CC0 Vitruvian base.
Run hero_maps.py first. See README.md for export, portrait and review commands.
"""

import math
import random
import sys
from math import cos, exp, pi, sin, tau
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "assets/characters/VitruvianGodot/godot_project"
OUT = ROOT / "assets/custom/block09"
QA = Path("/tmp/b09hero")
QA.mkdir(exist_ok=True)
stage = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else "review"
assert stage in ("review", "portrait", "game", "final")
game = stage == "game"
R = random.Random(42873)
rand = R.uniform
prefix = "mixamorig:"
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
for name in ("body", "head"):
    bpy.ops.import_scene.gltf(filepath=str(SRC / f"vitruvian_{name}.glb"))
rig = bpy.data.objects["mixamo_vitruvian"]
rig.animation_data_clear()
rig.data.pose_position = "REST"
for bone in rig.pose.bones:
    bone.custom_shape = None
    bone.matrix_basis.identity()
body, head, shirt, pants = [bpy.data.objects[n] for n in ("cm_vitruvian", "cm_vitruvian.001", "Shirt", "Pants")]
for ob in list(scene.objects):
    if ob not in [rig, body, head, shirt, pants]:
        bpy.data.objects.remove(ob, do_unlink=True)
rig.name = "Block09_Rig"
rig.show_in_front = True
rig.data.display_type = "STICK"
parts = []


def ease(x):
    x = max(0, min(1, x))
    return x * x * (3 - 2 * x)


def gauss(x):
    return exp(-x * x)


def sign(x):
    return -1 if x < 0 else 1


def surface(name, base=(1, 1, 1), rough=0.65, pbr=False):
    m = bpy.data.materials.new("09." + name)
    m.use_nodes = True
    tree = m.node_tree
    bs = tree.nodes["Principled BSDF"]
    bs.inputs["Base Color"].default_value = (*base, 1)
    bs.inputs["Roughness"].default_value = rough
    if name in ("body", "face"):
        bs.inputs["Subsurface Weight"].default_value = 0.075
        bs.inputs["Subsurface Scale"].default_value = 0.004
    if name in ("shirt", "pants"):
        bs.inputs["Sheen Weight"].default_value = 0.13
    if name == "trim":
        twill = tree.nodes.new("ShaderNodeTexNoise")
        twill.inputs["Scale"].default_value = 206
        bump = tree.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.29
        bump.inputs["Distance"].default_value = 0.0006
        tree.links.new(twill.outputs["Fac"], bump.inputs["Height"])
        tree.links.new(bump.outputs["Normal"], bs.inputs["Normal"])
    if name == "hair":
        bs.inputs["Anisotropic"].default_value = 0.13
        bs.inputs["Specular IOR Level"].default_value = 0.245
    if pbr or name == "eye":
        for i, k in enumerate(["color", "normal", "orm"] if pbr else ["color"]):
            n = tree.nodes.new("ShaderNodeTexImage")
            n.image = bpy.data.images.load(str(OUT / f"{name}_{k}.png"), check_existing=True)
            n.location = (-890, 330 - i * 340)
            if i:
                n.image.colorspace_settings.name = "Non-Color"
            if i == 0:
                tree.links.new(n.outputs[0], bs.inputs["Base Color"])
            elif i == 1:
                nm = tree.nodes.new("ShaderNodeNormalMap")
                nm.location = (-480, 0)
                nm.inputs["Strength"].default_value = 0.7
                tree.links.new(n.outputs[0], nm.inputs[1])
                tree.links.new(nm.outputs[0], bs.inputs["Normal"])
            else:
                sep = tree.nodes.new("ShaderNodeSeparateColor")
                sep.location = (-440, -270)
                tree.links.new(n.outputs[0], sep.inputs[0])
                tree.links.new(sep.outputs[1], bs.inputs["Roughness"])
                tree.links.new(sep.outputs[2], bs.inputs["Metallic"])
    return m


def setup(ob, name, mat):
    ob.name = name
    m = ob.data
    m.materials.clear()
    m.materials.append(mat)
    while m.color_attributes:
        m.color_attributes.remove(m.color_attributes[0])
    while len(m.uv_layers) > 1:
        m.uv_layers.remove(m.uv_layers[-1])
    for p in m.polygons:
        p.use_smooth = True
    ob.parent = rig
    ob.modifiers.clear()
    mod = ob.modifiers.new("Skin", "ARMATURE")
    mod.object = rig
    parts.append(ob)
    return ob


def mesh(name, vs, fs, mat):
    m = bpy.data.meshes.new(name)
    m.from_pydata(vs, [], fs)
    m.update()
    ob = bpy.data.objects.new(name, m)
    scene.collection.objects.link(ob)
    return setup(ob, name, mat)


def assign(ob, i, values):
    groups = ob.vertex_groups
    for bone, w in values.items():
        if w <= 0.00001:
            continue
        g = groups.get(bone) or groups.new(name=bone)
        g.add([i], w, "REPLACE")


def delete_faces(ob, exclude):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if exclude(f)], context="FACES")
    bm.to_mesh(ob.data)
    bm.free()


def spread(x):
    return x + 0.039 * sign(x) * ease(abs(x) / 0.18)


def frame():
    # Widen the rest skeleton together with the garment, including digit roots.
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bones = rig.data.edit_bones
    for b in list(bones):
        if any(s in b.name for s in ("Shoulder", "Arm", "Hand")):
            b.head.x = spread(b.head.x)
            b.tail.x = spread(b.tail.x)
    # These extra joints inherit the pelvis pose. Each controls a short
    # arc of the hem; the gameplay solver supplies a translation only.
    for i in range(12):
        a = tau * i / 12
        b = bones.new(f"Hem.{i:02d}")
        b.parent = bones[prefix + "Hips"]
        b.head = (0.19 * sin(a), 0.05 - 0.143 * cos(a), 0.966)
        b.tail = b.head + Vector((0, 0, 0.032))
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.context.view_layer.update()


def extend_openings(ob, neck):
    # The source was split at the neckline and sleeve ends. Extend the
    # boundary loops beneath the cloth; leave split normals/UVs untouched.
    bm = bmesh.new()
    bm.from_mesh(ob.data)

    def key(v):
        return tuple(round(t, 6) for t in v.co)

    counts = {}
    for e in bm.edges:
        if not e.is_boundary:
            continue
        k = tuple(sorted(key(v) for v in e.verts))
        counts.setdefault(k, []).append(e)
    edges = [
        ee[0]
        for ee in counts.values()
        if len(ee) == 1 and max(v.co.z for v in ee[0].verts) < (1.49 if neck else 1.3)
    ]
    deform = bm.verts.layers.deform.active
    if neck:
        neck_i = ob.vertex_groups[prefix + "Neck"].index
        spine_i = ob.vertex_groups.new(name=prefix + "Spine2").index
    for step in range(4 if neck else 2):
        geom = bmesh.ops.extrude_edge_only(bm, edges=edges)["geom"]
        edges = [e for e in geom if isinstance(e, bmesh.types.BMEdge)]
        for v in geom:
            if not isinstance(v, bmesh.types.BMVert):
                continue
            x, y, z = v.co
            if neck:
                v.co = (x * (1.0 + 0.035 * step), 0.05 + (y - 0.05) * 1.12, z - 0.021)
                v[deform].clear()
                w = 0.25 * (step + 1)
                v[deform][neck_i] = 1 - w
                v[deform][spine_i] = w
            else:
                # Taper the hidden end so it stays inside the rotating sleeve.
                center = Vector((sign(x) * (0.327 - 0.008 * step), 0.074, 1.252 + 0.010 * step))
                v.co = center + 0.52 * (v.co - center) + Vector((-0.008 * sign(x), 0, 0.010))
                v[deform].clear()
                v[deform][ob.vertex_groups[prefix + ("Left" if x > 0 else "Right") + "Arm"].index] = 1
        if neck:
            # Project each new quad into the skin below the jaw on the
            # original face map. Avoid stretching one edge texel downwards.
            uv = bm.loops.layers.uv.active
            for element in geom:
                if isinstance(element, bmesh.types.BMFace):
                    for l in element.loops:
                        x, y, z = l.vert.co
                        l[uv].uv = (0.5 + 2.6 * x, 0.04 + 1.75 * (1.482 - z))
    if neck:
        lower = [v for v in bm.verts if v.co.z < 1.49]
        for _ in range(4):
            bmesh.ops.smooth_vert(bm, verts=lower, factor=0.48, use_axis_x=True, use_axis_y=True, use_axis_z=False)
    bm.to_mesh(ob.data)
    bm.free()
    ob.data.update()


def sculpt():
    # Retain a little tension in the brows and upper eyelids before baking.
    for key, w in [
        ("Eyebrows_Frown_Left", 0.32),
        ("Eyebrows_Frown_Right", 0.25),
        ("Eyes_Squint", 0.34),
        ("Eyes_Closed_Max", 0.115),
        ("Sad", 0.045),
    ]:
        head.data.shape_keys.key_blocks[key].value = w
    shape = head.shape_key_add(name="Rest", from_mix=True)
    coords = [p.co.copy() for p in shape.data]
    head.shape_key_clear()
    for v, p in zip(head.data.vertices, coords):
        v.co = p
    delete_faces(head, lambda f: f.material_index != 0)
    setup(head, "face", surface("face", pbr=True))
    for v in head.data.vertices:
        x, y, z = v.co
        a = abs(x)
        front = ease((0.02 - y) / 0.06)
        jaw = gauss((z - 1.545) / 0.038)
        neck = ease((1.544 - z) / 0.053)
        brow = gauss((z - 1.654) / 0.01) * gauss((a - 0.027) / 0.035) * front
        nose = gauss(a / 0.016) * gauss((z - 1.594) / 0.02) * front
        x *= 1 + 0.13 * jaw + 0.055 * gauss((z - 1.585) / 0.026) + 0.19 * neck + 0.032 * gauss((z - 1.66) / 0.053)
        y += -0.008 * brow - 0.006 * nose - 0.009 * jaw * front + 0.002 * gauss((z - 1.565) / 0.009) * front
        y += (y - 0.042) * 0.14 * neck
        z += -0.011 * gauss((z - 1.529) / 0.025) * front - 0.002 * brow
        v.co = x, y, z
        w = ease((z - 1.486) / 0.043)
        assign(head, v.index, {prefix + "Head": w, prefix + "Neck": 1 - w})
    extend_openings(head, True)
    # Keep exposed skin only. Feet are enclosed by the slip-ons.
    delete_faces(
        body,
        lambda f: (
            f.material_index != 0 or f.calc_center_median().z < 0.50 or abs(f.calc_center_median().x) < 0.197
        ),
    )
    setup(body, "body", surface("body", pbr=True))
    for v in body.data.vertices:
        x, y, z = v.co
        # Increase forearm girth around its own axis, preserving the hands.
        d = abs(x) - 0.317
        t = max(0, min(1, (d * 0.173 + (1.219 - z) * 0.159) / 0.0552))
        a = 0.317 + 0.173 * t
        b = 0.074 - 0.041 * t
        c = 1.219 - 0.159 * t
        # Keep the elbow inside the cuff at full flexion. Taper to the
        # original sleeve axis, then build forearm mass below the elbow.
        along = 0.64 * (abs(x) - 0.317) + 0.768 * (1.219 - z)
        k = 0.235 * (1 - ease((t - 0.6) / 0.38)) * ease((along - 0.004) / 0.062)
        v.co = (spread(x) + sign(x) * (abs(x) - a) * k, y + (y - b) * k, z + (z - c) * k)
        if along < 0.043:
            center = Vector((sign(x) * (0.356 + 0.64 * along), 0.074, 1.219 - 0.768 * along))
            v.co = v.co.lerp(center, 0.21 * ease((0.043 - along) / 0.042))
    extend_openings(body, False)


def eyes():
    vs, fs = [], []
    rows, cols = 20, 36
    for side in (-1, 1):
        offset = len(vs)
        for i in range(rows + 1):
            t = 0.002 + (pi - 0.004) * i / rows
            for j in range(cols):
                a = tau * j / cols
                vs.append(
                    (
                        side * 0.0344 + 0.0146 * sin(t) * cos(a),
                        -0.0463 - 0.0146 * cos(t),
                        1.634 + 0.0146 * sin(t) * sin(a),
                    )
                )
                if i:
                    b = offset + i * cols + j
                    c = offset + i * cols + (j + 1) % cols
                    fs.append((b - cols, b, c, c - cols))
    ob = mesh("eye", vs, fs, surface("eye", rough=0.29))
    uv = ob.data.uv_layers.new()
    for loop in ob.data.loops:
        v = vs[loop.vertex_index]
        uv.data[loop.index].uv = (0.5 + (v[0] - 0.0344 * sign(v[0])) / 0.0292, 0.5 + (v[2] - 1.6346) / 0.0292)
    ob.vertex_groups.new(name=prefix + "Head").add(list(range(len(vs))), 1, "REPLACE")


def uniform():
    setup(shirt, "shirt", surface("shirt", pbr=True))
    for v in shirt.data.vertices:
        x, y, z = v.co
        a = abs(x)
        chest = ease((z - 1.055) / 0.28)
        x += (spread(x) - x) * (0.58 + 0.42 * chest)
        y = 0.05 + (y - 0.05) * (1 + 0.115 * chest)
        front = ease((0.052 - y) / 0.071)
        y -= front * 0.037 * gauss((z - 1.385) / 0.087) * gauss(a / 0.166)
        y += 0.014 * front * gauss((z - 1.265) / 0.06) * gauss((a - 0.083) / 0.048)
        # Long folds radiate from the underarm. Short compression folds at the belt.
        low = gauss((z - 1.073) / 0.099)
        seams = gauss((a - 0.14) / 0.059) * gauss((z - 1.328) / 0.122)
        wave = 0.0052 * sin(98 * z + 15 * x + 1.1 * sin(21 * x)) + 0.0027 * sin(158 * z - 38 * x)
        y += sign(y - 0.05) * (low * wave + seams * 0.0024 * sin(95 * a + 42 * z))
        y += 0.0017 * sin(112 * x + 12 * z) * chest * gauss((z - 1.375) / 0.18)
        z += 0.0064 * low * sin(x * 21 + 1) + 0.003 * sin(x * 37) * gauss((z - 0.97) / 0.046)
        # Ease the bottom of the sleeves over the exposed arms.
        cuff = ease((a - 0.207) / 0.044) * ease((1.343 - z) / 0.07)
        above = (a - 0.317) * 0.768 + (z - 1.219) * 0.64
        x += sign(x) * (0.013 + 0.16 * above) * cuff
        z += (-0.014 + 0.13 * above) * cuff
        y += 0.13 * cuff * (y - 0.074)
        v.co = x, y, z
        if z < 1.065:
            # Replace the lowest band with two neighbouring controls.
            alpha = ease((1.065 - z) / 0.09)
            angle = (math.atan2(x / 0.19, (0.05 - y) / 0.143) % tau) * 12 / tau
            i = int(angle)
            vals = {shirt.vertex_groups[g.group].name: g.weight * (1 - alpha) for g in v.groups}
            vals.update(
                {f"Hem.{i % 12:02d}": alpha * (1 - angle + i), f"Hem.{(i + 1) % 12:02d}": alpha * (angle - i)}
            )
            for g in list(v.groups):
                shirt.vertex_groups[g.group].remove([v.index])
            assign(shirt, v.index, vals)
    shirt.data.update()
    setup(pants, "pants", surface("pants", pbr=True))
    for v in pants.data.vertices:
        x, y, z = v.co
        side = sign(x)
        knee = gauss((z - 0.51) / 0.091)
        shin = gauss((z - 0.208) / 0.086)
        t = ease((0.845 - z) / 0.53)
        wrinkle = 0.0055 * knee * sin(108 * z + 26 * x + sin(16 * y)) + 0.005 * shin * sin(
            136 * z - 32 * x + sin(y * 39)
        )
        r = abs(x) - (0.101 + 0.04 * t)
        x += side * r * (0.32 * t + 0.05 + knee * 0.10)
        y += (y - 0.043) * (0.06 + 0.36 * t) + wrinkle
        z -= 0.046 * ease((0.38 - z) / 0.24)
        v.co = x, y, z
    pants.data.update()


def hair():
    # Sample the actual head triangles. Tapered swept locks keep a readable
    # silhouette without relying on alpha sorting or an engine hair shader.
    vs, fs = [], []
    m = head.data
    m.calc_loop_triangles()

    def lock(p, n, d, length, h, width):
        d = (d - n * d.dot(n)).normalized()
        side = d.cross(n).normalized()
        k = len(vs)
        for i, (t, w) in enumerate(((0, 0.7), (0.36, 1), (0.76, 0.6), (1, 0.025))):
            c = p + n * (h * (0.7 * t + 0.48 * sin(t * pi)) - 0.0014) + d * length * t
            vs.extend([c - side * (width * w), c + n * (width * 0.54 * w), c + side * (width * w)])
            if i:
                j = k + i * 3
                for a, b in ((0, 1), (1, 2), (2, 0)):
                    fs.append((j - 3 + a, j - 3 + b, j + b, j + a))

    for tri in m.loop_triangles:
        verts = [m.vertices[i] for i in tri.vertices]
        if max(v.co.z for v in verts) < 1.515:
            continue
        area = tri.area * (38500 if game else 230000)
        for _ in range(int(area + rand(0, 1))):
            u = math.sqrt(R.random())
            b = rand(0, u)
            w = (1 - u, u - b, b)
            p = sum((v.co * t for v, t in zip(verts, w)), Vector())
            n = sum((v.normal * t for v, t in zip(verts, w)), Vector()).normalized()
            x, y, z = p
            a = abs(x)
            line = (
                1.691
                - 0.039 * ease((a - 0.038) / 0.038)
                - 0.105 * ease((y + 0.012) / 0.103)
                + 0.002 * sin(x * 147)
            )
            if z > line + rand(-0.004, 0.002) and not (a > 0.074 and z < 1.644):
                top = ease((z - 1.653) / 0.071)
                length = (0.008 + 0.033 * top) * rand(0.65, 1.3)
                direction = Vector(
                    (-0.53 * top + rand(-0.28, 0.28), 0.85 + rand(-0.25, 0.3), -1 + 2.1 * top + rand(-0.27, 0.25))
                )
                h = (0.002 + 0.013 * top) * rand(0.5, 1.26)
                lock(p, n, direction, length, h, (0.0043 if game else 0.00145) * rand(0.55, 1.25))
            elif not game and (
                y < -0.005
                and z < 1.545 + 0.067 * ease((a - 0.022) / 0.053)
                and a < 0.082
                and n.y < 0.65
                and z > 1.509
            ):
                lock(
                    p,
                    n,
                    Vector((-0.23 * sign(x), 0.13, -1)),
                    rand(0.002, 0.005),
                    rand(0.001, 0.0024),
                    rand(0.00021, 0.00055),
                )
    ob = mesh("hair", vs, fs, surface("hair", (0.017, 0.009, 0.0055), 0.665))
    ob.vertex_groups.new(name=prefix + "Head").add(list(range(len(vs))), 1, "REPLACE")


def shoes():
    vs, fs = [], []
    owners = []
    for side in (-1, 1):
        start = len(vs)
        # Canvas slip-on with a slightly flared rubber sole.
        for i, (z, width, length, center) in enumerate(
            [
                (-0.009, 0.057, 0.131, -0.032),
                (-0.006, 0.061, 0.137, -0.032),
                (0.008, 0.062, 0.138, -0.032),
                (0.018, 0.062, 0.138, -0.032),
                (0.022, 0.059, 0.134, -0.032),
                (0.028, 0.059, 0.134, -0.032),
                (0.05, 0.057, 0.128, -0.03),
                (0.067, 0.05, 0.085, 0.001),
                (0.093, 0.046, 0.059, 0.028),
                (0.105, 0.042, 0.055, 0.037),
                (0.109, 0.043, 0.055, 0.037),
                (0.115, 0.04, 0.05, 0.04),
                (0.154, 0.04, 0.05, 0.04),
            ]
        ):
            for k in range(40):
                a = k * tau / 40
                vs.append(
                    (
                        0.147 * side + width * sign(cos(a)) * abs(cos(a)) ** 0.82,
                        center + length * sign(sin(a)) * abs(sin(a)) ** 0.81,
                        z,
                    )
                )
                owners.append(prefix + ("Left" if side > 0 else "Right") + "Foot")
                if i:
                    b = start + i * 40 + k
                    c = start + i * 40 + (k + 1) % 40
                    fs.append((b - 40, c - 40, c, b))
        fs.append(tuple(reversed(range(start, start + 40))))
        fs.append(tuple(range(len(vs) - 40, len(vs))))
    ob = mesh("shoes", vs, fs, surface("shoes", (0.024, 0.022, 0.019), 0.68))
    for i, n in enumerate(owners):
        assign(ob, i, {n: 1})


def fitting():
    # Projection onto the dressed rest surface. Interpolate the parent
    # triangle's exact skin weights for each snap and for the placket.
    m = shirt.data
    m.calc_loop_triangles()
    faces = [t.vertices[:] for t in m.loop_triangles]
    tree = BVHTree.FromPolygons([v.co for v in m.vertices], faces, all_triangles=True)

    def pin(x, z, d):
        p, n, idx, _ = tree.ray_cast((x, -0.42, z), (0, 1, 0))
        if p is None:
            raise ValueError((x, z))
        tri = [m.vertices[i] for i in faces[idx]]
        a, b, c = [v.co - p for v in tri]
        areas = [b.cross(c).length, c.cross(a).length, a.cross(b).length]
        weights = {}
        for v, w in zip(tri, areas):
            for g in v.groups:
                name = shirt.vertex_groups[g.group].name
                weights[name] = weights.get(name, 0) + w * g.weight / sum(areas)
        return p + Vector((0, -d, 0)), weights

    vs, ws, fs = [], [], []
    for i in range(72):
        z = 1.014 + 0.438 * i / 71
        for j, x in enumerate((-0.014, -0.012, -0.008, 0.008, 0.012, 0.014)):
            p, w = pin(x, z, [0.00025, 0.003, 0.0034, 0.0034, 0.003, 0.00025][j])
            k = len(vs)
            vs.append(p)
            ws.append(w)
            if i and j:
                fs.append((k - 7, k - 6, k, k - 1))
    for side in (-1, 1):
        # Folded points of the collar.
        start = len(vs)
        for i in range(13):
            t = i / 12
            for j in range(10):
                s = j / 9
                x = side * ((1 - t) * (0.007 + 0.082 * s) + t * (0.043 + 0.042 * s))
                z = (1 - t) * (1.449 + 0.026 * s) + t * (1.378 + 0.07 * s)
                p, w = pin(x, z, 0.004 + 0.018 * sin(pi * s) * (0.7 + 0.3 * t) + 0.004 * t)
                k = len(vs)
                vs.append(p)
                ws.append(w)
                if i and j:
                    f = (k - 11, k - 10, k, k - 1)
                    fs.append(f if side < 0 else tuple(reversed(f)))
    collar = mesh("trim", vs, fs, surface("trim", (0.31, 0.042, 0.009), 0.81))
    for i, v in enumerate(ws):
        assign(collar, i, v)
    vs, ws, fs = [], [], []
    for i in range(6):
        p, w = pin(0.001, 1.065 + i * 0.068, 0.003)
        for j, (r, d) in enumerate(((0.005, 0), (0.005, 0.0017), (0.004, 0.0023), (0.002, 0.0026))):
            start = len(vs)
            for k in range(16):
                a = tau * k / 16
                vs.append(p + Vector((r * cos(a), -d, r * sin(a))))
                ws.append(w)
                b = start + k
                c = start + (k + 1) % 16
                if j:
                    fs.append((b - 16, c - 16, c, b))
        fs.append(tuple(range(start, start + 16)))
    snaps = mesh("snaps", vs, fs, surface("snaps", (0.105, 0.066, 0.04), 0.36))
    for i, v in enumerate(ws):
        assign(snaps, i, v)


def validate():
    # Skin influences must be normalized and bounded before glTF export.
    for ob in parts:
        gs = ob.vertex_groups
        for v in ob.data.vertices:
            groups = sorted(((g.weight, g.group) for g in v.groups if g.weight > 0.00001), reverse=True)[:4]
            if not groups:
                raise ValueError((ob.name, v.index, "unweighted"))
            total = sum(w for w, _ in groups)
            if len(groups) != len(v.groups) or abs(total - 1) > 1e-5:
                for i in [g.group for g in v.groups]:
                    gs[i].remove([v.index])
                for w, i in groups:
                    gs[i].add([v.index], w / total, "REPLACE")
        assert all(g.name in rig.data.bones for g in ob.vertex_groups)
        assert all(
            len(v.groups) <= 4 and abs(sum(g.weight for g in v.groups) - 1) < 1e-4 for v in ob.data.vertices
        )
        print("skin", ob.name, len(ob.data.vertices), flush=True)
    bpy.context.view_layer.update()


def build():
    frame()
    sculpt()
    eyes()
    uniform()
    shoes()
    fitting()
    hair()
    validate()


def shoot():
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 5
    scene.cycles.max_bounces = 3
    scene.cycles.use_denoising = True
    scene.render.resolution_x = 684
    scene.render.resolution_y = 824
    scene.render.resolution_percentage = 100
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.world = bpy.data.worlds.new("Studio")
    scene.world.color = (0.127, 0.142, 0.16)
    for i, (loc, power, color) in enumerate(
        [
            ((-1.3, -1.6, 2.6), 125, (1, 0.84, 0.71)),
            ((1.65, -0.82, 1.6), 56, (0.63, 0.76, 1)),
            ((0.8, 0.9, 2.42), 155, (1, 0.74, 0.48)),
        ]
    ):
        bpy.ops.object.light_add(type="AREA", location=loc)
        l = bpy.context.object
        l.data.energy = power
        l.data.color = color
        l.data.size = 0.95
        l.rotation_euler = (Vector((0, 0, 1.39)) - l.location).to_track_quat("-Z", "Y").to_euler()
    bpy.ops.object.camera_add()
    scene.camera = c = bpy.context.object
    c.data.lens = 63
    for e, target, tag in [
        ((0.59, -0.868, 1.617), (0, 0, 1.49), "upper"),
        ((1.14, -3.14, 1.29), (0, 0, 0.86), "full"),
    ]:
        c.location = e
        c.rotation_euler = (Vector(target) - c.location).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(QA / (tag + ".png"))
        bpy.ops.render.render(write_still=True)


def portrait():
    from mathutils import Matrix, Quaternion

    rig.data.pose_position = "POSE"
    bpy.context.view_layer.update()

    def turn(name, axis, angle):
        b = rig.pose.bones[prefix + name]
        rot = Quaternion(axis, angle)
        b.matrix = Matrix.Translation(b.head) @ rot.to_matrix().to_4x4() @ Matrix.Translation(-b.head) @ b.matrix
        bpy.context.view_layer.update()

    def aim(name, dir):
        b = rig.pose.bones[prefix + name]
        q = (b.tail - b.head).rotation_difference(Vector(dir))
        turn(name, q.axis, q.angle)

    turn("Spine", (1, 0, 0), 0.295)
    turn("Spine1", (1, 0, 0), 0.087)
    turn("Spine2", (0, 0, 1), 0.15)
    turn("Neck", (1, 0, 0), -0.20)
    turn("Neck", (0, 0, 1), 0.168)
    turn("Head", (0, 0, 1), 0.428)
    turn("Head", (1, 0, 0), -0.06)
    for sign, side in [(-1, "Right"), (1, "Left")]:
        aim(side + "UpLeg", (0.38 * sign, -1, -0.09))
        aim(side + "Leg", (0.04 * sign, -0.15, -1))
        aim(side + "Arm", (0.34 * sign, -0.7, -1))
        aim(side + "ForeArm", (-0.42 * sign, -1, -0.55))
    # Share the authored set, lights remain independent for portrait work.
    with bpy.data.libraries.load(str(ROOT / "assets/custom/cell_window/cell_window.blend")) as (src, dst):
        dst.collections = [s for s in src.collections if s.startswith(("01 |", "02 |", "03 |", "04 |"))]
        dst.worlds = src.worlds[:1]
    scene.world = dst.worlds[0]
    for material in bpy.data.materials:
        if material.name.startswith("Suspended dust"):
            for node in material.node_tree.nodes:
                if node.type == "VOLUME_SCATTER":
                    node.inputs["Density"].default_value = 0.025
    for group in dst.collections:
        ob = bpy.data.objects.new(group.name, None)
        ob.instance_type = "COLLECTION"
        ob.instance_collection = group
        ob.location = (0.254, 0.50, 1.403)
        scene.collection.objects.link(ob)
    for loc, power, color, size in [
        ((0.36, 1, 0.31), 31, (1, 0.64, 0.33), 0),
        ((1.05, -0.56, 1.97), 23, (1, 0.74, 0.50), 0.88),
        ((-0.55, -1.3, 1.78), 8, (0.56, 0.69, 1), 1.16),
    ]:
        target = Vector((0, -0.12, 1.5)) if size else Vector()
        bpy.ops.object.light_add(type="AREA" if size else "SUN", location=loc)
        l = bpy.context.object
        l.data.energy = power
        l.data.color = color
        if size:
            l.data.size = size
        else:
            l.data.angle = 0.023
        l.rotation_euler = (target - l.location).to_track_quat("-Z", "Y").to_euler()
    bpy.ops.object.camera_add(location=(-0.032, -1.46, 1.552))
    scene.camera = c = bpy.context.object
    c.data.lens = 58
    c.rotation_euler = (Vector((0.114, -0.13, 1.512)) - c.location).to_track_quat("-Z", "Y").to_euler()
    c.data.dof.use_dof = True
    c.data.dof.focus_distance = (
        c.location
        - (
            rig.pose.bones[prefix + "Head"].matrix
            @ rig.data.bones[prefix + "Head"].matrix_local.inverted()
            @ Vector((-0.0344, -0.059, 1.634))
        )
    ).length
    c.data.dof.aperture_fstop = 5.0
    final = stage == "final"
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 14 if final else 9
    scene.cycles.max_bounces = 3
    scene.cycles.use_denoising = True
    scene.render.resolution_x = 1440
    scene.render.resolution_y = 900
    scene.render.resolution_percentage = 100 if final else 50
    scene.view_settings.look = "AgX - Medium High Contrast"
    (ROOT / "arts/renders").mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(ROOT / "arts/renders/hero_final.png" if final else QA / "portrait.png")
    if final:
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.file.pack_all()
        bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "hero.blend"))
    bpy.ops.render.render(write_still=True)


build()
if game:
    bpy.ops.object.select_all(action="DESELECT")
    for ob in [rig, *parts]:
        ob.select_set(True)
    rig.data.pose_position = "POSE"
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
elif stage in ("final", "portrait"):
    portrait()
else:
    shoot()
