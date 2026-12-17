"""Exports a Rigify character from a character_art .blend to the game's GLB.

    "$BLENDER" -b --factory-startup --python-exit-code 1 character_art/shorts_03.blend \
        -P tools/blender/export_character.py -- assets/custom/hero03/v03/hero.glb [multires]

Workflow step 7 (CHARACTER_WORKFLOW.md), for the files in `character_art/`:

- Only `DEF-` bones are exported. Rigify leaves some of them without a deform parent (thighs,
  shoulders, upper arms follow ORG/MCH bones through constraints). Each orphan is re-parented to
  the DEF bone of its nearest ORG ancestor, so the exported skeleton is one tree under DEF-spine and
  the hips carry the legs and the chest carries the arms. Bones keep their rest transforms.
- Meshes are exported in the rest pose. Pose-driven helpers (Smooth and Corrective Smooth
  modifiers, driven shape keys) are turned off: the game skins linearly and drives none of them.
- The multires sculpt is exported at its viewport level (or the level given after the path).
  Finer detail belongs in a normal map (workflow step 6).
- Every visible mesh parented to the rig is exported under its own object name; those names are
  the contract with `src/character/avatar.rs`. The source .blend is not saved.
"""

import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import game_uv  # noqa: E402

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
if not args:
    raise SystemExit("usage: blender -b <file.blend> -P export_character.py -- <out.glb> [multires level]")
out = Path(args[0]).resolve()
level = int(args[1]) if len(args) > 1 else None

rig = next((o for o in bpy.data.objects if o.type == "ARMATURE" and any(b.name.startswith("DEF-") for b in o.data.bones)), None)
if rig is None:
    raise SystemExit("no Rigify rig (armature with DEF- bones) in this file")
meshes = [o for o in bpy.data.objects if o.type == "MESH" and o.parent == rig and not o.hide_render and not o.name.startswith("WGT-")]
if not meshes:
    raise SystemExit(f"no meshes parented to {rig.name}")

# Rest pose: the bind shape, and pose drivers see no bend.
rig.data.pose_position = "REST"
bpy.context.view_layer.update()
for ob in meshes:
    for m in ob.modifiers:
        if m.type in {"SMOOTH", "CORRECTIVE_SMOOTH", "LAPLACIANSMOOTH"}:
            m.show_viewport = False
        if m.type == "MULTIRES" and level is not None:
            m.levels = min(level, m.total_levels)
    if ob.data.shape_keys:
        # Keep what the keys add at rest (fitting keys such as "Lid fit");
        # pose-driven ones are at zero in the rest pose.
        mix = [k.co.copy() for k in ob.shape_key_add(name="__rest", from_mix=True).data]
        ob.shape_key_clear()
        for v, co in zip(ob.data.vertices, mix):
            v.co = co

# UDIM-style tiles packed into one atlas (as bake_character.py bakes it).
for ob in meshes:
    game_uv.pack(ob)

# ATLAS culls back faces even for glTF doubleSided materials. Duplicate
# only the single-sided ribbon groom. Keep weights, UVs and scalp normals.
def two_sided_cards(mesh):
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(mesh)
    normals = [None] * len(mesh.vertices)
    for loop, normal in zip(mesh.loops, mesh.corner_normals):
        normals[loop.vertex_index] = normal.vector[:]
    source = bm.verts.layers.int.new("card_source")
    for v in bm.verts:
        v[source] = v.index
    dup = bmesh.ops.duplicate(bm, geom=list(bm.faces))
    for face in dup["geom"]:
        if isinstance(face, bmesh.types.BMFace):
            face.normal_flip()
    bm.verts.index_update()
    directions = [normals[v[source]] for v in bm.verts]
    bm.verts.layers.int.remove(source)
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    mesh.normals_split_custom_set_from_vertices(directions)


for ob in meshes:
    if ob.name == "hair" and ob.data.uv_layers.get("Strand atlas"):
        two_sided_cards(ob.data)

# Parts parented to a bone (eyes on the head) become skinned to that bone:
# the game's characters are skinned meshes only.
for ob in meshes:
    if ob.parent_type == "BONE" and ob.parent_bone:
        bone = ob.parent_bone
        world = ob.matrix_world.copy()
        ob.parent_type = "OBJECT"
        ob.parent_bone = ""
        ob.matrix_world = world
        vg = ob.vertex_groups.get(bone) or ob.vertex_groups.new(name=bone)
        vg.add(range(len(ob.data.vertices)), 1.0, "REPLACE")
        mod = ob.modifiers.new("Rigify", "ARMATURE")
        mod.object = rig
        print(f"export_character: {ob.name}: skinned to {bone}")

