//! Characters: skinned rigs, a shared motion library retargeted from the
//! KinemIQ (UE mannequin) clips, and a crossfading animator.

mod avatar;
mod hem;
mod spring;
pub mod strike;
pub use hem::{enabled as cloth_enabled, set_enabled as set_cloth_enabled};
pub use avatar::player_rig;

use std::cell::RefCell;
use std::collections::HashMap;

use atlas::asset::ModelData;
use atlas::math::{DVec3, Mat4, Quat, Vec3};
use atlas::render::{BakedPose, DrawParams, Model, Pose, Renderer, Retarget, RootMotion, SkinnedInstance};
use atlas::{info, warn};

use crate::assets::{Assets, CHARACTER_TEXTURES};

const KINEMIQ: &str = "animations/kinemiq/glb";

/// UE mannequin → 3ds Max Biped (Free Nomad "Scavenger_ ..." bones).
/// Root first; for each limb the next listed bone gives its direction.
const UE_TO_BIPED: &[(&str, &str)] = &[
    ("pelvis", "Pelvis"),
    ("spine_01", "Spine"),
    ("spine_03", "Spine1"),
    ("neck_01", "Neck"),
    ("Head", "Head"),
    ("thigh_l", "L Thigh"),
    ("calf_l", "L Calf"),
    ("foot_l", "L Foot"),
    ("ball_l", "L Toe0"),
    ("thigh_r", "R Thigh"),
    ("calf_r", "R Calf"),
    ("foot_r", "R Foot"),
    ("ball_r", "R Toe0"),
    ("clavicle_l", "L Clavicle"),
    ("upperarm_l", "L UpperArm"),
    ("lowerarm_l", "L Forearm"),
    ("hand_l", "L Hand"),
    ("middle_01_l", "L Finger2"),
    ("middle_02_l", "L Finger21"),
    ("middle_03_l", "L Finger22"),
    ("index_01_l", "L Finger1"),
    ("index_02_l", "L Finger11"),
    ("index_03_l", "L Finger12"),
    ("ring_01_l", "L Finger3"),
    ("ring_02_l", "L Finger31"),
    ("ring_03_l", "L Finger32"),
    ("pinky_01_l", "L Finger4"),
    ("pinky_02_l", "L Finger41"),
    ("pinky_03_l", "L Finger42"),
    ("thumb_01_l", "L Finger0"),
    ("thumb_02_l", "L Finger01"),
    ("thumb_03_l", "L Finger02"),
    ("clavicle_r", "R Clavicle"),
    ("upperarm_r", "R UpperArm"),
    ("lowerarm_r", "R Forearm"),
    ("hand_r", "R Hand"),
    ("middle_01_r", "R Finger2"),
    ("middle_02_r", "R Finger21"),
    ("middle_03_r", "R Finger22"),
    ("index_01_r", "R Finger1"),
    ("index_02_r", "R Finger11"),
    ("index_03_r", "R Finger12"),
    ("ring_01_r", "R Finger3"),
    ("ring_02_r", "R Finger31"),
    ("ring_03_r", "R Finger32"),
    ("pinky_01_r", "R Finger4"),
    ("pinky_02_r", "R Finger41"),
    ("pinky_03_r", "R Finger42"),
    ("thumb_01_r", "R Finger0"),
    ("thumb_02_r", "R Finger01"),
    ("thumb_03_r", "R Finger02"),
];

/// UE mannequin → Mixamo ("mixamorig:" prefix added on lookup).
const UE_TO_MIXAMO: &[(&str, &str)] = &[
    ("pelvis", "Hips"),
    ("spine_01", "Spine"),
    ("spine_02", "Spine1"),
    ("spine_03", "Spine2"),
    ("neck_01", "Neck"),
    ("Head", "Head"),
    ("thigh_l", "LeftUpLeg"),
    ("calf_l", "LeftLeg"),
    ("foot_l", "LeftFoot"),
    ("ball_l", "LeftToeBase"),
    ("thigh_r", "RightUpLeg"),
    ("calf_r", "RightLeg"),
    ("foot_r", "RightFoot"),
    ("ball_r", "RightToeBase"),
    ("clavicle_l", "LeftShoulder"),
    ("upperarm_l", "LeftArm"),
    ("lowerarm_l", "LeftForeArm"),
    ("hand_l", "LeftHand"),
    ("middle_01_l", "LeftHandMiddle1"),
    ("middle_02_l", "LeftHandMiddle2"),
    ("middle_03_l", "LeftHandMiddle3"),
    ("index_01_l", "LeftHandIndex1"),
    ("index_02_l", "LeftHandIndex2"),
    ("index_03_l", "LeftHandIndex3"),
    ("ring_01_l", "LeftHandRing1"),
    ("ring_02_l", "LeftHandRing2"),
    ("ring_03_l", "LeftHandRing3"),
    ("pinky_01_l", "LeftHandPinky1"),
    ("pinky_02_l", "LeftHandPinky2"),
    ("pinky_03_l", "LeftHandPinky3"),
    ("thumb_01_l", "LeftHandThumb1"),
    ("thumb_02_l", "LeftHandThumb2"),
    ("thumb_03_l", "LeftHandThumb3"),
    ("clavicle_r", "RightShoulder"),
    ("upperarm_r", "RightArm"),
    ("lowerarm_r", "RightForeArm"),
    ("hand_r", "RightHand"),
    ("middle_01_r", "RightHandMiddle1"),
    ("middle_02_r", "RightHandMiddle2"),
    ("middle_03_r", "RightHandMiddle3"),
    ("index_01_r", "RightHandIndex1"),
    ("index_02_r", "RightHandIndex2"),
    ("index_03_r", "RightHandIndex3"),
    ("ring_01_r", "RightHandRing1"),
    ("ring_02_r", "RightHandRing2"),
    ("ring_03_r", "RightHandRing3"),
    ("pinky_01_r", "RightHandPinky1"),
    ("pinky_02_r", "RightHandPinky2"),
    ("pinky_03_r", "RightHandPinky3"),
    ("thumb_01_r", "RightHandThumb1"),
    ("thumb_02_r", "RightHandThumb2"),
    ("thumb_03_r", "RightHandThumb3"),
];

