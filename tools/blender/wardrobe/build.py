"""Bind the fitted garment and keep an editable full-body mannequin in Blender."""

import math
import shutil
import sys
from collections import defaultdict
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import barycentric_transform

sys.path.insert(0, str(Path(__file__).resolve().parent))
from base import OUT, ROOT, base

game = "game" in sys.argv
prior = OUT.parent / "v6"
if game:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(prior / "hero.glb"), disable_bone_shape=True)
else:
    bpy.ops.wm.open_mainfile(filepath=str(prior / "Block09_Inmate_v6.blend"), load_ui=False)
scene = bpy.context.scene
objects = bpy.data.objects
rig = objects["Block09_Rig"]
rig.data.pose_position = "REST"
bpy.context.view_layer.update()
hips = "mixamorig:Hips"


def sampler(ob):
    m = ob.data
    m.calc_loop_triangles()
    pts = [v.co.copy() for v in m.vertices]
    tri = [t.vertices[:] for t in m.loop_triangles]
    tree = BVHTree.FromPolygons(pts, tri, all_triangles=True)
    groups = ob.vertex_groups.keys()
    weights = [[(groups[g.group], g.weight) for g in v.groups if g.weight > 0] for v in m.vertices]
    axes = [Vector(row) for row in np.eye(3)]

    def at(p):
        q, _, index, _ = tree.find_nearest(p)
        face = tri[index]
        values = barycentric_transform(q, *(pts[i] for i in face), *axes)
        result = defaultdict(float)
        for i, k in zip(face, values):
            for name, w in weights[i]:
                result[hips if name.startswith("Hem.") else name] += max(k, 0) * w
        return result

    return at


def bind(ob, weights):
    ob.parent = rig
    ob.modifiers.new("Block 09", "ARMATURE").object = rig
    ob.vertex_groups.clear()
    slots = {name: ob.vertex_groups.new(name=name) for name in list(rig.data.bones.keys())}
    for i, w in enumerate(weights):
        best = sorted(((k, v) for k, v in w.items() if v > 1e-6), key=lambda p: -p[1])[:4]
        total = sum(v for _, v in best)
        assert total > 0, (i, w)
        for key, v in best:
            slots[key].add([i], v / total, "REPLACE")
    for f in ob.data.polygons:
        f.use_smooth = True


def average(weights, neighbors, passes):
    for _ in range(passes):
        update = []
        for i, local in enumerate(neighbors):
            w = defaultdict(float)
            for name, a in weights[i].items():
                w[name] += 0.48 * a
            for j in local:
                for name, a in weights[j].items():
                    w[name] += 0.52 * a / len(local)
            update.append(w)
        weights = update
    return weights


def neighbors(m):
    table = [set() for _ in m.vertices]
    for e in m.edges:
        a, b = e.vertices
        table[a].add(b)
        table[b].add(a)
    return table


shirt_at = sampler(objects["shirt"])
form = base()


def fit_arms():
    # The old undersleeve tapered to a point at the elbow. Extend its last
    # two rings to the measured bicep, preserving the hand UV and the elbow.
    tree = BVHTree.FromPolygons([v.co for v in form.data.vertices], [p.vertices[:] for p in form.data.polygons])
    ob = objects["body"]
    for vert in ob.data.vertices:
        x, _y, z = vert.co
        sign = 1 if x > 0 else -1
        key = ob.vertex_groups["mixamorig:" + ("Left" if x > 0 else "Right") + "Arm"].index
        if not any(g.group == key and g.weight > 0.999 for g in vert.groups):
            continue
        axis = Vector((0.65 * sign, 0.083, -0.76)).normalized()
        t = (abs(x) - 0.346) * 0.65 - (z - 1.229) * 0.76
        if t > -0.021:
            continue
        origin = Vector((0.346 * sign, 0.074, 1.229))
        radial = vert.co - origin
        radial -= axis * radial.dot(axis)
        center = origin + axis * (-0.108 if t < -0.050 else -0.060)
        direction = radial.normalized()
        _, _, _, length = tree.ray_cast(center, direction, 0.105)
        if length is not None:
            vert.co = center + direction * min(0.053, 0.92 * length)
    ob.data.update()


