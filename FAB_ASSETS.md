# Fab asset library

Fab fills in the **prison-specific props, structures and characters** the existing CC0 library (Poly Haven /
ambientCG / KinemIQ / Kenney / VitruvianGodot) lacks. Assets are downloaded to `assets/fab/<key>/` and never committed
to Git (`assets/` is in `.gitignore`).

- Automatic download: `python3 tools/fetch_fab.py`
- Including PNG conversion for ATLAS: `python3 tools/fetch_fab.py --png`
- Show the list: `python3 tools/fetch_fab.py --list`
- Some categories only: `python3 tools/fetch_fab.py --only cell,laundry`
- Metadata: `_fab.json` in each asset folder (title, seller, license, source URL, format, size)
- Unity packages (`.unitypackage`) are unpacked automatically to get the FBX and textures out
- ATLAS fitness check: `python3 tools/fab_report.py --problems`
  (flags non-PNG textures, Draco/meshopt, skins, morph targets, sparse accessors)
- Convert GLBs already downloaded: `python3 tools/glb_png.py --in-place assets/fab/<key>`
- FBX → GLB: `python3 tools/fbx_to_glb.py` (binary FBX, Blender). ASCII FBX goes through an Assimp `glb2` export,
  then `tools/gltf_bake_meshes.py` → `tools/gltf_scale.py` → Blender (the Free Nomad example is in
  [docs/character-pipeline.md](docs/character-pipeline.md))
- GLB post-processing tools: `tools/gltf_bake_meshes.py` (bakes mesh node transforms),
  `tools/gltf_scale.py` (uniform scale), `tools/gltf_detach_skinned.py` (moves skinned meshes to the scene root)

> Fab's public `download-info` API issues short-lived signed URLs without a login, for free listings only. The script
> fetches a fresh URL every time. Paid and account-only assets aren't covered.

## License grades

| Grade | License | Commercial use in game | Redistributing originals | Git commit | Credit |
|---|---|---|---|---|---|
| A | **CC0** | Yes | Yes | Yes | Not needed |
| A | **CC BY 4.0** | Yes | Yes | Yes | Author, source, license |
| B | **Fab Standard License** (Personal/Professional) | Yes | **No** | **No** | Recommended (not required) |
| B | **Megascans** (Fab Standard) | Yes | **No** | **No** | Recommended |
| C | Extra restrictions such as NoAI | Check each | Check each | Check each | Check each |

Under the Fab EULA the **Personal and Professional tiers grant the same rights**. Commercial use and distribution
inside a project are allowed; reselling or redistributing the asset on its own is not. So grade B is fine inside game
builds, but sharing `assets/fab/` in a public repository or an asset pack is not.

Credits for CC BY assets are recorded in [THIRD_PARTY_ASSETS.md](THIRD_PARTY_ASSETS.md).

## Categories

### 1. Cell

| Asset | Seller | License | Format | Size | Status | Use |
|---|---|---|---|---|---|---|
| **Free Prison Cell Sampler** | AssetsFactory | B (Fab Standard) | GLB | 38.4 MB | Auto download | 15 realistic props: bunk, toilet + basin, steel door, mattress, mirror, shelf, chair. Real meter scale, 2K PBR |
| **PSX Prison Kit Free – Cell Block Sampler** | heyheythere | A (CC BY 4.0, AI-assisted) | GLB | 0.2 MB | Auto download | 15 PS1-style pieces: walls, barred entrance, sliding door, double bunk, desk, toilet, uniform, table. For structure and interaction tests |
| **Abandoned Prison — Horror Props Bundle** | SAMOOSAA | A (CC BY 4.0) | GLB | 19.3 MB | Auto download | 24 modular props: barred doors, bunks, watchtower, guard desk, tables, searchlight, fences. 3,314 tris in all |
| Urban Prison Door / Gate (Megascans) | Quixel | B (Fab Standard) | glTF | Tens of MB | Optional | Realistic barred doors / gates. Download individually when needed |

- The **Low Poly Prison Free – Cell Block Kit Sampler** (`7ca6edeb…`) first picked is now a 404 on Fab. Its successor
  with the same concept is **PSX Prison Kit Free – Cell Block Sampler** (`2f67f093…`): 15 pieces, GLB/FBX/OBJ and a
  Godot add-on.
