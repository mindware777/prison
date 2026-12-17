"""The prison compound (tools/building/plan.py, compound.py) in Blender.

Run from the repository root:

    BLENDER=~/App/blender-5.3.0-linux-x64/blender
    "$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/prison.py -- game
    "$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/prison.py -- review

- `game` writes assets/custom/prison/prison.glb (objects named
  `<material>__<class>__<group>`, world-anchored UVs, baked shade in the
  color attribute) and prison.blend next to it for hand editing.
- `review` renders the overview images to arts/renders/prison_*.png: the
  site plan from above, an aerial view, and views inside a cell house, the
  main corridor and the industries hall. Textures come from
  assets/custom/building (tools/building/materials.py).

Blender's +Z is up; the generator works in the game's axes (+Y up, +Z
north), so game (x, y, z) becomes Blender (x, -z, y) and the glTF exporter
turns it back.
"""

import math
import sys
import time
from pathlib import Path

import bpy

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/building"))
import compound as C  # noqa: E402
import plan as P  # noqa: E402

OUT = ROOT / "assets/custom/prison"
TEX = ROOT / "assets/custom/building"
POLY = ROOT / "assets/polyhaven/textures"
RENDERS = ROOT / "arts/renders"

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
mode = args[0] if args else "game"

# Review look per material: (kit texture set or polyhaven diffuse, tint).
LOOK = {
    "wall": ("wall_paint", None), "band": ("wall_band", None), "floor": ("floor_polished", None),
    "cellfloor": ("floor_cell", None), "ceiling": ("ceiling", None), "steel": ("steel_paint", None),
    "stainless": ("stainless", None), "rust": ("rust", None), "grate": ("grate", None), "tile": ("tile", None),
    "brick": ("brick", None), "grass": ("grass", None), "concrete": ("concrete_ext", None), "asphalt": ("asphalt", (0.72, 0.72, 0.72)),
    "yellow": ("steel_paint", (2.6, 1.75, 0.22)), "green": ("steel_paint", (0.55, 0.75, 0.6)),
    "roof": ("concrete_ext", (0.42, 0.42, 0.42)), "facade": ("concrete_ext", (0.86, 0.76, 0.62)), "sidewalk": ("concrete_ext", (1.1, 1.1, 1.1)),
    "gravel": ("poly:gravel_concrete", (0.85, 0.85, 0.82)), "plaster": ("poly:peeling_painted_wall", (0.78, 0.82, 0.8)),
    "bars": ("poly:painted_metal_shutter", (0.36, 0.4, 0.42)), "railing": ("poly:rusty_metal", (0.6, 0.48, 0.2)),
}
FLAT = {
    "dirt": (0.34, 0.27, 0.19), "rubber": (0.035, 0.035, 0.035), "glass": (0.02, 0.025, 0.03),
    "linen": (0.72, 0.71, 0.66), "orange": (0.62, 0.2, 0.05), "paint_white": (0.7, 0.7, 0.66), "paint_yellow": (0.7, 0.52, 0.06),
    "dark": (0.05, 0.05, 0.05), "wood": (0.36, 0.24, 0.13), "curtain": (0.35, 0.5, 0.48), "window_lit": (1.0, 0.8, 0.5),
}
EMIT = {"lamp": (5.0, 5.3, 5.5), "lamp_warm": (6.0, 4.6, 3.0)}


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def make_objects(buckets):
    coll = bpy.data.collections.new("prison")
    bpy.context.scene.collection.children.link(coll)
    objs = []
    for (mat, cls, group), g in sorted(buckets.items()):
        if not g.faces:
            continue
        name = f"{mat}__{cls}__{group}"
        me = bpy.data.meshes.new(name)
        verts = [(x, -z, y) for (x, y, z) in g.verts]
        me.from_pydata(verts, [], g.faces)
        # Per-corner UVs from the per-vertex ones (vertices aren't shared
        # between differently mapped faces). V flipped for glTF.
        uv = me.uv_layers.new(name="UVMap")
        loop_vi = [0] * len(me.loops)
        me.loops.foreach_get("vertex_index", loop_vi)
        flat_uv = []
        for vi in loop_vi:
            u, v = g.uvs[vi]
            flat_uv += (u, 1.0 - v)
        uv.data.foreach_set("uv", flat_uv)
        col = me.color_attributes.new(name="Col", type="FLOAT_COLOR", domain="POINT")
        rgba = []
        for c in g.cols:
            rgba += (c, c, c, 1.0)
        col.data.foreach_set("color", rgba)
        me.color_attributes.active_color = col
        me.polygons.foreach_set("use_smooth", g.smooth)
        me.validate(clean_customdata=False)
        me.update()
        ob = bpy.data.objects.new(name, me)
        coll.objects.link(ob)
        objs.append((ob, mat))
    return objs