fit_arms()
# Take in the waistband under the new pattern. The hips and legs keep their original shape.
for vertex in objects["pants"].data.vertices:
    x, y, z = vertex.co
    t = max(0, min(1, (z - 0.91) / 0.074))
    t = t * t * (3 - 2 * t)
    vertex.co = (x * (1 - 0.117 * t), 0.037 + (y - 0.037) * (1 - 0.125 * t), z)
if game:
    bpy.data.objects.remove(form, do_unlink=True)
else:
    sources = {n: sampler(objects[n]) for n in ("body", "face", "shoes", "pants")}
    sources["shirt"] = shirt_at

    def zone(v):
        x, _y, z = v
        if z < 0.152:
            return "shoes"
        if abs(x) > 0.333:
            return "body"
        if z < 1.02:
            return "pants"
        if abs(x) < 0.106 and z > 1.46:
            return "face"
        return "shirt"

    bind(form, average([sources[zone(v.co)](v.co) for v in form.data.vertices], neighbors(form.data), 2))
    groups = form.vertex_groups.keys()
    joints = np.zeros((len(form.data.vertices), 4), dtype=int)
    influence = np.zeros_like(joints, dtype=float)
    for vertex in form.data.vertices:
        for k, g in enumerate(vertex.groups):
            joints[vertex.index, k] = g.group
            influence[vertex.index, k] = g.weight
    np.savez_compressed(OUT / "pattern/bind.npz", j=joints, w=influence, names=groups)
    form.hide_render = True
    form.hide_set(True)
    form.display_type = "WIRE"
    form["purpose"] = "Full continuous body used for pattern measurements and draping. Unhide for fit checks."
    form["source"] = "Blender Studio Human Base Meshes • GEO-body_male_realistic"

materials = {}
for name in ("shirt", "trim", "snaps"):
    old = objects[name]
    if not game:
        materials[name] = old.active_material
    bpy.data.objects.remove(old, do_unlink=True)
if not game:
    for node in materials["shirt"].node_tree.nodes:
        if node.type == "TEX_IMAGE":
            img = bpy.data.images.load(str(OUT / Path(node.image.filepath).name))
            img.colorspace_settings.name = node.image.colorspace_settings.name
            node.image = img


def create(name, xyz, faces, uv=None):
    m = bpy.data.meshes.new(name)
    m.from_pydata(xyz, [], faces)
    m.update()
    ob = objects.new(name, m)
    scene.collection.objects.link(ob)
    if not game:
        m.materials.append(materials[name])
    if uv is not None:
        layer = m.uv_layers.new()
        layer.data.foreach_set("uv", np.asarray(uv, dtype="f").ravel())
    return ob


data = np.load(OUT / "pattern/panels.npz")
v = np.load(OUT / "pattern/tailored.npy")
faces = data["f"]
uv = data["uv"]
# Open surface. Orient using the mid-torso normals relative to the spine.
a, b, c = v[faces].transpose(1, 0, 2)
radial = a - [0, 0.05, 0]
radial[:, 2] = 0
if (np.cross(b - a, c - a) * radial).sum() < 0:
    faces = faces[:, ::-1]
    uv = uv[:, ::-1]
shirt = create("shirt", v.tolist(), faces.tolist(), uv)
m = shirt.data
weights = average([shirt_at(p.co) for p in m.vertices], neighbors(m), 6)
for point, w in zip(m.vertices, weights):
    x, y, z = point.co
    if z < 1.065:
        t = min(1, (1.065 - z) / 0.09)
        t = t * t * (3 - 2 * t)
        angle = (math.atan2(x / 0.19, (0.05 - y) / 0.143) % math.tau) * 12 / math.tau
        i = int(angle)
        for key in w:
            w[key] *= 1 - t
        w[f"Hem.{i:02d}"] = t * (1 - angle + i)
        w[f"Hem.{(i + 1) % 12:02d}"] = t * (angle - i)
bind(shirt, weights)

# Trace all four garment openings. Carry the same weights onto the folded bindings.
edges = {}
for a, b, c in faces.tolist():
    for i, j in ((a, b), (b, c), (c, a)):
        if (j, i) in edges:
            del edges[j, i]
        else:
            edges[i, j] = True
