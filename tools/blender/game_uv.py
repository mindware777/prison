"""One 0..1 UV atlas for a character mesh laid out in UDIM-style tiles.

The character_art body keeps each part in its own UV tile (head in tile 0, torso and limbs in
tiles 1..8, the right side mirrored two rows up). The game samples one texture with repeat, so
for export and for baking the tiles are packed into one square: the head tile gets a quarter of
it, every other tile a sixteenth. Mirrored tiles (rows 2 and 3) share their row 0/1 twin's cell.
Both bake_character.py and export_character.py call `pack`, so the bake and the GLB agree.
"""

import math


def direct_image(mat):
    """The image wired straight into Base Color (one hop through a scale
    allowed, the hair's per-card shade), if that's all there is to it. Such
    a material repeats the image per tile in Blender as the game does, so it
    needs neither a bake nor packing."""
    if not (mat and mat.node_tree):
        return None
    nt = mat.node_tree
    bsdf = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if not bsdf:
        return None
    src = next((l.from_node for l in nt.links if l.to_node == bsdf and l.to_socket.name == "Base Color"), None)
    if src and src.type == "VECT_MATH":
        src = next((l.from_node for l in nt.links if l.to_node == src and l.to_socket == src.inputs[0]), None)
    return src.image if src and src.type == "TEX_IMAGE" and src.image else None


def baked(ob):
    """Whether the mesh's color is baked (its material is more than one image)."""
    mats = [s.material for s in ob.material_slots if s.material]
    return bool(mats) and any(m.node_tree and direct_image(m) is None for m in mats) and not any(
        n.type == "MAPPING" for m in mats if m.node_tree for n in m.node_tree.nodes)


def tiles_of(me, uv):
    keys = set()
    for p in me.polygons:
        n = len(p.loop_indices)
        cu = sum(uv[i].uv[0] for i in p.loop_indices) / n
        cv = sum(uv[i].uv[1] for i in p.loop_indices) / n
        keys.add((math.floor(cu), math.floor(cv)))
    return keys


def pack(ob, name="Game"):
    """Adds UV layer `name` with the packed atlas and makes it the only one
    (and active). Returns False if the mesh already fits in 0..1 or isn't
    baked."""
    if not baked(ob):
        return False
    me = ob.data
    src = me.uv_layers.active
    uv = src.data
    tiles = tiles_of(me, uv)
    if tiles <= {(0, 0)}:
        return False
    # Mirrored rows share a cell: tile (u, v) -> (u, v % 2).
    unique = sorted({(u, v % 2) for u, v in tiles})
    head = (0, 0)
    quarter = [(x * 0.25, y * 0.25) for y in range(4) for x in range(4) if not (x < 2 and y >= 2)]
    cells = {head: ((0.0, 0.5), 0.5)}
    rest = [t for t in unique if t != head]
    if len(rest) > len(quarter):
        raise SystemExit(f"game_uv: {ob.name}: {len(unique)} tiles, room for {len(quarter) + 1}")
    for t, o in zip(rest, quarter):
        cells[t] = (o, 0.25)
    new = me.uv_layers.new(name=name)
    out = new.data
    for p in me.polygons:
        n = len(p.loop_indices)
        cu = sum(uv[i].uv[0] for i in p.loop_indices) / n
        cv = sum(uv[i].uv[1] for i in p.loop_indices) / n
        tu, tv = math.floor(cu), math.floor(cv)
        (ox, oy), size = cells[(tu, tv % 2)]
        for i in p.loop_indices:
            u, v = uv[i].uv
            out[i].uv = (ox + (u - tu) * size, oy + (v - tv) * size)
    keep = new.name
    for layer in [l for l in me.uv_layers if l.name != keep]:
        me.uv_layers.remove(layer)
    me.uv_layers.active = me.uv_layers[keep]
    me.uv_layers[keep].active_render = True
    print(f"game_uv: {ob.name}: {len(tiles)} tiles packed into {len(cells)} cells")
    return True
