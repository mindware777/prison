# Asset sources and licenses

This project aims at a **GTA-style 3D open world that starts with the player as a prison inmate**.
Assets are downloaded under `assets/` and, because of size and licensing, are **never committed to Git**.
They will later move to a large-asset store such as [Lore](https://lore.org).

## Rules

1. **CC0 by default; CC BY 4.0 is allowed.** CC BY assets get their author, source and license credited in
   `THIRD_PARTY_ASSETS.md` and the game credits.
2. **Free sources that aren't CC0** (Fab Standard, Megascans, Mixamo, Sonniss) may go into the game, but
   **redistributing the original files is forbidden**. Never put them in a public repository.
3. `assets/` is in `.gitignore`. Only the scripts and this document are committed.
4. Check each model's license on its download page (Fab, Sketchfab and so on) **individually**.

## Automatic download

```bash
python3 tools/fetch_assets.py            # everything (about 2 GB)
python3 tools/fetch_assets.py --only models
python3 tools/fetch_assets.py --list
```

`fetch_assets.py` checks files it already has by md5/size and skips them, so rerunning it after an interruption
resumes.

| Source | License | Content | Notes |
|---|---|---|---|
| [Poly Haven](https://polyhaven.com) | **CC0** | 71 models (4k/2k), 12 PBR texture sets (4k), 5 HDRIs (4k) | Alley / prison yard / factory kits |
| [Sierra Water](https://patch.gg/rehan/sierra-water) by Rehan | **CC BY 4.0** | Foliage atlas (`sierra/forest.png`): five pines and an aspen used for the forest outside the wall | From `src/forest.webp` in <https://git.patch.gg/rehan/sierra-water.git>, converted to PNG with transparent texels filled (credit in `THIRD_PARTY_ASSETS.md`) |
| [ambientCG](https://ambientcg.com) | **CC0** | 8 sets: chain-link, grating, graffiti, puddles and so on | 2K JPG |
| [KinemIQ](https://kinemiq.itch.io/free-game-animations) | **CC0** | Animation clips (GLB + FBX) | Walk / run / combat / zombie etc. |
| [Kenney](https://kenney.nl) | **CC0** | Low-poly blockout kits | Copied from `libreworld/assets/kenney` |
| [VitruvianGodot](https://github.com/ibrews/VitruvianGodot) | **CC0** (assets) / MIT (code) | Photoreal humans, FACS expressions | Godot 4.6 project |

### Fab (prison-specific additions)

Free Fab listings, fetched by category. The full list, why each was picked and the ATLAS check results are in
[FAB_ASSETS.md](FAB_ASSETS.md).

```bash
python3 tools/fetch_fab.py --list
python3 tools/fetch_fab.py
python3 tools/fetch_fab.py --png     # JPEG → PNG for ATLAS
```

| Asset | Seller | License | Format | Use |
|---|---|---|---|---|
| Free Prison Cell Sampler | AssetsFactory | Fab Standard | GLB | 15 cell props |
| PSX Prison Kit Free – Cell Block Sampler | heyheythere | CC BY 4.0 | GLB | Cell / block structure |
| Abandoned Prison — Horror Props Bundle | SAMOOSAA | CC BY 4.0 | GLB | Doors, bunks, tables, fences |
| Police Station / Police Offices | a9908244 | CC BY 4.0 | GLB | Guard room / police station |
| Metal Food Tray | Kami Rapacz | CC BY 4.0 | GLB | Mess hall |
| Laundry / Washing Machine | Elbolillo / Gerardo Justel | CC BY 4.0 | GLB | Laundry |
| Tokyo Takeshiba PLATEAU v2 | Authentic Japan 3D Assets | CC BY 4.0 | FBX/BLEND | City blocks |
| FREE Testing Chamber | Larissa Sgobbo | CC BY 4.0 | GLB | Renderer checks |
| Survival Character | Arberry | Fab Standard | FBX | Character |
| Mall Cop / Zombie / Ninja | Tony Flanagan | CC BY 4.0 | GLB | Animation tests |

### From Poly Haven

- **Models**: `modular_chainlink_fence`, `large_iron_gate`, `large_castle_door`,
  `modular_factory_facade`, `modular_urban_apartments_facade`,
  `concrete_road_barrier`, `modular_fire_escape`, `security_camera_*`,
  `street_lamp_*`, `old_bed_frame`, `korean_public_payphone_01`, `Megaphone_01`,
  `Barrel_*`, `wooden_crate_*`, `plastic_crate_*`, `metal_toolbox`, `Shelf_01`,
  `SchoolDesk_01`, `SchoolChair_01`, `metal_office_desk`, `wall_clock`, `ceiling_fan` and more
- **Textures**: `asphalt_01`, `concrete`, `concrete_floor`, `concrete_block_wall`,
  `brick_4`, `blue_plaster_weathered`, `rusty_metal`, `painted_metal_shutter`,
  `metal_grate_rusty`, `peeling_painted_wall`, `gravel_concrete`, `dirty_concrete`
- **HDRIs**: `courtyard`, `courtyard_night`, `cobblestone_street_night`,
  `factory_yard`, `abandoned_parking`

## Directory layout

```
assets/
├── polyhaven/
│   ├── models/<model_id>/          # .gltf + .bin + textures/
│   ├── textures/<texture_id>/      # 4k JPG (diff, nor_gl, rough, ao, arm, disp)
│   └── hdris/                      # 4k .hdr
├── ambientcg/<AssetId>/            # 2K JPG materials / decals
├── sierra/forest.png               # Sierra Water foliage atlas (CC BY 4.0)
├── animations/kinemiq/{glb,fbx}/   # CC0 clips
├── characters/VitruvianGodot/      # CC0 humans (cloned by hand)
├── fab/<asset>/                    # free Fab assets + _fab.json
└── kenney/                         # CC0 blockout kits (copied by hand)
```

## Manual downloads

### 1. Quixel Megascans (environment detail, optional)

- Where: [Fab - Quixel Megascans](https://www.fab.com/sellers/Quixel%20Megascans)
- License: **Fab Standard License**: free, commercial use allowed, **not CC0**
- Download from Fab / the Epic Launcher with an Epic account
- **No redistribution of the originals and no commits to public repositories.** Shipping them in game builds is allowed.
- Good picks for the prison: concrete walls, rusted metal, gravel, decals, vegetation

### 2. Mixamo (extra animation)

- Where: <https://www.mixamo.com>
- License: free, commercial use allowed, **not CC0**
- Needs an Adobe account. No redistribution of the original animations.
- Only for clips KinemIQ lacks (guards, boxing, work motions and so on).

### 3. VitruvianGodot (photoreal humans)

```bash
git clone --depth 1 --filter=blob:none --sparse \
  https://github.com/ibrews/VitruvianGodot.git \
  assets/characters/VitruvianGodot
cd assets/characters/VitruvianGodot
git sparse-checkout set --no-cone '/godot_project/' '/LICENSE' '/NOTICE.md'
```

- Assets are CC0, code and shaders MIT. See `NOTICE.md`.
- Made for Godot 4.6. Moving it to ATLAS needs GLB conversion and the skin importer.

### 4. Kenney blockout kits

```bash
cp -r ../libreworld/assets/kenney assets/kenney
```

- All CC0. Low-poly proxies for vehicles, buildings, characters and nature.
- They're for **level layout and prototyping**, not final visuals.

### 5. Sonniss GDC audio (optional)

- Where: <https://gdc.sonniss.com>
- Royalty-free, commercial use allowed. **No redistribution of the originals and no AI training.**
- Over 7 GB, so download by hand when needed. Useful for prison ambience (steel doors, footsteps, shouting).

## License traps

- **Fab Standard / Megascans / Mixamo / Sonniss aren't CC0.** They're fine in a commercial game, but the original files
  must never go into a public repository.
- **CC BY 4.0 requires credit.** Keep the author, asset name, source link and license link in
  `THIRD_PARTY_ASSETS.md` and the game credits.
- **On Sketchfab/Fab the title and the actual license can differ.** Always check the license field on the download
  page. CC-BY needs credit; CC-BY-NC can't be used commercially.
- **A title may say CC0 while the license field says CC-BY** (Wash Basin). Treat it as the stricter license.
- **Assets with a NoAI clause** are left out of the library (Modern Clothes Dryer).
- **CC0 doesn't clear trademarks or likeness rights.** Take separate care with real car brands, logos and characters
  that resemble real people.
- AI-generated assets (Grab3D, Mint, the Meshy community) carry quality and rights risks even when CC0; use them only
  as filler or blockout, not hero assets.

## Next steps

1. One-cell vertical slice in ATLAS (Free Prison Cell Sampler → `atlas-cook`)
2. Grow the corridor and block with PSX Cell Block + Abandoned Prison
3. Mess hall / laundry / yard / guard room
4. City expansion after converting Tokyo Takeshiba FBX → GLB
5. ATLAS skin / morph target importer → characters and animation
6. Migrate `assets/` as is once Lore is in
