//! Hits between characters, first draft. Not a ragdoll solver (the engine
//! only has a slot for one: `atlas::physics::impact`), but the reaction
//! follows where and how hard a hit lands:
//!
//! - **Bodies** are capsules on the posed skeleton (head, chest, belly,
//!   upper and lower arms and legs), each with a mass.
//! - **Strikers** are spheres on the attacker's hands, or on the tool it
//!   holds, carrying the weapon's effective mass and swing speed
//!   ([`Weapon`]). Momentum = mass × speed, so a chair hits much harder
//!   than a fist at the same speed.
//! - **Reaction**: the impulse at the contact point becomes angular
//!   velocity on the joints above that part (r × J, shared along a short
//!   chain: a jab to the head mostly snaps the neck, one to the belly folds
//!   the spine). Each joint is a damped spring back to the animation.
//!   The horizontal impulse also pushes the body (a stagger), and enough
//!   of it in a short time topples it in the hit's direction; it lies
//!   limp for a moment, then gets up.

use atlas::math::{Mat4, Quat, Vec3};
use atlas::physics::{Impact, Striker};
use atlas::render::Pose;

use super::Rig;

/// What a body hits with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Weapon {
    #[default]
    Fist,
    /// A guard's baton: light, but swung fast at the end of a lever.
    Baton,
    /// A mess-hall tray.
    Tray,
    /// A stool or chair swung two-handed.
    Chair,
}

impl Weapon {
    /// Effective mass (kg) behind the contact.
    pub fn mass(self) -> f32 {
        match self {
            Weapon::Fist => 3.5,
            Weapon::Baton => 1.4,
            Weapon::Tray => 1.6,
            Weapon::Chair => 6.0,
        }
    }

    /// Speed (m/s) of a committed swing at the contact point.
    pub fn swing(self) -> f32 {
        match self {
            Weapon::Fist => 7.0,
            Weapon::Baton => 11.0,
            Weapon::Tray => 8.0,
            Weapon::Chair => 5.5,
        }
    }

    /// How far (m) past the hand the contact is (the tool's length).
    fn reach(self) -> f32 {
        match self {
            Weapon::Fist => 0.0,
            Weapon::Baton => 0.4,
            Weapon::Tray => 0.18,
            Weapon::Chair => 0.35,
        }
    }

    pub fn striker(self) -> Striker {
        let radius = match self {
            Weapon::Fist => 0.07,
            Weapon::Baton => 0.06,
            Weapon::Tray => 0.16,
            Weapon::Chair => 0.28,
        };
        Striker { mass: self.mass(), radius }
    }
}

/// A body part as a capsule from one bone toward the next (or straight up
/// from the bone, for the head), with the joints that take its hits.
struct Part {
    from: &'static str,
    to: Option<&'static str>,
    /// Length (m, before the rig's scale) when `to` is `None`: along the
    /// body's up axis.
    up: f32,
    radius: f32,
    mass: f32,
    /// Joints that turn when the part is hit, with their share.
    chain: &'static [(&'static str, f32)],
}

const PARTS: [Part; 11] = [
    Part { from: "Head", to: None, up: 0.2, radius: 0.11, mass: 5.0, chain: &[("neck_01", 0.6), ("spine_03", 0.25), ("spine_02", 0.15)] },
    Part { from: "spine_03", to: Some("neck_01"), up: 0.0, radius: 0.17, mass: 18.0, chain: &[("spine_03", 0.45), ("spine_02", 0.3), ("spine_01", 0.25)] },
    Part { from: "pelvis", to: Some("spine_03"), up: 0.0, radius: 0.16, mass: 16.0, chain: &[("spine_01", 0.55), ("spine_02", 0.3), ("pelvis", 0.15)] },
    Part { from: "upperarm_l", to: Some("lowerarm_l"), up: 0.0, radius: 0.06, mass: 2.5, chain: &[("upperarm_l", 0.75), ("clavicle_l", 0.25)] },
    Part { from: "lowerarm_l", to: Some("hand_l"), up: 0.0, radius: 0.05, mass: 1.5, chain: &[("lowerarm_l", 0.6), ("upperarm_l", 0.4)] },
    Part { from: "upperarm_r", to: Some("lowerarm_r"), up: 0.0, radius: 0.06, mass: 2.5, chain: &[("upperarm_r", 0.75), ("clavicle_r", 0.25)] },
    Part { from: "lowerarm_r", to: Some("hand_r"), up: 0.0, radius: 0.05, mass: 1.5, chain: &[("lowerarm_r", 0.6), ("upperarm_r", 0.4)] },
    Part { from: "thigh_l", to: Some("calf_l"), up: 0.0, radius: 0.08, mass: 8.0, chain: &[("thigh_l", 0.7), ("pelvis", 0.3)] },
    Part { from: "calf_l", to: Some("foot_l"), up: 0.0, radius: 0.06, mass: 4.0, chain: &[("calf_l", 0.6), ("thigh_l", 0.4)] },
    Part { from: "thigh_r", to: Some("calf_r"), up: 0.0, radius: 0.08, mass: 8.0, chain: &[("thigh_r", 0.7), ("pelvis", 0.3)] },
    Part { from: "calf_r", to: Some("foot_r"), up: 0.0, radius: 0.06, mass: 4.0, chain: &[("calf_r", 0.6), ("thigh_r", 0.4)] },
];

