# Character workflow

How a playable or crowd character goes from a CC0 base mesh to the game. Everything is authored in Blender; the game
only loads, attaches, dyes and animates what Blender exports. If a step looks wrong in Blender it will look wrong in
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
| 5. Hair and beard | Style parts on the head bone | Every style follows the head and neck |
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
4. UVs: keep the base mesh's UV islands where possible (skin textures and the face overlays depend on them).

**Body lock.** After this, the body and head topology and UVs are frozen. Proportions can still change through the
rest pose of the skeleton, not by moving vertices.

Do not use extracted game assets, or fit a face or body to a ripped model or a real or existing character. A character
must be original; references are for anatomy and style, not for matching.

## 2. Rig (Rigify) and animation check

1. Add the Rigify human metarig, fit the bones to the body (joint centers, not the skin surface) and generate the rig.
2. Skin the body with automatic weights, then fix them by hand: shoulders, armpits, elbows, wrists, fingers, hips,
   groin, knees, neck. Weights: at most 4 influences per vertex, normalized.
3. The game contract is Rigify's **deform skeleton**, not its controls. **Do not use a Mixamo rig and do not rename
   Rigify bones to Mixamo names.** Keep the generated `DEF-` names (`DEF-spine`, `DEF-upper_arm.L`, `DEF-thigh.L`,
   `DEF-f_index.01.L` …), export only deform bones (no controls, `ORG-` or `MCH-` bones), and add a Rigify mapping
   next to the game's motion table in `src/character.rs` (`Skeleton::Rigify` + `UE_TO_RIGIFY`): the KinemIQ clips'
   52 UE mannequin roles map onto the matching Rigify `DEF-` bones. The game resolves bones by contract role
   (`Head` for hair, hips/thighs for facing, …), not by a hard-coded rig name. Unmapped `DEF-` bones (face, extra
   spine, …) simply stay in their rest pose.
   Extra helper joints (like the shirt's `Hem.00`–`Hem.11` under the hips) are allowed; give them stable names.
4. Animation check in Blender: play the test set and look for collapsing volume, candy-wrapper twists and popping.
   - Walk, run, sit, crouch, arms overhead, arms crossed, punch, look left/right/up/down, head tilt.
   - The game's motions come from the KinemIQ library (`assets/animations/kinemiq`); retarget a few of them onto the rig.
5. Animation check in the game (the retarget log must say `52 of 52 bones mapped`):

   ```bash
   PRISON_SCENE=0 PRISON_TRACE=1 cargo run --release
   ```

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

Styles are separate parts the game picks and dyes (`src/character/groom.rs`), not part of the body.

1. Build each style on the locked head in rest pose: hair curves in Blender for the look, converted to cards for the
   game (see `tools/blender/hair_styles.py` and `tools/blender/groom.py`).
2. Card rules: texture V runs from root (0) to tip (1); both windings carry the skin normal at the root; alpha is cut at
   the engine's fiber threshold; the atlas is neutral enough to be dyed.
3. Short hair, stubble and the scalp under every style are masks on the face skin, not cards
   (`hero_maps.py hair`: R scalp, G beard and jaw stubble, B chin).
4. Weights follow the skin: each hair vertex takes the weights of the nearest skin vertex, so a beard moves with the
   neck and the scalp stays on the head bone. Long hair adds spring bones.
5. Files: `assets/custom/hair/hair_<style>.glb` and `beard_<beard>.glb`, ids from `src/look.rs`.
6. Check: every style with the head turned, tilted and pitched; no gap or poking at the hairline, ears, jaw and neck.

## 6. Textures

Texturing can run alongside steps 4–5 once the parts it covers are locked.

1. Bake from the sculpt to the game mesh: normal (OpenGL, +Y), ambient occlusion, curvature for masks.
2. Paint the materials (skin, cloth, leather, metal) in Blender or another texture tool.
3. Per part, three maps named after the node: `{node}_color.png` (sRGB), `{node}_normal.png` (linear),
   `{node}_orm.png` (linear: R occlusion, G roughness, B metalness). 2048² for face and body, less for small parts.
4. Judge them under the game's lighting, not only in Cycles: Cycles renders individual hairs and full indirect light,
   the game does not.

## 7. Export

1. glTF binary, Y up, skins and shape keys on, only the Rigify deform skeleton (`DEF-` bones; no controls, `ORG-` or
   `MCH-` bones) and the character's meshes (no scene, lights or cameras). In Blender's glTF exporter enable
   *Deformation Bones Only*.
2. Node names are the contract with `src/character/avatar.rs`, which assigns materials by node name (`face`, `body`,
   `eye`, `shirt`, `pants` ...). Keep them stable between versions.
3. Put the GLB and its PNGs together under `assets/custom/<character>/<version>/`. `assets/` is not in Git; back it up
   separately.
4. Run the export check (like `tools/blender/verify_uniform.py`): skin influences, unweighted vertices, UVs, missing
   textures, card UV direction, joint names.

## 8. In-game check

```bash
# Character screen still (portrait.mp4 and still.png in the output folder)
PRISON_VIDEO=out/look PRISON_VIDEO_FRAMES=30 PRISON_PORTRAIT=1 cargo run --release --features video

# A scene in motion
PRISON_SCENE=0 cargo run --release
```

Check skin, eyes, hair edges and clothing at the character screen distance and at gameplay distance, in the morning
cell light and at night, standing, walking and sitting. Full demo renders are made separately once a version is
signed off.

## Roles

| Who | Does |
|---|---|
| Astra | Art and direction: body type, sculpt, outfit design, face, hair styles, textures; signs off each gate |
| Claude | Scripts and engine: build and export scripts, check scripts, weight transfer, game integration, small debug renders |
| DeepSeek | Full and demo renders |
