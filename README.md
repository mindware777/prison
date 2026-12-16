# Prison

A **GTA-style 3D open world** that starts with the player as a prison inmate.

- Engine: **ATLAS** (Rust + Vulkan 1.3), PC target (moved over from Godot 4.6)
- Goal: environment visuals close to GTA 6; start in the cell block and yard, then grow into a city
- Current stage: **Prison demo**: scenes 1–7 are all playable (choices carry into the next scene; graphics are blockout)
- Languages: English is built in; picking Korean in Options downloads its language pack, applied after a restart

## Running

```bash
python3 tools/make_fonts.py   # once: NotoSansKR variable font → Regular/Medium/Bold static instances (needs fontTools)
cargo run --release           # builds the ../atlas engine as a path dependency
```

| Key | Action |
|---|---|
| `↑ ↓` · `Enter` | Menu (title: Start / Character / Options / Quit) |
| Character screen | `← →` choice · `↑ ↓` item (avatar V8 / Mira, hairstyle, beard, hair color, skin tone) · `Q E` turn · `Z` face/full body · `Enter` apply · `Esc` back. The choice is saved to `look.cfg` in the user data folder and used in every scene |
| `N` / `B` / `R` | Next scene / previous scene / restart |
| `1` `2` `3` or `↑ ↓` + `Enter` | Dialogue choices |
| `Space` | Skip the intro |
| `WASD` · mouse · `Shift` · `E` | Move · look · run · interact |
| `F1` | HUD on/off (for filming) |
| `F3` | Population sim overlay (map of every inmate and guard, LOD tiers, cost) |
| `F12` | Developer window (dev builds only): once = FPS and frame time, twice = full panel (render options, debug views, scene jump, story values; ↑↓←→/Enter), three times = close |
| `Esc` | Pause menu (Continue / Options / Title / Quit) |