/// Joints that react, parents first, with their rotational inertia
/// (kg·m², rough: what an angular impulse has to turn).
const JOINTS: [(&str, f32); 15] = [
    ("pelvis", 2.5),
    ("spine_01", 1.1),
    ("spine_02", 0.9),
    ("spine_03", 0.8),
    ("neck_01", 0.22),
    ("clavicle_l", 0.25),
    ("upperarm_l", 0.16),
    ("lowerarm_l", 0.08),
    ("clavicle_r", 0.25),
    ("upperarm_r", 0.16),
    ("lowerarm_r", 0.08),
    ("thigh_l", 0.9),
    ("calf_l", 0.4),
    ("thigh_r", 0.9),
    ("calf_r", 0.4),
];

/// Joint springs: stiffness (1/s²) and damping (1/s), and limp ones while
/// falling or down.
const STIFF: f32 = 70.0;
const DAMP: f32 = 10.0;
const LIMP_STIFF: f32 = 8.0;
const LIMP_DAMP: f32 = 4.0;
/// Largest bend a hit can put into one joint (rad).
const MAX_BEND: f32 = 1.1;
/// Whole-body mass (kg) for the stagger, and how much it is exaggerated.
const BODY_MASS: f32 = 75.0;
const STAGGER: f32 = 2.5;
/// Parts at least this heavy (kg) pass a hit's whole push to the body.
const CORE_MASS: f32 = 16.0;
/// Stagger slide friction (1/s).
const FRICTION: f32 = 5.0;
/// Momentum (N·s) that knocks someone down in one go; smaller hits add up
/// and the tally drains at `RECOVER` per second.
const KNOCKDOWN: f32 = 55.0;
const RECOVER: f32 = 0.45;
/// Hits to the head count this much more toward a knockdown.
const HEAD_FACTOR: f32 = 1.6;
/// Lying-down time (s) and how long getting up takes.
const DOWN_TIME: f32 = 2.5;
const RISE_TIME: f32 = 1.3;
/// Tilt (rad) at which a falling body is on the ground.
const GROUND_TILT: f32 = 1.45;

/// A capsule on a posed body (world space).
#[derive(Clone, Copy, Debug)]
pub struct Capsule {
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
    pub part: usize,
}

