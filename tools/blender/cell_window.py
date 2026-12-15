"""Block 09 | Dawn. Run in Blender 5.3 background mode with -- block, clay,
neutral, intro, preview, game or final. The origin is on the sill, midway through the wall.
+Y faces outside. One Blender unit = one metre.
"""

import math
import random
import sys
from math import cos, sin, tau
from pathlib import Path

import bpy
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/custom/cell_window"
QA = Path("/tmp/block09-review")
OUT.mkdir(exist_ok=True, parents=True)
QA.mkdir(exist_ok=True, parents=True)
stage = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else "preview"
if stage not in {"block", "clay", "neutral", "preview", "intro", "game", "final"}:
    raise ValueError(f"Unknown stage: {stage}")
final = stage == "final"
game = stage == "game"
clay = stage in ("block", "clay")
R = random.Random(901)
rand = R.uniform
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.samples = 24 if final else 8
scene.cycles.use_denoising = True
scene.cycles.max_bounces = 4 if final else 2
scene.cycles.sample_clamp_indirect = 4
scene.cycles.adaptive_threshold = 0.055
scene.render.resolution_x = 2560 if final else 800
scene.render.resolution_y = scene.render.resolution_x * 9 // 16
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - Medium High Contrast"
scene.render.film_transparent = False
scene.unit_settings.system = "METRIC"
scene.world = bpy.data.worlds.new("Morning")
scene.world.use_nodes = True
world = scene.world.node_tree
bg = world.nodes.get("Background")
bg.inputs[0].default_value = (0.70, 0.81, 1, 1)
bg.inputs[1].default_value = 1.4


def collection(name):
    c = bpy.data.collections.new(name)
    scene.collection.children.link(c)
    return c


iron = collection("01 | Security grille")
stone = collection("02 | Masonry")
detail = collection("03 | Surface details")
set_dressing = collection("04 | Exterior silhouettes")
rig = collection("05 | Photography")
group = stone


def material(name, color, metallic=0, rough=0.68, emission=0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bs = mat.node_tree.nodes.get("Principled BSDF")
    bs.inputs["Base Color"].default_value = (*color, 1)
    bs.inputs["Roughness"].default_value = rough
    bs.inputs["Metallic"].default_value = metallic
    if emission:
        bs.inputs["Emission Color"].default_value = (*color, 1)
        bs.inputs["Emission Strength"].default_value = emission
    mat.diffuse_color = (*color, 1)
    return mat


wall = material("Limewash", (0.41, 0.37, 0.31))
sill = material("Cast concrete", (0.27, 0.25, 0.21))
steel = material("Enamel", (0.07, 0.10, 0.115), 0.2, 0.45)
bare = material("Oxide", (0.086, 0.057, 0.039), 0.58, 0.46)
matte = material("Clay", (0.45, 0.45, 0.45))


def mesh(name, verts, faces, mat, bevel=0, smooth=False):
    data = bpy.data.meshes.new(name)
    data.from_pydata(verts, [], faces)
    data.update()
    ob = bpy.data.objects.new(name, data)
    group.objects.link(ob)
    data.materials.append(matte if clay and group != set_dressing else mat)
    if smooth or bevel:
        for f in data.polygons:
            f.use_smooth = True
    if bevel:
        b = ob.modifiers.new("Edge radius", "BEVEL")
        b.width, b.segments, b.harden_normals = bevel, 2 if game else 4, True
        ob.modifiers.new("Keep planes flat", "WEIGHTED_NORMAL")
    return ob


def box(name, p, size, mat, bevel=0):
    verts = [
        (p[0] + i * size[0] / 2, p[1] + j * size[1] / 2, p[2] + k * size[2] / 2)
        for k in (-1, 1)
        for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))
    ]
    faces = [(3, 2, 1, 0), (4, 5, 6, 7)] + [(i, (i + 1) % 4, 4 + (i + 1) % 4, 4 + i) for i in range(4)]
    return mesh(name, verts, faces, mat, bevel)


