# Character workflow

How a playable or crowd character goes from a CC0 base mesh to the game. Everything is authored in Blender; the game
only loads, shades and animates what Blender exports. If a step looks wrong in Blender it will look wrong in
the game, but looking right in Blender is not enough: every step ends with a check in motion, and the last one in the
engine.

The order matters because later work sits on earlier work. Textures are painted on UVs and skin weights are stored per
vertex, so changing the mesh after either of them means redoing both. The **lock** checkpoints below mark the points
after which the topology and UVs of a part must not change.

| Step | Output | Gate |
|---|---|---|
| 1. Base body | Body and head mesh in the target proportions | Body lock |
| 2. Rig and animation check | Rig, skin weights, deform skeleton | Moves cleanly in every test clip |
| 3. Clothing and animation check | Outfit meshes, weights, hidden body parts | Outfit lock |
| 4. Face | Facial detail, eyes, teeth, expression shape keys | Blinks and talks without tearing |
| 5. Hair and beard | One hair style (and beard) on the head | Follows the head and neck |
| 6. Textures | Final color, normal and ORM maps | Reads right under the game's lighting |
| 7. Export | GLB and PNGs in `assets/custom/...` | Export check script passes |
| 8. In-game check | Portrait and scene renders | Signed off by art direction |

## 1. Base body (CC0 mesh, then the body type)

1. Start from a Blender Studio human base mesh (CC0).
2. Model the wanted body type: height, build, shoulders, belly, hands, feet. Sculpt on a copy and keep the base
   topology; only add edge loops where joints bend (shoulders, elbows, knees, hips, neck).
