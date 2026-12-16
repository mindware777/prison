//! Spring bones: secondary motion for hair (a ponytail, long strands)
//! and other dangling parts. Any joint whose name contains `Hair`,
//! `Pony` or `Spring` (and has a child to aim at) swings: its child's tip
//! is a point mass pulled toward where the animation puts it, with
//! gravity and damping, and the joint turns to point at it. Joints are
//! solved root to tip, so a chain whips. Rigs without such joints cost
//! nothing.

use atlas::math::{Mat4, Quat, Vec3};
use atlas::render::{Model, Pose};

const MARKERS: [&str; 3] = ["hair", "pony", "spring"];
/// Pull back toward the animated pose (1/s²), damping (1/s).
const STIFFNESS: f32 = 90.0;
const DAMPING: f32 = 9.0;
const GRAVITY: f32 = 9.8;
/// Never swing further than this from the animated direction (radians).
const MAX_SWING: f32 = 1.2;

/// A swinging joint and the child it aims at.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub node: usize,
    pub child: usize,
}

/// The spring joints of a model, parents before children.
pub fn find(model: &Model) -> Vec<Joint> {
    let mut out = Vec::new();
    for (i, n) in model.nodes.iter().enumerate() {
        let name = n.name.to_ascii_lowercase();
        if !MARKERS.iter().any(|m| name.contains(m)) || !n.meshes.is_empty() {
            continue;
        }
        if let Some(child) = model.nodes.iter().position(|c| c.parent == Some(i as u32)) {
            out.push(Joint { node: i, child });
        }
    }
    out
}

/// Per-character state: each tip's position and velocity (world space).
#[derive(Default)]
pub struct Springs {
    tips: Vec<(Vec3, Vec3)>,
}

impl Springs {
    /// Swings `joints` of `pose` (drawn with `matrix`) after animation.
    pub fn solve(&mut self, model: &Model, joints: &[Joint], pose: &mut Pose, matrix: Mat4, dt: f32) {
        if joints.is_empty() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(1.0 / 30.0);
        let fresh = self.tips.len() != joints.len();
        if fresh {
            self.tips.clear();
        }
        let inv = matrix.inverse();
        for (k, j) in joints.iter().enumerate() {
            pose.update_world(model);
            let world = |i: usize| matrix.transform_point3(pose.world[i].translation());
            let (root, goal) = (world(j.node), world(j.child));
            let len = (goal - root).length();
            if len < 1e-4 {
                if fresh {
                    self.tips.push((goal, Vec3::ZERO));
                }
                continue;
            }
            if fresh {
                self.tips.push((goal, Vec3::ZERO));
                continue;
            }
            let (p, v) = &mut self.tips[k];
            let accel = (goal - *p) * STIFFNESS - *v * DAMPING - Vec3::new(0.0, GRAVITY, 0.0);
            *v += accel * dt;
            *p += *v * dt;
            // Keep the bone's length, and within reach of the animation.
            let mut dir = (*p - root).normalize_or_zero();
            let rest = (goal - root) / len;
            let angle = dir.dot(rest).clamp(-1.0, 1.0).acos();
            if angle > MAX_SWING {
                let axis = rest.cross(dir).normalize_or_zero();
                dir = Quat::from_axis_angle(axis, MAX_SWING).rotate(rest);
            }
            *p = root + dir * len;
            // Turn the joint: the rotation from the animated to the swung
            // direction, in model space, applied in the joint's parent frame.
            let (a, b) = (inv.transform_vector3(rest).normalize_or_zero(), inv.transform_vector3(dir).normalize_or_zero());
            let turn = Quat::from_rotation_arc(a, b);
            let parent = model.nodes[j.node].parent.map_or(Quat::IDENTITY, |p| pose.world[p as usize].to_quat());
            let local = parent.conjugate() * turn * parent;
            pose.local[j.node].rotation = (local * pose.local[j.node].rotation).normalize();
        }
        pose.update_world(model);
    }
}