/// UE mannequin → Rigify deform bones ("DEF-" prefix added on lookup), as
/// exported by `tools/blender/export_character.py` (one DEF tree). The
/// twist halves (`.001`) and palms are left to follow their parents.
const UE_TO_RIGIFY: &[(&str, &str)] = &[
    ("pelvis", "spine"),
    ("spine_01", "spine.001"),
    ("spine_02", "spine.002"),
    ("spine_03", "spine.003"),
    ("neck_01", "spine.004"),
    ("Head", "spine.006"),
    ("thigh_l", "thigh.L"),
    ("calf_l", "shin.L"),
    ("foot_l", "foot.L"),
    ("ball_l", "toe.L"),
    ("thigh_r", "thigh.R"),
    ("calf_r", "shin.R"),
    ("foot_r", "foot.R"),
    ("ball_r", "toe.R"),
    ("clavicle_l", "shoulder.L"),
    ("upperarm_l", "upper_arm.L"),
    ("lowerarm_l", "forearm.L"),
    ("hand_l", "hand.L"),
    ("middle_01_l", "f_middle.01.L"),
    ("middle_02_l", "f_middle.02.L"),
    ("middle_03_l", "f_middle.03.L"),
    ("index_01_l", "f_index.01.L"),
    ("index_02_l", "f_index.02.L"),
    ("index_03_l", "f_index.03.L"),
    ("ring_01_l", "f_ring.01.L"),
    ("ring_02_l", "f_ring.02.L"),
    ("ring_03_l", "f_ring.03.L"),
    ("pinky_01_l", "f_pinky.01.L"),
    ("pinky_02_l", "f_pinky.02.L"),
    ("pinky_03_l", "f_pinky.03.L"),
    ("thumb_01_l", "thumb.01.L"),
    ("thumb_02_l", "thumb.02.L"),
    ("thumb_03_l", "thumb.03.L"),
    ("clavicle_r", "shoulder.R"),
    ("upperarm_r", "upper_arm.R"),
    ("lowerarm_r", "forearm.R"),
    ("hand_r", "hand.R"),
    ("middle_01_r", "f_middle.01.R"),
    ("middle_02_r", "f_middle.02.R"),
    ("middle_03_r", "f_middle.03.R"),
    ("index_01_r", "f_index.01.R"),
    ("index_02_r", "f_index.02.R"),
    ("index_03_r", "f_index.03.R"),
    ("ring_01_r", "f_ring.01.R"),
    ("ring_02_r", "f_ring.02.R"),
    ("ring_03_r", "f_ring.03.R"),
    ("pinky_01_r", "f_pinky.01.R"),
    ("pinky_02_r", "f_pinky.02.R"),
    ("pinky_03_r", "f_pinky.03.R"),
    ("thumb_01_r", "thumb.01.R"),
    ("thumb_02_r", "thumb.02.R"),
    ("thumb_03_r", "thumb.03.R"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    IdleRelaxed,
    IdleSitting,
    IdleArmsFolded,
    IdleTalking,
    SitDown,
    StandUp,
    Walk,
    WalkFormal,
    Jog,
    Interact,
    PickUp,
}

impl Motion {
    fn file(self) -> &'static str {
        match self {
            Motion::IdleRelaxed => "Idle_relaxed",
            Motion::IdleSitting => "Idle_sitting",
            Motion::IdleArmsFolded => "Idle_arms_folded_waiting",
            Motion::IdleTalking => "Idle_talking",
            Motion::SitDown => "Action_sit_down",
            Motion::StandUp => "Action_stand_up_from_sitting",
            Motion::Walk => "Walk_forwards",
            Motion::WalkFormal => "Walk_formal",
            Motion::Jog => "Run_jog_forwards",
            Motion::Interact => "Action_interact",
            Motion::PickUp => "Action_pick_up_from_a_table",
        }
    }

    pub fn looping(self) -> bool {
        !matches!(self, Motion::SitDown | Motion::StandUp | Motion::Interact | Motion::PickUp)
    }

    /// Locomotion clips are played in place; the game moves the body.
    fn root_motion(self) -> RootMotion {
        match self {
            Motion::Walk | Motion::WalkFormal | Motion::Jog | Motion::IdleRelaxed | Motion::IdleArmsFolded | Motion::IdleTalking | Motion::Interact => RootMotion::InPlace,
            _ => RootMotion::Keep,
        }
    }

    pub const ALL: [Motion; 11] = [
        Motion::IdleRelaxed,
        Motion::IdleSitting,
        Motion::IdleArmsFolded,
        Motion::IdleTalking,
        Motion::SitDown,
        Motion::StandUp,
        Motion::Walk,
        Motion::WalkFormal,
        Motion::Jog,
        Motion::Interact,
        Motion::PickUp,
    ];
}

