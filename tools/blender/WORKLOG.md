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