Language, resolution and volume are changed in **Options** and saved to `settings.cfg`; like the resolution,
they **apply after a restart**. Picking Korean downloads `lang/ko.lang` from GitHub
(`raw.githubusercontent.com/mindware777/prison/main/lang/`), checks it, and installs it in the user data folder
(`~/.local/share/prison/lang/`, on Windows `%APPDATA%\prison\lang\`).
Vsync and the audio device (`vsync`, `audio_device`) are edited in `settings.cfg` directly.
Sound goes through ALSA on Linux (`libasound2`; routed to PipeWire/PulseAudio when they run) and WASAPI on Windows.
Scene notes are in [docs/first-scene.md](docs/first-scene.md) (scene 1) and [docs/demo.md](docs/demo.md) (scenes 2–7,
choices and outcomes, language packs); engine graphics features still needed are in
[docs/graphics-todo.md](docs/graphics-todo.md); the prison-wide NPC simulation is described in
[docs/sim-architecture.md](docs/sim-architecture.md) (`prison --sim-bench` runs a day without the renderer).

## Release build (Linux)

```bash
python3 tools/package.py      # → dist/prison-<version>-linux-x86_64.tar.gz
```

`cargo build --profile dist` (LTO, strip) → `prison --bake` pre-cooks only what the game actually reads into a single
`data/prison.apak` (no source assets, art or tools) → adds README, CREDITS and licenses and compresses → unpacks into a
temporary folder and runs it with an empty home. CREDITS is generated from the list of source files in the pack, and
the build fails if a file has no credit (add it to `CREDITS` in `tools/package.py`). Baking and the check run
headless when xvfb is available.

A release build reads only `data/prison.apak` next to the executable, keeps settings in `~/.config/prison/` and
language packs in `~/.local/share/prison/lang/`. A source checkout keeps using `assets/`, `cooked/` and `settings.cfg`.

## Automatic demo recording

```bash
python3 tools/record_demo.py
```

Plays the game through in demo order while recording, and uses the FilmCraft CLI to build a roughly 5-minute
`demo/prison-demo.mp4` and an editable `demo/prison-demo.fcproj`. The default is a quick draft at
640×360 · 15 fps · 900 kbps; `--width 1920 --height 1080 --fps 30 --bitrate-kbps 12000` gives a high-quality output.
Raw clips and logs go to `demo/clips/`, the FilmCraft command log to `demo/build.log`, and the verification result to
`demo/verification.json`. Main options: `--target-seconds 300`, `--output-dir demo`, `--width 640`, `--height 360`,
`--fps 15`, `--bitrate-kbps 900`, `--record-only`, `--assemble-only`, `--timescale 1.0`, `--audio`, `--build`.

## Video mode (offline frame dump)

```bash
tools/record_video.sh                          # scenes 1–7, 960×540, 30 fps → out/video/<time>/
SCENES=3-4 tools/record_video.sh out/laundry   # some scenes only
HUD=0 tools/record_video.sh out/clean          # no HUD or subtitles
SIZE=1920x1080 FPS=60 CRF=18 tools/record_video.sh out/hq   # high quality
```

Not real time: **every frame is 1/FPS s of game time**, and every frame is read back from the GPU and piped to
ffmpeg (libx264). Slow rendering only makes the recording take longer; the video never stutters (with software
rendering at 960×540, about 0.4 s per frame → about 12 s per second of video). Every scene plays itself (the same
autopilot as `PRISON_AUTO`) and chains into the next, and each scene is written to its own file — `scene_01.mp4` …
`scene_07.mp4` and the ending `end.mp4` — for editing. Key hints and the skip button are hidden; sound isn't recorded.

- Compiled only with the cargo feature `video` (`--target-dir target/video`). Normal builds and `tools/package.py`
  releases contain no video-mode code.
- The output size is the virtual X screen the script starts (`SIZE`). The 3D resolution and shadow quality are in
  `video.cfg` in the output folder (written with low-quality defaults on the first run: `render_width/height` 960×540,
  `shadow_resolution` 1024, `shadow_filter` 0, `draw_distance` 0.8); raise them there.
- Environment (set by the script): `PRISON_VIDEO=<folder>`, `PRISON_VIDEO_FPS`, `PRISON_VIDEO_SCENES` (`1-7`),
  `PRISON_VIDEO_CRF` (23), `PRISON_VIDEO_HUD` (`0` hides it).
- Progress goes to `<folder>/game.log`: every 150 frames, update/render time, draw count and triangle count.

## Rendering by distance

Quality is split by distance from the camera: ultra-close gets the original, and farther away detail is cut as far as
it stops being visible on screen.

| Range | Shading (engine `Quality`) | Characters (`character.rs`) | Props (`props.rs`) |
|---|---|---|---|
| Ultra-close, to 1.5 m | Shadow PCF one step softer (inside `lod_near`, 4 m) | Original mesh | Original mesh |
| Close, to 5 m | Normal maps and PCF as is | Original mesh | First simplified tier from where its error is ≈1 px |
| Mid, 5–25 m | 〃 | LOD1 (about 35%), LOD2 (about 14%) from 15 m; shadows from an LOD2 proxy, only within 20 m | Each tier clustered 3× coarser (up to 3 tiers) |
| Far, 25 m+ | 1-tap shadows; normal maps fade out over 25–37.5 m (`lod_far`) | A baked pose of LOD2 shared by everyone on the same clip frame (no skinning, instanced); dithered out from 90 m | No shadows beyond size × 12 m (per part, 2–60 m) |

- Tier switches crossfade: past a draw's `max_distance` the outgoing tier dissolves over `lod_fade` (15%) of the
  distance while the incoming one fills in the complementary pixels of a 4×4 ordered dither, so nothing pops. Shadows
  switch hard at the threshold.
- Far crowd poses (`Rig::far_pose`): each looping clip is cut into frames at 10 per second (6–32 per clip), each frame
  is LOD2 deformed once into a static mesh and cached per rig (256 at most), and every body beyond 25 m draws the
  frame nearest its clip time. Bodies in a crossfade or a one-shot clip keep skinning LOD2.
- Thin detail (cell-front and window bars, railings, fence wire): split into 4 m cells and dropped, crossfading out,
  where the bars would be thinner than a pixel at the current resolution (`DrawParams::thickness`). Speed over
  detail: a 3 cm bar goes at about 14 m at 540 lines (times `draw_distance`), fence wire within a few metres.
- Everything: culled when smaller than `min_pixels` (1 px) on screen, and from the shadow map below 2 px. The shading
  tier distances (`lod_near`, `lod_far`) and batch draw distances are multiplied by `draw_distance`.
- `DrawParams.shadow_distance` is a per-draw shadow distance (0 = unlimited); `DrawParams.shadow_only` draws a
  shadow-only proxy mesh.
- Simplified meshes are made at load time by `atlas::asset::simplify` (grid vertex clustering that keeps skinning).
  The prison compound (`compound.rs`) has its own draw and shadow distances per detail class.
- Forest outside the wall (`src/treeline.rs`): about 4,800 pines and aspens in a band 38–200 m out, each two crossed
  alpha-cut cards (8 triangles) from the Sierra Water foliage atlas, chunked by 80 m for culling, unshadowed.
- Crowds: at most `GATHER_MAX` (16) crowd bodies per scene, and at most `CLOSE_MAX` (8) of them within
  `CLOSE_RADIUS` (6 m) of the player, where they'd be full-detail meshes (`scenes/play.rs`). Other agents keep living in
  the sim without a body. A body keeps its agent while the agent stays in the place (no reshuffling as the player
  moves), and bodies appear or vanish only outside the camera's view.
- Walking (`scenes/nav.rs`): an occupancy grid rasterized from the colliders (grown by the body radius), A* plus string
  pulling. The autopilot, scripted walks and the crowd follow these routes around tables and stools; sitting down and
  standing up slide between the stand point and the seat.
- Fights (first draft, `character/strike.rs`): bodies are capsules on the posed skeleton, strikers are spheres on the
  fists or the held tool (`Weapon`: fist, baton, tray, chair, each with an effective mass and swing speed), and a hit
  carries mass × speed of momentum. It bends the joints above the part it lands on (r × J on damped springs back to
  the animation), pushes the body, and enough of it in a short time knocks the body down; it lies limp, then gets up.
  Swings hit whoever is in the way, not only the target. The player punches with F or the left mouse button (the
  developer panel picks the weapon and swing strength); a first punch starts a fight in the sim. There are no punch
  clips yet: a punch is the generic reach clip with the arm thrown at the opponent. The engine only has a slot for
  this (`atlas::physics::impact`) until it gets an active-ragdoll solver.
- Dialogue shots (`Play::hush`): while someone speaks or a choice is open, the floor behind the conversation in frame
  is closed to the crowd. Bodies route around it and anyone already inside holds still (seated ones stay seated), so
  nobody walks through the background. Guards running to a fight and brawlers are exempt.

## Assets

Assets live in `assets/` and aren't committed to Git (size and licensing).
See [ASSETS.md](ASSETS.md) for sources, licenses and manual downloads,
[FAB_ASSETS.md](FAB_ASSETS.md) for the Fab category library,
[THIRD_PARTY_ASSETS.md](THIRD_PARTY_ASSETS.md) for CC BY credits,
[docs/character-pipeline.md](docs/character-pipeline.md) for the character conversion and skinning plan, and
[docs/prison-plan.md](docs/prison-plan.md) for the prison compound layout and how it is generated.

The prison compound (cell houses 1–8, the spine, facilities, perimeter) is a GLB baked in Blender. Build it once in a
new checkout; without it the game falls back to the old backdrop.

```bash
python3 tools/building/materials.py    # assets/custom/building/ material textures
~/App/blender-5.3.0-linux-x64/blender -b --factory-startup --python-exit-code 1 \
    -P tools/blender/prison.py -- game  # assets/custom/prison/prison.glb
~/App/blender-5.3.0-linux-x64/blender -b --factory-startup --python-exit-code 1 \
    -P tools/blender/props.py -- game   # assets/custom/props/*.glb (demo location props)
```

- Character test target: Free Nomad `assets/fab/free_nomad/Scavenger.glb`
  (CC BY 4.0, 1.68 m, 51 bones, `Take 001`, 4K PBR)

```bash
python3 tools/fetch_assets.py          # download every CC0 asset (about 2 GB)
python3 tools/fetch_assets.py --list   # show the download list

python3 tools/fetch_fab.py             # free Fab assets (GLB)
python3 tools/fetch_fab.py --png       # + convert textures to PNG for ATLAS
```

- Poly Haven / ambientCG / KinemIQ / Kenney / VitruvianGodot: **CC0**
- Fab CC BY 4.0: usable with credit (`THIRD_PARTY_ASSETS.md`)
- Fab Standard / Megascans / Mixamo: commercial use allowed, **no redistribution of the originals** → never commit them

## ATLAS import status

- Native glTF/GLB importer: `atlas-asset/src/gltf.rs`
- Supported: meshes, base color textures (PNG / baseline JPEG), node TRS animation, **skins** (JOINTS/WEIGHTS, inverse bind)
- Not supported: morph targets, normal/roughness/metallic textures from glTF, progressive JPEG, FBX
- FBX: binary files convert to GLB with `tools/fbx_to_glb.py` (Blender); ASCII files with Assimp plus the post-processing tools

## Next steps

1. ~~One-cell vertical slice~~, ~~mess hall / laundry / yard~~, ~~ATLAS skin importer~~ (done)
2. Prison compound: colliders and entrances for the GLB buildings outside Block 09, NPCs in the other cell houses
3. Facility interiors and interactions (workshops, infirmary, segregation, main gate control)
4. City expansion with Tokyo Takeshiba GLB (465 MB, after texture compression)
5. Migrate `assets/` once Lore is in