/// The UE mannequin skeleton with every clip remapped onto its nodes.
pub struct Library {
    pub skeleton: Model,
    clips: HashMap<Motion, usize>,
}

impl Library {
    pub fn load(r: &mut Renderer, a: &Assets) -> Result<Self, String> {
        let mut skeleton = a.model(r, &format!("{KINEMIQ}/KinemIQ_Mannequin.glb"), 256)?;
        skeleton.animations.clear();
        let mut clips = HashMap::new();
        for m in Motion::ALL {
            let path = format!("{KINEMIQ}/GLB/{}.glb", m.file());
            let data: ModelData = match a.model_data(&path, 0) {
                Ok(d) => d,
                Err(e) => {
                    warn!("motion {m:?}: {e}");
                    continue;
                }
            };
            let Some(mut anim) = data.animations.into_iter().next() else { continue };
            // Clip files carry their own node list: remap by name.
            anim.channels.retain_mut(|c| match skeleton.node(&data.nodes[c.node as usize].name) {
                Some(n) => {
                    c.node = n as u32;
                    true
                }
                None => false,
            });
            clips.insert(m, skeleton.animations.len());
            skeleton.animations.push(anim);
        }
        info!("motion library: {} clips", clips.len());
        Ok(Self { skeleton, clips })
    }

