# Block 09 work log

2026-12-15 · Blender 5.3 / Cycles, Prison / ATLAS Vulkan 1.4, Mesa llvmpipe

The reference photo is the second shot: the inmate in an orange short-sleeved uniform, sitting on the bed and looking
back toward the door. The first things checked were the figure's center of mass, how much the short hair shows against
the backlight, and the silhouette of the neck and sleeves. Where in-game production techniques had to be guessed, the
published Frostbite and Unreal material was used; Rockstar's actual implementation couldn't be confirmed.

## Window and figure

|Attempt|What the screen showed|What to check when reworking|
|---|---|---|
|Barred window|Frame depth, short highlights on the edges and the weathered materials read well in morning backlight. Uses Poly Haven concrete, paint, metal and an HDRI.|Zoomed onto the frame alone, the spacing of the bar shadows is hard to judge. Look at the whole cell too.|
|Base body|Kept Vitruvian's UVs and skeleton and took cheek and jaw depth and the forearm sections from Blender Studio's male mesh. All 52 protagonist joints map onto the existing motions.|Scaling up to the elbow in one go makes the arm and sleeve overlap. Check wrist and elbow radii separately, and bent poses too.|
|Hair and beard|In Cycles: 95,668 scalp strands, 1,807 eyebrow strands, 3,304 on the chin, 1,278 fine hairs along the jaw. The short chin hair only stays visible from a distance if the root color remains.|The example the user sent was in another mesh's coordinates. Chin and lips were redone to fit this model.|
|In-game close-up|At first the thick cards looked angular at the edges and the side hair turned into dots. Cards were made thinner and longer, with the same root normal on both sides; the same alpha threshold applies in color and shadow, and the final composite filters only around the hair.|For short hair, the link between scalp color and hairline matters most. Inertia, collision and inter-strand scattering of long hair weren't checked.|
|Composition and pose|A poke-through at the back of the neck, invisible in the standing default pose, showed up when leaning forward and looking at the door. The hidden extension at the back of the neck was reduced; a small exposure remained in V5.|Check front, side, back of the head, sitting and standing every time. Turning only the head made the gaze look stiff; the rotation is split across spine and neck too.|

## Clothing and NeDO