def turned(name, p, profile, mat, sides=48, front=False, weld=False):
    if game and sides != 48:
        sides //= 2
    verts, faces = [], []
    phase = rand(0, tau)
    for j, (r, z) in enumerate(profile):
        for i in range(sides):
            a = tau * i / sides
            v = (
                (0.00035 * sin(19 * a + phase + j * 0.6) + 0.0004 * sin(7 * a) + rand(-0.00024, 0.00024))
                if weld
                else 0
            )
            x, y, h = (r + v) * cos(a), (r + v) * sin(a), z + v
            verts.append(Vector(p) + Vector((x, -h, y) if front else (x, y, h)))
            if j:
                k, l = j * sides + i, j * sides + (i + 1) % sides
                faces.append((k - sides, l - sides, l, k))
    faces.extend((tuple(reversed(range(sides))), tuple(range(len(verts) - sides, len(verts)))))
    ob = mesh(name, verts, faces, mat, smooth=True)
    for f in ob.data.polygons[-2:]:
        f.use_smooth = False
    return ob


def build():
    global group
    group = stone
    if game:
        # One continuous plaster surface. The outer shell is already in the level.
        verts = [(x, -0.1, z) for z in (-1.95, 0, 0.6, 0.95) for x in (-1.3, -0.35, 0.35, 1.3)]
        faces = [(i, i + 1, i + 5, i + 4) for i in (0, 1, 2, 4, 6, 8, 9, 10)]
        opening = (5, 6, 10, 9)
        for j, a in enumerate(opening):
            x, _, z = verts[a]
            verts.append((x, 0.1, z))
            k = (j + 1) % 4
            faces.append((a, opening[k], 16 + k, 16 + j))
        mesh("Reveal", verts, faces, wall)
    else:
        for sign in (-1, 1):
            box("Jamb", (0.825 * sign, 0, 0.30), (0.95, 0.2, 0.6), wall, 0.003)
            low, high = (-1.95, 0) if sign < 0 else (0.6, 0.95)
            box("Spandrel", (0, 0, (low + high) / 2), (2.6, 0.2, high - low), wall, 0.002)
    chipped_sill()
    group = iron
    for z in (0.007, 0.593):
        box("Anchor strip", (0, 0, z), (0.7, 0.066, 0.014), steel, 0.0014)
    for sign in (-1, 1):
        box("Angle web", (0.343 * sign, 0, 0.30), (0.014, 0.067, 0.58), steel, 0.0016)
        box("Angle flange", (0.327 * sign, -0.031, 0.30), (0.041, 0.009, 0.574), steel, 0.0011)
    box("Tie plate", (0, 0, 0.30), (0.68, 0.049, 0.019), steel, 0.0014)
    for i in range(-2, 3):
        x = i * 0.14
        turned("Round bar", (x, 0, 0), [(0.014, 0.011), (0.014, 0.589)], steel)
    if stage == "block":
        return
    for i in range(-2, 3):
        x = i * 0.14
        for z, sign in ((0.014, 1), (0.2905, -1), (0.3095, 1), (0.586, -1)):
            profile = [(0.0195, -0.0007), (0.0191, 0.0006), (0.017, 0.0025), (0.015, 0.004), (0.0135, 0.0054)]
            turned("Fillet weld", (x, 0, z), [(r, h * sign) for r, h in profile[::sign]], bare, 64, weld=True)
    for sign in (-1, 1):
        for z in (0.046, 0.144, 0.3, 0.456, 0.554):
            p = (0.324 * sign, -0.035, z)
            turned("Washer", p, [(0.010, 0), (0.010, 0.0015), (0.0096, 0.002)], bare, 32, True)
            turned(
                "Round head rivet",
                p,
                [(0.0078, 0.0019), (0.0076, 0.003), (0.006, 0.0047), (0.004, 0.0055), (0.001, 0.006)],
                steel,
                32,
                True,
            )
    for x in (-0.21, -0.07, 0.07, 0.21):
        turned(
            "Set pin",
            (x, -0.024, 0.30),
            [(0.005, 0), (0.0048, 0.002), (0.003, 0.003), (0.001, 0.0032)],
            steel,
            24,
            True,
        )