    pub fn duration(&self, m: Motion) -> f32 {
        self.clips.get(&m).map_or(1.0, |&i| self.skeleton.animations[i].duration)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skeleton {
    Biped,
    Mixamo,
    /// Blender Rigify `DEF-` bones (the character_art characters).
    Rigify,
}

/// A character model plus how library motions map onto it.
pub struct Rig {
    pub model: Model,
    /// Simplified copies for the near and far tiers (same nodes: poses fit
    /// all of them), finest first.
    pub lod: Vec<Model>,
    retarget: Retarget,
    gaze: [Option<usize>; 3],
    hem: Option<hem::Binding>,
    /// Uniform scale bringing the model to its intended height.
    pub scale: f32,
    /// Rotation turning the model's rest facing to +Z.
    face: Quat,
    /// The model's own clips by name (e.g. Mixamo "Walking").
    own: HashMap<String, usize>,
    /// Hips/pelvis node, for baking root motion.
    root: Option<usize>,
    /// Nodes by UE mannequin role ("Head", "hand_r", ...), for hits.
    roles: HashMap<&'static str, usize>,
    /// Far-tier poses: the coarsest LOD frozen at a few frames per looping
    /// clip, shared by every distant body playing that clip (instanced).
    far: RefCell<HashMap<FarKey, BakedPose>>,
    /// Swinging joints (hair), see [`spring`].
    springs: Vec<spring::Joint>,
    /// Blend shapes that close the eyes (`blink`, or ARKit's
    /// `eyeBlink_L` / `eyeBlink_R`).
    blink: Vec<String>,
}

/// Blend shape names that close one or both eyes.
const BLINK_SHAPES: [&str; 5] = ["blink", "Blink", "eyeBlink_L", "eyeBlink_R", "eyesClosed"];

/// A clip and a frame of it (see [`FAR_FPS`]).
type FarKey = (Clip, u16);

impl Rig {
    /// Has a TinyNeDO hem binding (see [`cloth_enabled`]).
    pub fn has_hem(&self) -> bool {
        self.hem.is_some()
    }

    pub fn new(model: Model, lib: &Library, skeleton: Skeleton, height: f32) -> Self {
        let owned: Vec<(String, String)> = match skeleton {
            Skeleton::Biped => UE_TO_BIPED.iter().map(|(s, d)| (s.to_string(), format!("Scavenger_ {d}"))).collect(),
            Skeleton::Mixamo => UE_TO_MIXAMO.iter().map(|(s, d)| (s.to_string(), format!("mixamorig:{d}"))).collect(),
            Skeleton::Rigify => UE_TO_RIGIFY.iter().map(|(s, d)| (s.to_string(), format!("DEF-{d}"))).collect(),
        };
        let pairs: Vec<(&str, &str)> = owned.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        // Mixamo has one more spine joint than Biped. Locate by role.
        let thigh = |name: &str| *pairs.iter().find(|(src, _)| *src == name).expect("missing thigh mapping");
        let thighs = [thigh("thigh_l"), thigh("thigh_r")];
        let retarget = Retarget::new(&lib.skeleton, &model, &pairs, thighs);
        info!("rig {}: {} of {} bones mapped", model.name, retarget.mapped(), pairs.len());

        // Facing from the rest pose: right = R thigh - L thigh.
        let pos = |name: &str| model.node(name).map(|i| model.bind_world(i).translation());
        let mut face = Quat::IDENTITY;
        if let (Some(l), Some(r)) = (pos(thighs[0].1), pos(thighs[1].1)) {
            let right = Vec3::new(r.x - l.x, 0.0, r.z - l.z).normalize_or_zero();
            let fwd = Vec3::Y.cross(right);
            if fwd != Vec3::ZERO {
                face = Quat::from_rotation_arc(fwd, Vec3::Z);
            }
        }
        let size = model.size().y.max(0.01);
        let own = model.animations.iter().enumerate().map(|(i, a)| (a.name.clone(), i)).collect();
        let root = model.node(pairs[0].1);
        let gaze = ["spine_03", "neck_01", "Head"].map(|role| {
            pairs.iter().find(|(src, _)| *src == role).and_then(|(_, dst)| model.node(dst))
        });
        let table = match skeleton {
            Skeleton::Biped => UE_TO_BIPED,
            Skeleton::Mixamo => UE_TO_MIXAMO,
            Skeleton::Rigify => UE_TO_RIGIFY,
        };
        let roles = table.iter().zip(&pairs).filter_map(|((role, _), (_, dst))| Some((*role, model.node(dst)?))).collect();
        let springs = spring::find(&model);
        let blink: Vec<String> = model.morph_names().into_iter().filter(|n| BLINK_SHAPES.contains(n)).map(str::to_owned).collect();
        if !springs.is_empty() || !blink.is_empty() {
            info!("rig {}: {} spring joints, blink shapes {:?}", model.name, springs.len(), blink);
        }
        Self {
            lod: Vec::new(), hem: None, gaze, scale: height / size, model, retarget, face, own, root, roles, far: RefCell::default(), springs, blink }
    }

    /// The node playing a UE mannequin role ("Head", "hand_r", ...).
    pub fn bone(&self, role: &str) -> Option<usize> {
        self.roles.get(role).copied()
    }

    /// Rotation from the model's rest facing to +Z.
    pub fn face_rotation(&self) -> Quat {
        self.face
    }

    /// The far-tier pose for `key`, baking it from `pose` on first use.
    /// `None` without LODs, when the cache is full, or if baking fails.
    fn far_pose(&self, r: &mut Renderer, key: FarKey, pose: &Pose) -> Option<std::cell::Ref<'_, BakedPose>> {
        let coarsest = self.lod.last()?;
        if !self.far.borrow().contains_key(&key) {
            if self.far.borrow().len() >= FAR_CACHE {
                return None;
            }
            match r.bake_skinned(coarsest, pose) {
                Ok(b) => {
                    self.far.borrow_mut().insert(key, b);
                }
                Err(e) => {
                    warn!("{}: far pose: {e}", self.model.name);
                    return None;
                }
            }
        }
        std::cell::Ref::filter_map(self.far.borrow(), |m| m.get(&key)).ok()
    }

    pub fn own_clip(&self, name: &str) -> Option<usize> {
        self.own.get(name).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Clip {
    Lib(Motion),
    /// One of the rig's own animations, looping.
    Own(usize),
}

pub struct Character {
    pub rig: usize,
    pub pos: Vec3,
    pub yaw: f32,
    pub tint: [f32; 4],
    skinned: SkinnedInstance,
    /// The rig's LOD models, skinned.
    skinned_lod: Vec<SkinnedInstance>,
    cloth: hem::Cloth,
    pose: Pose,
    src: Pose,
    clip: Clip,
    time: f32,
    speed: f32,
    fade: Option<(Pose, f32, f32)>,
    /// The far-tier frame this pose stands for (looping clips only, not
    /// while crossfading).
    far: Option<FarKey>,
    /// Hit reactions (joint springs, stagger, falls).
    pub react: strike::Reaction,
    /// Hide meshes (e.g. a backpack) by part index.
    pub hidden: Vec<usize>,
    springs: spring::Springs,
    /// Eye blinks: seconds until the next one, and the phase of the
    /// current one (0..1, `None` between blinks).
    blink: (f32, Option<f32>),
    /// Current head turn (yaw, pitch) of [`Character::look_at`].
    gaze: (f32, f32),
}

/// One blink lasts this long (seconds): a quick close, a slower open.
const BLINK_TIME: f32 = 0.22;

impl Character {
    pub fn new(r: &mut Renderer, rigs: &[Rig], lib: &Library, rig: usize, pos: Vec3, yaw: f32, clip: Clip) -> Result<Self, String> {
        let model = &rigs[rig].model;
        let skinned = r.create_skinned(model).map_err(|e| e.to_string())?;
        let skinned_lod = rigs[rig].lod.iter().map(|m| r.create_skinned(m).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            rig,
            pos,
            yaw,
            tint: [1.0; 4],
            skinned,
            skinned_lod,
            cloth: hem::Cloth::new(),
            pose: Pose::new(model),
            src: Pose::new(&lib.skeleton),
            clip,
            time: 0.0,
            speed: 1.0,
            fade: None,
            far: None,
            react: strike::Reaction::default(),
            hidden: Vec::new(),
            springs: spring::Springs::default(),
            blink: (1.0 + (pos.x * 7.3 + pos.z * 3.1).rem_euclid(3.0), None),
            gaze: (0.0, 0.0),
        })
    }

    pub fn clip(&self) -> Clip {
        self.clip
    }

    pub fn clip_time(&self) -> f32 {
        self.time
    }

    /// Switches clips with a crossfade (no-op if already playing it).
    pub fn play(&mut self, clip: Clip, fade: f32) {
        if self.clip == clip {
            return;
        }
        self.fade = (fade > 0.0).then(|| (self.pose.clone(), 0.0, fade));
        self.clip = clip;
        self.time = 0.0;
    }

    /// Restarts even if the clip is already playing.
    pub fn restart(&mut self, clip: Clip, fade: f32) {
        self.fade = (fade > 0.0).then(|| (self.pose.clone(), 0.0, fade));
        self.clip = clip;
        self.time = 0.0;
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed;
    }

    /// True once a one-shot clip has played to its end.
    pub fn finished(&self, lib: &Library) -> bool {
        match self.clip {
            Clip::Lib(m) => !m.looping() && self.time >= lib.duration(m),
            Clip::Own(_) => false,
        }
    }

    pub fn update(&mut self, rigs: &[Rig], lib: &Library, dt: f32) {
        self.time += dt * self.speed;
        let rig = &rigs[self.rig];
        let model = &rig.model;
        let cycle = match self.clip {
            Clip::Lib(m) if m.looping() => Some(lib.duration(m)),
            Clip::Lib(_) => None,
            Clip::Own(a) => model.animations.get(a).map(|a| a.duration),
        };
        self.far = cycle.filter(|&d| d > 0.0 && self.fade.is_none()).map(|d| {
            let frames = (d * FAR_FPS).round().clamp(FAR_FRAMES.0, FAR_FRAMES.1);
            let phase = (self.time / d).rem_euclid(1.0);
            (self.clip, ((phase * frames) as u16).min(frames as u16 - 1))
        });
        match self.clip {
            Clip::Lib(m) => {
                if let Some(&a) = lib.clips.get(&m) {
                    self.src.reset(&lib.skeleton);
                    self.src.sample(&lib.skeleton, a, self.time, m.looping());
                    self.src.update_world(&lib.skeleton);
                    self.pose.reset(model);
                    rig.retarget.apply(&self.src, model, &mut self.pose, m.root_motion());
                }
            }
            Clip::Own(a) => {
                self.pose.reset(model);
                self.pose.sample(model, a, self.time, true);
            }
        }
        if let Some((from, t, dur)) = &mut self.fade {
            *t += dt;
            let k = (*t / *dur).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            self.pose.blend_from(from, k);
            if *t >= *dur {
                self.fade = None;
            }
        }
        self.pose.update_world(model);
        self.react.step(dt);
        self.react.apply(rig, &mut self.pose);
    }

    /// The body's hit capsules in world space.
    pub fn capsules(&self, rigs: &[Rig], out: &mut Vec<strike::Capsule>) {
        strike::capsules(&rigs[self.rig], &self.pose, self.matrix(rigs), out);
    }

    /// Where this body's `weapon` would make contact (world space).
    pub fn strikers(&self, rigs: &[Rig], weapon: strike::Weapon, out: &mut Vec<Vec3>) {
        strike::strikers(&rigs[self.rig], &self.pose, self.matrix(rigs), weapon, out);
    }

    /// Throws an arm toward `target` by `w` (0..1), for a punch.
    pub fn reach(&mut self, rigs: &[Rig], right: bool, target: Vec3, w: f32) {
        let m = self.matrix(rigs);
        strike::reach_toward(&rigs[self.rig], &mut self.pose, m, right, target, w);
    }

    /// Takes a hit on part `part`; true if it knocks the body down.
    pub fn take_hit(&mut self, rigs: &[Rig], part: usize, impact: &atlas::physics::Impact) -> bool {
        let m = self.matrix(rigs);
        self.react.hit(&rigs[self.rig], &self.pose, m, self.yaw, part, impact)
    }

    /// Distribute an additive look across the upper torso, neck and head.
    /// Apply pitch in the actor's +Z facing frame. The two skeletons do
    /// not share local joint axes. Positive pitch lowers the chin.
    pub fn look_offset(&mut self, rigs: &[Rig], yaw: f32, pitch: f32) {
        let rig = &rigs[self.rig];
        for (joint, (y, p)) in rig.gaze.into_iter().zip([(0.18, 0.62), (0.31, 0.22), (0.51, 0.16)]) {
            let Some(i) = joint else { continue };
            let Some(parent) = rig.model.nodes[i].parent else { continue };
            let q = rig.face * self.pose.world[parent as usize].to_quat();
            let turn = q.conjugate() * Quat::from_rotation_y(yaw * y) * Quat::from_rotation_x(pitch * p) * q;
            self.pose.local[i].rotation = turn * self.pose.local[i].rotation;
        }
        self.pose.update_world(&rig.model);
    }

    /// Turns the head (the neck and upper back a little) toward a world
    /// point, eased, within a comfortable range; a point behind the
    /// shoulder releases it. `weight` 0..1 blends it in. Call after
    /// animation (each frame it's wanted), before [`Self::update_cloth`].
    pub fn look_at(&mut self, rigs: &[Rig], target: Vec3, weight: f32, dt: f32) {
        let rig = &rigs[self.rig];
        let Some(head) = rig.gaze[2] else { return };
        let eye = self.matrix(rigs).transform_point3(self.pose.world[head].translation());
        let d = Quat::from_rotation_y(-self.yaw).rotate(target - eye);
        let flat = (d.x * d.x + d.z * d.z).sqrt();
        let (mut yaw, mut pitch) = (d.x.atan2(d.z), (-d.y).atan2(flat.max(1e-4)));
        if yaw.abs() > 1.7 || weight <= 0.0 {
            (yaw, pitch) = (0.0, 0.0);
        }
        let want = (yaw.clamp(-1.1, 1.1) * weight, pitch.clamp(-0.45, 0.5) * weight);
        let k = 1.0 - (-6.0 * dt).exp();
        self.gaze.0 += (want.0 - self.gaze.0) * k;
        self.gaze.1 += (want.1 - self.gaze.1) * k;
        self.look_offset(rigs, self.gaze.0, self.gaze.1);
    }

    /// After animation, before submitting the skinned draw: cloth, hair
    /// springs and blinks.
    pub fn update_cloth(&mut self, r: &mut Renderer, rigs: &[Rig], dt: f32) {
        let matrix = self.matrix(rigs);
        let rig = &rigs[self.rig];
        self.cloth.solve(r, rig, &mut self.pose, matrix, dt);
        self.springs.solve(&rig.model, &rig.springs, &mut self.pose, matrix, dt);
        if !rig.blink.is_empty() {
            let closed = self.update_blink(dt);
            for name in &rig.blink {
                self.skinned.set_morph(name, closed);
            }
        }
    }

    /// Advances the blink timer; how closed the eyes are (0..1).
    fn update_blink(&mut self, dt: f32) -> f32 {
        let (wait, phase) = &mut self.blink;
        match phase {
            None => {
                *wait -= dt;
                if *wait <= 0.0 {
                    *phase = Some(0.0);
                }
                0.0
            }
            Some(t) => {
                *t += dt / BLINK_TIME;
                if *t >= 1.0 {
                    // Next one in 2..6 s, varied by where we are in time.
                    *wait = 2.0 + (self.time * 12.9898 + self.pos.x).sin().abs() * 4.0;
                    *phase = None;
                    return 0.0;
                }
                let t = *t;
                if t < 0.35 { t / 0.35 } else { 1.0 - (t - 0.35) / 0.65 }
            }
        }
    }

    pub fn matrix(&self, rigs: &[Rig]) -> Mat4 {
        let rig = &rigs[self.rig];
        // A fall tips the whole body about its feet.
        let tilt = self.react.tilt().unwrap_or(Quat::IDENTITY);
        Mat4::from_scale_rotation_translation(Vec3::splat(rig.scale), tilt * Quat::from_rotation_y(self.yaw) * rig.face, self.pos)
    }

    /// Seat placement and animation probes work with either rig family.
    pub fn hips(&self, rigs: &[Rig]) -> Option<Vec3> {
        let i = rigs[self.rig].root?;
        Some(self.matrix(rigs).transform_point3(self.pose.world[i].translation()))
    }

    /// Draws by distance from the camera: the full model in close-up,
    /// coarser copies further out ([`LOD_BEYOND`]), a shared baked pose of
    /// the coarsest copy beyond [`FAR_BEYOND`] (no skinning), nothing
    /// beyond [`HIDE_BEYOND`]. Distances scale with the quality's draw
    /// distance. Neighbouring tiers overlap across the renderer's dithered
    /// crossfade band, so both are drawn there and nothing pops.
    ///
    /// Shadows: the full model casts its own up to the first threshold,
    /// then the coarsest copy stands in (to [`SHADOW_WITHIN`]).
    pub fn draw(&mut self, r: &mut Renderer, rigs: &[Rig]) {
        let q = r.quality();
        let (range, band) = (q.draw_distance, 1.0 + q.lod_fade.max(0.0));
        let cam = r.camera().position;
        // The renderer measures from the mesh centre: about the waist.
        let center = self.pos + Vec3::Y * 0.9;
        let d = (DVec3::new(center.x as f64, center.y as f64, center.z as f64) - cam).length();
        if d > HIDE_BEYOND * range * band + DRAW_SLACK {
            return;
        }
        let m = self.matrix(rigs);
        let rig = &rigs[self.rig];
        let lods = rig.lod.len().min(self.skinned_lod.len()).min(LOD_BEYOND.len());
        // Tier k covers [edges[k], edges[k + 1]] (scaled by `range`); the
        // last skinned tier hands over to the baked far pose.
        let mut edges = [0.0; LOD_BEYOND.len() + 3];
        edges[1..=lods].copy_from_slice(&LOD_BEYOND[..lods]);
        let far = self.far.filter(|_| lods > 0);
        let skinned_end = if far.is_some() { FAR_BEYOND } else { HIDE_BEYOND };
        edges[lods + 1] = skinned_end;
        edges[lods + 2] = HIDE_BEYOND;
        let wanted = |k: usize| d + DRAW_SLACK >= edges[k] * range && d - DRAW_SLACK <= edges[k + 1] * range * band;
        let tier_params = |k: usize, cast: bool| DrawParams {
            tint: self.tint,
            cast_shadow: cast,
            shadow_distance: SHADOW_WITHIN,
            min_distance: edges[k],
            max_distance: edges[k + 1],
            ..Default::default()
        };

        let mut result = Ok(());
        // Skinned tiers: 0 is the full model, k > 0 is `lod[k - 1]`.
        for k in (0..=lods).filter(|&k| wanted(k)) {
            let coarsest = lods > 0 && k == lods;
            let params = tier_params(k, k == 0 || coarsest);
            result = result.and(if k == 0 {
                r.draw_skinned(&rig.model, &mut self.skinned, &self.pose, DVec3::ZERO, m, params)
            } else {
                r.draw_skinned(&rig.lod[k - 1], &mut self.skinned_lod[k - 1], &self.pose, DVec3::ZERO, m, params)
            });
        }
        // Shadow proxy between the full model and the coarsest tier.
        if lods > 1 && d + DRAW_SLACK >= edges[1] * range && d - DRAW_SLACK <= (edges[lods] * range).min(SHADOW_WITHIN * range) {
            let shadow = DrawParams {
                shadow_only: true,
                shadow_distance: SHADOW_WITHIN,
                min_distance: edges[1],
                max_distance: edges[lods],
                ..Default::default()
            };
            result = result.and(r.draw_skinned(&rig.lod[lods - 1], &mut self.skinned_lod[lods - 1], &self.pose, DVec3::ZERO, m, shadow));
        }
        if let Some(key) = far.filter(|_| wanted(lods + 1)) {
            match rig.far_pose(r, key, &self.pose) {
                Some(baked) => r.draw_baked(&baked, DVec3::ZERO, m, tier_params(lods + 1, false)),
                // Cache full or bake failed: keep skinning the coarsest copy.
                None => {
                    let params = DrawParams { min_distance: edges[lods + 1], max_distance: HIDE_BEYOND, ..tier_params(lods, false) };
                    result = result.and(r.draw_skinned(&rig.lod[lods - 1], &mut self.skinned_lod[lods - 1], &self.pose, DVec3::ZERO, m, params));
                }
            }
        }
        if let Err(e) = result {
            warn!("draw character: {e}");
        }
        let _ = &self.hidden;
    }

    /// Horizontal offset of the hips from where they rest in the bind pose
    /// (world space). After a clip with root motion, add it to `pos` and
    /// switch to an in-place clip without a crossfade.
    pub fn root_offset(&self, rigs: &[Rig]) -> Vec3 {
        let rig = &rigs[self.rig];
        let Some(root) = rig.root else { return Vec3::ZERO };
        let m = self.matrix(rigs);
        let now = m.transform_point3(self.pose.world[root].translation());
        let rest = m.transform_point3(rig.model.bind_world(root).translation());
        Vec3::new(now.x - rest.x, 0.0, now.z - rest.z)
    }

    /// Moves the body to where the clip's root motion left the hips.
    pub fn bake_root(&mut self, rigs: &[Rig]) {
        let off = self.root_offset(rigs);
        self.pos += off;
    }

    pub fn dispose(self, r: &mut Renderer) {
        r.destroy_skinned(self.skinned);
        for lod in self.skinned_lod {
            r.destroy_skinned(lod);
        }
    }

    /// Facing direction on the ground plane.
    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())
    }
}

