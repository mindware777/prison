"""Render a clothed full-length walk from an ATLAS capture. Never resave the seated source."""

import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

here = Path(__file__).resolve().parent
sys.path[:0] = [str(here), str(here.parent / "motion")]
from base import OUT, ROOT
from inspect_motion import Capture

version = "v8" if "v8" in sys.argv else "v7"
OUT = OUT.parent / version
review = Path(sys.argv[-1])
cap = Capture(review, OUT / "hero.glb")
frame = 40
assert cap.clips[frame] == "Walk"
bpy.ops.wm.open_mainfile(filepath=str(OUT / f"Block09_Inmate_{version}.blend"), load_ui=False)
s = bpy.context.scene
rig = bpy.data.objects["Block09_Rig"]
for ob in s.objects:
    if ob.type not in {"ARMATURE", "CAMERA"} and ob.parent != rig and ob.find_armature() != rig:
        ob.hide_render = True
skin = cap.data["skins"][0]
names = [cap.data["nodes"][index]["name"] for index in skin["joints"]]
ib = cap.attr(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
y_up_to_z = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
# Bone axes in the importer may differ. Transfer each deformation in object space.
for b in sorted(rig.pose.bones, key=lambda b: len(b.parent_recursive)):
    mat = Matrix(cap.world[frame, cap.names.index(b.name)] @ ib[names.index(b.name)])
    b.matrix = y_up_to_z @ mat @ y_up_to_z.transposed() @ b.bone.matrix_local
    bpy.context.view_layer.update()
for name in ("face", "shoes", "shirt", "body"):
    ob = bpy.data.objects[name]
    assert not ob.hide_render
    points = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).data.vertices
    actual = min(p.co.z for p in points)
    _, pose = cap.part(name)
    reference = pose(frame)[:, 1].min()
    print(name, actual, reference, flush=True)
    assert abs(actual - reference) < 0.01
    if name == "shoes":
        floor = actual
s.world = bpy.data.worlds.new("North light")
s.world.color = (0.12, 0.145, 0.19)
bpy.ops.mesh.primitive_plane_add(size=200, location=(0, 0, floor))
mat = bpy.data.materials.new("Slate")
mat.diffuse_color = (0.095, 0.113, 0.131, 1)
bpy.context.object.data.materials.append(mat)
for pos, power, size, c in [
    ((2, -2.6, 3.45), 245, 1.9, (1, 0.82, 0.66)),
    ((-1.9, -1.1, 2.1), 90, 2.2, (0.56, 0.73, 1)),
    ((-0.7, 1.7, 2.6), 320, 1.2, (1, 0.74, 0.44)),
]:
    bpy.ops.object.light_add(type="AREA", location=pos)
    light = bpy.context.object
    light.data.energy = power
    light.data.color = c
    light.data.size = size
    light.rotation_euler = (Vector((0, 0, 1.12)) - light.location).to_track_quat("-Z", "Y").to_euler()
bpy.ops.object.camera_add(location=(2.08, -3.51, 1.43))
s.camera = bpy.context.object
s.camera.rotation_euler = (Vector((0, -0.023, 0.89)) - s.camera.location).to_track_quat("-Z", "Y").to_euler()
s.camera.data.lens = 72
s.cycles.samples = 10
s.cycles.adaptive_threshold = 0.04
s.render.resolution_percentage = 100
s.render.resolution_x = 800
s.render.resolution_y = 1180
s.render.filepath = str(ROOT / f"arts/renders/Block09_Walk_{version}.png")
bpy.ops.render.render(write_still=True)