def chipped_sill():
    # Nonuniform radius around a cast lip. Spalling is concentrated in clusters.
    verts, faces = [], []
    damage = [(rand(-0.38, 0.38), rand(0.003, 0.022), rand(0.002, 0.015)) for _ in range(22)]
    # Give the sill sub-millimetre clearance from the wall behind it.
    top, back = 0.0006, 0.1002
    n = 200 if game else 540
    for i in range(n + 1):
        x = 0.806 * (i / n - 0.5)
        chip = max(0, max(h * (1 - abs(x - c) / w) for c, w, h in damage))
        r = 0.003 + chip * rand(0.65, 1.3) + rand(-0.0006, 0.0006)
        profile = [
            (back, top),
            (-0.19 + r * 1.35, top),
            (-0.19 + 0.55 * r, -r * 0.16),
            (-0.19 + 0.16 * r, -r * 0.64),
            (-0.19, -r),
            (-0.19, -0.063),
            (-0.189, -0.067),
            (-0.184, -0.072),
            (back, -0.072),
        ]
        m = len(profile)
        for j, (y, z) in enumerate(profile):
            a = len(verts)
            verts.append((x, y, z))
            if i:
                b = i * m + (j + 1) % m
                faces.append((a - m, b - m, b, a))
    faces.extend((tuple(reversed(range(m))), tuple(range(n * m, (n + 1) * m))))
    mesh("Spalled sill", verts, faces, sill)


def grit():
    verts, faces = [], []
    for _ in range(600):
        x, y = rand(-0.348, 0.348), rand(-0.175, -0.034)
        if abs(x) < 0.29 and y < -0.066 and R.random() < 0.72:
            continue
        radius = 0.00035 + 0.0035 * R.random() ** 5
        start = len(verts)
        height = rand(0.19, 0.85) * radius
        verts.append((x, y, height + 0.0006))
        for k in range(6):
            a = tau * k / 6
            r = radius * rand(0.5, 1.5)
            verts.append((x + cos(a) * r, y + sin(a) * r * 0.64, rand(-0.0002, height * 0.4) + 0.0006))
            faces.append((start, start + k + 1, start + (k + 1) % 6 + 1))
    mesh("Plaster crumbs", verts, faces, sill)


