//! Sparse cloth skinning. The rig owns a shared TinyNeDO pipeline, but
//! each actor has its own moving boundary, velocities and optimizer history.
use atlas::math::{Mat4, Vec3};
use atlas::render::{ComputeId, Model, Pose, Renderer};
use atlas::{info, warn};
use std::sync::atomic::{AtomicBool, Ordering};

const N: usize = 12;
const ANCHOR: usize = 4;
const POSITION: usize = ANCHOR + 4 * N;
const WORDS: usize = 4 + 5 * 4 * N;
const SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hem.spv"));
const WEIGHTS: &[u8; 11272 * 4] =
    include_bytes!("../../third_party/tiny_nedo/tiny_nedo_v2_w32.f32.bin");

/// Runtime switch for the TinyNeDO hem (developer panel; `PRISON_NO_CLOTH`
/// starts it off). Off, the hem joints stay at their rest offsets, so the
/// shirt bottom follows the skeleton like the rest of the clothing.
static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub(super) struct Binding {
    kernel: ComputeId,
    parent: usize,
    joints: [usize; N],
}

impl Binding {
    pub fn load(r: &mut Renderer, model: &Model) -> Result<Self, String> {
        let mut joints = [0; N];
        for (i, j) in joints.iter_mut().enumerate() {
            let name = format!("Hem.{i:02}");
            *j = model.node(&name).ok_or_else(|| format!("missing {name}"))?;
        }
        let parent = model.nodes[joints[0]].parent.ok_or("unparented hem")?;
        if joints
            .iter()
            .any(|&j| model.nodes[j].parent != Some(parent))
        {
            return Err("hem must share one parent".into());
        }
        // SAFETY: trusted, compiled-in one-group kernel, five arrays of 12
        // vec4s plus scale/dt, followed by v2's 11272 little-endian floats.
        let kernel = unsafe { r.create_compute("TinyNeDO v2 hem", SHADER, WORDS, WEIGHTS) }
            .map_err(|e| e.to_string())?;
        verify(r, kernel)?;
        info!("TinyNeDO v2 Vulkan FP32: {N} hem joints, 5 iterations");
        Ok(Self {
            kernel,
            parent: parent as usize,
            joints,
        })
    }
}

// The same asymmetric impulse is evaluated independently in
// tools/blender/verify_hem.py. A failed shader must not corrupt a pose.
fn verify(r: &mut Renderer, kernel: ComputeId) -> Result<(), String> {
    let anchors = std::array::from_fn(|i| {
        Vec3::new(i as f32, (i % 3) as f32, if i % 2 == 0 { 4. } else { -4. }) * 0.001
    });
    let mut state = State::new(&[Vec3::ZERO; N]);
    state.prepare(&anchors, 1. / 30.);
    r.compute_in_place(kernel, &mut state.0)
        .map_err(|e| e.to_string())?;
    let expected = [
        (0, Vec3::new(0.00040109, -0.00191462, 0.00038527)),
        (5, Vec3::new(0.00172562, -0.00103347, -0.00019811)),
        (11, Vec3::new(0.00446072, -0.00027286, -0.00046336)),
    ];
    let error = expected
        .into_iter()
        .map(|(i, p)| p.distance(state.position(i)))
        .fold(0f32, f32::max);
    if !state.valid(&anchors) || error > 0.000005 {
        return Err(format!("TinyNeDO device check failed, error {error} m"));
    }
    info!("TinyNeDO Vulkan reference check, max sample error {error:.3e} m");
    Ok(())
}

struct State([f32; WORDS]);
impl State {
    fn new(anchors: &[Vec3; N]) -> Self {
        let mut state = Self([0.; WORDS]);
        state.0[..3].fill(1e-4_f32.ln());
        for (i, p) in anchors.iter().enumerate() {
            let at = POSITION + i * 4;
            state.0[at..at + 3].copy_from_slice(&p.to_array());
        }
        state
    }

    fn position(&self, i: usize) -> Vec3 {
        let k = POSITION + i * 4;
        Vec3::new(self.0[k], self.0[k + 1], self.0[k + 2])
    }