- Free Prison Cell Sampler is the free sample of "Prison & Police Station Kit" (219 pieces, paid). It's the best first
  import for the cell vertical slice.

### 2. Corridor / block

| Asset | Seller | License | Format | Size | Status | Use |
|---|---|---|---|---|---|---|
| PSX Cell Block Sampler | heyheythere | A (CC BY 4.0) | GLB | 0.2 MB | Auto download | Basis for block walls, barred entrances, sliding doors, stairs / railings |
| Abandoned Prison Props | SAMOOSAA | A (CC BY 4.0) | GLB | 19.3 MB | Auto download | Doors, bunks, desks, fences for the corridor |
| Modular Prison (paid) | Various | Paid | UE/FBX | - | Excluded | 80+ modules: mess hall, showers, phone booths, stairs. Consider when there's budget |
| Existing Poly Haven / ambientCG | - | A (CC0) | glTF/JPG | - | Have | `modular_factory_facade`, `concrete_block_wall`, `metal_grate_rusty` and so on |

- There's no free corridor kit. Building corridors from **the PSX block sampler + existing CC0 walls/floors + Kenney
  blockout** is the realistic route.
- The full PSX Prison Kit (141 pieces, paid) has a two-tier block, mess hall, control room, infirmary, death-row cells,
  yard and guard towers. It isn't in the free library.

### 3. Cafeteria

| Asset | Seller | License | Format | Size | Status | Use |
|---|---|---|---|---|---|---|
| **Metal Food Tray** | Kami Rapacz | A (CC BY 4.0) | GLB (converted) | 34.1 MB | Auto download | Stainless serving tray. PBR with wear and grime |
| PSX Cell Block Sampler | heyheythere | A (CC BY 4.0) | GLB | 0.2 MB | Auto download | Includes tables, stools, trays |
| Abandoned Prison Props | SAMOOSAA | A (CC BY 4.0) | GLB | 19.3 MB | Auto download | Mess tables |
| Existing Poly Haven | - | A (CC0) | glTF | - | Have | `SchoolDesk_01`, `SchoolChair_01`, `metal_office_desk` |
| Existing Kenney | - | A (CC0) | GLB | - | Have | Table / chair blockout |

- There's no free prison-cafeteria room kit. Build it from **tables, trays, stools + industrial kitchen props** and
  fill walls and ceilings with CC0 concrete materials.

### 4. Laundry

| Asset | Seller | License | Format | Size | Status | Use |
|---|---|---|---|---|---|---|
| **Laundry** | Elbolillo | A (CC BY 4.0) | GLB (converted) | 8.0 MB | Auto download | Retro laundry room scene |
| **Washing Machine** | Gerardo Justel | A (CC BY 4.0) | GLB (converted) | 58.7 MB | Auto download | Washer with 4K textures |
| **Wash Basin** | plaggy | A (CC BY 4.0)* | GLB (converted) | 28.9 MB | Auto download | Plastic basin, 4K PBR |
| PSX Cell Block Sampler | heyheythere | A (CC BY 4.0) | GLB | 0.2 MB | Auto download | Folded uniforms |
| Modern Clothes Dryer | Glowbox3D | C (NoAI clause) | FBX | 22.9 MB | Excluded | Its description forbids use as AI training data; on hold |

\* The Fab license field says CC-BY, while the title and description say "CC0 1.0". Legally it's treated as the
stricter **CC BY 4.0** and credited.

### 5. Yard

| Asset | Seller | License | Format | Size | Status | Use |
|---|---|---|---|---|---|---|
| **modular_chainlink_fence** (existing) | Poly Haven | A (CC0) | glTF | - | Have | Yard fence / chain-link. The core of this category |
| Classic Dome Jungle Gym | Cygnos | A (CC BY 4.0) | GLB | 263.8 MB | Auto download | 3D-scanned dome jungle gym. Heavy, and not prison-specific |
| Wire Obstacle / Defence Set | Richmond Nti | A (CC BY 4.0) | GLB (converted) | 149.5 MB | Optional | Barbed wire / barricades. Only when needed |
| Spiky Iron Fence | Get Dead Entertainment | A (CC BY 4.0) | GLB (converted) | 82.6 MB | Optional | Spiked iron fence. Alternatives exist |
| Existing ambientCG | - | A (CC0) | JPG | - | Have | `gravel`, `chainlink`, `grating`, `concrete` |