/// Orange jumpsuit: recolor the Scavenger's clothing UV islands (pants,
/// hoodie, vest) keeping their shading, and darken the cap.
pub fn inmate_texture(data: &mut ModelData, hue: [f32; 3]) {
    let Some(mat) = data.materials.iter().position(|_| true) else { return };
    let Some(ti) = data.materials[mat].texture else { return };
    let t = &mut data.textures[ti as usize];
    let (w, h) = (t.width as f32, t.height as f32);
    for y in 0..t.height {
        for x in 0..t.width {
            let (u, v) = (x as f32 / w, y as f32 / h);
            // UV islands (from the 4K albedo layout).
            let pants = u < 0.51 && v < 0.43;
            let hoodie = u > 0.25 && u < 0.99 && v > 0.19 && v < 0.99 && !(u > 0.79 && v > 0.73 && v < 0.91) && !(u < 0.46 && v > 0.70);
            let vest = u > 0.61 && v < 0.21;
            let cap = u > 0.81 && v > 0.21 && v < 0.44;
            if !(pants || hoodie || vest || cap) {
                continue;
            }
            let o = ((y * t.width + x) * 4) as usize;
            let px = &mut t.rgba[o..o + 3];
            let (r, g, b) = (px[0] as f32, px[1] as f32, px[2] as f32);
            // Skin and hands live inside some islands' bounding boxes: keep
            // warm, saturated skin tones untouched.
            let sat = r.max(g).max(b) - r.min(g).min(b);
            let skin = r > g * 1.18 && g > b * 1.05 && sat > 40.0 && !pants;
            if skin {
                continue;
            }
            let lum = (0.3 * r + 0.55 * g + 0.15 * b) / 255.0;
            let shade = (lum * 1.9).powf(1.1).min(1.6);
            let c = if cap { [0.12, 0.12, 0.13] } else if vest { [hue[0] * 0.8, hue[1] * 0.8, hue[2] * 0.8] } else { hue };
            for k in 0..3 {
                px[k] = (c[k] * shade * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Distance tiers for characters (m from the camera): full detail in
/// close-up, then each LOD in turn (clustered at `LOD_CELLS` of the
/// model's size: 2.5% is 4–5 cm on a person, 5% about 9 cm).
const LOD_BEYOND: [f32; 2] = [5.0, 15.0];
const LOD_CELLS: [f32; 2] = [0.022, 0.05];
const SHADOW_WITHIN: f32 = 20.0;
/// Beyond this a body is a baked pose of the coarsest copy (see
/// [`Rig::far_pose`]) rather than skinned every frame.
const FAR_BEYOND: f32 = 25.0;
pub const HIDE_BEYOND: f32 = 90.0;
/// Far-tier frames per second of clip, and the per-clip floor and cap.
const FAR_FPS: f32 = 10.0;
const FAR_FRAMES: (f32, f32) = (6.0, 32.0);
/// Baked poses kept per rig (beyond it, far bodies skin the coarsest copy).
const FAR_CACHE: usize = 256;
/// Margin (m) for picking which tiers to submit around the thresholds: the
/// renderer measures from the mesh centre, which this only approximates.
const DRAW_SLACK: f32 = 0.5;

/// The LOD copies of a character model, finest first.
pub fn lod_models(r: &mut Renderer, data: &ModelData, name: &str) -> Vec<Model> {
    LOD_CELLS.iter().filter_map(|&k| lod_model(r, data, name, k)).collect()
}

fn lod_model(r: &mut Renderer, data: &ModelData, name: &str, cell: f32) -> Option<Model> {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for m in &data.meshes {
        lo = lo.min(m.bounds_min);
        hi = hi.max(m.bounds_max);
    }
    let e = hi - lo;
    let size = e.x.max(e.y).max(e.z);
    if !size.is_finite() || size <= 0.0 {
        return None;
    }
    let lod = atlas::asset::simplify::model_lod(data, size * cell);
    let (before, after) = (data.meshes.iter().map(|m| m.indices.len() / 3).sum::<usize>(), lod.meshes.iter().map(|m| m.indices.len() / 3).sum::<usize>());
    match r.load_model(&lod, &format!("{name}_lod{cell}")) {
        Ok(m) => {
            info!("{name}: LOD {after} triangles (of {before})");
            Some(m)
        }
        Err(e) => {
            warn!("{name}: LOD: {e}");
            None
        }
    }
}

/// Loads the Scavenger as an inmate in an orange jumpsuit, with its LOD.
pub fn load_inmate_lod(r: &mut Renderer, a: &Assets, hue: [f32; 3], name: &str) -> Result<(Model, Vec<Model>), String> {
    let mut data = a.model_data("fab/free_nomad/Scavenger.glb", CHARACTER_TEXTURES)?;
    for n in &mut data.nodes {
        if n.name.contains("backpack") {
            n.meshes.clear();
        }
    }
    inmate_texture(&mut data, hue);
    let model = r.load_model(&data, name).map_err(|e| e.to_string())?;
    Ok((model, lod_models(r, &data, name)))
}

pub fn load_guard_lod(r: &mut Renderer, a: &Assets) -> Result<(Model, Vec<Model>), String> {
    let path = "fab/mall_cop_animated/source/mall_cop_sf.glb";
    let data = a.model_data(path, CHARACTER_TEXTURES)?;
    let model = r.load_model(&data, "mall_cop_sf.glb").map_err(|e| e.to_string())?;
    Ok((model, lod_models(r, &data, "guard")))
}

/// Loads the Scavenger as an inmate in an orange jumpsuit.
pub fn load_inmate(r: &mut Renderer, a: &Assets, hue: [f32; 3], name: &str) -> Result<Model, String> {
    let mut data = a.model_data("fab/free_nomad/Scavenger.glb", CHARACTER_TEXTURES)?;
    // Drop the backpack mesh: inmates don't carry one.
    for n in &mut data.nodes {
        if n.name.contains("backpack") {
            n.meshes.clear();
        }
    }
    inmate_texture(&mut data, hue);
    r.load_model(&data, name).map_err(|e| e.to_string())
}

