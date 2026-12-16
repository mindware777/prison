# Block 09 barred cell window

Run from the repository root. Uses Blender 5.3 and Python 3 with NumPy and Pillow. Needs the 4K originals of the
Poly Haven CC0 sets `dirty_concrete`, `gravel_concrete`, `peeling_painted_wall`, `rusty_metal` and the `factory_yard`
HDRI from the project's `tools/fetch_assets.py` list.

```bash
BLENDER=~/App/blender-5.3.0-linux-x64/blender
python3 tools/blender/window_maps.py
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/cell_window.py -- game
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/cell_window.py -- final
```

- `game` writes the GLB to `assets/custom/cell_window/` together with 9 PNGs. Without the asset the game falls back to
  the old procedural window.
- `final` makes `cell_window.blend` with textures and HDRI packed, and `arts/renders/cell_window_final.png`. It
  overwrites existing files.
- `block`, `clay`, `neutral`, `preview` and `intro` save review images (composition, shape, neutral light, morning
  sun, the game's intro view) to `/tmp/block09-review/`.
- Blender +Y is outside the cell. The GLB is Y-up with its origin at the middle of the sill; the game places it 1.95 m
  above the floor. Window and back wall are one set; the view outside and the lighting are drawn by the game.
- The GLB nodes `steel`, `stone` and `plaster` find the color (sRGB), normal (OpenGL) and ORM (linear) maps of the same
  name. The `oxide` on welds and washers is a flat color. ORM keeps R at 1, roughness in G and metalness in B.

To check the real-time close-up again, start the game with:

```bash
PRISON_SCENE=0 PRISON_CAM=0.236,2.133,-3.74,-0.054,2.101,-4.1 cargo run --release
```

## character_art export

`export_character.py` exports a Rigify character from `character_art/` to the game (workflow step 7): DEF bones
only, re-parented into one tree, meshes in rest pose without the Blender-only smoothing, multires at its viewport
level, a UV Mapping scale baked into the UVs and a Multiply tint written as the base color factor. The source file
is not saved.

```bash
"$BLENDER" -b --factory-startup --python-exit-code 1 character_art/shorts_03.blend \
    -P tools/blender/export_character.py -- assets/custom/hero03/v03/hero.glb
```

## Block 09 protagonist

The base skeleton, UVs and skin source are the CC0 output of
[VitruvianGodot](https://github.com/ibrews/VitruvianGodot/tree/8b643c3e72f39cb2f775ddeeac1612f70a9e1606/godot_project),
derived from Sean Buckley's and Olaf Delgado-Friedrichs' Vitruvian. It goes in
`assets/characters/VitruvianGodot/godot_project` in this repository; no add-on is needed. Face depth and forearm
sections are corrected against the CC0 male mesh `GEO-body_male_realistic` from
[Blender Studio Human Base Meshes v1.4.1](https://www.blender.org/download/demo-files/), downloaded separately from the
[official mirror](https://mirror.blender.org/demo/asset-bundles/human-base-meshes/).

These commands rebuild the character outputs. They need Blender 5.3, NumPy, Pillow, SciPy and DejaVu Sans Bold. The
photographs also use the `cell_window.blend` made above.

```bash
BLENDER=~/App/blender-5.3.0-linux-x64/blender
mkdir -p assets/characters/BlenderStudio
curl -fLsS https://mirror.blender.org/demo/asset-bundles/human-base-meshes/human-base-meshes-bundle-v1.4.1.zip -o /tmp/human-v1.4.1.zip
echo '811f43accbb31a88266d932f8f5563b2d13586fca0ba2693aad1f5fe582b3515  /tmp/human-v1.4.1.zip' | sha256sum -c -
unzip -j /tmp/human-v1.4.1.zip '*.blend' -d assets/characters/BlenderStudio
python3 tools/blender/hero_maps.py
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/inmate.py -- game
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/inmate.py -- final
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/inmate.py -- studies
```

- `game` writes `assets/custom/block09/hero.glb`, used with the PNGs in the same folder. `src/character/avatar.rs`
  sets the model, height, skeleton type and materials by name. The old inmate model stays as the fallback character
  for dev environments without the file.
- `final` makes `assets/custom/block09/Block09_Inmate_v5.blend` with textures packed and
  `arts/renders/Block09_Cinematic_v5.png`. `studies` adds a near-front 3/4 view and a profile in the same folder.
  `review` and `portrait` write working images to `/tmp/b09hero`.
- In Blender, scalp hair, eyebrows and the short hair on the chin and jawline are separate hair curves you can edit.
  For the game, double-sided hair cards are generated from the same growth areas, and the short beard and fine eyebrow
  hair are baked into the skin. V runs from root to tip. ATLAS applies the same alpha threshold in the color and
  shadow passes; strand motion and hair physics aren't simulated.
- Both sides of a card get the normal of the skin at its root. Reflection along the length is computed from the UVs.
  In ATLAS's HDR scene buffer hair pixels have alpha 0, other surfaces and the sky alpha 1; the composite pass uses
  that mask to apply a 3×3 filter only on hair and its edges. Hand-made cards must follow the same normal and UV
  rules.
- `arts/renders/Block09_Game_v5.png` and `Block09_Game_Profile_v5.png` are 1920×1080 frames of the intro running on
  Vulkan. `Cinematic`, `Portrait` and `Profile` are Cycles renders with individual hairs and indirect light. `assets/`
  and `arts/` aren't tracked by Git, so keep the working files in those folders backed up separately.
- Blender and the game both use 52 Mixamo joints. `Hem.00` to `Hem.11` at the bottom of the shirt are helper joints
  under the pelvis. ATLAS reads their positions corrected by [TinyNeDO](../../third_party/tiny_nedo/README.md) on Vulkan
  and passes them to CPU skinning. Positions and velocities per pose are kept per character instance.
- In the game, start with `PRISON_SCENE=0 PRISON_TRACE=1 cargo run --offline`. The first log lines should show
  `52 of 52 bones mapped`, `TinyNeDO Vulkan reference check` and the correction amounts. Adding `PRISON_NO_CLOTH=1`
  compares plain skinning in the same motion. To pin the camera add
  `PRISON_CAM=0.015,1.296,-1.86,-0.545,1.194,-2.278`.

To check whether the skin at the back of the neck pokes through the shirt when the head turns, pin the camera behind
the bed like this. About 8–9 s into the intro, head and shoulders turn at different angles.

```bash
PRISON_SCENE=0 PRISON_CAM=-1.211,1.304,-2.105,-0.525,1.116,-1.904 cargo run --offline
```

References: [EA Frostbite on strand and card hair](https://www.ea.com/frostbite/amp/news/frostbite-hair-rendering-and-simulation-2),
[Epic's guide to hair cards and meshes](https://dev.epicgames.com/documentation/en-us/unreal-engine/setting-up-cards-and-meshes-for-grooms-in-unreal-engine),
[Epic's short-beard case](https://dev.epicgames.com/documentation/en-us/unreal-engine/digital-humans?application_version=4.27),
[Epic's modular character guide](https://dev.epicgames.com/documentation/unreal-engine/working-with-modular-characters-in-unreal-engine?lang=en-US).

## V6 body and prison uniform

The [work log](WORKLOG.md) records causes, before/after image paths and what was verified. V6 is an outfit draft kept
on its own in `assets/custom/block09/v6/`; the game's `hero.glb` and materials in the parent folder are left as they
are. It reuses the V5 eye, face and hair PNGs and the cell window scene.

```bash
BLENDER=~/App/blender-5.3.0-linux-x64/blender
python3 tools/blender/hero_maps.py uniform
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/inmate.py -- uniform-game
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/inmate.py -- uniform
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/verify_uniform.py
```

- `uniform` makes the editable `Block09_Inmate_v6.blend` and `arts/renders/Block09_Uniform_v6.png`,
  `Block09_Collar_v6.png`. The saved scene's `Block 09 • seated` and `Fold • cotton` cameras show the seated torso and
  the shirt front. Switching the rig to Rest Position shows the cut shape.
- `fitting` makes quick review shots of the front, torso and back without the scalp curves; `tailor` makes review
  shots in the actual seated pose. Both write to `/tmp/b09hero/`.
- `uniform-game` is a separate `v6/hero.glb` plus 17 PNGs in the same folder; keep them together when combining in the
  game. The GLB holds only the person and skeleton, not the scene's bunk and lights. Prison assigns materials by node
  name, so ordinary GLB viewers may show it plain gray.
- `verify_uniform.py` opens the source and the exported model separately and checks packed textures, cameras, hair
  parent joints, mesh structure, UVs, skin weights, hem connections and hair alpha. Every runtime pose and clothing
  intersection still needs a separate review.

## V6 motion review

`uniform-source` saves the same editable scene as `uniform` and skips the render. After exporting a new GLB, the
commands below make a review video separate from the game. They copy the working tree's character code and build
scripts to a temporary folder and put the V6 paths and pose lookups only into that copy, so the game's V5 model and
code stay as they are.

ATLAS must be next to the repository at `../atlas`. Needs local Cargo dependencies, the game assets, Vulkan, Xvfb, xwd,
FFmpeg with libx264 and the Noto Sans CJK font. The example uses Mesa's software Vulkan driver; drop
`VK_DRIVER_FILES` to use the system default device. A full capture needs about 1.2 GB of temporary space.

```bash
REVIEW=$(mktemp -d /tmp/block09-motion.XXXXXXXX)
python3 tools/blender/motion/stage.py "$REVIEW"
(
    cd "$REVIEW" || exit 1
    STEP=1 PRISON_TRACE=1 VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json \
        xvfb-run -a -s "-screen 0 1280x720x24" ./review
)
python3 tools/blender/motion/inspect_motion.py "$REVIEW"
python3 tools/blender/motion/publish.py "$REVIEW"
```

- `STEP=0` computes animation and cloth and keeps only the coordinate logs. `STEP=10` reviews every tenth frame.
  `publish.py` uses the full `STEP=1` capture.
- `trace.csv` holds time and travel, `source.csv` the heights of the source skeleton's joints, `bones.f32` the V6 joint
  matrices without forward travel; the name for each column is in `joints.txt`. Measure with the same GLB as the
  capture.
- Floor lines are 25 cm apart. Forward speed is measured on the middle side view. All three views draw the pose at the
  same moment. Each motion starts on its own. Chairs, walls, the game's transition blending and seat height
  correction are outside the review.
- `arts/renders/Block09_Motion_v6.mp4` has 24 poses per second and a 0.5× replay at the end. The six source frames are
  in `arts/renders/motion/After_*.png`. Detailed observations and limits are in the [work log](WORKLOG.md).

## Prison compound

The layout is in `tools/building/plan.py` and the geometry in `tools/building/compound.py` (plain Python, no Blender).
`prison.py` turns the result into Blender objects to export or render. Details are in
[docs/prison-plan.md](../../docs/prison-plan.md).

```bash
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/prison.py -- game
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/prison.py -- review cycles [shot names...]
```

- `game` makes `assets/custom/prison/prison.glb` and `prison.blend` for review. It exports vertex colors (edge shading)
  only, no materials. Node names are `material__class__group`.
- `review` makes `arts/renders/prison_*.png`. The shots are `plan`, `aerial`, `front`, `spine`, `cellhouse`, `tiers`,
  `industries` and `yard`; naming some renders only those. Without `cycles` it renders with EEVEE. Block 09, the mess
  hall, the laundry and the first stretch of the spine are built by the game, so they're stood in for by gray masses.

## Demo location props

`props.py` makes the props for the mess hall (tray sets, steam tables, kitchen), the laundry (washers, dryers, carts,
work tables), the dayroom (tables, guard desk, chairs) and the yard (bench, pull-up bars, dip bars, hoop, flood lights,
watchtower).

```bash
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/props.py -- game [names...]
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/props.py -- review [names...]
```

- `game` writes `assets/custom/props/<name>.glb`. Object names are material names; `src/props.rs` maps them to Kit
  materials.
- `review` renders `arts/renders/props/<name>.png` under HDRI light.
- AO is baked into vertex colors with Cycles; the subdivision spacing is `res` in `PROPS`. The game builds up to three
  simplified tiers per part at load time (see "Rendering by distance" in the main README), so dense detail costs
  little far away, but it still fills the shared vertex pool.

## V7 full-body uniform

The [full-body fitting guide](wardrobe/README.md) covers the Studio mannequin, GarmentCode panels, CPU drape,
Vulkan motion review and contact measurements. The new files live under `assets/custom/block09/v7/`. Pass `v7`
to both motion scripts and `-- v7` to the Blender verifier. The default commands above still target V6.

## V8 neck and shoulders

[Rebuild and compare V8](wardrobe/README.md#v8-neck-and-shoulders) from the saved V7 files. The comparison
uses the same camera and KinemIQ frames for each version. The live avatar selection is unchanged.
