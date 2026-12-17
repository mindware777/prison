"""Writes the game's color maps for a character_art .blend (workflow step 6).

    "$BLENDER" -b --factory-startup --python-exit-code 1 character_art/head_04_cards.blend \\
        -P tools/blender/bake_character.py -- assets/custom/hero04/v04 body hair eye.L eye.R

For each named mesh, `<out>/<name>_color.png`:

- a material that feeds one image straight into Base Color (iris, hair cards) gives that image as
  it is, with alpha coverage adjusted for the strand atlas;
- anything else (the face: projected tone, stubble and scalp masks mixed in nodes) is baked in
  Cycles to the mesh's UVs as its diffuse color, at 2048². The scalp mask also produces body_orm.png.

Run it on the same file as export_character.py, before or after; it doesn't save the .blend.
"""

import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import game_uv  # noqa: E402

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
if len(args) < 2:
    raise SystemExit("usage: blender -b <file.blend> -P bake_character.py -- <out dir> <mesh> [mesh ...]")
out = Path(args[0]).resolve()
out.mkdir(parents=True, exist_ok=True)
SIZE = 2048


def save_image(img, path, cards=False):
    copy = img.copy()
    if cards:
        # Fiber discards alpha below 0.32. Give each of the eight card
        # strips a dense core that survives minification. Keep fine tips.
        import numpy as np
        w, h = img.size
        rgba = np.empty((h, w, 4), dtype=np.float32)
        img.pixels.foreach_get(rgba.ravel())
        x = abs(((np.arange(w) + .5) * 8 / w) % 1 * 2 - 1)
        t = (np.arange(h)[:, None] + .5) / h
        core = np.clip((.87 - x - .22 * t**3) * 5, 0, 1)
        core *= np.clip((.96 - t) * 7, 0, 1) * np.clip(t * 24, 0, 1)
        rgba[:, :, 3] = np.maximum(core * .88, rgba[:, :, 3])
        copy.pixels.foreach_set(rgba.ravel())
    copy.filepath_raw = str(path)
    copy.file_format = "PNG"
    copy.save()
    bpy.data.images.remove(copy)


scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 4
scene.render.bake.use_pass_direct = False
scene.render.bake.use_pass_indirect = False
scene.render.bake.use_pass_color = True
scene.render.bake.margin = 8

for name in args[1:]:
    ob = bpy.data.objects.get(name)
    if ob is None or ob.type != "MESH":
        raise SystemExit(f"no mesh {name}")
    game_uv.pack(ob)
    mat = ob.active_material
    path = out / f"{name}_color.png"
    img = game_uv.direct_image(mat)
    if img is not None:
        save_image(img, path, name == "hair" and "Strand atlas" in ob.data.uv_layers)
        print(f"bake_character: {name}: {img.name} {tuple(img.size)} -> {path.name}")
        continue
    # Bake: a target image node selected in every material of the mesh.
    target = bpy.data.images.new(f"{name}_bake", SIZE, SIZE, alpha=False)
    target.colorspace_settings.name = "sRGB"
    nodes = []
    for slot in ob.material_slots:
        if slot.material and slot.material.node_tree:
            nt = slot.material.node_tree
            n = nt.nodes.new("ShaderNodeTexImage")
            n.image = target
            for other in nt.nodes:
                other.select = False
            n.select = True
            nt.nodes.active = n
            nodes.append((nt, n))
    bpy.ops.object.select_all(action="DESELECT")
    ob.hide_set(False)
    ob.hide_render = False
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"COLOR"}, use_clear=True, margin=8)
    target.filepath_raw = str(path)
    target.file_format = "PNG"
    target.save()
    if name == "body":
        # The scalp shares the body mesh. Bake its actual coverage so
        # the skin shader doesn't put an oily highlight under the cards.
        nt = mat.node_tree
        scalp = next((n for n in nt.nodes if n.type == "TEX_IMAGE" and n.image
                      and n.image.name == "occipital.png"), None)
        if scalp:
            import numpy as np
            output = next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL" and n.is_active_output)
            surface = output.inputs["Surface"]
            old = surface.links[0].from_socket
            emit = nt.nodes.new("ShaderNodeEmission")
            nt.links.new(scalp.outputs["Alpha"], emit.inputs["Color"])
            nt.links.new(emit.outputs[0], surface)
            target.colorspace_settings.name = "Non-Color"
            for tree, node in nodes:
                tree.nodes.active = node
            bpy.ops.object.bake(type="EMIT", use_clear=True, margin=8)
            nt.links.new(old, surface)
            nt.nodes.remove(emit)
            pixels = np.empty((SIZE, SIZE, 4), np.float32)
            target.pixels.foreach_get(pixels.ravel())
            mask = np.clip(pixels[:, :, 0] * 1.6, 0, 1)
            pixels[:, :, 0] = 1 - .94 * mask
            pixels[:, :, 1] = .55 + .43 * mask
            pixels[:, :, 2] = 0
            pixels[:, :, 3] = 1
            target.pixels.foreach_set(pixels.ravel())
            target.filepath_raw = str(out / "body_orm.png")
            target.save()
    for nt, n in nodes:
        nt.nodes.remove(n)
    print(f"bake_character: {name}: baked {SIZE}² -> {path.name}")