adj = dict(edges.keys())
positions = []
quads = []
chart = []
skin = []
rings = []
while adj:
    start = next(iter(adj))
    loop = [start]
    while (nxt := adj.pop(loop[-1])) != start:
        loop.append(nxt)
    rings.append(loop)
assert len(rings) == 4
points = [p.co.copy() for p in m.vertices]
for ring in rings:
    ctr = sum((points[i] for i in ring), Vector()) / len(ring)
    neck = ctr.z > 1.32
    if neck:
        low = min(points[i].z for i in ring)
    width = 0.014 if neck else 0.012
    section = [
        (-0.012, -0.003),
        (-0.001, -0.002),
        (0.001, -0.001),
        (0.002, 0.002),
        (0.002, width * 0.83),
        (0.0002, width),
        (-0.003, width),
    ]
    offset = len(positions)
    for j, i in enumerate(ring):
        normal = m.vertices[i].normal.copy()
        tangent = points[ring[(j + 1) % len(ring)]] - points[ring[j - 1]]
        across = normal.cross(tangent).normalized()
        for depth, dist in section:
            positions.append(points[i] + normal * depth + across * dist)
            skin.append(weights[i])
        for k in range(len(section) - 1):
            a = offset + j * len(section) + k
            b = offset + (j + 1) % len(ring) * len(section) + k
            quads.append([a, b, b + 1, a + 1])
            u = j / len(ring)
            u2 = (j + 1) / len(ring)
            chart.extend([(u, k / 6), (u2, k / 6), (u2, (k + 1) / 6), (u, (k + 1) / 6)])
bind(create("trim", positions, quads, chart), skin)
tree = BVHTree.FromPolygons(points, faces.tolist(), all_triangles=True)
positions = []
quads = []
skin = []
for z in (low - 0.014, low - 0.045):
    q, n, i, _ = tree.ray_cast(Vector((0, -0.42, z)), Vector((0, 1, 0)))
    u = n.cross(Vector((0, 0, 1))).normalized()
    v = n.cross(u)
    w = weights[min(faces[i], key=lambda j: (points[j] - q).length)]
    for k, (radius, height) in enumerate(
        [
            (0.0048, -0.002),
            (0.005, 0.0015),
            (0.0042, 0.0024),
            (0.0028, 0.0024),
            (0.0025, 0.0014),
            (0.00005, 0.0015),
        ]
    ):
        first = len(positions)
        for j in range(20):
            t = math.tau * j / 20
            positions.append(q + height * n + radius * (math.cos(t) * u + math.sin(t) * v))
            skin.append(w)
            if k:
                a = first + j
                b = first + (j + 1) % 20
                quads.append([a - 20, b - 20, b, a])
bind(create("snaps", positions, quads), skin)

if game:
    for f in prior.glob("*.png"):
        if not f.name.startswith("shirt_"):
            shutil.copyfile(f, OUT / f.name)
    bpy.ops.object.select_all(action="DESELECT")
    for name in ("face", "body", "eye", "hair", "shirt", "pants", "trim", "snaps", "shoes"):
        objects[name].select_set(True)
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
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
else:
    rig.data.pose_position = "POSE"
    scene.camera = objects["Block 09 • seated"]
    scene.render.resolution_x = 1200
    scene.render.resolution_y = 1160
    scene.render.resolution_percentage = 100
    scene.cycles.samples = 16
    scene.cycles.adaptive_threshold = 0.032
    bpy.context.preferences.filepaths.save_version = 0
    scene.render.filepath = str(ROOT / "arts/renders/Block09_Uniform_v7.png")
    bpy.data.texts.new("V7 • Fit").write(
        "See tools/blender/wardrobe/README.md. Atlas • full body is the hidden rigged fitting mesh. Select REST position for the original drape."
    )
    bpy.context.view_layer.update()
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.ops.file.pack_all()
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "Block09_Inmate_v7.blend"), compress=True)
    if "preview" in sys.argv:
        scene.cycles.samples = 4
        scene.render.resolution_percentage = 56
        scene.render.filepath = str(Path(sys.argv[-1]).resolve())
    bpy.ops.render.render(write_still=True)
