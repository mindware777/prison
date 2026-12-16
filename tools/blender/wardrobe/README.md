# Block 09 V7 · Full-body shirt fitting

Open `assets/custom/block09/v7/Block09_Inmate_v7.blend` in Blender 5.3. The saved pose is the seated study.
Use the Outliner to unhide **Atlas • full body** and switch **Block09_Rig** to Rest Position to inspect the
wireframe inside the shirt. The fitting body has a continuous surface, UVs and 10,582 weighted vertices.
It stays hidden in the beauty render. The game draws the textured head, neck, arms and hands from V6, with
the upper ends of the arms fitted to the new body. Covered skin stays out of the GLB. The pants use the
previous cut with a narrower waistband. Only the shirt has been drafted from a new pattern so far.

## Review files

| File relative to the repository | What to inspect |
|---|---|
| `arts/renders/Block09_Uniform_v7.png` | Cycles in the cell. Look at the folded V opening, shoulder seam and cuffs in the seated pose. |
| `arts/renders/Block09_Walk_v7.png` | Full length in Cycles, driven by the captured deformation matrices of walk frame 40. |
| `arts/renders/Block09_Motion_v7.mp4` | Three simultaneous ATLAS Vulkan views at 24 poses per second, then half-speed gait samples. |
| `arts/renders/motion/v7/` | Original 1280 × 720 stills. Compare Waist with WaistFixed at frame 4, Mirror with After_Walk at frame 40. |
| `assets/custom/block09/v7/pattern/contact.csv` | Signed distances by frame. Negative millimetres indicate a potential intersection with the fitting body. |
| `arts/exports/Block09_Uniform_v7.zip` | Standalone review package for Prison, with hero.glb and 17 PNGs at the same level. The game resolves materials by node name. |

The project ignores generated assets and renders in Git. Keep the local files or rebuild them with the steps
below. The active avatar and the V6 assets remain untouched.

## How to change the fit