3. Scene conventions, so everything downstream lines up:
   - Meters, Z up, the character faces −Y, feet on the ground at the origin.
   - One rest pose for everything (A or T pose, the base mesh's own), applied scale and rotation.
   - The head is part of this mesh. Its shape, the neck seam and the head UVs are decided here, not in step 4:
     hair, beards and hats are all fitted to this head.
4. UVs: keep the base mesh's UV islands where possible (the skin textures depend on them).

**Body lock.** After this, the body and head topology and UVs are frozen. Proportions can still change through the
rest pose of the skeleton, not by moving vertices.

Do not use extracted game assets, or fit a face or body to a ripped model or a real or existing character. A character
must be original; references are for anatomy and style, not for matching.

## 2. Rig (Rigify) and animation check

1. Use **Rigify**. Start with the human metarig and keep only the components the character needs for its movements.
   Fit the bones to the joint centers and generate the rig.
2. Skin the body with automatic weights, then fix them by hand: shoulders, armpits, elbows, wrists, fingers, hips,
   groin, knees, neck. Weights: at most 4 influences per vertex, normalized.
3. Animate with Rigify controls in Blender. Keep the generated `DEF-` names for the deform bones the character uses.
   There is no fixed bone count or required mapping to another skeleton.
4. In Blender, test the character's movements and watch for volume loss, twisting and popping. Examples include
   walking, running, sitting, crouching, raising or crossing the arms, punching, turning the head and tilting it.
5. Check the same movements in the game. Confirm that the poses and joint deformation match Blender. Export
   (step 7) and open the **character viewer** (title menu → Character viewer, or `PRISON_VIEWER=1`): the character
   plays every library motion in the cell block or the yard while the camera orbits it.

   ```bash
   PRISON_VIEWER=1 cargo run --release
   ```

   Smooth and Corrective Smooth modifiers, B-bone segments and pose-driven shape keys only exist in Blender. The game
   skins linearly with at most 4 joints per vertex, so judge joints in the viewer, not in Blender alone.

## 3. Clothing and animation check

1. Model the outfit over the rest-pose body (the prison uniform is built by `tools/blender/wardrobe/`). Keep a small
   gap to the skin; thickness comes from the cloth mesh, not from pushing the body in.
2. Copy skin weights from the body to each garment (Data Transfer, nearest face interpolated), then fix hems, collars
   and cuffs by hand.
3. Delete or hide the body under the clothes where it can never be seen; it stops skin poking through.
4. Parts that swing (shirt hem, coat tails, skirts) get helper joints driven at runtime (the hem uses TinyNeDO, see
   `third_party/tiny_nedo`) or spring bones; keep them out of the deform skeleton's core names.
5. Repeat the step 2 animation set, with the outfit on, in Blender and in the game. Watch shoulders, elbows, knees,
   the waist when sitting, and the collar when the head turns.

**Outfit lock.** After this, garment topology and UVs are frozen.

## 4. Face

The head shape is fixed since step 1; this step adds what sits on it.

1. Facial detail: sculpted forms (brows, eyelids, nose, lips, ears) baked to normal maps, so the topology stays.
2. Eyes and teeth as separate parts with their own nodes (`eye`, `iris` ...), skinned to the head.
3. Expression shape keys. The game blinks with any of `blink`, `Blink`, `eyeBlink_L`/`eyeBlink_R` or `eyesClosed`;
   ARKit names are recommended for anything further (mouth, brows).
4. Check: blink, open the mouth, smile, frown, in profile and from below; nothing tears at the eyelids or lips.

## 5. Hair and beard

Each character has one hair style (and beard, if any), authored with the character and exported in the same GLB as
its own node (`hair`). There is no in-game style choice.

1. Groom on the locked head in rest pose: hair curves in Blender for the look, converted to cards for the game (see
   `tools/blender/groom.py`, which makes the hero's crop and chin tuft).
2. Card rules: texture V runs from root (0) to tip (1); both windings carry the skin normal at the root; alpha is cut at
   the engine's fiber threshold. The atlas is `hair_color.png` next to the GLB.
3. Very short hair, stubble, brows and the scalp under the hair are painted into the face texture, not cards (see
   `tools/blender/hero_maps.py`).
4. Weights follow the skin: each hair vertex takes the weights of the nearest skin vertex, so a beard moves with the
   neck and the scalp stays on the head bone. Long hair adds spring bones.
5. Check with the head turned, tilted and pitched: no gap or poking at the hairline, ears, jaw and neck.

## 6. Textures

Texturing can run alongside steps 4–5 once the parts it covers are locked.

1. Bake from the sculpt to the game mesh: normal (OpenGL, +Y), ambient occlusion, curvature for masks.
2. Paint the materials (skin, cloth, leather, metal) in Blender or another texture tool.
3. Per part, three maps named after the node: `{node}_color.png` (sRGB), `{node}_normal.png` (linear),
   `{node}_orm.png` (linear: R occlusion, G roughness, B metalness). 2048² for face and body, less for small parts.
4. Judge them under the game's lighting, not only in Cycles: Cycles renders individual hairs and full indirect light,
   the game does not.
5. `tools/blender/bake_character.py` writes the color maps from the source file. A material that is one image
   into Base Color is copied directly. For the eight-strip `Strand atlas`, the bake strengthens alpha inside
   each ribbon to keep coverage in smaller mip levels. The exporter adds reversed triangles with matching
   normals for these cards. Cycles bakes the face color to `body_color.png` and the scalp mask to
   `body_orm.png` for occlusion and roughness at 2048². A mesh laid out in UDIM-style tiles (the body: head
   in tile 0, limbs in tiles 1–8, the right side mirrored two rows up) is packed into one atlas first
   (`tools/blender/game_uv.py`: head a quarter, every other tile a sixteenth); the export packs it the same way:

   ```bash
   "$BLENDER" -b --factory-startup --python-exit-code 1 character_art/head_04_cards.blend \
       -P tools/blender/bake_character.py -- assets/custom/hero04/v04 body hair eye.L eye.R
   ```

## 7. Export

1. Export the character's meshes and only the Rigify `DEF-` bones needed for deformation and their hierarchy.
   Include helper joints only where clothing or hair needs them. Leave out controls, `ORG-` and `MCH-` bones,
   lights and cameras. Use glTF binary, Y up, with skins, shape keys and *Deformation Bones Only* enabled.
   `tools/blender/export_character.py` does this for a `character_art/` file. It also re-parents the DEF bones
   Rigify leaves without a deform parent (thighs, shoulders, upper arms), so the legs follow the hips and the arms
   the chest:

   It keeps what static shape keys add at rest (e.g. "Lid fit") and skins parts parented to a bone (the eyes) to
   that bone. The player's GLB takes multires level 1, the crowd's (`cast.glb`, same folder and maps) level 0:

   ```bash
   for v in hero:1 cast:0; do
     "$BLENDER" -b --factory-startup --python-exit-code 1 character_art/head_04_cards.blend \
         -P tools/blender/export_character.py -- assets/custom/hero04/v04/${v%%:*}.glb ${v#*:}
   done
   ```
2. Node names are the contract with `src/character/avatar.rs`, which assigns materials by node name (`face`, `body`,
   `eye`, `shirt`, `pants` ...). Keep them stable between versions.
3. Put the GLB and its PNGs together under `assets/custom/<character>/<version>/`. `assets/` is not in Git; back it up
   separately.
4. Run the export check (like `tools/blender/verify_uniform.py`): skin influences, unweighted vertices, UVs, missing
   textures, card UV direction, joint names.

## 8. In-game check

```bash
# Character viewer, interactive: ← → motion, Q E / drag orbit, ↑ ↓ height, Z / wheel zoom,
# 1-6 preset views, P place (cell block morning/night, yard), Tab character, Space auto, T turntable
PRISON_VIEWER=1 cargo run --release

# Character viewer recorded: every motion on a turntable (viewer.mp4)
PRISON_VIDEO=out/viewer PRISON_VIEWER=1 cargo run --release --features video

# One still: motion 4 (walk) from preset view 3 (side), place 1 (still.png)
PRISON_VIDEO=out/walk PRISON_VIDEO_FRAMES=20 PRISON_VIEWER=4 PRISON_VIEWER_VIEW=3 PRISON_VIEWER_PLACE=1 \
    cargo run --release --features video

# A scene in motion
PRISON_SCENE=0 cargo run --release
```

Check skin, eyes, hair edges and clothing at the viewer's close-up distance and at gameplay distance, in the morning
cell light and at night, standing, walking and sitting. Full demo renders are made separately once a version is
signed off.

## Roles

| Who | Does |
|---|---|
| Astra | Art and direction: body type, sculpt, outfit design, face, hair, textures; signs off each gate |
| Claude | Scripts and engine: build and export scripts, check scripts, weight transfer, game integration, small debug renders |
| DeepSeek | Full and demo renders |
