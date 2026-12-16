//! Fixed-step pose evaluation and three-view Vulkan review. Compiled by stage.py.
#![allow(dead_code)]
mod assets;
mod character;
use assets::Assets;
use atlas::{
    AppDesc, Engine, Game,
    asset::Vertex,
    math::{DVec3, Mat4, Quat, Vec3},
    render::{
        Camera, DrawParams, Environment, Light, MaterialDesc, MaterialId, MeshId, Pose, Renderer,
        SkinnedInstance,
    },
};
use character::{Character, Clip, Library, Motion, Rig};
use std::{
    error::Error,
    f32::consts::{FRAC_PI_2, PI},
    fs::File,
    io::{BufWriter, Write},
    path::Path,
    process::{Command, ExitCode},
};
const HERO: &str = "custom/block09/v6/hero.glb";
const FPS: f32 = 24.;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Frame {
    pose: Pose,
    matrix: Mat4,
    distance: f32,
}
struct Stage {
    rig: Rig,
    inst: SkinnedInstance,
    samples: Vec<Frame>,
    cursor: usize,
    step: usize,
    previous: Vec<u8>,
    surface: (MeshId, MaterialId),
    marks: (MeshId, MaterialId),
}
fn sample(r: &mut Renderer, rigs: &[Rig], lib: &Library) -> Result<Vec<Frame>> {
    let mut frames = Vec::new();
    let mut trace = BufWriter::new(File::create("trace.csv")?);
    let mut bones = BufWriter::new(File::create("bones.f32")?);
    let model = &rigs[0].model;
    let sample_bones = [
        "pelvis", "thigh_l", "calf_l", "foot_l", "ball_l", "foot_r", "ball_r",
    ];
    let ids = sample_bones.map(|name| lib.skeleton.node(name).unwrap());
    let mut src = BufWriter::new(File::create("source.csv")?);
    writeln!(src, "sample,{}", sample_bones.join(","))?;
    writeln!(
        src,
        "bind,{}",
        ids.map(|i| lib.skeleton.bind_world(i).translation().y.to_string())
            .join(",")
    )?;

    let mut joint_names = File::create("joints.txt")?;
    for n in &model.nodes {
        writeln!(joint_names, "{}", n.name)?;
    }
    writeln!(trace, "frame,clip,time,phase,travel")?;
    for (motion, rate, speed, cycles) in [
        (Motion::StandUp, 1., 0., 1.),
        (Motion::Walk, 1.05, 1.35, 3.),
        (Motion::Jog, 1., 3., 3.),
        (Motion::Interact, 1., 0., 1.),
        (Motion::SitDown, 1., 0., 1.),
    ] {
        let duration = lib.duration(motion);
        let count = (duration * cycles * FPS / rate).round() as usize;
        let mut actor = Character::new(r, rigs, lib, 0, Vec3::ZERO, 0., Clip::Lib(motion))?;
        actor.set_speed(rate);
        for k in 0..count {
            let t = k as f32 / FPS;
            actor.pos.z = speed * t;
            actor.update(rigs, lib, if k == 0 { 0. } else { 1. / FPS });
            actor.update_cloth(r, rigs, 1. / FPS);
            let matrix = Mat4::from_translation(-actor.pos) * actor.matrix(rigs);
            let pose = actor.review_pose().clone();
            writeln!(
                src,
                "{},{}",
                frames.len(),
                ids.map(|i| actor.review_source().world[i].translation().y.to_string())
                    .join(",")
            )?;
            let phase = (actor.clip_time() / duration).fract();
            writeln!(
                trace,
                "{},{motion:?},{t},{phase},{}",
                frames.len(),
                actor.pos.z
            )?;
            for m in &pose.world {
                for f in (matrix * *m).to_cols_array() {
                    bones.write_all(&f.to_le_bytes())?;
                }
            }
            frames.push(Frame {
                matrix,
                pose,
                distance: actor.pos.z,
            });
        }
        actor.dispose(r);
        println!("{motion:?} {duration} s, {count} samples");
    }
    Ok(frames)
}
fn plane(r: &mut Renderer, half: f32, color: [f32; 4]) -> Result<(MeshId, MaterialId)> {
    let verts = [
        [-half, 0., -5.],
        [-half, 0., 5.],
        [half, 0., 5.],
        [half, 0., -5.],
    ]
    .map(|position| Vertex {
        position,
        normal: [0., 1., 0.],
        color: [255; 4],
        uv: [0., 0.],
    });
    let mesh = r.create_mesh(&verts, &[0, 1, 2, 0, 2, 3])?;
    let mat = r.create_material(&MaterialDesc {
        texture: None,
        unlit: false,
        color,
    })?;
    Ok((mesh, mat))
}
impl Game for Stage {
    fn init(engine: &mut Engine) -> Result<Self> {
        let assets = Assets::open(Path::new("assets"), Path::new("cooked"), None)?;
        let r = engine.renderer();
        let lib = Library::load(r, &assets)?;
        let rigs = [character::player_rig(r, &assets, &lib)?];
        assert_eq!(rigs[0].model.name, HERO);
        assert!(rigs[0].active_hem(), "cloth disabled");
        let mut samples = sample(r, &rigs, &lib)?;
        let [rig] = rigs;
        let inst = r.create_skinned(&rig.model)?;
        let surface = plane(r, 6., [0.056, 0.072, 0.09, 1.])?;
        let marks = plane(r, 0.0025, [0.107, 0.129, 0.142, 1.])?;
        let step = std::env::var("STEP")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        if step == 0 {
            samples.clear();
        }
        Ok(Self {
            rig,
            inst,
            samples,
            cursor: 0,
            step,
            previous: Vec::new(),
            surface,
            marks,
        })
    }
    fn update(&mut self, e: &mut Engine, _dt: f32) {
        if self.cursor != 0 {
            // Wait for presentation before copying the Xvfb screen. Wall-clock
            // speed must not affect the sampled animation or cloth state.
            e.renderer().gpu().wait_idle();
            // Queue idle can precede the X server's Present event. Allow a
            // refresh and retry the readback without advancing the simulation.
            let f = format!("frames/{:04}.xwd", self.cursor - self.step);
            for attempt in 0..8 {
                std::thread::sleep(std::time::Duration::from_millis(24));
                let capture = Command::new("xwd")
                    .args(["-root", "-silent"])
                    .output()
                    .unwrap();
                assert!(capture.status.success());
                if capture.stdout != self.previous {
                    std::fs::write(&f, &capture.stdout).unwrap();
                    self.previous = capture.stdout;
                    break;
                }
                assert!(attempt < 7, "stale X11 frame {f}");
            }
        }
        if self.cursor >= self.samples.len() {
            e.quit();
            return;
        }
        let frame = &self.samples[self.cursor];
        let r = e.renderer();
        let backdrop = Vec3::new(0.034, 0.047, 0.065);
        r.set_environment(Environment {
            sun_dir: Vec3::new(-0.64, 1., 0.85).normalize_or_zero(),
            sun_color: Vec3::new(1., 0.84, 0.69) * 1.95,
            ambient_sky: Vec3::new(0.38, 0.44, 0.55),
            ambient_ground: Vec3::new(0.2, 0.17, 0.15),
            sky_horizon: backdrop,
            sky_zenith: Vec3::new(0.062, 0.085, 0.117),
            fog_color: backdrop,
            fog_density: 0.002,
            exposure: 1.12,
            shadows: true,
            shadow_extent: 3.,
            shadow_center: Some(DVec3::new(0., 0.9, 0.)),
            shadow_fallback: 1.,
        });
        r.set_camera(Camera {
            position: DVec3::new(0., 1.24, 8.4),
            forward: Vec3::new(0., -0.041, -1.).normalize_or_zero(),
            fov_y: 15.4f32.to_radians(),
            near: 0.05,
        });
        let params = DrawParams::default();
        r.draw_mesh(
            self.surface.0,
            self.surface.1,
            DVec3::ZERO,
            Mat4::IDENTITY,
            params,
        );
        for i in -12..=12 {
            let x = 0.25 * i as f32 - frame.distance.rem_euclid(0.25);
            r.draw_mesh(
                self.marks.0,
                self.marks.1,
                DVec3::ZERO,
                Mat4::from_translation(Vec3::new(x, 0.0005, 0.)),
                params,
            );
        }
        for (x, angle) in [(-1.34, 0.16), (0., FRAC_PI_2), (1.34, PI - 0.16)] {
            let model = Mat4::from_translation(Vec3::new(x, 0., 0.))
                * Mat4::from_quat(Quat::from_rotation_y(angle))
                * frame.matrix;
            r.add_light(Light {
                position: DVec3::new(x as f64 + 0.55, 2.2, -0.9),
                color: Vec3::new(0.76, 0.87, 1.) * 3.,
                radius: 2.7,
                spot: None,
            });
            r.draw_skinned(
                &self.rig.model,
                &mut self.inst,
                &frame.pose,
                DVec3::ZERO,
                model,
                params,
            )
            .unwrap();
        }
        self.cursor += self.step;
    }
}
fn main() -> ExitCode {
    atlas::run::<Stage>(&AppDesc {
        title: "Block 09 motion review",
        id: "prison-motion",
        settings_path: Path::new("settings.cfg"),
        base_language: None,
        dev_tools: false,
    })
}