1. Edit `base.py` to adjust stature, chest depth or limb alignment. The body comes from
   [Blender Studio Human Base Meshes 1.4.1](https://mirror.blender.org/demo/asset-bundles/human-base-meshes/)
   (CC0). The arm axes meet the existing V6 shoulder, elbow and wrist pivots. The mesh has no authored
   weights in the source bundle. The scene transfers nearby triangle weights and smooths the transitions.
2. Edit [design.json](design.json) for the cut. Units are centimetres and degrees. Chest ease adds to circumference.
   The cuff value is the full opening measured along both free edges. Sleeve length includes the cap. The hem is an elevation above the floor. The arm girth is
   an oblique section estimate. Shoulder breadth is the distance between calibrated pivots. The section
   measurements use convex hulls, so concavities and the exact armpit boundary affect the estimates.
3. `pattern.py` uses the standard Shirt and VNeckHalf programs from
   [GarmentCode](https://github.com/maria-korosteleva/GarmentCode/tree/d449629979028123a5c4dc9e732a2ec19b7fce31)
   (MIT). It starts from the repository's average male parameter defaults and replaces the relevant
   measurements. The actual surface is the fitted Studio mesh. Inspect `measurements.json`, `parameters.json`,
   the eight panels and fourteen seam pairs in `shirt.json` and the sampled boundaries in `curves.json`.
4. `sew.py` triangulates flat panels, samples paired edges at equal counts, welds the seams and stores
   per-corner UVs in `panels.npz`. A local CPU solver uses pattern edge lengths, bending regularization,
   gravity, shoulder support and distance queries against the full body. The first drape and its diagnostics
   are `drape.npy` and `fit.json`. This prototype has no cloth self-collision, friction model or trained network.
5. `finish.py` adjusts the waist, folds and chest by hand-coded displacements, limits edge strain and projects
   vertices out of the body again. Compare `tailored.npy` and `tailored.json` with the first drape. The solver
   uses centimetres internally. The saved body, drape, finished geometry and Blender scene use metres.
6. `fabric.py` paints the split UV chart at 2048² with twill, seam relief, a pocket outline and stencil ink.
   The pocket is a surface detail. The folded bindings and two snaps have geometry. `build.py` transfers
   V6 rig weights to the shirt, keeps four influences per vertex and maps the lowest band to 12 hem helpers.
   The game continues to run [TinyNeDO](../../../third_party/tiny_nedo/README.md) on those helpers only.
   Shoulder, chest and sleeve motion comes from skinning.

## Rebuild from the repository root

First generate [V6](../README.md#v6-body-and-prison-uniform), including the editable scene, game export
and maps. Put the Studio bundle at `assets/characters/BlenderStudio/human_base_meshes_bundle.blend`.
The fitting environment is separate from Blender. The tested host used Python 3.12, Cairo, DejaVu Sans Bold,
NumPy, SciPy, Triangle and libigl. The ZIP contains only the exported model and maps.

```bash
W=tools/blender/wardrobe
B=~/App/blender-5.3.0-linux-x64/blender
TEMP=$(mktemp -d /tmp/block09-v7.XXXXXXXX)
GC="$TEMP/GarmentCode"
git clone https://github.com/maria-korosteleva/GarmentCode.git "$GC"
git -C "$GC" checkout d449629979028123a5c4dc9e732a2ec19b7fce31
uv venv --python 3.12 "$TEMP/env"
PY="$TEMP/env/bin/python"
uv pip install --python "$PY" -r "$W/requirements.txt"
export OPENBLAS_NUM_THREADS=1
"$B" -b --factory-startup --python-exit-code 1 -P "$W/base.py"
"$PY" "$W/pattern.py" "$GC"
"$PY" "$W/sew.py"
"$PY" "$W/finish.py"
"$PY" "$W/fabric.py"
"$B" -b --factory-startup --python-exit-code 1 -P "$W/build.py" -- game
"$B" -b --factory-startup --python-exit-code 1 -P "$W/build.py"
"$B" -b --factory-startup --python-exit-code 1 -P tools/blender/verify_uniform.py -- v7
mkdir -p arts/exports
ARCHIVE="$PWD/arts/exports/Block09_Uniform_v7.zip"
(cd assets/custom/block09/v7 && zip -0q "$ARCHIVE" hero.glb *.png)
unzip -tq "$ARCHIVE"
```

For a low-sample test use `-- preview /tmp/block09-fit.png` at the end of the second build command.
It still saves the editable scene. Re-run the sequence from the first changed stage. After changes to the cut,
rebuild the texture too. The atlas assumes eight panels in the current order. Substantial proportion changes
require reviewing seam orientation, UV bounds, label positions, silhouette and collision measurements again.

## Reproduce the motion review

Use the [V6 review dependencies](../README.md#v6-motion-review), including the sibling ATLAS checkout and
[KinemIQ motion library](https://kinemiq.itch.io/free-game-animations) (CC0). Keep the previous shell variables.
The review binary is a temporary build using the production pose code and renderer. It never switches the
live avatar. The review builder, publisher and Blender verifier default to V6 when the version is omitted.

```bash
REVIEW="$TEMP/review"
python3 tools/blender/motion/stage.py "$REVIEW" v7
(
  cd "$REVIEW" || exit 1
  STEP=1 PRISON_TRACE=1 VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json \
    xvfb-run -a -s "-screen 0 1280x720x24" ./review
)
python3 tools/blender/motion/inspect_motion.py "$REVIEW" assets/custom/block09/v7/hero.glb
"$PY" "$W/contact.py" "$REVIEW"
"$B" -b --factory-startup --python-exit-code 1 -P "$W/walk.py" -- "$REVIEW"
python3 tools/blender/motion/publish.py "$REVIEW" v7
```

## Measurements on 2026-12-16

Height 174.4 cm, chest 96.43 cm, waist 78.63 cm, upper arm approximately 37.18 cm, neck width 14.74 cm,
shoulder pivots 39 cm apart. The current draft asks for 18 cm chest ease, a 36.99 cm cuff circumference, 21.66 cm sleeve
length and a 9.5 cm front V. The final mesh has 7,773 distinct shirt positions, 15,334 triangles and 8,081
export vertices including UV splits. Static minimum vertex clearance was 2.98 mm after draping and 3.00 mm
after shaping. After shaping the 5th, 50th and 95th percentiles of edge length divided by flat pattern
length were 0.876, 1.055 and 1.189. The peak was 1.688. Local stretch remains too high for a production cut.

The following are minimum signed distances in mm across the whole clip. Each column may reach its minimum
on a different frame. The last column counts the most shirt vertices deeper than 3 mm in any single frame.

| Motion | Frames | Neck | Underarm | Sleeve | Waist | Peak count / 7,773 |
|---|---:|---:|---:|---:|---:|---:|
| Stand up | 25 | 3.80 | −36.25 | −9.29 | −37.17 | 324 |
| Walk | 89 | 2.23 | −24.41 | −4.97 | −0.44 | 147 |
| Jog | 62 | −7.35 | −6.27 | −5.06 | −32.90 | 53 |
| Reach | 48 | 4.17 | −29.16 | −4.17 | 2.63 | 136 |
| Sit down | 31 | 2.16 | −38.61 | −4.60 | −34.05 | 327 |

`contact.py` evaluates the skinned full body against the exported shirt at all 255 poses with the recorded
ATLAS matrices. Region masks are fixed in rest space. The signed-distance test is approximate near a folded
armpit or a self-intersecting body. It excludes trim, pants, visible skin replacements and face interiors
between vertices. A negative value can be hidden under the garment. Verify it in the viewport too.
The sleeve preset retains the unrounded dimensions of the reviewed cut for reproducibility.
The reach clip raises the arm forward. Overhead reach, touching a chair, transitions and full garment
simulation remain untested. Prioritize the axilla and seated hem before promoting this variant.

## V8 neck and shoulders

`posture.py` takes the saved V7 scene, its GLB and the fitted body as inputs. Its outputs are isolated under
`assets/custom/block09/v8`. Run both builds to keep the scene and game geometry in sync. The V8 pattern
directory holds the adjusted fitting form, skin weights, panel topology and final shirt positions. The
original flat pattern and fabric maps are unchanged. Edit the cut in V7 and re-run this step to rebind it.

With the same environment as above, keep the original V7 review for comparison. It needs both joint logs
and frames 40 and 130. A step of 10 captures the selected frames while sampling all 255 poses.

```bash
"$B" -b --factory-startup --python-exit-code 1 -P "$W/posture.py" -- game
"$B" -b --factory-startup --python-exit-code 1 -P "$W/posture.py"
"$B" -b --factory-startup --python-exit-code 1 -P tools/blender/verify_uniform.py -- v8
NEXT="$TEMP/review-v8"
python3 tools/blender/motion/stage.py "$NEXT" v8
(
  cd "$NEXT" || exit 1
  STEP=10 PRISON_TRACE=1 VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json \
    xvfb-run -a -s "-screen 0 1280x720x24" ./review
)
"$PY" "$W/contact.py" "$NEXT" v8
"$B" -b --factory-startup --python-exit-code 1 -P "$W/walk.py" -- v8 "$NEXT"
python3 tools/blender/motion/inspect_posture.py "$REVIEW" "$NEXT"
ARCHIVE="$PWD/arts/exports/Block09_Uniform_v8.zip"
(cd assets/custom/block09/v8 && zip -0q "$ARCHIVE" hero.glb *.png)
```

`arts/renders/Block09_Posture_v7_v8.png` pairs the two seated renders with matched crops from the Vulkan
walk and jog. `arts/renders/motion/v8/posture.csv` reports the mean position of 478 ear-region vertices relative
to the midpoint between the two upper-arm pivots, in cm. The world column uses the forward axis of the stage.
The torso column projects onto the perpendicular to the upper-arm span and the spine axis. Positive is forward.
The mask is specific to this face topology. The seated Blender composition has its own pose, separate from the
SitDown motion clip.