- No suitable free **guard tower, prison bus or basketball hoop** was found on Fab. Fill them with a paid kit or
  Blender modelling if needed.
- For fences, **Poly Haven chain-link + CC0 concrete/gravel** beats the 263 MB scan in both performance and quality.

### 6. Guard room / police

| Asset | Seller | License | Format | Size | Status | Use |
|---|---|---|---|---|---|---|
| **Police Station** | a9908244 | A (CC BY 4.0) | GLB (converted) | 78.4 MB | Auto download | Full police station interior |
| **Police Offices** | a9908244 | A (CC BY 4.0) | GLB (converted) | 85.8 MB | Auto download | Police office wing |
| PSX Police Station Kit Free | heyheythere | A (CC BY 4.0, AI-assisted) | GLB | 0.2 MB | Auto download | Retro police station blockout |
| free security camera | Z-TR-ZTR | A (CC BY 4.0, AI-generated geometry) | GLB | 67.9 MB | Auto download | CCTV. Heavy, being a scan |
| Existing Poly Haven | - | A (CC0) | glTF | - | Have | `security_camera_01`, `wall_clock`, `metal_office_desk` |

- There are no dedicated free assets for control-room consoles, the armory or lockers. Fill them with Police
  Station/Offices + Kenney/blockout, and model individual props if needed.

### 7. Characters

| Asset | Seller | License | Format | Size | Status | Use |
|---|---|---|---|---|---|---|
| **Free Nomad** | Paul N | A (CC BY 4.0) | Unity package → **converted to GLB** | 76.6 MB → GLB 75.5 MB | **Ready · cooks** | 20,922 tris, 51-bone biped rig, 1.68 m A-pose, `Take 001` 32 frames, 4K PBR (Albedo/Normal/ORM) + 1K hair. Realistic scavenger, **the inmate test target**. `Scavenger.glb`, `.amdl` 69 MB |
| **Survival Character** | Arberry | B (Fab Standard) | FBX + textures | 9.4 MB + 609 MB | FBX downloaded only | Male, modular outfit, Epic Skeleton 5.1, 8K textures. On hold |
| Mall Cop — Animated | Tony Flanagan | A (CC BY 4.0) | GLB | 15.8 MB | Auto download | Built-in animation |
| Zombie Number 6 — Animated | Tony Flanagan | A (CC BY 4.0) | GLB | 78.5 MB | Auto download | Built-in animation |
| Ninja Number 6 — Animated | Tony Flanagan | A (CC BY 4.0) | GLB | 43.0 MB | Auto download | Built-in animation |
| VitruvianGodot (existing) | ibrews | A (CC0) | Godot project | - | Have | Photoreal humans, FACS. Needs GLB conversion |
| Mixamo (later) | Adobe | B (free, no redistribution) | FBX | - | On hold | Extra walk / run / combat clips |

- **There's no free GTA 6-grade inmate character.** The options are (1) retexture Free Nomad (CC BY, GTA 5-grade) in a
  prison uniform, (2) VitruvianGodot + Mixamo, (3) MetaHuman (free but not CC0, under the UE EULA, `metahuman` format),
  (4) outsourcing or buying assets.