    fn prepare(&mut self, anchors: &[Vec3; N], dt: f32) {
        if dt > 0.25
            || anchors
                .iter()
                .enumerate()
                .any(|(i, p)| self.position(i).distance(*p) > 0.42)
        {
            *self = Self::new(anchors);
        }
        self.0[3] = dt.clamp(1. / 240., 1. / 15.);
        for (i, p) in anchors.iter().enumerate() {
            let at = ANCHOR + i * 4;
            self.0[at..at + 3].copy_from_slice(&p.to_array());
        }
    }

    fn valid(&self, anchors: &[Vec3; N]) -> bool {
        self.0.iter().all(|x| x.is_finite())
            && anchors
                .iter()
                .enumerate()
                .all(|(i, p)| self.position(i).distance(*p) < 0.0241)
    }
}

pub(super) struct Cloth {
    state: Option<Box<State>>,
    disabled: bool,
    frames: u32,
    trace: bool,
}

impl Cloth {
    pub fn new() -> Self {
        Self {
            state: None,
            disabled: false,
            frames: 0,
            trace: std::env::var_os("PRISON_TRACE").is_some(),
        }
    }

    pub fn solve(
        &mut self,
        r: &mut Renderer,
        rig: &super::Rig,
        pose: &mut Pose,
        matrix: Mat4,
        dt: f32,
    ) {
        let Some(b) = &rig.hem else { return };
        let parent = matrix * pose.world[b.parent];
        let rest = b.joints.map(|j| rig.model.nodes[j].translation);
        let anchors = rest.map(|p| parent.transform_point3(p));
        // Pose crossfades can include the previous cloth pose. Always start
        // from the unmodified rest offsets, even on a reset or driver error.
        for (i, &joint) in b.joints.iter().enumerate() {
            pose.local[joint].translation = rest[i];
        }
        if !enabled() {
            // Switched off: drop the solver state so switching back on
            // starts from rest instead of a stale velocity history.
            self.state = None;
        } else if !self.disabled && dt.is_finite() && dt > 0. {
            let state = self
                .state
                .get_or_insert_with(|| Box::new(State::new(&anchors)));
            state.prepare(&anchors, dt);
            let result = r.compute_in_place(b.kernel, &mut state.0);
            if result.is_ok() && state.valid(&anchors) {
                let inv = parent.inverse();
                for (i, &joint) in b.joints.iter().enumerate() {
                    pose.local[joint].translation = inv.transform_point3(state.position(i));
                }
                self.frames += 1;
                if self.trace && (self.frames == 1 || self.frames.is_multiple_of(12)) {
                    let mut movement = 0f32;
                    let mut correction = 0f32;
                    for (i, &a) in anchors.iter().enumerate() {
                        movement = movement.max(state.position(i).distance(a));
                        correction = correction.max(state.0[POSITION + i * 4 + 3]);
                    }
                    info!(
                        "TinyNeDO frame {}: max offset {:.4} mm, correction from prediction {:.4} mm",
                        self.frames,
                        movement * 1000.,
                        correction * 1000.
                    );
                }
            } else {
                self.disabled = true;
                warn!(
                    "disabling cloth: {}",
                    result.err().map_or_else(
                        || "invalid or out-of-bounds output".into(),
                        |e| e.to_string()
                    )
                );
            }
        }
        pose.update_world(&rig.model);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn teleport_resets_velocity_and_history() {
        let mut s = State::new(&[Vec3::ZERO; N]);
        s.0[WORDS - 2] = 0.5;
        let anchors = [Vec3::X; N];
        s.prepare(&anchors, 1. / 60.);
        assert!(s.valid(&anchors));
        assert_eq!(s.0[WORDS - 2], 0.);
        assert_eq!(s.0[0], 1e-4_f32.ln());
    }
    #[test]
    fn rejects_excess_travel_and_nonfinite_history() {
        let anchors = [Vec3::ZERO; N];
        let mut s = State::new(&anchors);
        s.0[POSITION] = 0.025;
        assert!(!s.valid(&anchors));
        s.0[POSITION] = 0.023;
        assert!(s.valid(&anchors));
        s.0[WORDS - 1] = f32::NAN;
        assert!(!s.valid(&anchors));
    }
}