def image(path):
    return bpy.data.images.load(str(path), check_existing=True)


def look_material(name):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    vc = nt.nodes.new("ShaderNodeVertexColor")
    vc.layer_name = "Col"
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.blend_type = "MULTIPLY"
    mix.inputs["Factor"].default_value = 1.0
    nt.links.new(vc.outputs["Color"], mix.inputs["B"])
    base = None
    if name in EMIT:
        bsdf.inputs["Emission Color"].default_value = (*[c / 6 for c in EMIT[name]], 1)
        bsdf.inputs["Emission Strength"].default_value = 14.0
        bsdf.inputs["Base Color"].default_value = (1, 1, 1, 1)
        return m
    if name in LOOK:
        src, tint = LOOK[name]
        if src.startswith("poly:"):
            n = src[5:]
            col = POLY / n / f"{n}_diff_4k.jpg"
            orm = None
        else:
            col = TEX / f"{src}_color.png"
            orm = TEX / f"{src}_orm.png"
        if col.exists():
            tc = nt.nodes.new("ShaderNodeTexImage")
            tc.image = image(col)
            base = tc.outputs["Color"]
            if tint:
                tm = nt.nodes.new("ShaderNodeMix")
                tm.data_type = "RGBA"
                tm.blend_type = "MULTIPLY"
                tm.inputs["Factor"].default_value = 1.0
                tm.inputs["B"].default_value = (*tint, 1)
                nt.links.new(base, tm.inputs["A"])
                base = tm.outputs["Result"]
            if orm and orm.exists():
                to = nt.nodes.new("ShaderNodeTexImage")
                to.image = image(orm)
                to.image.colorspace_settings.name = "Non-Color"
                sep = nt.nodes.new("ShaderNodeSeparateColor")
                nt.links.new(to.outputs["Color"], sep.inputs["Color"])
                nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
                nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
        else:
            mix.inputs["A"].default_value = (0.5, 0.5, 0.5, 1)
    else:
        c = FLAT.get(name, (0.5, 0.5, 0.5))
        mix.inputs["A"].default_value = (*c, 1)
        bsdf.inputs["Roughness"].default_value = 0.2 if name == "glass" else 0.8
        if name == "glass":
            # Clear panes so daylight reaches the interiors in review renders
            # (the game draws glass as a dark flat material).
            bsdf.inputs["Transmission Weight"].default_value = 1.0
            bsdf.inputs["Roughness"].default_value = 0.05
            mix.inputs["A"].default_value = (0.9, 0.95, 0.95, 1)
    if base is not None:
        nt.links.new(base, mix.inputs["A"])
    nt.links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    return m


def assign_looks(objs):
    mats = {}
    for ob, mat in objs:
        if mat not in mats:
            mats[mat] = look_material(mat)
        ob.data.materials.append(mats[mat])


def export_game(objs):
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    for ob, _ in objs:
        ob.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=str(OUT / "prison.glb"),
        export_format="GLB",
        use_selection=True,
        export_materials="NONE",
        export_vertex_color="ACTIVE",
        export_active_vertex_color_when_no_material=True,
        export_yup=True,
        export_apply=False,
        export_tangents=False,
    )


def to_blender(p):
    x, y, z = p
    return (x, -z, y)


def camera(name, eye, target, lens=24.0, ortho=None):
    cam = bpy.data.cameras.new(name)
    cam.lens = lens
    cam.clip_start = 0.05
    cam.clip_end = 3000
    if ortho:
        cam.type = "ORTHO"
        cam.ortho_scale = ortho
    ob = bpy.data.objects.new(name, cam)
    bpy.context.scene.collection.objects.link(ob)
    e, t = to_blender(eye), to_blender(target)
    ob.location = e
    d = (t[0] - e[0], t[1] - e[1], t[2] - e[2])
    from mathutils import Vector

    if ortho:
        ob.rotation_euler = (0.0, 0.0, 0.0)
    else:
        ob.rotation_euler = Vector(d).to_track_quat("-Z", "Y").to_euler()
    return ob


def sun_and_sky(strength=2.2):
    sc = bpy.context.scene
    world = bpy.data.worlds.new("sky")
    sc.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    sky = world.node_tree.nodes.new("ShaderNodeTexSky")
    try:
        sky.sky_type = "MULTIPLE_SCATTERING"
    except TypeError:
        pass
    sky.sun_elevation = math.radians(38)
    try:
        sky.sun_disc = False
    except AttributeError:
        pass
    sky.sun_rotation = math.radians(215)
    world.node_tree.links.new(sky.outputs["Color"], bg.inputs["Color"])
    bg.inputs["Strength"].default_value = 0.12
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy = strength
    sun.angle = math.radians(1.0)
    so = bpy.data.objects.new("sun", sun)
    sc.collection.objects.link(so)
    so.rotation_euler = (math.radians(52), 0, math.radians(215))