The [NeDO paper and official code](https://zhoujingyu.com/nedo/) are joint research by Dalian University of Technology
and NVIDIA. This project adapts the optimization code and weights of the
[tinyNeDO Vulkan example](https://github.com/wrong-nebula/tinyNeDO/tree/4add69b0a58375a8cace0a77036ca5d99e071dfa/native/vulkan)
to a small prototype setup. The scope of changes and the license are in the
[porting notes](../../third_party/tiny_nedo/README.md).

- The 12 helper joints at the bottom of the shirt affect 2,598 vertices. Each frame runs 5 correction passes, with the
  largest move capped at 24 mm. It's computed in Vulkan FP32 and the result is read back into CPU skinning.
- At startup the largest error against NumPy over 3 joints was 7.040 × 10⁻⁹ m. In frame 60 of the real intro the
  largest correction against the predicted position was about 14.8 mm. The error figure verifies the implementation
  of the same formula; it says nothing about error against real fabric.
- The rest of the shirt and the trousers follow the skeleton. Full-body cloth simulation, body contact and
  self-collision aren't implemented. It waits for the GPU to finish, so performance needs its own review. The Blender
  clothing shots below are still poses for checking the rig and the cut.

## Pattern notes

V5 left out the part that wraps around the neck and stuck two small triangles on the front panel. From the front the
two points met in the middle and looked like a bow tie. It was redrawn from the stand, fold line and fall of a
[one-piece shirt collar pattern](https://patternmakerpro.com/academy/docs/pattern-drafting/necklines-collars/convertible-collars/).

V6 cuts a V into the front panel and gives thickness to a single collar running behind the neck to both front edges.
In the first draft the collar tips came down to the inmate number on the chest, so the outer ends were shortened by
30 mm. The top button was lowered 46 mm from its original height. Fabric is turned in at the sleeve openings. To keep
the visible skin unbroken, the area between neck and collarbone was extended, and elbow and wrist thickness were each
corrected.

## Comparison material

Paths are relative to the repository root. Images and source models are in local-only folders; to rebuild them, follow
the [build commands](README.md).

|File|What it shows|
|---|---|
|`arts/renders/cell_window_final.png`, `cell_window_atlas.png`|The window in Cycles and in ATLAS|
|`arts/renders/Block09_Game_Earlier.png`|The early game character. Camera and resolution differ too, so it isn't used for numeric comparison.|
|`arts/renders/Block09_Game_v5.png`, `Block09_Game_Profile_v5.png`|1920×1080 captures of the game's default intro|
|`arts/renders/Block09_Game_Rear_v5.png`|Game capture with the camera pinned behind the bed after narrowing the back of the neck|
|`arts/renders/Block09_Cinematic_v5.png`, `Block09_Portrait_v5.png`, `Block09_Profile_v5.png`|Cycles backlight, front, profile. Used to compare the V5 collar.|

### Problems the seated pose exposed

1. Even with the collar fitting in the arms-out pose, leaning forward made the shoulder blades drag the middle of the
   chest. Vertices near the chest center of the original shirt had about 14% influence from each shoulder. The central
   shoulder influence was reduced and moved to the spine, and the front placket and buttons interpolate the weights of
   the fabric below. The hidden skin at the front of the neck was extended down far enough.
2. Bending the spine at one joint creased the lower chest. The lean now starts at the pelvis and is split over the
   thoracic spine, neck and shoulders. The thighs were raised a little, and the fingers bend along the axis joining the
   index and little finger knuckles. Hand and knee contact is a hand-made pose for this shot.
3. Evenly spaced ripples at the waist made the folds repeat. The compressed folds at the left and right waist were
   separated from the pull coming down from the armpits; the buttoned placket folds less. Collar and sleeves got a fine
   fabric grain, and the number was made smaller and moved below the collar.
4. With the skin material alone the arms looked smooth. 1,488 short hairs were added where they follow the forearm bones
   almost exactly, except at the elbow and wrist. These strands are for Cycles.

### Verification notes

- `arts/renders/review/` keeps the early hair cards `Block09_Hair_Before.png`, the skin poking through at the back
  `Block09_Nape_Before.png`, the too-long collar `Block09_Collar_Long.png`, and the front breaking when leaning
  `Block09_Collar_Intersection.png`. Hair was left out of the early pattern shots.
- `arts/renders/Block09_Uniform_v6.png` and `Block09_Collar_v6.png` come from the corrected Blender scene. V6 was split
  off as a separate delivery model; the version run in the game is V5.
- Re-checking V6 found 26 file textures and 6 curve groups in the Blender source. Re-importing the GLB kept 9 parts and
  12 hem joints. Affected vertices: shirt 2,994, placket 296, lower buttons 64. The check failed at first because it
  assumed only the shirt should be affected; the attachment heights and affected joints were checked and the criterion
  corrected.
- Still open: arm-to-sleeve clearance in other motions, the back collar intersecting the neck, and how far fabric
  contact should be handled. The current 12-joint model can't compute sleeve or trouser folds.

### 2026-12-16 · Fingertips and hem re-check

A bump showed at the tip of the right ring finger in the seated pose. Vertex 9979 in the default pose sat among
neighbors following the ring fingertip joint, but had a weight of 1 on the first little-finger joint. The tool doesn't
hard-code the index: it finds isolated vertices whose neighbors are all bound to the ring fingertip and replaces their
weights with the neighbors' average.

The bottom of the shirt was checked the same way. The original shirt partly follows the thighs, and two hem joints were
added on top. Cutting weights to four per vertex made neighboring vertices follow different joints. The thigh weights
were moved to the pelvis, and the upper-arm influence left in the middle of the torso was moved to the spine.

|Area|Largest length ratio before|Largest length ratio after|
|---|---:|---:|
|Fingers|12.472|1.858|
|Shirt bottom|8.635|1.527|

The ratio is a mesh edge's length in the seated pose divided by the same edge's length in the default pose. Hands were
compared beyond 54 cm left and right of the body center, the shirt below a height of 1.14 m. It's a check for visible
errors in one pose, not a measurement of real fabric strain.

The GLB exported after the fix has 9 meshes including the body and 12 hem joints. Vertices with final weights: shirt
3,335, placket 368, lower buttons 64. Cleaning up the thigh weights left more hem joints within the four weights.
`arts/exports/Block09_Uniform_v6.zip` contains this GLB and 17 PNGs; each file was unpacked and compared byte for byte
with the original. V6 was reviewed in Blender, and the game's V5 files weren't replaced.

For checking the cut on its own, front and back shots under neutral light are kept in
`arts/renders/Block09_Collar_Front_v6.png` and `arts/renders/Block09_Collar_Back_v6.png`; hair curves are left out of
both.

### 2026-12-16 · V6 walking and sitting

V6 was run separately with Prison's character code and ATLAS in `tools/blender/motion/`. The KinemIQ animations
connected all 52 joints. TinyNeDO's Vulkan FP32 pass ran 5 iterations on Mesa llvmpipe. The startup reference check on
the 12 hem joints had a largest error of 7.04 × 10⁻⁹ m; that compares only computed results, and the quality of
fabric-to-body contact was checked separately on video.

- Sampled at 24 fps: stand up 25 frames, walk 89, jog 62, interact 48, sit down 31. Walk and jog are three cycles
  each, using `wakeup.rs`'s walk at 1.35 m/s with playback rate 1.05 and jog at 3 m/s with rate 1. The character state
  is reset at the start of each motion.
- At first the back of the trouser waist gaped when standing up. Back vertices around 99 cm height had about 88%
  average thigh influence. The waistline now follows the pelvis and blends toward the legs further down the seat. An
  overlapping waistband was added, and sleeves and trouser hems are folded in. The front of the thighs mixes in a
  little pelvis weight so the palms don't sink in too far when sitting. Hands aren't pinned to the trousers every
  frame, so a small gap or overlap can remain at the fingertips.
- The whole shoe followed only the ankle rotation. The shoe was rebuilt in sections along the ball of the foot, with
  the toe and the top of the ankle bound to the toe and shin joints. In the source animation the pelvis pivot was lower
  than the waist; the V6 pelvis pivot and knee joints were adjusted and the trouser knees moved with them. The review
  floor and actor height settings were kept.
- Source frames for comparison are in `arts/renders/motion/Before_Rise.png`, `After_Rise.png`, `Before_Walk.png`,
  `After_Walk.png`. The seated torso of the newly saved Blender source is in `arts/renders/Block09_Uniform_v6.png`.

In the review scene, shoe vertices were transformed with each frame's joint matrices and the GLB inverse bind
matrices, and the height above the floor of the lowest vertex over both shoes was recorded. Negative is below the
floor.

| Item | Before | After |
|---|---:|---:|
| Walk samples with both feet more than 2 cm up | 64 / 89 | 0 / 89 |
| Median lowest point while walking | 2.98 cm | 0.60 cm |
| Range of the lowest point while walking | 0.89 to 5.04 cm | −0.20 to 1.40 cm |
| Deepest penetration while jogging | 5.68 cm | 3.85 cm |
| Median lowest point while interacting | 2.83 cm | −0.48 cm |

**Remaining motion issues**

- Taking the stretches where heel and toe are both within 2.4 cm of the floor, the actual forward travel was added to
  the average position of the same toe vertices. In walk frames 28–34, 58–64 and 88–94 the left foot slid forward
  7.01, 7.10 and 7.13 cm; under the same condition the right foot slid back 1.46–1.85 cm. These approximate the
  contact phases. The directions differ left and right, so changing the travel speed alone can't pin both feet.
- For the jog, the take-off phase is considered fine. Samples where the right toe went more than 1 cm into the floor
  were 117, 137 and 158; 158 is kept separately as `After_Toe.png`. A next step worth considering is retargeting and
  foot locking based on foot contact phases and ankle targets.
- Frame numbers in `arts/renders/Block09_Motion_v6.mp4` count from 0. Xvfb sometimes returns the same screen twice, so
  the capture waits for an update and duplicate consecutive frames are checked again before encoding. Game V5 and the
  engine code weren't changed by this review.

## 2026-12-16 · V7 full-body fitting

The [rebuild guide and measurement table](wardrobe/README.md) accompany this pass. The goal was to fit one
short-sleeved shirt from editable pieces and judge it on the existing motions. The Blender Studio full-body mesh
now drives measurements and drape and follows the same skeleton during contact tests. The V6 portrait,
hair, hand UVs, trousers, shoes and cell set were retained. The game still loads the original avatar.

| Observation | Change | Evidence under `arts/renders/` |
|---|---|---|
| The first pattern clung under the chest and flared at the sleeve ends. | Increased chest allowance from 14 to 18 cm and reduced the flat cuff circumference from 45.08 to 36.99 cm. Extended the upper arm rings to the fitted surface under the cuff. | `Block09_Uniform_v7.png` and `Block09_Walk_v7.png` |
| The folded collar on the earlier uniform crowded the throat. | Cut a V into the front panels, then bound the opening and added two small snaps. The point and inside neck shadow still look stiff close up. | Seated Cycles camera and `motion/v7/After_Reach.png` |
| The back stencil was reversed across the shared seam. | Flipped the ink before splitting it between the two UV islands. | `motion/v7/Mirror.png` and `motion/v7/After_Walk.png`, frame 40 |
| Pulling the hem in produced visible blocks of trouser fabric on both sides of the waist. | Tapered the top of the pants, reduced the hem taper and allowed more depth behind the hips. | `motion/v7/Waist.png` and `motion/v7/WaistFixed.png`, frame 4 |
| A static 3 mm gap did not survive the reach or seated motions. | Replayed 255 sets of joint matrices against the rigged fitting mesh. The largest underarm overlap was 38.61 mm at frame 250. | `assets/custom/block09/v7/pattern/contact.csv` and `motion/v7/After_Sit.png` |

For a tapered sleeve, the maximum panel height is set by the armpit. In this cut, adding the two panel
heights gave 44.72 cm while the two free edges totalled 36.99 cm. The generator now solves for the actual
free edges and accounts for the cap in the sleeve length. A second draft reproduced the sampled curves.

The nine-part export passed the Blender reimport and skin checks. The editable file had 26 packed images and
six hair curve groups. ATLAS mapped 52 of 52 motion bones. Mesa llvmpipe ran the Vulkan TinyNeDO reference
check with a maximum sample error of 7.04e-9 m. This measures the hem solver's arithmetic. It cannot establish
garment fit. The 255 viewport frames took 266.9 seconds on this host while other render jobs were running.
The 14.875 second video contains 255 poses and a half-speed replay of 51 selected poses.

The gait still has the V6 left forefoot drift of roughly 7 cm during the sampled stance intervals. The right
sole reached 3.85 cm below the floor at jog frame 158. No motion edits were made. The next fitting pass should
check armhole weights against the raised humerus, reduce the extreme flat-pattern edge stretch and check
the hem against the trousers during hip flexion. The side and back views exposed errors hidden by the seated
camera. Keep the same source frames for future comparisons.

## 2026-12-16 · V8 posture

[Build instructions](wardrobe/README.md#v8-neck-and-shoulders) and the paired image at
`arts/renders/Block09_Posture_v7_v8.png` record this iteration. V6, V7, the active game asset, the motion
library and the ATLAS retargeter were preserved.

The original horizontal ear-to-shoulder measurement included torso lean. Moving only the head until that
measurement was zero would have overcorrected the jog. Instead the upper neck and skull pivot pair moved
4 mm rearward, the head surface moved 14 mm through a smooth cervical transition and the clavicle and
upper-arm sockets moved 4 mm forward. The eyes, hair cards and bone-parented curves follow the face. The
inner yoke rises toward the neck. In the seated Blender shot the two spine rotations were reduced by a
combined 8 degrees and the neck and head counter-rotated. A two-link solve kept the wrists in position.
The measured spine axis inclination changed from 26.2 to 20.6 degrees.

| Sample | World offset V7 → V8 (cm) | Torso-relative V7 → V8 (cm) |
|---|---:|---:|
| Rest | 1.97 → 0.17 | 3.33 → 1.53 |
| Walk median | 3.89 → 2.17 | 1.69 → −0.05 |
| Jog median | 6.06 → 4.65 | 2.60 → 1.08 |
| Reach median | 1.64 → −0.10 | 0.66 → −1.08 |
| Seated Blender shot | 6.04 → 3.81 | −2.26 → −2.97 |

The first V8 pass drove the rear shoulder surface with too much neck rotation. A jog produced a minimum
clearance of −11.28 mm at frame 114. Redistributing lower neck weights to Spine2 and giving the upper yoke
additional room brought this to +0.17 mm. This is the smallest neck-region vertex clearance in the final
255-pose sample. Check the same frame again if the collar changes. This metric excludes the trim and cannot
detect every triangle crossing. The hidden form still intersects the underarm by up to 39.56 mm during
sitting, about 1 mm deeper than V7. The lower garment and motion source remain unchanged.

The review used Mesa llvmpipe Vulkan and 52 mapped motion bones, with 26 viewport captures and 255 matrix
samples. The Blender verifier reopened the packed scene and checked all nine exported mesh parts and the
12 weighted hem controls. The archive in `arts/exports/Block09_Uniform_v8.zip` contains the GLB and 17 maps.

## V8 fabric review · Research only

Treat a matte, midweight woven cotton twill as a visual hypothesis for the orange shirt. The reference
image does not identify a fabric weight or blend. The observations below concern the shirt. The trousers
have a separate wrinkle generator in `inmate.py`.

**Geometry.** In the band 1.068–1.180 m above the rest floor, 1.1% of adjacent triangle pairs differed in
normal direction by over 15° in the raw drape. This rose to 17.7% after shaping. Of 757 marked edges in
the final rest shape, 735 still crossed the threshold at walk frame 40, 721 at jog 130 and 732 at sit 250.
The sample uses the 4,265 interior edges whose rest midpoints fall in the band and matches the exported
skin to the stitched vertices. This is a local comparison, not a target for real cloth. It cannot separate
the waist taper from the waves in `wardrobe/finish.py`. Keep the taper fixed when testing the waves alone.

**Motion.** [Wang et al.](https://graphics.berkeley.edu/papers/Wang-DDE-2011-08/Wang-DDE-2011-08.pdf)
measured directional stretch and bending. Figure 1 shows the same shirt cut forming different folds with
different materials. [Gillette et al.](https://www.cs.ubc.ca/labs/imager/tr/2015/CoarseClothWrinkle/index.html)
track local compression over time. For the next comparison, keep the same pattern, use flat triangle
coordinates from `panels.npz`, and check which parts compress, relax and stretch as the character sits and rises.
Compare against a high-resolution drape first. Prison's [TinyNeDO integration](../../third_party/tiny_nedo/README.md)
only drives the hem. The [full solver](https://zhoujingyu.com/nedo/) solves the specified deformation
problem. The input garment and material model still matter.

**Surface.** [EA's Swish paper](https://media.contentapi.ea.com/content/dam/ea/seed/presentations/seed-swish-cloth-simulation-madden-nfl.pdf)
describes separating a smoothed game mesh from fine detail in pose-dependent normal maps for fitted jerseys.
For a looser work shirt, retain silhouette motion in geometry. Test this at the same camera distance with
neutral diffuse shading before enabling detail. [Irawan and Marschner](https://www.graphics.cornell.edu/pubs/2006/IM06.pdf)
measured woven cotton including twill. Compare the thread scale with
[Poly Haven Denim Fabric 04](https://polyhaven.com/a/denim_fabric_04) as a CC0 weave reference. Keep its dye
and large folds out of the uniform. Cycles adds a 0.16 sheen weight and bump in `inmate.py`. ATLAS uses the
general Lambert and GGX path in `mesh.frag`. Compare the same lighting with subtle
[cloth sheen](https://blog.selfshadow.com/publications/s2017-shading-course/imageworks/s2017_pbs_imageworks_sheen.pdf)
before deciding whether to add a cloth shader. No solver, shader, asset or motion was changed in this review.