def yard():
    global group
    group = set_dressing
    # Soft, low-contrast layers of scenery at optical distance.
    haze = material("Distant warm haze", (0.39, 0.32, 0.25), emission=1.1)
    dark = material("Silhouette", (0.058, 0.041, 0.032), emission=2.6)
    concrete = material("Wall in shade", (0.20, 0.19, 0.19), emission=0.38)
    box("Perimeter", (0, 18, -2.85), (60, 0.55, 8), concrete)
    texture(concrete, "stone")
    unwrap(group.objects[-1])
    box("Coping", (0, 18, 1.17), (60, 0.76, 0.18), haze)
    for i in range(-14, 3):
        box("Buttress", (i * 2.8, 17.67, -2.9), (0.27, 0.27, 8), concrete)
        box("Post", (i * 2.8, 18, 1.68), (0.055, 0.055, 1.05), dark)
    for z in (1.56, 1.88, 2.1):
        box("Wire", (0, 18, z), (80, 0.021, 0.021), dark)
    # Coiled wire seen as a soft silhouette, beyond the playable space.
    data = bpy.data.curves.new("Coil", "CURVE")
    data.dimensions, data.bevel_depth, data.bevel_resolution = "3D", 0.016, 0
    spline = data.splines.new("POLY")
    spline.points.add(2250)
    for i, pt in enumerate(spline.points):
        t = i * tau / 18
        pt.co = (
            -38 + i * 0.015 + 0.15 * cos(t),
            17.9 + 0.34 * cos(t),
            1.71 + 0.36 * sin(t) + 0.048 * sin(0.008 * t),
            1,
        )
    wire = bpy.data.objects.new("Coil", data)
    data.materials.append(dark)
    group.objects.link(wire)
    for ob in list(group.objects):
        ob.location.z -= 1.34
    for i in (0, 1, 2):
        x = -21.7 + i * 2.8
        box("Utility pole", (x, 17.74, 0.67), (0.052, 0.052, 1.88), dark)
        box("Floodlight", (x, 17.74, 1.58), (0.55, 0.18, 0.23), dark)
    x, y = -25.1, 24

    start = len(group.objects)
    box("Tower", (x, y, -1.55), (2.25, 2.25, 7.4), haze)
    box("Glazing", (x, y, 2.91), (2.48, 2.48, 1.55), dark)
    for z in (2.16, 3.71):
        box("Overhang", (x, y, z), (3.7, 3.7, 0.18), haze)
    for i in range(5):
        box("Mullion", (x - 1.26 + i * 0.63, y - 1.25, 2.91), (0.08, 0.1, 1.55), haze)
        box("Mullion", (x + 1.25, y - 1.26 + i * 0.63, 2.91), (0.1, 0.08, 1.55), haze)
    box("Aerial", (x + 0.86, y, 4.72), (0.05, 0.05, 2.35), dark)
    box("Beacon", (x + 0.86, y, 5.84), (0.12, 0.12, 0.19), material("Red", (1, 0.046, 0.005), emission=9))
    for ob in list(group.objects)[start:]:
        ob.location.z -= 1.14
    for i in range(17):
        box("Roofline", (i * 4 - 51, 38, -2), (4.5, 6, rand(6, 10.5)), haze)
    group = rig


def aim(ob, p, target):
    ob.location = p
    ob.rotation_euler = (Vector(target) - Vector(p)).to_track_quat("-Z", "Y").to_euler()


def camera(name, eye, target, lens):
    data = bpy.data.cameras.new(name)
    data.lens, data.clip_start = lens, 0.01
    ob = bpy.data.objects.new(name, data)
    rig.objects.link(ob)
    aim(ob, eye, target)
    return ob


def light(name, kind, p, target, power, rgb, size):
    data = bpy.data.lights.new(name, kind)
    data.energy, data.color = power, rgb
    if kind == "SUN":
        data.angle = size
    else:
        data.shape, data.size = "DISK", size
    ob = bpy.data.objects.new(name, data)
    rig.objects.link(ob)
    aim(ob, p, target)
    return ob


def texture(mat, key):
    tree = mat.node_tree
    bs = tree.nodes.get("Principled BSDF")

    def node(kind, x, y):
        n = tree.nodes.new("ShaderNode" + kind)
        n.location = (x, y)
        return n

    for i, kind in enumerate(("color", "normal", "orm")):
        tex = node("TexImage", -850, 360 - i * 330)
        tex.image = bpy.data.images.load(str(OUT / f"{key}_{kind}.png"), check_existing=True)
        if i:
            tex.image.colorspace_settings.name = "Non-Color"
        if kind == "normal":
            n = node("NormalMap", -490, 0)
            tree.links.new(tex.outputs[0], n.inputs["Color"])
            tree.links.new(n.outputs[0], bs.inputs["Normal"])
        elif kind == "orm":
            n = node("SeparateColor", -490, -260)
            tree.links.new(tex.outputs[0], n.inputs[0])
            tree.links.new(n.outputs[1], bs.inputs["Roughness"])
            tree.links.new(n.outputs[2], bs.inputs["Metallic"])
        else:
            tree.links.new(tex.outputs[0], bs.inputs["Base Color"])


