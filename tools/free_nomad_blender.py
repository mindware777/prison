#!/usr/bin/env python3
"""Blender stage for the Free Nomad character: materials, UV cleanup, export.

Run headless after converting the ASCII FBX with Assimp and running
``tools/gltf_bake_meshes.py`` and ``tools/gltf_scale.py --scale 0.01``:

    ~/App/blender-5.3.0-linux-x64/blender -b --factory-startup \\
        --python tools/free_nomad_blender.py -- step2_m.glb assets/fab/free_nomad/Scavenger.glb

The input GLB is expected to be in metres (scale applied) with mesh nodes
detached to the scene root and textures already prepared by
``tools/free_nomad_textures.py``. The export keeps skins and the "Take 001"
action; afterwards run ``tools/gltf_detach_skinned.py`` so non-skinning
renderers also draw the bind pose at the right place.
"""

from __future__ import annotations

import sys
from pathlib import Path

import bpy

ROOT = Path(__file__).resolve().parent.parent
TEXDIR = ROOT / "assets/fab/free_nomad/Homeless_people/Free_Scavenger/Textures"


def main() -> int:
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if len(argv) != 2:
        print("usage: ... -- input.glb output.glb", file=sys.stderr)
        return 2
    src = Path(argv[0]).resolve()
    out = Path(argv[1]).resolve()

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(src))

    # The glTF importer adds an "Icosphere" helper as a bone custom shape; drop it.
    for obj in list(bpy.data.objects):
        if obj.name.startswith("Icosphere"):
            for arm in [x for x in bpy.data.objects if x.type == "ARMATURE"]:
                for bone in arm.pose.bones:
                    if bone.custom_shape == obj:
                        bone.custom_shape = None
            bpy.data.objects.remove(obj, do_unlink=True)

    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        mesh = obj.data
        print("MESH", obj.name, "uvs", [u.name for u in mesh.uv_layers],
              "colors", [c.name for c in mesh.color_attributes])
        while len(mesh.uv_layers) > 1:
            mesh.uv_layers.remove(mesh.uv_layers[-1])
        if mesh.uv_layers:
            mesh.uv_layers.active_index = 0
            mesh.uv_layers[0].active_render = True
        if mesh.color_attributes:
            mesh.color_attributes.active_color_index = 0
            mesh.color_attributes.render_color_index = 0

    for image in list(bpy.data.images):
        if image.users == 0:
            bpy.data.images.remove(image)

    def load_img(name: str, colorspace: str):
        image = bpy.data.images.load(str(TEXDIR / name), check_existing=True)
        image.colorspace_settings.name = colorspace
        return image

    def reset_mat(mat):
        mat.use_nodes = True
        nodes = mat.node_tree
        nodes.nodes.clear()
        output = nodes.nodes.new("ShaderNodeOutputMaterial")
        output.location = (450, 0)
        bsdf = nodes.nodes.new("ShaderNodeBsdfPrincipled")
        bsdf.location = (120, 0)
        nodes.links.new(bsdf.outputs["BSDF"], output.inputs["Surface"])
        return nodes, bsdf

    def tex_node(nodes, image, loc):
        node = nodes.nodes.new("ShaderNodeTexImage")
        node.image = image
        node.location = loc
        return node

    # --- body (backpack shares this material) ------------------------------
    body = bpy.data.materials.get("01 - Default")
    if body is None:
        raise RuntimeError("body material missing")
    nodes, bsdf = reset_mat(body)
    albedo = tex_node(nodes, load_img("Scavenger_AlbedoTransparency.png", "sRGB"), (-560, 340))
    nodes.links.new(albedo.outputs["Color"], bsdf.inputs["Base Color"])
    normal = tex_node(nodes, load_img("Scavenger_Normal.png", "Non-Color"), (-560, 20))
    nmap = nodes.nodes.new("ShaderNodeNormalMap")
    nmap.location = (-240, 20)
    nodes.links.new(normal.outputs["Color"], nmap.inputs["Color"])
    nodes.links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])
    orm_node = tex_node(nodes, load_img("Scavenger_ORM.png", "Non-Color"), (-780, -330))
    sep = nodes.nodes.new("ShaderNodeSeparateColor")
    sep.location = (-460, -330)
    nodes.links.new(orm_node.outputs["Color"], sep.inputs["Color"])
    nodes.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nodes.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    group = bpy.data.node_groups.get("glTF Material Output")
    if group is None:
        group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        group.interface.new_socket(name="Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
        group.interface.new_socket(name="Thickness", in_out="INPUT", socket_type="NodeSocketFloat")
        group.nodes.new("NodeGroupOutput")
        group.nodes.new("NodeGroupInput")
    occ = nodes.nodes.new("ShaderNodeGroup")
    occ.node_tree = group
    occ.location = (120, -360)
    nodes.links.new(sep.outputs["Red"], occ.inputs["Occlusion"])

    # --- hair (alpha-clipped cards, double sided) --------------------------
    hair_mat = bpy.data.materials.get("Material #11")
    if hair_mat is None:
        raise RuntimeError("hair material missing")
    nodes, bsdf = reset_mat(hair_mat)
    hair = tex_node(nodes, load_img("Scavenger_hair.png", "sRGB"), (-560, 220))
    nodes.links.new(hair.outputs["Color"], bsdf.inputs["Base Color"])
    less = nodes.nodes.new("ShaderNodeMath")
    less.operation = "LESS_THAN"
    less.inputs[1].default_value = 0.113  # Unity _Cutoff
    less.location = (-300, -160)
    sub = nodes.nodes.new("ShaderNodeMath")
    sub.operation = "SUBTRACT"
    sub.inputs[0].default_value = 1.0
    sub.location = (-90, -160)
    nodes.links.new(hair.outputs["Alpha"], less.inputs[0])
    nodes.links.new(less.outputs["Value"], sub.inputs[1])
    nodes.links.new(sub.outputs["Value"], bsdf.inputs["Alpha"])
    hair_mat.use_backface_culling = False

    # --- eyes (source material is transparent black; use dark gloss) --------
    eye = bpy.data.materials.get("Material #13")
    if eye is not None:
        nodes, bsdf = reset_mat(eye)
        bsdf.inputs["Base Color"].default_value = (0.02, 0.02, 0.02, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.2
        bsdf.inputs["Metallic"].default_value = 0.0

    body.name = "Scavenger_Body"
    hair_mat.name = "Scavenger_Hair"
    if eye is not None:
        eye.name = "Scavenger_Eyes"

    out.parent.mkdir(parents=True, exist_ok=True)
    bpy.context.scene.frame_set(0)
    bpy.ops.export_scene.gltf(
        filepath=str(out),
        export_format="GLB",
        use_selection=False,
        export_skins=True,
        export_animations=True,
        export_animation_mode="ACTIONS",
        export_yup=True,
        export_apply=False,
        export_image_format="AUTO",
        export_materials="EXPORT",
        export_vertex_color="ACTIVE",
        export_all_vertex_colors=False,
        export_texcoords=True,
        export_normals=True,
    )
    print("EXPORTED", out, out.stat().st_size)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