# glTF-friendly materials. The engine reads neither KHR_texture_transform nor a tint mixed into
# the color texture, so a shared UV Mapping scale is baked into the mesh's UVs, and a
# "Mix · Multiply" tint becomes the material's base color factor (patched into the GLB below).
tints = {}
for ob in meshes:
    scales = set()
    for slot in ob.material_slots:
        m = slot.material
        if not (m and m.node_tree):
            continue
        nt = m.node_tree
        for n in list(nt.nodes):
            # The engine ignores the normal map strength: a weakened one would come out at full
            # strength, so it is left out.
            if n.type == "NORMAL_MAP" and n.inputs["Strength"].default_value < 0.5:
                for l in [l for l in nt.links if l.from_node == n]:
                    nt.links.remove(l)
            if n.type == "MAPPING" and n.vector_type == "POINT":
                scales.add(tuple(round(v, 6) for v in n.inputs["Scale"].default_value[:2]))
            base = nt.nodes.get("Principled BSDF")
            if n.type == "MIX_RGB" and n.blend_type == "MULTIPLY" and n.inputs[0].default_value == 1.0 and base:
                src = next((l.from_socket for l in nt.links if l.to_node == n and l.to_socket == n.inputs[1]), None)
                if src and any(l.from_node == n and l.to_node == base for l in nt.links):
                    tints[m.name] = list(n.inputs[2].default_value)
                    nt.links.new(src, base.inputs["Base Color"])
    if len(scales) == 1 and scales != {(1.0, 1.0)}:
        su, sv = next(iter(scales))
        for loop in ob.data.uv_layers.active.data:
            loop.uv = (loop.uv[0] * su, loop.uv[1] * sv)
        for slot in ob.material_slots:
            for n in slot.material.node_tree.nodes if slot.material and slot.material.node_tree else []:
                if n.type == "MAPPING":
                    n.inputs["Scale"].default_value = (1.0, 1.0, 1.0)
        print(f"export_character: {ob.name}: UV scale {su} x {sv} baked")

# One DEF tree: give each orphan DEF bone the DEF twin of its nearest ORG ancestor.
bpy.ops.object.select_all(action="DESELECT")
bpy.context.view_layer.objects.active = rig
rig.select_set(True)
bpy.ops.object.mode_set(mode="EDIT")
bones = rig.data.edit_bones
root = bones.get("DEF-spine")


def deform_parent(eb):
    p = eb.parent
    while p and not p.use_deform:
        p = p.parent
    return p


fixed = []
for eb in bones:
    if not eb.name.startswith("DEF-") or eb == root or deform_parent(eb):
        continue
    org = bones.get("ORG-" + eb.name[4:])
    target = None
    p = org.parent if org else None
    while p and target is None:
        if p.name.startswith("ORG-"):
            target = bones.get("DEF-" + p.name[4:])
        p = p.parent
    target = target or root
    if target is None or target == eb:
        continue
    eb.use_connect = False
    eb.parent = target
    fixed.append(f"{eb.name} -> {target.name}")
bpy.ops.object.mode_set(mode="OBJECT")
print("export_character: re-parented", len(fixed), "DEF bones:", ", ".join(fixed))

for ob in meshes:
    ob.select_set(True)
rig.select_set(True)
out.parent.mkdir(parents=True, exist_ok=True)
bpy.ops.export_scene.gltf(
    filepath=str(out),
    export_format="GLB",
    use_selection=True,
    export_apply=True,
    export_animations=False,
    export_yup=True,
    export_morph=False,
    export_skins=True,
    export_def_bones=True,
    export_materials="EXPORT",
)


def patch_glb(path, edit):
    """Rewrites the JSON chunk of a GLB through `edit(json) -> None`."""
    import json
    import struct
    data = path.read_bytes()
    n = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + n])
    rest = data[20 + n:]
    edit(doc)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    body = struct.pack("<II", len(text), 0x4E4F534A) + text + rest
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body)


def apply_tints(doc):
    for mat in doc.get("materials", []):
        if mat.get("name") in tints:
            mat.setdefault("pbrMetallicRoughness", {})["baseColorFactor"] = tints[mat["name"]]


if tints:
    patch_glb(out, apply_tints)
    print("export_character: tints", {k: [round(c, 3) for c in v[:3]] for k, v in tints.items()})
print("export_character:", out, "meshes", [o.name for o in meshes])