def unwrap(ob):
    m = ob.data
    uv = m.uv_layers.new()
    name = ob.name.split(".")[0]
    cx = (min(v.co.x for v in m.vertices) + max(v.co.x for v in m.vertices)) / 2
    for f in m.polygons:
        nx, ny, nz = map(abs, f.normal)
        for idx in f.loop_indices:
            vi = m.loops[idx].vertex_index
            x, y, z = m.vertices[vi].co
            if name == "Round bar":
                # Cylindrical seam behind each bar, away from the camera.
                a = (vi % 48 - 12) % 48
                if a == 0 and (f.vertices[0] - 12) % 48 == 47:
                    a = 48
                st = (0.012 + (round(cx / 0.14) + 2) * 0.10 + 0.089 * a / 48, 0.346 + z)
            elif name in ("Anchor strip", "Tie plate"):
                base = 0.06 if z < 0.1 else 0.17 if z < 0.5 else 0.28
                h = z - (0.007 if base == 0.06 else 0.30 if base == 0.17 else 0.593)
                st = (0.5 + x * 1.05, base + (h if ny > nz else 0.013 + y + 0.033))
            elif name in ("Angle flange", "Angle web"):
                st = (0.67 + (0.17 if cx > 0 else 0) + (x - cx if ny > nx else y + 0.068), 0.346 + z)
            elif name in ("Spalled sill", "Plaster crumbs"):
                st = (0.5 + y, 0.42 + z) if nx > 0.9 else (0.5 + x, 0.42 + (z if ny > nz else y + 0.19))
            elif name == "Reveal":
                # Keep the tally in a single tile across the full camera sweep.
                st = (0.332 + (x if ny > nx else y) * 0.424, 0.41 + (z if nz < 0.7 else y) * 0.424)
            elif name == "Spandrel":
                st = (0.66 + x * 0.43, 0.34 + (z if nz < 0.7 else y) * 0.45)
            elif name == "Jamb":
                st = (0.48 + (x if ny > nx else y) * 0.77, 0.34 + (z if nz < 0.7 else y) * 0.77)
            elif name == "Perimeter":
                st = (x * 0.15, z * 0.15)
            else:
                st = (0.82 + x * 0.38 + y, 0.35 + z)
            uv.data[idx].uv = st


def lookdev():
    for ob in (*iron.objects, *stone.objects, *detail.objects):
        unwrap(ob)
    if game:
        return
    texture(steel, "steel")
    texture(wall, "plaster")
    texture(sill, "stone")


def lighting():
    global group
    group = set_dressing
    bounce = material("Interior shade", (0.17, 0.152, 0.143))
    for side in (-1, 1):
        box("Room side", (side * 1.32, -2, 0), (0.12, 4, 5), bounce)
    box("Room ceiling", (0, -2, 1), (3, 4, 0.12), bounce)
    box("Room floor", (0, -2, -2), (3, 4, 0.12), bounce)
    box("Room rear", (0, -4, 0), (3, 0.1, 5), bounce)
    hd = world.nodes.new("ShaderNodeTexEnvironment")
    hd.location = (-640, 0)
    hd.image = bpy.data.images.load(str(ROOT / "assets/polyhaven/hdris/factory_yard_4k.hdr"))
    world.links.new(hd.outputs[0], bg.inputs[0])
    bg.inputs[1].default_value = 0.75
    scene.view_settings.exposure = -0.12
    fog = bpy.data.materials.new("Suspended dust")
    fog.use_nodes = True
    nodes = fog.node_tree.nodes
    nodes.remove(nodes.get("Principled BSDF"))
    media = nodes.new("ShaderNodeVolumeScatter")
    media.inputs["Density"].default_value = 0.068
    media.inputs["Anisotropy"].default_value = 0.38
    fog.node_tree.links.new(media.outputs[0], nodes.get("Material Output").inputs["Volume"])
    box("Room air", (0, -0.61, 0.18), (2.4, 1.017, 1.35), fog)
    scene.cycles.volume_bounces = 1
    # Warm, backlit marine layer between the yard and distant sky.
    mix = world.nodes.new("ShaderNodeMixShader")
    mix.location = (360, 0)
    sky = world.nodes.new("ShaderNodeBackground")
    sky.location = (100, -210)
    sky.inputs[0].default_value = (1, 0.76, 0.46, 1)
    sky.inputs[1].default_value = 10
    path = world.nodes.new("ShaderNodeLightPath")
    path.location = (-190, -200)
    world.links.new(path.outputs[0], mix.inputs[0])
    world.links.new(bg.outputs[0], mix.inputs[1])
    world.links.new(sky.outputs[0], mix.inputs[2])
    world.links.new(mix.outputs[0], world.nodes.get("World Output").inputs[0])
    # Isolated floating particles within the cone of direct light.
    flecks = material("Dust in light", (0.89, 0.63, 0.36), emission=4.8)
    verts, faces = [], []
    for i in range(185):
        y = rand(-0.44, -0.035)
        x = rand(-0.4, 0.29)
        z = rand(-0.04, 0.48)
        if x - y * 0.80 > 0.34 or z - y * 0.65 > 0.60:
            continue
        r = rand(0.00009, 0.00056)
        n = len(verts)
        verts.extend([(x - r, y, z - r), (x + r, y, z - r), (x, y, z + r)])
        faces.append((n, n + 1, n + 2))
    mesh("Sunlit motes", verts, faces, flecks)