- A survey of 975 free Fab listings found **zero CC0 characters**. All are CC BY 4.0 or Fab Standard.
- MetaHumans (such as Fab's Editable Metahuman – Hannah) have GTA 6-grade faces but are Fab Standard in a UE-only
  format, so they can't go straight into ATLAS. They need a pipeline exporting FBX from UE/Maya.

### 8. Animations

| Source | License | Format | Status | Use |
|---|---|---|---|---|
| **KinemIQ** (existing) | A (CC0) | GLB + FBX | Have | 36 clips: walk / run / combat / zombie and so on |
| Mall Cop / Zombie / Ninja built-in clips | A (CC BY 4.0) | GLB | Auto download | Animations included with the characters |
| Mixamo | B (free, no redistribution) | FBX | On hold | Motions KinemIQ lacks |

### 9. City / validation

| Asset | Seller | License | Format | Size | Status | Use |
|---|---|---|---|---|---|---|
| **Tokyo Takeshiba PLATEAU Game-Ready Sample v2** | Authentic Japan 3D Assets | A (CC BY 4.0, AI-assisted) | BLEND + FBX + **GLB** | 227.9 MB (GLB 465 MB) | Auto download | 600 m × 600 m Tokyo block, 6 buildings, roads / drainage / sidewalks, LOD 0/1/2. **Has a GLB; cooking on hold over 3.61 GB of textures** |
| FREE Testing Chamber | Larissa Sgobbo | A (CC BY 4.0) | GLB (converted) | 0.1 MB | Auto download | For renderer checks. Floor / glass, no textures |

- The Tokyo package includes a 465 MB GLB, so no FBX conversion is needed. All 140 textures are PNG, but **the raw RGBA
  alone, including four 8K images, is 3.61 GB**, about 3.7 GB once cooked to `.amdl`. It isn't cooked for now: first
  BC7/KTX2 compression and texture downscaling / LOD streaming, then expand **prison block → yard → city block**.
  `EXT_texture_webp` is declared but every image is actually PNG.

## ATLAS import status

What ATLAS reads (`crates/atlas-asset/src/gltf.rs`):

- Mesh position / normal / UV, indices
- Material **base color factor + base color texture**, `KHR_materials_unlit`
- Node TRS, node TRS animation (STEP/LINEAR; CUBICSPLINE approximated linearly)
- Skins (joints / weights / inverse bind matrices)
- PNG and baseline JPEG textures (embedded / external)

Not read yet:

- Morph targets, sparse accessors
- normal / metallic-roughness / occlusion / emissive textures from glTF materials

### Texture format: no decoding at runtime

- The game runtime doesn't read PNG/JPEG. `atlas-cook` unpacks source textures to **raw RGBA8** in `.amdl`, and the
  renderer uploads that raw data to the GPU (`create_texture`).
- So PNG/JPEG are only **cook input formats**.
- Fab GLBs often have JPEG base colors (14 of the sampler's 15). `tools/glb_png.py` turns them into PNG before cooking;
  it's a lossless re-encode, so there's no further quality loss.
- Cost: GLBs get a little bigger (for example the bunk 4.65 MB → 5.28 MB, +14%).
- The real cost is elsewhere: `.amdl` doesn't compress textures, so one 2K texture is 16 MB (bunk 5.3 MB GLB →
  17.1 MB `.amdl`). GPU compression such as BC7/KTX2 is needed before release, independently of JPEG support.

### Check results (2026-12-15)

Of the 19 downloaded Fab assets (by folder), the 18 with GLBs — **84 GLBs** — were checked:

- **83 cooked / 0 failed** (Tokyo Takeshiba, 1, is on hold — see above)
- At first 15 JPEG base colors (Free Prison Cell Sampler 14 + Police Station 1) failed; all succeeded after rewriting
  them as PNG with `tools/glb_png.py`.
- The 5 `tools/fab_report.py` warned about:
  - 4 skinned (Free Nomad, Mall Cop, Ninja 6, Zombie 6): skins and animations are stored correctly in the GLB.
  - 1 Tokyo: the images are PNG, but the `EXT_texture_webp` extension is declared.
- Free Nomad: 11,817 v / 20,922 t / 4 meshes / 51-bone skin / `Take 001` with 165 channels, `.amdl` 69 MB (0.83 s).
  Bind-pose height 1.68 m.
- Full re-cook without Tokyo: `cooked 83, failed 0` (the earlier 82 + Free Nomad).

```bash
# re-cook after JPEG → PNG
python3 tools/glb_png.py --in-place assets/fab/free_prison_cell_sampler
cargo run -p atlas-cook --release -- \
  assets/fab/free_prison_cell_sampler /tmp/opencode/cooked_sampler
# cooked 15, failed 0

# Free Nomad (character test target)
cargo run -p atlas-cook --release -- \
  assets/fab/free_nomad /tmp/opencode/cooked_final/free_nomad
# cooked 1, failed 0
```

### Cooking

```bash
# in the ATLAS repository
cargo run -p atlas-cook --release -- \
  /home/kwang/Documents/git-repos/prison/assets/fab \
  /tmp/opencode/cooked_prison

# summary of a result
cargo run -p atlas-cook --release -- --info /tmp/opencode/cooked_prison/....amdl
```

GLB sources become `cooked/....amdl`. Binary FBX goes through `tools/fbx_to_glb.py`, ASCII FBX through Assimp to GLB
and the post-processing tools, then the same steps.

## Recommended vertical-slice order

1. **One cell**: Free Prison Cell Sampler → ATLAS cook → check scale / materials / door
2. **Block / corridor**: PSX Cell Block Sampler + Abandoned Prison props
3. **Mess hall / laundry**: Metal Food Tray, Laundry, Washing Machine
4. **Yard**: Poly Haven chain-link + ambientCG gravel/concrete + guard lights
5. **Guard room**: Police Station / Police Offices + CCTV
6. **City**: expand after converting Tokyo Takeshiba FBX → GLB
7. **Characters**: Free Nomad (`Take 001`) → prison-uniform retexture, then Mixamo / more animation

## License notes

- CC BY assets get **author, asset name, source URL and license URL** in the game credits and
  [THIRD_PARTY_ASSETS.md](THIRD_PARTY_ASSETS.md).
- Fab Standard / Megascans assets can be used in a commercial game but **the original files must not be
  redistributed**. Never put `assets/fab/` in a public repository.
- Assets marked AI-generated/assisted (the PSX kits, Tokyo, CCTV) get a separate quality and rights review.
- Assets whose title and license disagree (Wash Basin) are treated under the stricter license.
- Assets with a NoAI clause (Modern Clothes Dryer) were left out of the library.
- Paid kits (the full PSX Prison Kit, AssetsFactory's 219 pieces, Modular Prison) aren't included.

## Source links

- Free Prison Cell Sampler — <https://www.fab.com/listings/80019141-882a-4015-95de-660b36e051fb>
- PSX Prison Kit Free – Cell Block Sampler — <https://www.fab.com/listings/2f67f093-6906-4980-9b9a-9736c565fb32>
- Abandoned Prison — Horror Props Bundle — <https://www.fab.com/listings/fd932a37-34be-4f65-8672-ef037b1db30a>
- PSX Police Station Kit Free — <https://www.fab.com/listings/f3bc6ce2-5ac6-47b7-be7a-2138ada8c22c>
- Police Station — <https://www.fab.com/listings/967d0cd9-2682-4317-9f7d-dd3776bfe309>
- Police Offices — <https://www.fab.com/listings/d50c5a79-350c-4c3e-8e53-e2c44583b8b4>
- free security camera — <https://www.fab.com/listings/781d85f7-274c-49d8-bd05-adef7a1bbe66>
- Classic Dome Jungle Gym — <https://www.fab.com/listings/532e08da-d972-4d1b-83c9-771dd28573c4>
- Metal Food Tray — <https://www.fab.com/listings/fbebe61b-eb0a-4d69-8f5c-6f3394928f69>
- Laundry — <https://www.fab.com/listings/fa515cdd-9f75-443c-8e79-d90cbc433568>
- Washing Machine — <https://www.fab.com/listings/804dff83-39c8-4511-ad2b-248ced2a3be6>
- Wash Basin — <https://www.fab.com/listings/c151750e-dfb3-4065-b615-8416efefeabf>
- Free Nomad — <https://www.fab.com/listings/a0074d85-ecdc-4459-b8dc-d4cc8eae179f>
- Survival Character — <https://www.fab.com/listings/11d20d01-b764-4936-8163-cb20d05c369e>
- Mall Cop — <https://www.fab.com/listings/c83c5052-990e-4ceb-a1e9-93dfc15f4ae6>
- Zombie Number 6 — <https://www.fab.com/listings/e651e65f-3b10-4e0c-b363-b1e72c6204f8>
- Ninja Number 6 — <https://www.fab.com/listings/0241f17c-5b2c-4163-8467-14cb0ba5ee41>
- Tokyo Takeshiba PLATEAU v2 — <https://www.fab.com/listings/a0430014-6808-4291-9199-0e4f49051e9c>
- FREE Testing Chamber — <https://www.fab.com/listings/36a8e613-e2ff-43ad-9158-c0f5ad40272f>