def render(path, cam, res=(1600, 900), exposure=0.0):
    sc = bpy.context.scene
    sc.view_settings.exposure = exposure
    sc.camera = cam
    sc.render.resolution_x, sc.render.resolution_y = res
    sc.render.resolution_percentage = 100
    sc.render.filepath = str(path)
    t = time.time()
    bpy.ops.render.render(write_still=True)
    print(f"rendered {path.name} in {time.time() - t:.0f} s")


def setup_render(engine):
    sc = bpy.context.scene
    sc.view_settings.view_transform = "AgX"
    if engine == "CYCLES":
        sc.render.engine = "CYCLES"
        sc.cycles.samples = 24
        sc.cycles.use_denoising = True
        sc.cycles.max_bounces = 3
        sc.cycles.device = "CPU"
    else:
        sc.render.engine = "BLENDER_EEVEE"


def stand_ins():
    """Gray massing for what the game builds itself (Block 09, mess hall,
    laundry, yard, south corridor), so the review images read whole."""
    s = C.Scene()
    s.group = "game"
    b9 = next(b for b in P.BLOCKS if b["rust"])
    s.box("facade", (b9["x0"] - 0.3, P.GROUND, b9["zs"]), (b9["x1"] + 0.3, b9["roof"] + 0.3, b9["zn"]), 63 & ~4)
    for f in P.FACILITIES:
        if f["rust"]:
            s.box("concrete", (f["x0"] - 0.3, P.GROUND, f["z0"] - 0.3), (f["x1"] + 0.3, f["h"] + 0.3, f["z1"] + 0.3), 63 & ~4)
    sp = P.SPINE
    s.box("concrete", (sp["x0"] - 0.2, P.GROUND, sp["z0"]), (sp["x1"] + 0.2, sp["h"] + 0.3, P.SPINE_RUST_END), 63 & ~4)
    y = P.YARD
    s.box("asphalt", (y["x0"], P.GROUND - 0.05, y["z0"]), (y["x1"], P.GROUND + 0.005, -4.2), 8)
    s.box("gravel", (-34.0, P.GROUND - 0.05, -4.6), (64.3, P.GROUND + 0.004, -1.7), 8)
    return make_objects(s.buckets)


def review(objs):
    RENDERS.mkdir(parents=True, exist_ok=True)
    objs = objs + stand_ins()
    assign_looks(objs)
    sun_and_sky()
    p = P.PERIMETER
    cx, cz = (p["x0"] + p["x1"]) / 2, (p["z0"] + p["z1"]) / 2
    shots = [
        ("prison_plan.png", camera("plan", (cx, 400, cz), (cx, 0, cz), ortho=330), (1400, 1800)),
        ("prison_aerial.png", camera("aerial", (-170, 140, -150), (25, 0, 95), lens=30), (1600, 900)),
        ("prison_front.png", camera("front", (70, 30, 330), (20, 4, 215), lens=32), (1600, 900)),
        ("prison_spine.png", camera("spine", (18.6, 1.7, 60), (18.6, 1.6, 120), lens=18), (1600, 900), 1.5),
        ("prison_cellhouse.png", camera("cellhouse", (-58, 5.5, 45), (-10, 3.5, 45), lens=16), (1600, 900), 1.5),
        ("prison_tiers.png", camera("tiers", (-30, 1.6, 41.5), (-50, 4.5, 46.5), lens=16), (1600, 900), 1.5),
        ("prison_industries.png", camera("industries", (25, 3.0, 179), (80, 1.0, 195), lens=18), (1600, 900), 1.0),
        ("prison_yard.png", camera("yardview", (0, 1.7, -18), (30, 6, 60), lens=20), (1600, 900)),
    ]
    only = [a for a in args[1:] if a not in ("cycles", "eevee")]
    for name, cam, res, *ev in shots:
        if only and not any(o in name for o in only):
            continue
        render(RENDERS / name, cam, res, *ev)


t0 = time.time()
clear()
buckets = C.build()
objs = make_objects(buckets)
print(f"built {len(objs)} objects in {time.time() - t0:.1f} s")
if mode == "game":
    export_game(objs)
    nc, nd = C.write_colliders(OUT / "colliders.txt")
    print(f"wrote {OUT / 'colliders.txt'}: {nc} boxes, {nd} doors")
    assign_looks(objs)
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "prison.blend"))
    print(f"wrote {OUT / 'prison.glb'}")
elif mode == "review":
    setup_render("CYCLES" if "cycles" in args else "EEVEE")
    review(objs)