def export_game():
    """One node per surface. Keep material images external for ATLAS's linear uploads."""
    deps = bpy.context.evaluated_depsgraph_get()
    bpy.ops.object.select_all(action="DESELECT")
    for name, mat in [("steel", steel), ("oxide", bare), ("stone", sill), ("plaster", wall)]:
        copies = []
        for ob in (*iron.objects, *stone.objects):
            if ob.data.materials[0] != mat:
                continue
            data = bpy.data.meshes.new_from_object(ob.evaluated_get(deps))
            data.materials.clear()
            part = bpy.data.objects.new("Export", data)
            scene.collection.objects.link(part)
            copies.append(part)
        for part in copies:
            part.select_set(True)
        bpy.context.view_layer.objects.active = copies[0]
        if len(copies) > 1:
            bpy.ops.object.join()
        copies[0].name = name
        copies[0].select_set(False)
    for name in ("steel", "stone", "oxide", "plaster"):
        bpy.data.objects[name].select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=str(OUT / "cell_window.glb"),
        export_format="GLB",
        use_selection=True,
        export_materials="NONE",
        export_yup=True,
    )


build()
if not game:
    group = detail
    grit()
if not clay:
    lookdev()
if game:
    export_game()

if not game:
    hero = camera("Dawn | 50 mm", (0.675, -0.72, 0.207), (-0.121, 0, 0.158), 50)
    intro = camera(
        "Intro | 0.0 s", (0.55, -1.05, 0.10), (-0.05, 0.2, 0.40), 36 * 9 / 16 / (2 * math.tan(math.radians(29)))
    )
    scene.camera = intro if stage == "intro" else hero
    if stage == "clay":
        scene.camera = camera("Construction", (0.24, -1.26, 0.51), (0, 0, 0.30), 40)
    if clay or stage == "neutral":
        light("Softbox", "AREA", (-0.5, -0.6, 1.1), (0, 0, 0.25), 24, (1, 1, 1), 0.55)
    else:
        light("Dawn", "SUN", (1.08, 1, 0.91), (0, 0, 0), 31, (1, 0.56, 0.24), 0.019)
        light("Bounce", "AREA", (-0.75, -0.9, 0.62), (0, 0, 0.2), 9, (0.68, 0.81, 1), 1.05)
        edge = light("Sky strip", "AREA", (0.485, -0.26, 0.39), (0, 0, 0.18), 1.35, (0.88, 0.88, 1), 0.07)
        edge.data.shape = "RECTANGLE"
        edge.data.size_y = 0.45
        yard()
        lighting()
        hero.data.dof.use_dof = True
        hero.data.dof.focus_distance = 1.023
        hero.data.dof.aperture_fstop = 9

    scene.render.filepath = str(ROOT / "arts/renders/cell_window_final.png" if final else QA / (stage + ".png"))
    if final:
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.file.pack_all()
        bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "cell_window.blend"))
    bpy.ops.render.render(write_still=True)