impl Capsule {
    /// The closest point on the capsule's axis to `p`.
    pub fn axis_point(&self, p: Vec3) -> Vec3 {
        let ab = self.b - self.a;
        let t = if ab.length_squared() > 1e-8 { ((p - self.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
        self.a + ab * t
    }
}

/// The body's capsules in world space (`m` is the character's matrix).
pub fn capsules(rig: &Rig, pose: &Pose, m: Mat4, out: &mut Vec<Capsule>) {
    out.clear();
    let at = |i: usize| m.transform_point3(pose.world[i].translation());
    let up = m.transform_vector3(Vec3::Y).normalize_or_zero();
    for (k, p) in PARTS.iter().enumerate() {
        let Some(a) = rig.bone(p.from).map(at) else { continue };
        let b = match p.to {
            Some(to) => match rig.bone(to) {
                Some(i) => at(i),
                None => continue,
            },
            None => a + up * p.up,
        };
        out.push(Capsule { a, b, radius: p.radius, part: k });
    }
}

/// Contact spheres of an attacker holding `weapon`: both fists, or the
/// tool in the right hand (pushed `reach` along the forearm).
pub fn strikers(rig: &Rig, pose: &Pose, m: Mat4, weapon: Weapon, out: &mut Vec<Vec3>) {
    out.clear();
    let at = |i: usize| m.transform_point3(pose.world[i].translation());
    let hands: &[(&str, &str)] = if weapon == Weapon::Fist { &[("hand_l", "lowerarm_l"), ("hand_r", "lowerarm_r")] } else { &[("hand_r", "lowerarm_r")] };
    for &(hand, arm) in hands {
        let (Some(h), Some(f)) = (rig.bone(hand), rig.bone(arm)) else { continue };
        let (h, f) = (at(h), at(f));
        out.push(h + (h - f).normalize_or_zero() * weapon.reach());
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    /// Bend as an axis-angle vector in the body's frame (facing +Z).
    angle: Vec3,
    rate: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct Fall {
    /// World axis the body tips about (horizontal).
    axis: Vec3,
    tilt: f32,
    rate: f32,
    /// Time on the ground; then getting up.
    down: f32,
}

/// A character's hit state: joint springs, stagger and falling.
#[derive(Clone, Debug, Default)]
pub struct Reaction {
    joints: [Spring; JOINTS.len()],
    /// Stagger velocity (world, m/s): the caller moves the body.
    pub push: Vec3,
    tally: f32,
    fall: Option<Fall>,
}

impl Reaction {
    /// Lying down or getting up (can't walk or fight).
    pub fn down(&self) -> bool {
        self.fall.is_some()
    }

    /// Keeps a fallen body on the ground (out cold).
    pub fn hold(&mut self) {
        if let Some(f) = &mut self.fall
            && f.down > 0.0
        {
            f.down = f.down.min(DOWN_TIME * 0.5);
        }
    }

    /// Topples the body away from `from` (world direction to the hitter)
    /// if it isn't falling already.
    pub fn fell(&mut self, from: Vec3) {
        if self.fall.is_some() {
            return;
        }
        let dir = Vec3::new(-from.x, 0.0, -from.z).normalize_or_zero();
        let axis = Vec3::Y.cross(if dir == Vec3::ZERO { Vec3::Z } else { dir }).normalize_or_zero();
        self.fall = Some(Fall { axis, tilt: 0.05, rate: 1.2, down: 0.0 });
        self.tally = 0.0;
    }

    /// Applies a hit to part `part` of a body facing `yaw`; returns true if
    /// it knocks the body down.
    pub fn hit(&mut self, rig: &Rig, pose: &Pose, m: Mat4, yaw: f32, part: usize, impact: &Impact) -> bool {
        let j = impact.impulse();
        let to_body = Quat::from_rotation_y(-yaw);
        let Some(p) = PARTS.get(part) else { return false };
        for &(joint, share) in p.chain {
            let (Some(node), Some(k)) = (rig.bone(joint), JOINTS.iter().position(|(n, _)| *n == joint)) else { continue };
            let pivot = m.transform_point3(pose.world[node].translation());
            let torque = (impact.point - pivot).cross(j) * share;
            let s = &mut self.joints[k];
            s.rate += to_body * torque / JOINTS[k].1;
        }
        // A light part (an arm) soaks up a hit; the torso takes it whole.
        let flat = Vec3::new(j.x, 0.0, j.z) * (p.mass / CORE_MASS).min(1.0);
        self.push += flat * (STAGGER / BODY_MASS);
        self.tally += impact.momentum * if part == 0 { HEAD_FACTOR } else { 1.0 } / KNOCKDOWN;
        if self.fall.is_none() && self.tally >= 1.0 {
            let dir = flat.normalize_or_zero();
            let axis = Vec3::Y.cross(if dir == Vec3::ZERO { Vec3::Z } else { dir }).normalize_or_zero();
            self.fall = Some(Fall { axis, tilt: 0.05, rate: 0.8 + flat.length() / BODY_MASS * 4.0, down: 0.0 });
            self.tally = 0.0;
            return true;
        }
        false
    }

    /// Advances the springs, the stagger and any fall.
    pub fn step(&mut self, dt: f32) {
        let limp = self.fall.is_some_and(|f| f.down < DOWN_TIME);
        let (k, c) = if limp { (LIMP_STIFF, LIMP_DAMP) } else { (STIFF, DAMP) };
        for s in &mut self.joints {
            s.rate = s.rate + (s.angle * -k - s.rate * c) * dt;
            s.angle += s.rate * dt;
            let len = s.angle.length();
            if len > MAX_BEND {
                s.angle *= MAX_BEND / len;
                s.rate *= 0.5;
            }
        }
        self.push *= (-FRICTION * dt).exp();
        self.tally = (self.tally - RECOVER * dt).max(0.0);
        if let Some(f) = &mut self.fall {
            if f.tilt < GROUND_TILT && f.down == 0.0 {
                // Toppling: an inverted pendulum about the feet (~1 m).
                f.rate += 9.81 * f.tilt.sin() * dt;
                f.tilt += f.rate * dt;
                if f.tilt >= GROUND_TILT {
                    f.tilt = GROUND_TILT;
                    f.down = dt;
                }
            } else {
                f.down += dt;
                if f.down > DOWN_TIME {
                    let k = ((f.down - DOWN_TIME) / RISE_TIME).clamp(0.0, 1.0);
                    f.tilt = GROUND_TILT * (1.0 - k * k * (3.0 - 2.0 * k));
                    if k >= 1.0 {
                        self.fall = None;
                    }
                }
            }
        }
    }

    /// The whole-body tilt of a fall (about the feet), if any.
    pub fn tilt(&self) -> Option<Quat> {
        self.fall.map(|f| Quat::from_axis_angle(f.axis, f.tilt))
    }

    /// Bends the posed joints by the springs (after animation).
    pub fn apply(&self, rig: &Rig, pose: &mut Pose) {
        if self.joints.iter().all(|s| s.angle.length_squared() < 1e-8) {
            return;
        }
        for (k, &(joint, _)) in JOINTS.iter().enumerate() {
            let a = self.joints[k].angle;
            let len = a.length();
            let Some(i) = rig.bone(joint) else { continue };
            if len < 1e-4 {
                continue;
            }
            let parent = rig.model.nodes[i].parent.map_or(Quat::IDENTITY, |p| pose.world[p as usize].to_quat());
            let q = rig.face_rotation() * parent;
            let turn = q.conjugate() * Quat::from_axis_angle(a / len, len) * q;
            pose.local[i].rotation = turn * pose.local[i].rotation;
        }
        pose.update_world(&rig.model);
    }
}

/// Throws the arm toward `target` (world space) by `w` (0..1): the upper
/// arm, then the forearm, turn to point at it. Animation library clips
/// have no punches; this turns a generic reach into one.
pub fn reach_toward(rig: &Rig, pose: &mut Pose, m: Mat4, right: bool, target: Vec3, w: f32) {
    if w <= 0.0 {
        return;
    }
    let (upper, lower, hand) = if right { ("upperarm_r", "lowerarm_r", "hand_r") } else { ("upperarm_l", "lowerarm_l", "hand_l") };
    let (Some(u), Some(l), Some(h)) = (rig.bone(upper), rig.bone(lower), rig.bone(hand)) else { return };
    let t = m.inverse().transform_point3(target);
    for (joint, tip) in [(u, l), (l, h)] {
        let (a, b) = (pose.world[joint].translation(), pose.world[tip].translation());
        let (from, to) = ((b - a).normalize_or_zero(), (t - a).normalize_or_zero());
        if from == Vec3::ZERO || to == Vec3::ZERO {
            return;
        }
        let turn = Quat::IDENTITY.slerp(Quat::from_rotation_arc(from, to), w.min(1.0));
        let parent = rig.model.nodes[joint].parent.map_or(Quat::IDENTITY, |p| pose.world[p as usize].to_quat());
        pose.local[joint].rotation = parent.conjugate() * turn * parent * pose.local[joint].rotation;
        pose.update_world(&rig.model);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn springs_settle_back_to_the_animation() {
        let mut r = Reaction::default();
        r.joints[4].rate = Vec3::new(5.0, 0.0, 0.0);
        let mut peak: f32 = 0.0;
        for _ in 0..300 {
            r.step(1.0 / 60.0);
            peak = peak.max(r.joints[4].angle.length());
        }
        assert!(peak > 0.2 && peak <= MAX_BEND, "peak {peak}");
        assert!(r.joints[4].angle.length() < 0.01);
    }

    #[test]
    fn a_fall_lands_then_gets_up() {
        let mut r = Reaction { fall: Some(Fall { axis: Vec3::X, tilt: 0.05, rate: 1.0, down: 0.0 }), ..Default::default() };
        let mut landed = false;
        for _ in 0..(60 * 8) {
            r.step(1.0 / 60.0);
            landed |= r.fall.is_some_and(|f| f.tilt >= GROUND_TILT);
        }
        assert!(landed);
        assert!(!r.down());
    }

    #[test]
    fn heavier_weapons_hit_harder() {
        assert!(Weapon::Chair.mass() * Weapon::Chair.swing() > Weapon::Fist.mass() * Weapon::Fist.swing());
        assert!(Weapon::Chair.mass() * Weapon::Chair.swing() > KNOCKDOWN * 0.5);
        // A fist alone takes a few punches to knock someone down.
        assert!(Weapon::Fist.mass() * Weapon::Fist.swing() < KNOCKDOWN);
    }
}
