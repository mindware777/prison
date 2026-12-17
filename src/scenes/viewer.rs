//! Character viewer: a test stage in the game's own world and lighting,
//! laid out like a character select screen. One body stands in the cell
//! block (morning or night) or the yard and plays the motion library while
//! the camera orbits it, so a character is checked in motion, from every
//! side, under the game's shading (workflow steps 2, 3 and 8).
//!
//! Title menu → Character viewer, the developer panel, or `PRISON_VIEWER=1`
//! at start. In video mode it plays itself (auto + turntable) into
//! `viewer.mp4`.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use atlas::i18n::tr;
use atlas::math::{DVec3, Vec3};
use atlas::render::{Camera, Color, Light, Renderer};
use atlas::{Engine, Key, MouseButton};

use crate::character::{Character, Clip, Motion};
use crate::hud::{ACCENT, DIM, PANEL, Ui};
use crate::scenes::play::night;
use crate::scenes::wakeup::{World, morning};

/// The motions in viewing order: standing, moving, actions, sitting.
const MOTIONS: [Motion; 11] = [
    Motion::IdleRelaxed,
    Motion::IdleArmsFolded,
    Motion::IdleTalking,
    Motion::Walk,
    Motion::WalkFormal,
    Motion::Jog,
    Motion::Interact,
    Motion::PickUp,
    Motion::SitDown,
    Motion::IdleSitting,
    Motion::StandUp,
];

fn motion_key(m: Motion) -> &'static str {
    match m {
        Motion::IdleRelaxed => "viewer.motion.idle",
        Motion::IdleArmsFolded => "viewer.motion.arms_folded",
        Motion::IdleTalking => "viewer.motion.talking",
        Motion::Walk => "viewer.motion.walk",
        Motion::WalkFormal => "viewer.motion.walk_formal",
        Motion::Jog => "viewer.motion.jog",
        Motion::Interact => "viewer.motion.interact",
        Motion::PickUp => "viewer.motion.pick_up",
        Motion::SitDown => "viewer.motion.sit_down",
        Motion::IdleSitting => "viewer.motion.sitting",
        Motion::StandUp => "viewer.motion.stand_up",
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lighting {
    Morning,
    Night,
    Day,
}

struct Place {
    name: &'static str,
    /// Feet of the body, and the way it faces (yaw, +Z = 0).
    spot: fn(&World) -> Vec3,
    facing: f32,
    light: Lighting,
}

const PLACES: [Place; 3] = [
    Place { name: "viewer.place.hall", spot: |_| Vec3::new(-3.0, 0.0, crate::level::HALL_D * 0.5), facing: FRAC_PI_2, light: Lighting::Morning },
    Place { name: "viewer.place.night", spot: |_| Vec3::new(-3.0, 0.0, crate::level::HALL_D * 0.5), facing: FRAC_PI_2, light: Lighting::Night },
    Place { name: "viewer.place.yard", spot: |w| w.areas.yard.bench.stand - Vec3::new(0.0, 0.0, 2.5), facing: 0.0, light: Lighting::Day },
];

/// Preset views: camera angle around the body from its front.
const VIEWS: [(&str, f32); 6] = [
    ("viewer.view.front", 0.0),
    ("viewer.view.front34", PI * 0.25),
    ("viewer.view.side", FRAC_PI_2),
    ("viewer.view.back34", PI * 0.75),
    ("viewer.view.back", PI),
    ("viewer.view.other", -FRAC_PI_2),
];

const RIG_NAMES: [&str; 3] = ["viewer.rig.hero", "viewer.rig.inmate", "viewer.rig.guard"];

/// Seconds a looping motion plays in auto mode; a one-shot plays through
/// and holds its last frame for [`HOLD`].
const AUTO_LOOP: f32 = 6.0;
const HOLD: f32 = 0.9;
/// Turntable speed (rad/s).
const SPIN: f32 = 0.35;

pub struct Viewer {
    body: Character,
    rig: usize,
    /// The body's model name (shown under the character's name).
    model: String,
    motion: usize,
    place: usize,
    /// Camera angle around the body from its front, and height (-0.3 .. 1).
    orbit: f32,
    orbit_to: f32,
    pitch: f32,
    /// 0 = face .. 1 = whole body (eased toward `zoom_to`).
    zoom: f32,
    zoom_to: f32,
    view: Option<usize>,
    auto: bool,
    turntable: bool,
    /// Time in the current motion, and since a one-shot ended.
    played: f32,
    ended: f32,
    t: f32,
    /// The key that opened the viewer is still down on its first frame.
    opening: bool,
    /// Auto mode has played every motion once.
    pub lap: bool,
}

impl Viewer {
    pub fn new(w: &World, r: &mut Renderer) -> Result<Self, String> {
        // Debug: PRISON_VIEWER=<n> starts on motion n (1-based),
        // PRISON_VIEWER_PLACE=<n> in place n, PRISON_VIEWER_VIEW=<n> holds
        // preset view n (no turntable): for stills of one pose.
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok()).filter(|&n| n >= 1).map(|n| n - 1);
        let motion = num("PRISON_VIEWER").unwrap_or(0) % MOTIONS.len();
        let place = num("PRISON_VIEWER_PLACE").unwrap_or(0) % PLACES.len();
        let view = num("PRISON_VIEWER_VIEW").map(|n| n % VIEWS.len());
        let body = spawn(w, r, 0, motion, place)?;
        let auto = crate::video_on() && view.is_none();
        let orbit = view.map_or(PI * 0.2, |k| VIEWS[k].1);
        // PRISON_VIEWER_ZOOM=0..1: 0 the face, 1 the whole body.
        let zoom = std::env::var("PRISON_VIEWER_ZOOM").ok().and_then(|v| v.parse::<f32>().ok()).map_or(1.0, |z| z.clamp(0.0, 1.0));
        Ok(Self {
            body,
            rig: 0,
            model: w.rigs[0].model.name.clone(),
            motion,
            place,
            orbit,
            orbit_to: orbit,
            pitch: 0.1,
            zoom,
            zoom_to: zoom,
            view,
            auto,
            turntable: auto,
            played: 0.0,
            ended: 0.0,
            t: 0.0,
            opening: true,
            lap: false,
        })
    }

    pub fn dispose(self, r: &mut Renderer) {
        self.body.dispose(r);
    }

    fn respawn(&mut self, w: &World, r: &mut Renderer) {
        match spawn(w, r, self.rig, self.motion, self.place) {
            Ok(body) => {
                std::mem::replace(&mut self.body, body).dispose(r);
                self.model = w.rigs[self.rig].model.name.clone();
            }
            Err(e) => atlas::error!("viewer: {e}"),
        }
        self.played = 0.0;
        self.ended = 0.0;
    }

    fn set_motion(&mut self, w: &World, r: &mut Renderer, k: usize) {
        self.motion = k % MOTIONS.len();
        // Root-motion clips (sitting down) move the body: start each one
        // from the spot again.
        self.respawn(w, r);
    }

    /// Returns true when the viewer should close (Esc).
    pub fn update(&mut self, e: &mut Engine, w: &World, dt: f32) -> bool {
        self.t += dt;
        let input = e.input();
        let opening = std::mem::take(&mut self.opening);
        let mut motion = None;
        let (mut rig, mut place) = (self.rig, self.place);
        if !opening {
            if input.was_pressed(Key::Escape) {
                return true;
            }
            if input.was_pressed(Key::Right) || input.was_pressed(Key::D) {
                motion = Some(self.motion + 1);
            }
            if input.was_pressed(Key::Left) || input.was_pressed(Key::A) {
                motion = Some(self.motion + MOTIONS.len() - 1);
            }
            if input.was_pressed(Key::Space) {
                self.auto = !self.auto;
            }
            if input.was_pressed(Key::T) {
                self.turntable = !self.turntable;
            }
            if input.was_pressed(Key::Tab) {
                rig = (rig + 1) % w.rigs.len().min(RIG_NAMES.len());
            }
            if input.was_pressed(Key::P) {
                place = (place + 1) % PLACES.len();
            }
            // Orbit: Q/E or drag; height: up/down or drag; zoom: wheel or Z.
            let (dx, dy) = if input.is_mouse_down(MouseButton::Left) || input.is_mouse_down(MouseButton::Right) { input.mouse_delta() } else { (0.0, 0.0) };
            let turn = input.axis(Key::Q, Key::E) * dt * 2.0 + dx * 0.006;
            let lift = input.axis(Key::Down, Key::Up) * dt * 0.8 - dy * 0.004;
            if turn != 0.0 {
                self.orbit_to += turn;
                self.view = None;
            }
            self.pitch = (self.pitch + lift).clamp(-0.3, 1.0);
            if input.was_pressed(Key::Z) {
                self.zoom_to = if self.zoom_to > 0.75 { 0.45 } else if self.zoom_to > 0.2 { 0.0 } else { 1.0 };
            }
            self.zoom_to = (self.zoom_to - input.wheel() * 0.12).clamp(0.0, 1.0);
            let presets = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];
            if let Some(k) = presets.iter().position(|&k| input.was_pressed(k)) {
                // Take the short way round to the preset.
                let to = VIEWS[k].1;
                self.orbit_to = self.orbit + (to - self.orbit + PI).rem_euclid(TAU) - PI;
                self.view = Some(k);
            }
        }
        let r = e.renderer();
        if rig != self.rig || place != self.place {
            (self.rig, self.place) = (rig, place);
            self.respawn(w, r);
        }

        // Motion: one-shots hold their end, then replay (or auto-advance).
        self.played += dt;
        let m = MOTIONS[self.motion];
        if self.body.finished(&w.lib) {
            self.ended += dt;
        }
        let next = if m.looping() { self.auto && self.played >= AUTO_LOOP } else { self.ended >= HOLD };
        if let Some(k) = motion {
            self.set_motion(w, r, k);
        } else if next {
            if self.auto {
                self.lap |= self.motion + 1 == MOTIONS.len();
                self.set_motion(w, r, self.motion + 1);
            } else {
                self.respawn(w, r);
            }
        }
        if self.turntable {
            self.orbit_to += SPIN * dt;
            self.view = None;
        }
        let k = 1.0 - (-dt * 6.0).exp();
        self.orbit += (self.orbit_to - self.orbit) * k;
        self.zoom += (self.zoom_to - self.zoom) * k;
        self.body.update(&w.rigs, &w.lib, dt);
        self.body.update_cloth(r, &w.rigs, dt);
        false
    }

    pub fn draw(&mut self, e: &mut Engine, w: &World) {
        let r = e.renderer();
        let place = &PLACES[self.place];
        let spot = (place.spot)(w);
        // Orbit about the body's height at this zoom: the face close up,
        // the middle of the body when whole.
        let z = self.zoom * self.zoom * (3.0 - 2.0 * self.zoom);
        let height = w.rigs[self.rig].model.size().y * w.rigs[self.rig].scale;
        let k = height / 1.79;
        let target = spot + Vec3::Y * ((1.62 - 0.70 * z) * k);
        let dist = (0.85 + 2.75 * z) * k;
        let angle = place.facing + self.orbit;
        let flat = Vec3::new(angle.sin(), 0.0, angle.cos());
        let pitch = self.pitch * 0.6;
        let eye = target + (flat * pitch.cos() + Vec3::Y * pitch.sin()) * dist;
        let forward = (target - eye).normalize_or_zero();
        // Shift the view so the body stands right of centre, clear of the
        // panel on the left.
        let left = Vec3::new(forward.z, 0.0, -forward.x).normalize_or_zero();
        let eye = eye + left * dist * 0.12;
        r.set_camera(Camera { position: DVec3::from_vec3(eye), forward, fov_y: (32.0 + 8.0 * z).to_radians(), near: 0.05 });

        let mut env = match place.light {
            Lighting::Night => night(w.level.sun_dir),
            _ => morning(w.level.sun_dir),
        };
        if place.light == Lighting::Day {
            env.exposure *= 0.72;
        } else {
            env.fog_density *= 0.25;
        }
        env.shadow_center = Some(DVec3::new(spot.x as f64, 1.0, spot.z as f64));
        env.shadow_extent = 6.0;
        r.set_environment(env);
        r.draw_batch(&w.level.batch);
        r.draw_batch(&w.level.yard);
        r.draw_batch(&w.level.compound);
        r.draw_batch(&w.areas.batch);
        let dim = if place.light == Lighting::Night { 0.25 } else { 1.0 };
        for l in w.level.lights.iter().chain(&w.areas.lights) {
            let mut l = *l;
            l.color *= dim;
            r.add_light(l);
        }
        // A soft fill from the camera side so the shadow side still reads.
        if place.light != Lighting::Day {
            let side = Vec3::new(flat.z, 0.0, -flat.x);
            let fill = eye + side * 0.8 + Vec3::Y * 0.6;
            let power = if place.light == Lighting::Night { 0.5 } else { 1.4 };
            r.add_light(Light { position: DVec3::from_vec3(fill), color: Vec3::new(1.0, 0.93, 0.85) * power, radius: 5.0, spot: None });
        }
        self.body.draw(r, &w.rigs);
    }

    pub fn draw_ui(&self, u: &mut Ui<'_>) {
        let f = u.fonts;
        let a = ((self.t / 0.5).clamp(0.0, 1.0) * 255.0) as u8;
        let (x, top) = (64.0, 120.0);
        let row = 38.0;
        u.rect(0.0, 0.0, 470.0, 1080.0, PANEL.with_alpha(a / 2));
        u.text(f.medium, x, top, 22.0, DIM.with_alpha(a), tr("viewer.title"));
        u.text(f.bold, x, top + 34.0, 46.0, Color::WHITE.with_alpha(a), tr(RIG_NAMES[self.rig]));
        u.text(f.regular, x, top + 96.0, 20.0, DIM.with_alpha(a), &self.body_label());

        // The motion list, the current one marked.
        let mut y = top + 160.0;
        u.text(f.medium, x, y, 20.0, ACCENT.with_alpha(a), tr("viewer.motion"));
        y += 40.0;
        for (i, &m) in MOTIONS.iter().enumerate() {
            let on = i == self.motion;
            if on {
                u.rect(x - 16.0, y - 4.0, 4.0, 30.0, ACCENT.with_alpha(a));
            }
            let color = if on { Color::WHITE } else { DIM };
            u.text(if on { f.bold } else { f.regular }, x, y, 22.0, color.with_alpha(if on { a } else { a / 2 + a / 4 }), tr(motion_key(m)));
            y += row;
        }

        y += 24.0;
        let view = self.view.map_or(tr("viewer.view.free"), |k| tr(VIEWS[k].0));
        let onoff = |b: bool| if b { tr("viewer.on") } else { tr("viewer.off") };
        for (label, value) in [
            (tr("viewer.place"), tr(PLACES[self.place].name)),
            (tr("viewer.view"), view),
            (tr("viewer.auto"), onoff(self.auto)),
            (tr("viewer.turntable"), onoff(self.turntable)),
        ] {
            u.text(f.regular, x, y, 20.0, DIM.with_alpha(a), label);
            u.text(f.medium, x + 150.0, y, 20.0, Color::WHITE.with_alpha(a), value);
            y += 32.0;
        }

        u.key_hints(
            &[
                (tr("viewer.key.motion"), "← →"),
                (tr("viewer.key.orbit"), "Q E"),
                (tr("viewer.key.height"), "↑ ↓"),
                (tr("viewer.key.zoom"), "Z"),
                (tr("viewer.key.view"), "1-6"),
                (tr("viewer.key.place"), "P"),
                (tr("viewer.key.rig"), "Tab"),
                (tr("viewer.key.auto"), "Space"),
                (tr("viewer.key.turntable"), "T"),
                (tr("viewer.key.back"), "Esc"),
            ],
            a as f32 / 255.0,
        );
    }

    /// The model and how far into the motion it is.
    fn body_label(&self) -> String {
        format!("{}  ·  {:.1} s", self.model, self.body.clip_time())
    }
}

fn spawn(w: &World, r: &mut Renderer, rig: usize, motion: usize, place: usize) -> Result<Character, String> {
    let p = &PLACES[place];
    Character::new(r, &w.rigs, &w.lib, rig, (p.spot)(w), p.facing, Clip::Lib(MOTIONS[motion]))
}
