//! Scene 1 — 00:00 Wake-up. Black screen and the guard's wake-up call, a slow
//! camera move over the cell in morning light, the protagonist getting up
//! from the bunk, then free exploration: bed, sink, door, window. When all
//! four are seen, roll call: the cell door slides open.

use atlas::math::{DVec3, Mat4, Vec2, Vec3};
use atlas::render::{Camera, DrawParams, Environment, Renderer, Sh9};
use std::borrow::Cow;

use atlas::audio::{Audio, Listener, PlayParams, Spatial, Voice};
use atlas::i18n::{tr, trf};
use atlas::{Engine, Key};

use crate::character::{Character, Clip, Library, Motion, Rig};
use crate::hud::{Minimap, Objective, Ui};
use crate::sfx::{BUS_AMBIENCE, BUS_SFX, Sfx};
use crate::level::{self, CELL_D, CELL_H, DOOR_W, DOOR_X0, DOOR_Z, Level, Spot};
use crate::sim::Sim;
use crate::sim::agent::Act;
use crate::sim::events::{EventDesc, EventKind};
use crate::sim::schedule::Shift;
use crate::sim::store::AgentId;

pub const RIG_PLAYER: usize = 0;
pub const RIG_INMATE: usize = 1;
pub const RIG_GUARD: usize = 2;

/// Everything loaded once and shared by the scenes.
pub struct World {
    pub level: Level,
    pub rigs: Vec<Rig>,
    pub lib: Library,
    pub minimap: Minimap,
    pub sfx: Sfx,
    /// Hips offset from the feet origin when seated (facing +Z).
    pub seat_offset: Vec3,
    pub inmate_offset: Vec3,
    pub areas: crate::areas::Areas,
}

const BLACK_END: f32 = 3.8;
const INTRO_LEN: f32 = 9.0;
const STAND_AT: f32 = BLACK_END + 6.2;
const WALK_SPEED: f32 = 1.35;
const RUN_SPEED: f32 = 3.0;
const BODY_RADIUS: f32 = 0.26;

/// Where the protagonist's hips rest on the bunk at the start.
fn seat_point() -> Vec3 {
    Vec3::new(-CELL_W_HALF + 0.60, level::SEAT_Y + 0.07, -2.25)
}
const CELL_W_HALF: f32 = level::CELL_W * 0.5;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Black,
    Intro,
    Explore,
    RollCall,
    Done,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    /// Walking to the spot's stand point.
    Approach,
    /// Playing the spot's action; `t` counts up.
    Act,
}

#[derive(Clone, Copy, Debug)]
struct Action {
    spot: Spot,
    stage: Stage,
    t: f32,
    target: Vec3,
    face: f32,
}

struct Line {
    start: f32,
    dur: f32,
    speaker: &'static str,
    text: Cow<'static, str>,
    thought: bool,
    voiced: bool,
}

#[derive(Clone, Copy)]
enum Sfx1 {
    Bell,
    DoorSlide,
    Rattle,
    Water,
    Creak,
}

/// A one-shot sound due at scene time `at`.
struct Cue {
    at: f32,
    sound: Sfx1,
    volume: f32,
    /// `None`: heard everywhere (PA, off-screen).
    pos: Option<Vec3>,
}

fn dv(v: Vec3) -> DVec3 {
    DVec3::from_vec3(v)
}

struct Patrol {
    /// 0..1 progress along the current leg, legs alternate direction.
    x: f32,
    dir: f32,
    wait: f32,
}

pub struct WakeUp {
    t: f32,
    phase: Phase,
    phase_t: f32,
    chars: Vec<Character>,
    cam_yaw: f32,
    cam_pitch: f32,
    cam_eye: Vec3,
    cam_target: Vec3,
    /// Blend from the last cinematic camera into gameplay (0..1).
    cam_blend: f32,
    fov: f32,
    auto: bool,
    done: [bool; 4],
    action: Option<Action>,
    lines: Vec<Line>,
    door_open: f32,
    patrol: Patrol,
    objective_alpha: f32,
    prompt_alpha: f32,
    window_view: f32,
    stood_up: bool,
    pub hud: bool,
    cues: Vec<Cue>,
    ambience: Option<Voice>,
    /// Footsteps for the player and the guard: last position, distance
    /// walked since the last step.
    steps: [(Vec3, f32); 2],
    rng: u32,
    /// The patrolling guard's agent in the population simulation (it
    /// decides, this scene moves the body).
    guard_agent: Option<AgentId>,
    /// Where the player rattled the bars this frame (reported to the sim).
    rattled: Option<Vec3>,
    /// Point the guard was told to watch by the sim.
    guard_watch: Option<Vec3>,
}

fn spot_index(s: Spot) -> usize {
    match s {
        Spot::Bed => 0,
        Spot::Sink => 1,
        Spot::Door => 2,
        Spot::Window => 3,
    }
}

fn spot_label(s: Spot) -> &'static str {
    match s {
        Spot::Bed => tr("s1.spot.bed"),
        Spot::Sink => tr("s1.spot.sink"),
        Spot::Door => tr("s1.spot.door"),
        Spot::Window => tr("s1.spot.window"),
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(to.z - from.z)
}

fn angle_diff(a: f32, b: f32) -> f32 {
    let d = (b - a).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI { d - std::f32::consts::TAU } else { d }
}

/// Intro camera path: (time since fade-in, eye, target).
const INTRO_KEYS: &[(f32, [f32; 3], [f32; 3])] = &[
    (0.0, [0.55, 2.05, -3.05], [-0.05, 2.35, -4.3]),
    (2.6, [0.6, 1.85, -2.85], [-0.25, 1.4, -3.9]),
    (3.6, [0.30, 1.37, -1.68], [-0.49, 1.15, -2.31]),
    (4.8, [-0.50, 1.29, -1.49], [-0.43, 1.17, -2.25]),
    (5.7, [-1.11, 1.29, -1.61], [-0.31, 1.15, -2.12]),
    (6.6, [-1.09, 1.30, -1.25], [-0.32, 1.26, -2.32]),
    (7.35, [-0.57, 1.41, -0.85], [-0.31, 1.38, -2.27]),
    (9.0, [0.85, 1.55, -0.55], [-0.35, 1.29, -2.2]),
];

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    (p1 * 2.0 + (p2 - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2 + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3) * 0.5
}

fn intro_camera(t: f32) -> (Vec3, Vec3) {
    let k = INTRO_KEYS;
    let v = |a: [f32; 3]| Vec3::new(a[0], a[1], a[2]);
    let t = t.clamp(0.0, k[k.len() - 1].0);
    let i = (0..k.len() - 1).find(|&i| t <= k[i + 1].0).unwrap_or(k.len() - 2);
    let f = smooth((t - k[i].0) / (k[i + 1].0 - k[i].0));
    // Ease the segment timing but keep a continuous path.
    let f = f * 0.5 + (t - k[i].0) / (k[i + 1].0 - k[i].0) * 0.5;
    let at = |j: isize| k[j.clamp(0, k.len() as isize - 1) as usize];
    let i = i as isize;
    let eye = catmull(v(at(i - 1).1), v(at(i).1), v(at(i + 1).1), v(at(i + 2).1), f);
    let target = catmull(v(at(i - 1).2), v(at(i).2), v(at(i + 1).2), v(at(i + 2).2), f);
    (eye, target)
}

/// Where a rig's hips rest in the seated clip (zero origin, facing +Z).
fn measure_seat(r: &mut Renderer, rigs: &[Rig], lib: &Library, rig: usize) -> Vec3 {
    let mut probe = Character::new(r, rigs, lib, rig, Vec3::ZERO, 0.0, Clip::Lib(Motion::IdleSitting)).expect("probe");
    probe.update(rigs, lib, 0.0);
    let offset = probe.hips(rigs).unwrap_or(Vec3::new(0.0, 0.5, -0.3));
    probe.dispose(r);
    offset
}

impl World {
    pub fn new(level: Level, areas: crate::areas::Areas, rigs: Vec<Rig>, lib: Library, sfx: Sfx, r: &mut Renderer) -> Self {
        // Minimap shapes from the level layout.
        let mut minimap = Minimap::default();
        minimap.rects.push((Vec2::new(-level::HALL_X, 0.0), Vec2::new(level::HALL_X, level::HALL_D), 0));
        for k in -5..=5 {
            let cx = k as f32 * level::PITCH;
            minimap.rects.push((Vec2::new(cx - CELL_W_HALF, -CELL_D), Vec2::new(cx + CELL_W_HALF, 0.0), if k == 0 { 2 } else { 0 }));
            minimap.rects.push((Vec2::new(cx - CELL_W_HALF, level::HALL_D), Vec2::new(cx + CELL_W_HALF, level::HALL_D + CELL_D), 0));
        }
        for c in &level.colliders {
            minimap.rects.push((c.min, c.max, 1));
        }
        // Measure where the hips sit in the seated clip.
        let seat_offset = measure_seat(r, &rigs, &lib, RIG_PLAYER);
        let inmate_offset = measure_seat(r, &rigs, &lib, RIG_INMATE);
        atlas::info!("seated hips offset {seat_offset:?}");
        minimap.label = "BLOCK 09";
        Self { level, rigs, lib, minimap, sfx, seat_offset, inmate_offset, areas }
    }

    /// Re-measures the seated hip offset after the player rig was replaced
    /// (the character screen can switch between the hero and Mira).
    pub fn refresh_seat(&mut self, r: &mut Renderer) {
        self.seat_offset = measure_seat(r, &self.rigs, &self.lib, RIG_PLAYER);
        atlas::info!("seated hips offset {seat_offset:?}", seat_offset = self.seat_offset);
    }

    /// Feet origin putting the seated hips at `hips`, facing `yaw`.
    fn seated_origin(&self, hips: Vec3, yaw: f32) -> Vec3 {
        Self::seat_from_offset(hips, yaw, self.seat_offset)
    }

    fn beside_bunk(&self) -> Vec3 {
        let at = seat_point();
        let clear = self.level.collide(Vec2::new(at.x, at.z), BODY_RADIUS, false);
        Vec3::new(clear.x, 0.0, clear.y)
    }

    // Warp the clip towards the same walkable endpoint for the intro
    // and subsequent bunk interactions, before sampling clothing inertia.
    fn align_bunk(&self, p: &mut Character) {
        let Clip::Lib(m @ (Motion::SitDown | Motion::StandUp)) = p.clip() else { return };
        let k = smooth(p.clip_time() / self.lib.duration(m));
        let seat = self.seated_origin(seat_point(), p.yaw);
        let stand = self.beside_bunk();
        p.pos = if m == Motion::StandUp {
            seat.lerp(stand - p.root_offset(&self.rigs), k)
        } else {
            stand.lerp(seat, k)
        };
    }

    pub fn seat_from_offset(hips: Vec3, yaw: f32, o: Vec3) -> Vec3 {
        let (s, c) = yaw.sin_cos();
        // Rotate the +Z-facing offset by yaw.
        let r = Vec3::new(o.x * c + o.z * s, o.y, -o.x * s + o.z * c);
        hips - r
    }
}

impl WakeUp {
    pub fn new(w: &World, r: &mut Renderer) -> Result<Self, String> {
        let face_x = std::f32::consts::FRAC_PI_2;
        let start = w.seated_origin(seat_point(), face_x);
        let mut chars = Vec::new();
        let mut player = Character::new(r, &w.rigs, &w.lib, RIG_PLAYER, start, face_x, Clip::Lib(Motion::IdleSitting))?;
        player.set_speed(0.9);
        chars.push(player);
        let walking = w.rigs[RIG_GUARD].own_clip("Walking").map_or(Clip::Lib(Motion::WalkFormal), Clip::Own);
        chars.push(Character::new(r, &w.rigs, &w.lib, RIG_GUARD, Vec3::new(-9.0, 0.0, 3.0), face_x, walking)?);
        // Inmates across the hall and upstairs.
        let mut a = Character::new(r, &w.rigs, &w.lib, RIG_INMATE, Vec3::new(0.35, 0.0, level::HALL_D + 0.55), std::f32::consts::PI, Clip::Lib(Motion::IdleArmsFolded))?;
        a.set_speed(0.8);
        chars.push(a);
        let north_seat = Vec3::new(level::PITCH + CELL_W_HALF - 0.52, level::SEAT_Y + 0.07, level::HALL_D + 2.3);
        let mut b = Character::new(r, &w.rigs, &w.lib, RIG_INMATE, World::seat_from_offset(north_seat, -face_x, w.inmate_offset), -face_x, Clip::Lib(Motion::IdleSitting))?;
        b.set_speed(0.7);
        chars.push(b);
        let mut c = Character::new(r, &w.rigs, &w.lib, RIG_INMATE, Vec3::new(-2.0 * level::PITCH + 0.3, level::TIER, level::HALL_D + 0.55), std::f32::consts::PI + 0.3, Clip::Lib(Motion::IdleTalking))?;
        c.set_speed(0.9);
        chars.push(c);
        let mut d = Character::new(r, &w.rigs, &w.lib, RIG_INMATE, Vec3::new(2.0 * level::PITCH - 0.2, level::TIER, 0.45), 0.2, Clip::Lib(Motion::IdleRelaxed))?;
        d.set_speed(1.1);
        chars.push(d);
        for (i, ch) in chars.iter_mut().enumerate() {
            ch.update(&w.rigs, &w.lib, i as f32 * 0.37);
        }

        let wake = tr("s1.wake");
        let ten = tr("s1.ten_minutes");
        let lines = vec![
            Line { start: 0.8, dur: 2.2, speaker: "", text: tr("s1.sfx.door").into(), thought: false, voiced: false },
            Line { start: 2.0, dur: 3.4f32.max(crate::voice::duration(wake) + 0.2), speaker: tr("speaker.guard"), text: wake.into(), thought: false, voiced: false },
            Line { start: BLACK_END + 3.0, dur: 3.2f32.max(crate::voice::duration(ten) + 0.2), speaker: tr("speaker.guard"), text: ten.into(), thought: false, voiced: false },
        ];
        for l in lines.iter().filter(|l| l.start < 1e6) {
            atlas::info!("line: {}: {} (at {:.2}, {:.2}s)", l.speaker, l.text, l.start, l.dur);
        }
        Ok(Self {
            t: 0.0,
            phase: Phase::Black,
            phase_t: 0.0,
            chars,
            cam_yaw: std::f32::consts::PI,
            cam_pitch: 0.12,
            cam_eye: Vec3::ZERO,
            cam_target: Vec3::Z,
            cam_blend: 0.0,
            fov: 58.0,
            auto: crate::autoplay(),
            done: [false; 4],
            action: None,
            lines,
            door_open: 0.0,
            patrol: Patrol { x: 0.0, dir: 1.0, wait: 0.0 },
            objective_alpha: 0.0,
            prompt_alpha: 0.0,
            window_view: 0.0,
            stood_up: false,
            hud: true,
            cues: vec![
                // A door somewhere in the block, then the wake-up bell.
                Cue { at: 0.5, sound: Sfx1::DoorSlide, volume: 0.45, pos: None },
                Cue { at: 1.7, sound: Sfx1::Bell, volume: 0.7, pos: None },
            ],
            ambience: None,
            steps: [(Vec3::ZERO, 0.0); 2],
            rng: 0x9e37_79b9,
            guard_agent: None,
            rattled: None,
            guard_watch: None,
        })
    }

    pub fn dispose(self, r: &mut Renderer) {
        for c in self.chars {
            c.dispose(r);
        }
    }

    fn last_line_end(&self) -> f32 {
        self.lines.iter().map(|l| l.start + l.dur).fold(self.t, f32::max)
    }

    fn queue_start(&self, delay: f32) -> f32 {
        let start = self.t + delay;
        let end = self.last_line_end();
        if end > start { end + 0.1 } else { start }
    }

    fn say(&mut self, delay: f32, dur: f32, speaker: &'static str, text: impl Into<Cow<'static, str>>) {
        let text = text.into();
        let dur = dur.max(crate::voice::duration(&text) + 0.2);
        let start = self.queue_start(delay);
        atlas::info!("line: {speaker}: {text} (at {start:.2}, {dur:.2}s)");
        self.lines.push(Line { start, dur, speaker, text, thought: false, voiced: false });
    }

    fn think(&mut self, delay: f32, dur: f32, text: &'static str) {
        let dur = dur.max(crate::voice::duration(text) + 0.2);
        let start = self.queue_start(delay);
        atlas::info!("line: ({text}) (at {start:.2}, {dur:.2}s)");
        self.lines.push(Line { start, dur, speaker: "", text: text.into(), thought: true, voiced: false });
    }

    /// Hooks the scene into the population simulation: the patrolling
    /// guard becomes Block 09's day-shift hall guard, pinned at full detail
    /// and embodied by this scene's character.
    pub fn bind(&mut self, sim: &mut Sim) {
        let hall = sim.places.halls[sim.places.halls.len() - 1];
        let guard = sim.guards_at(hall, Shift::Day).next();
        if let Some(g) = guard {
            sim.pin(g, true);
            sim.embody(g);
            sim.sync(g, self.chars[1].pos, self.chars[1].yaw);
        }
        self.guard_agent = guard;
        sim.sync(sim.player(), self.chars[0].pos, self.chars[0].yaw);
    }

    /// Before the scene update: speech decided by the sim last frame.
    fn hear(&mut self, sim: &mut Sim) {
        let player = self.chars[0].pos;
        let mut barks = sim.take_barks();
        // The guard you can see speaks first, the voices from other cells after.
        barks.sort_by_key(|b| Some(b.speaker) != self.guard_agent);
        let mut delay = 0.9;
        for b in barks {
            atlas::info!("sim: {} says \"{}\"", sim.agent(b.speaker).map_or("?", |a| a.name.as_str()), b.text);
            if b.pos.distance(player) < 12.0 || Some(b.speaker) == self.guard_agent {
                let label = if b.label == tr("speaker.inmate") { tr("speaker.neighbour") } else { b.label };
                self.say(delay, 2.8, label, b.text);
                delay += 3.0;
            }
        }
        self.guard_watch = self.guard_agent.and_then(|g| sim.agent(g)).filter(|a| a.activity.act == Act::Watch).and_then(|a| a.activity.at);
    }

    /// After the scene update: report bodies and what the player did.
    fn report(&mut self, sim: &mut Sim) {
        let player = sim.player();
        if let Some(pos) = self.rattled.take() {
            let place = sim.places.cells[sim.places.cells.len() - 1][0];
            sim.emit(EventDesc::new(EventKind::DoorRattle, place, pos).by(player));
        }
        sim.sync(player, self.chars[0].pos, self.chars[0].yaw);
        if let Some(g) = self.guard_agent {
            sim.sync(g, self.chars[1].pos, self.chars[1].yaw);
        }
    }

    fn voice_lines(&mut self, e: &mut Engine) {
        for line in &mut self.lines {
            if !line.voiced && self.t >= line.start {
                line.voiced = true;
                crate::voice::trigger(e, 1, line.start, &line.text);
            }
        }
    }

    fn cue(&mut self, delay: f32, sound: Sfx1, volume: f32, pos: Option<Vec3>) {
        self.cues.push(Cue { at: self.t + delay, sound, volume, pos });
    }

    /// Seconds since the scene's last beat finished, once it has.
    pub fn finished(&self) -> Option<f32> {
        let lines_done = self.lines.iter().all(|l| self.t >= l.start + l.dur);
        (self.phase == Phase::Done && lines_done).then_some(self.phase_t)
    }

    fn set_phase(&mut self, p: Phase) {
        self.phase = p;
        self.phase_t = 0.0;
    }

    fn skip_intro(&mut self, w: &World) {
        if matches!(self.phase, Phase::Black | Phase::Intro) {
            self.t = self.t.max(BLACK_END + INTRO_LEN);
            self.lines.retain(|l| l.start > 1e6);
            self.cues.clear();
            let p = &mut self.chars[0];
            p.pos = Vec3::new(-0.25, 0.0, -2.25);
            p.yaw = std::f32::consts::FRAC_PI_2 + 0.6;
            p.restart(Clip::Lib(Motion::IdleRelaxed), 0.0);
            self.stood_up = true;
            self.begin_explore(w);
        }
    }

    fn begin_explore(&mut self, _w: &World) {
        self.set_phase(Phase::Explore);
        self.cam_blend = 0.0;
        // Gameplay camera starts behind the player.
        self.cam_yaw = self.chars[0].yaw;
        self.cam_pitch = 0.18;
        self.think(0.6, 3.5, tr("s1.another_day"));
    }

    pub fn update(&mut self, e: &mut Engine, w: &World, sim: &mut Sim, dt: f32) {
        self.hear(sim);
        self.t += dt;
        self.phase_t += dt;
        let input = e.input();
        let (mdx, mdy) = input.mouse_delta();
        let skip = input.was_pressed(Key::Space) || input.was_pressed(Key::Enter);
        let interact = input.was_pressed(Key::E);
        let fwd = input.axis(Key::S, Key::W);
        let side = input.axis(Key::A, Key::D);
        let run = input.is_down(Key::LeftShift);

        match self.phase {
            Phase::Black => {
                if self.t >= BLACK_END {
                    self.set_phase(Phase::Intro);
                }
                if skip {
                    self.skip_intro(w);
                }
            }
            Phase::Intro => {
                if !self.stood_up && self.t >= STAND_AT {
                    self.chars[0].play(Clip::Lib(Motion::StandUp), 0.35);
                    self.chars[0].set_speed(1.0);
                    self.stood_up = true;
                }
                if self.stood_up && self.chars[0].clip() == Clip::Lib(Motion::StandUp) && self.chars[0].finished(&w.lib) {
                    self.chars[0].bake_root(&w.rigs);
                    self.chars[0].restart(Clip::Lib(Motion::IdleRelaxed), 0.0);
                }
                if self.t >= BLACK_END + INTRO_LEN && self.chars[0].clip() != Clip::Lib(Motion::StandUp) {
                    self.begin_explore(w);
                }
                if skip {
                    self.skip_intro(w);
                }
            }
            Phase::Explore | Phase::RollCall | Phase::Done => {
                self.cam_yaw -= mdx * 0.0024;
                self.cam_pitch = (self.cam_pitch + mdy * 0.0022).clamp(-0.75, 0.9);
                self.cam_blend = (self.cam_blend + dt / 1.4).min(1.0);
                self.control(w, dt, fwd, side, run, interact);
            }
        }
        if self.phase == Phase::Explore && self.done.iter().all(|&d| d) && self.action.is_none() {
            self.set_phase(Phase::RollCall);
            self.say(1.0, 3.0, tr("speaker.guard"), tr("s1.rollcall"));
            self.cue(0.2, Sfx1::Bell, 0.45, None);
            self.cue(4.5, Sfx1::DoorSlide, 0.8, Some(Vec3::new(DOOR_X0 + DOOR_W * 0.5, 1.0, DOOR_Z)));
            self.say(4.6, 2.4, "", tr("s1.door_slides"));
            self.think(7.5, 3.0, tr("s1.lets_go"));
        }
        if self.phase == Phase::RollCall {
            if self.phase_t > 4.5 {
                self.door_open = (self.door_open + dt / 2.6).min(1.0);
            }
            if self.chars[0].pos.z > 0.55 {
                self.set_phase(Phase::Done);
            }
        }

        self.voice_lines(e);
        self.update_guard(w, dt);
        let objective_on = matches!(self.phase, Phase::Explore | Phase::RollCall) && self.window_view < 0.5;
        self.objective_alpha = (self.objective_alpha + if objective_on { dt * 2.0 } else { -dt * 3.0 }).clamp(0.0, 1.0);
        for c in &mut self.chars {
            c.update(&w.rigs, &w.lib, dt);
            if c.rig == RIG_PLAYER {
                w.align_bunk(c);
                if self.phase == Phase::Intro && !self.stood_up {
                    let attention = smooth((self.t - 7.2) / 1.15);
                    let rise = smooth((self.t - (STAND_AT - 0.64)) / 0.64);
                    c.look_offset(&w.rigs, -0.93 * attention * (1.0 - rise), (0.30 - 0.09 * attention) * (1.0 - rise));
                }
            }
            c.update_cloth(e.renderer(), &w.rigs, dt);
        }
        self.camera(e, w, dt);
        self.sounds(e.audio(), w);
        self.report(sim);
    }

    fn sounds(&mut self, a: &mut Audio, w: &World) {
        let sfx = &w.sfx;
        if self.ambience.is_none() {
            let p = PlayParams { volume: 0.3, looping: true, bus: BUS_AMBIENCE, fade_in: 3.0, ..Default::default() };
            self.ambience = Some(a.play(&sfx.room_tone, p));
        }
        let t = self.t;
        let mut due = Vec::new();
        self.cues.retain(|c| {
            if c.at <= t {
                due.push((c.sound, c.volume, c.pos));
                false
            } else {
                true
            }
        });
        for (kind, volume, pos) in due {
            let sound = match kind {
                Sfx1::Bell => &sfx.bell,
                Sfx1::DoorSlide => &sfx.door_slide,
                Sfx1::Rattle => &sfx.rattle,
                Sfx1::Water => &sfx.water,
                Sfx1::Creak => &sfx.creak,
            };
            let spatial = pos.map(|p| Spatial { position: dv(p), min_distance: 1.5, max_distance: 30.0 });
            a.play(sound, PlayParams { volume, spatial, bus: BUS_SFX, ..Default::default() });
        }

        // Footsteps from distance walked (player: soft shoes, guard: boots).
        for i in 0..2 {
            let p = self.chars[i].pos;
            let (last, acc) = self.steps[i];
            self.steps[i].0 = p;
            let d = Vec2::new(p.x - last.x, p.z - last.z).length();
            if last == Vec3::ZERO || d > 0.5 || p.y > 0.05 && i == 0 {
                continue; // first frame, teleport, or on the bunk
            }
            let running = self.chars[i].clip() == Clip::Lib(Motion::Jog);
            let stride = if running { 1.05 } else { 0.7 };
            let acc = acc + d;
            self.steps[i].1 = if acc >= stride {
                self.rng ^= self.rng << 13;
                self.rng ^= self.rng >> 17;
                self.rng ^= self.rng << 5;
                let r = (self.rng % 1000) as f32 / 1000.0;
                let (sound, volume) = if i == 0 { (&sfx.step, if running { 0.55 } else { 0.4 }) } else { (&sfx.boot, 0.6) };
                let spatial = Some(Spatial { position: dv(p), min_distance: 1.0, max_distance: 22.0 });
                a.play(sound, PlayParams { volume: volume * (0.85 + 0.3 * r), pitch: 0.9 + 0.2 * r, spatial, bus: BUS_SFX, ..Default::default() });
                acc - stride
            } else {
                acc
            };
        }
    }

    fn nearest_spot(&self, w: &World) -> Option<usize> {
        if self.phase != Phase::Explore && self.phase != Phase::RollCall {
            return None;
        }
        let p = self.chars[0].pos;
        let f = self.chars[0].forward();
        w.level
            .spots
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                let d = Vec2::new(s.stand.x - p.x, s.stand.z - p.z).length();
                let to = Vec3::new(s.focus.x - p.x, 0.0, s.focus.z - p.z).normalize_or_zero();
                d < s.radius + 0.35 && (to.dot(f) > 0.0 || d < 0.45)
            })
            .min_by(|a, b| {
                let da = Vec2::new(a.1.stand.x - p.x, a.1.stand.z - p.z).length();
                let db = Vec2::new(b.1.stand.x - p.x, b.1.stand.z - p.z).length();
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
    }

    fn control(&mut self, w: &World, dt: f32, fwd: f32, side: f32, run: bool, interact: bool) {
        // Scripted action in progress.
        if let Some(mut a) = self.action {
            // Swing the camera behind the player so the action reads.
            if a.stage == Stage::Act || (a.target - self.chars[0].pos).length() < 0.6 {
                self.cam_yaw += angle_diff(self.cam_yaw, a.face) * (dt * 2.2).min(1.0);
                self.cam_pitch += (0.22 - self.cam_pitch) * (dt * 2.0).min(1.0);
            }
            let lib = &w.lib;
            match a.stage {
                Stage::Approach => {
                    let p = self.chars[0].pos;
                    let to = Vec3::new(a.target.x - p.x, 0.0, a.target.z - p.z);
                    let d = to.length();
                    if d > 0.05 {
                        let step = (WALK_SPEED * 0.8 * dt).min(d);
                        self.chars[0].pos += to / d * step;
                        let want = to.x.atan2(to.z);
                        self.chars[0].yaw += angle_diff(self.chars[0].yaw, want) * (dt * 10.0).min(1.0);
                        self.chars[0].play(Clip::Lib(Motion::Walk), 0.2);
                    } else {
                        let diff = angle_diff(self.chars[0].yaw, a.face);
                        self.chars[0].yaw += diff * (dt * 8.0).min(1.0);
                        self.chars[0].play(Clip::Lib(Motion::IdleRelaxed), 0.25);
                        if diff.abs() < 0.08 {
                            self.chars[0].yaw = a.face;
                            a.stage = Stage::Act;
                            a.t = 0.0;
                            self.start_action(a.spot, w);
                        }
                    }
                }
                Stage::Act => {
                    a.t += dt;
                    let finished = self.act(&mut a, w, dt);
                    if finished {
                        self.done[spot_index(a.spot)] = true;
                        self.action = None;
                        let _ = lib;
                        return;
                    }
                }
            }
            self.action = Some(a);
            return;
        }

        // Free movement relative to the camera.
        let cf = Vec3::new(self.cam_yaw.sin(), 0.0, self.cam_yaw.cos());
        let cr = Vec3::new(-self.cam_yaw.cos(), 0.0, self.cam_yaw.sin());
        let mut wish = cf * fwd + cr * side;
        if self.auto && self.phase == Phase::RollCall && self.door_open > 0.7 {
            let p = self.chars[0].pos;
            let goal = Vec3::new(DOOR_X0 + DOOR_W * 0.5, 0.0, if p.z < -0.3 { -0.2 } else { 2.0 });
            wish = (goal - p).normalize_or_zero();
        }
        let len = wish.length();
        let p = &mut self.chars[0];
        if len > 0.01 {
            wish /= len.max(1.0);
            let speed = if run { RUN_SPEED } else { WALK_SPEED };
            let want = wish.x.atan2(wish.z);
            p.yaw += angle_diff(p.yaw, want) * (dt * 9.0).min(1.0);
            let next = p.pos + wish * speed * dt;
            let open = self.door_open > 0.7;
            let c = w.level.collide(Vec2::new(next.x, next.z), BODY_RADIUS, open);
            p.pos = Vec3::new(c.x, 0.0, c.y);
            p.play(Clip::Lib(if run { Motion::Jog } else { Motion::Walk }), 0.22);
            p.set_speed(if run { 1.0 } else { 1.05 });
        } else {
            p.play(Clip::Lib(Motion::IdleRelaxed), 0.3);
            p.set_speed(1.0);
        }

        // Debug: PRISON_AUTO plays the scene by itself (each spot in turn).
        if self.phase == Phase::Explore
            && self.auto
            && let Some(i) = (0..w.level.spots.len()).find(|&i| !self.done[spot_index(w.level.spots[i].spot)])
        {
            self.begin_action(i, w);
            return;
        }
        if interact && let Some(i) = self.nearest_spot(w) {
            self.begin_action(i, w);
        }
    }

    fn begin_action(&mut self, i: usize, w: &World) {
        let s = w.level.spots[i];
        let mut target = s.stand;
        let mut face = yaw_to(s.stand, s.focus);
        if s.spot == Spot::Bed {
            // Stand so that sitting down lands the hips on the mattress.
            face = std::f32::consts::FRAC_PI_2;
            target = w.beside_bunk();
        }
        self.action = Some(Action { spot: s.spot, stage: Stage::Approach, t: 0.0, target, face });
    }

    fn start_action(&mut self, spot: Spot, w: &World) {
        let p = &mut self.chars[0];
        match spot {
            Spot::Bed => {
                p.play(Clip::Lib(Motion::SitDown), 0.25);
                self.think(1.2, 3.6, tr("s1.bed"));
                self.cue(0.9, Sfx1::Creak, 0.5, Some(seat_point()));
            }
            Spot::Sink => {
                p.play(Clip::Lib(Motion::Interact), 0.25);
                self.think(0.6, 3.6, tr("s1.sink"));
                let sink = w.level.spots.iter().find(|s| s.spot == Spot::Sink).map(|s| s.focus);
                self.cue(0.5, Sfx1::Water, 0.5, sink);
            }
            Spot::Door => {
                p.play(Clip::Lib(Motion::Interact), 0.25);
                self.think(0.8, 3.4, tr("s1.door"));
                let bars = Vec3::new(DOOR_X0 + DOOR_W * 0.5, 1.2, DOOR_Z);
                self.cue(0.45, Sfx1::Rattle, 0.6, Some(bars));
                // Whoever hears it reacts through the sim (the guard warns
                // you if near enough, neighbours may complain).
                self.rattled = Some(bars);
            }
            Spot::Window => {
                p.play(Clip::Lib(Motion::IdleRelaxed), 0.3);
                self.think(1.4, 4.0, tr("s1.window"));
            }
        }
        let _ = w;
    }

    /// Advances the current action. Returns true when it is over.
    fn act(&mut self, a: &mut Action, w: &World, dt: f32) -> bool {
        let lib = &w.lib;
        let p = &mut self.chars[0];
        match a.spot {
            Spot::Bed => {
                match p.clip() {
                    Clip::Lib(Motion::SitDown) => {
                        if p.finished(lib) {
                            p.play(Clip::Lib(Motion::IdleSitting), 0.3);
                            a.t = 0.0;
                        }
                    }
                    Clip::Lib(Motion::IdleSitting) => {
                        p.pos = w.seated_origin(seat_point(), a.face);
                        if a.t > 3.2 {
                            p.play(Clip::Lib(Motion::StandUp), 0.3);
                            self.cues.push(Cue { at: self.t + 0.3, sound: Sfx1::Creak, volume: 0.4, pos: Some(seat_point()) });
                        }
                    }
                    Clip::Lib(Motion::StandUp)
                        if p.finished(lib) => {
                            p.pos.y = 0.0;
                            p.bake_root(&w.rigs);
                            let c = w.level.collide(Vec2::new(p.pos.x, p.pos.z), BODY_RADIUS, false);
                            p.pos = Vec3::new(c.x, 0.0, c.y);
                            p.restart(Clip::Lib(Motion::IdleRelaxed), 0.0);
                            return true;
                        }
                    _ => {}
                }
                false
            }
            Spot::Sink | Spot::Door => {
                if p.finished(lib) || a.t > 4.0 {
                    p.play(Clip::Lib(Motion::IdleRelaxed), 0.35);
                    return a.t > 1.0;
                }
                false
            }
            Spot::Window => {
                let hold = 6.0;
                self.window_view = if a.t < hold { (self.window_view + dt * 1.2).min(1.0) } else { (self.window_view - dt * 1.5).max(0.0) };
                a.t > hold && self.window_view <= 0.0
            }
        }
    }

    fn update_guard(&mut self, w: &World, dt: f32) {
        let walking = w.rigs[RIG_GUARD].own_clip("Walking").map_or(Clip::Lib(Motion::WalkFormal), Clip::Own);
        let idle = w.rigs[RIG_GUARD].own_clip("Idle").map_or(Clip::Lib(Motion::IdleRelaxed), Clip::Own);
        let player = self.chars[0].pos;
        let g = &mut self.chars[1];
        // The sim told the guard to stop and look (e.g. at rattled bars).
        if let Some(at) = self.guard_watch
            && !matches!(self.phase, Phase::RollCall | Phase::Done)
        {
            let want = yaw_to(g.pos, at);
            g.yaw += angle_diff(g.yaw, want) * (dt * 4.0).min(1.0);
            g.play(idle, 0.4);
            return;
        }
        // Roll call: walk to the player's door and stand there.
        if matches!(self.phase, Phase::RollCall | Phase::Done) {
            let target = Vec3::new(DOOR_X0 + DOOR_W + 0.9, 0.0, 1.6);
            let to = Vec3::new(target.x - g.pos.x, 0.0, target.z - g.pos.z);
            let d = to.length();
            if d > 0.1 {
                g.pos += to / d * (1.3 * dt).min(d);
                let want = to.x.atan2(to.z);
                g.yaw += angle_diff(g.yaw, want) * (dt * 5.0).min(1.0);
                g.play(walking, 0.3);
            } else {
                let want = yaw_to(g.pos, player);
                g.yaw += angle_diff(g.yaw, want) * (dt * 4.0).min(1.0);
                g.play(idle, 0.4);
            }
            return;
        }
        let pt = &mut self.patrol;
        let (x0, x1, z) = (-11.0f32, 11.0f32, 3.0f32);
        if pt.wait > 0.0 {
            pt.wait -= dt;
            g.play(idle, 0.4);
            let want = if pt.dir > 0.0 { std::f32::consts::FRAC_PI_2 } else { -std::f32::consts::FRAC_PI_2 };
            if pt.wait < 1.2 {
                g.yaw += angle_diff(g.yaw, want) * (dt * 3.0).min(1.0);
            }
            return;
        }
        g.play(walking, 0.3);
        g.pos.x += pt.dir * 1.25 * dt;
        g.pos.z += (z - g.pos.z) * (dt * 2.0).min(1.0);
        let want = if pt.dir > 0.0 { std::f32::consts::FRAC_PI_2 } else { -std::f32::consts::FRAC_PI_2 };
        g.yaw += angle_diff(g.yaw, want) * (dt * 5.0).min(1.0);
        if (pt.dir > 0.0 && g.pos.x > x1) || (pt.dir < 0.0 && g.pos.x < x0) {
            pt.dir = -pt.dir;
            pt.wait = 3.0;
        }
        pt.x = g.pos.x;
    }

    fn camera(&mut self, e: &mut Engine, w: &World, dt: f32) {
        let (eye, target) = match self.phase {
            Phase::Black => intro_camera(0.0),
            Phase::Intro => intro_camera(self.t - BLACK_END),
            _ => {
                let p = &self.chars[0];
                let (sy, cy) = self.cam_yaw.sin_cos();
                let (sp, cp) = self.cam_pitch.sin_cos();
                let f = Vec3::new(sy * cp, -sp, cy * cp);
                let right = Vec3::new(-cy, 0.0, sy);
                let inside = p.pos.z < 0.0;
                let pivot = p.pos + Vec3::new(0.0, 1.52, 0.0) + right * if inside { 0.22 } else { 0.34 };
                // The cell is only 2.6 m wide: inside it the camera pulls
                // back as far as the walls allow and rises toward the
                // ceiling, looking down past the shoulder.
                let dist = 2.4;
                let lift = if inside { 0.85 } else { 0.0 };
                let want_eye = pivot - f * dist + Vec3::new(0.0, lift, 0.0);
                let open = self.door_open > 0.7;
                let k = w.level.ray_xz(Vec2::new(p.pos.x, p.pos.z), Vec2::new(want_eye.x, want_eye.z), open);
                let mut eye = p.pos + Vec3::new(0.0, 1.52, 0.0) + (want_eye - p.pos - Vec3::new(0.0, 1.52, 0.0)) * (k - 0.08).max(0.12);
                if inside {
                    eye.y = eye.y.clamp(0.4, CELL_H - 0.12);
                }
                let target = pivot + f * 2.0 - Vec3::new(0.0, lift * 0.35, 0.0);
                // Window look: the camera rises to the window and looks out.
                let (weye, wtar) = (Vec3::new(0.05, 2.12, -CELL_D + 0.55), Vec3::new(-0.6, 2.9, -16.0));
                let k = smooth(self.window_view);
                let (eye, target) = (eye.lerp(weye, k), target.lerp(wtar, k));
                // Blend in from the end of the intro.
                let (ie, it) = intro_camera(INTRO_LEN);
                let b = smooth(self.cam_blend);
                (ie.lerp(eye, b), it.lerp(target, b))
            }
        };
        // Debug: PRISON_CAM="ex,ey,ez,tx,ty,tz" pins the camera.
        let (eye, target) = match std::env::var("PRISON_CAM").ok().map(|v| v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>()) {
            Some(v) if v.len() == 6 => (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5])),
            _ => (eye, target),
        };
        if (self.t * 2.0).floor() != ((self.t - dt) * 2.0).floor() && std::env::var("PRISON_TRACE").is_ok() {
            let tm = e.timings();
            let st = e.renderer().stats();
            atlas::info!("timings wait {:.1} update {:.1} render {:.1} ms; draws {} visible {} shadow {} tris {}", tm.wait, tm.update, tm.render, st.submitted, st.visible, st.shadow_instances, st.triangles);
            let p = &self.chars[0];
            atlas::info!("t={:.1} phase={:?} pos={:?} yaw={:.2} pelvis={:?} clip={:?}", self.t, self.phase, p.pos, p.yaw, p.hips(&w.rigs), p.clip());
        }
        let a = if matches!(self.phase, Phase::Black | Phase::Intro) { 1.0 } else { (dt * 14.0).min(1.0) };
        let want_fov = if matches!(self.phase, Phase::Black | Phase::Intro) || self.chars[0].pos.z >= 0.0 { 58.0 } else { 58.0 + 12.0 * smooth(self.cam_blend) * (1.0 - smooth(self.window_view)) };
        self.fov += (want_fov - self.fov) * (dt * 3.0).min(1.0);
        if self.cam_eye == Vec3::ZERO {
            self.cam_eye = eye;
            self.cam_target = target;
        }
        self.cam_eye = self.cam_eye.lerp(eye, a);
        self.cam_target = self.cam_target.lerp(target, a);
        let fwd = (self.cam_target - self.cam_eye).normalize_or_zero();
        e.audio().set_listener(Listener { position: dv(self.cam_eye), forward: fwd, up: Vec3::new(0.0, 1.0, 0.0) });
        let r = e.renderer();
        r.set_camera(Camera { position: DVec3::new(self.cam_eye.x as f64, self.cam_eye.y as f64, self.cam_eye.z as f64), forward: fwd, fov_y: self.fov.to_radians(), near: 0.05 });
        let mut env = morning(w.level.sun_dir);
        // Resolve the 28 mm bars in close-up with the existing shadow map.
        let near_window = 1.0 - smooth(((self.cam_eye.distance(level::WINDOW) - 1.25) / 1.75).clamp(0.0, 1.0));
        env.shadow_extent += (3.0 - env.shadow_extent) * near_window;
        let focus = self.cam_eye + fwd * (4.0 - 3.0 * near_window);
        env.shadow_center = Some(DVec3::new(focus.x as f64, focus.y as f64, focus.z as f64));
        r.set_environment(env);
    }

    pub fn draw(&mut self, e: &mut Engine, w: &World) {
        let r = e.renderer();
        r.draw_batch(&w.level.batch);
        r.draw_batch(&w.level.yard);
        r.draw_batch(&w.level.compound);
        let dx = -self.door_open * DOOR_W * 0.94;
        for &(mesh, mat) in &w.level.door {
            r.draw_mesh(mesh, mat, DVec3::ZERO, Mat4::from_translation(Vec3::new(DOOR_X0 + dx, 0.0, DOOR_Z)), DrawParams::default());
        }
        for l in &w.level.lights {
            r.add_light(*l);
        }
        // Don't render the player from inside their own body (camera
        // squeezed against a wall).
        let p = self.chars[0].pos;
        let near = {
            let y = self.cam_eye.y.clamp(p.y + 0.2, p.y + 1.75);
            (self.cam_eye - Vec3::new(p.x, y, p.z)).length() < 0.42
        };
        for (i, c) in self.chars.iter_mut().enumerate() {
            if i == 0 && near && !matches!(self.phase, Phase::Black | Phase::Intro) {
                continue;
            }
            c.draw(r, &w.rigs);
        }
    }

    pub fn draw_ui(&mut self, ui: &mut Ui<'_>, w: &World) {
        let t = self.t;
        // Letterbox and fades for the cinematic part.
        let cine = match self.phase {
            Phase::Black | Phase::Intro => 1.0,
            _ => 1.0 - smooth(self.cam_blend * 1.6),
        };
        let black = if t < BLACK_END { 1.0 } else { 1.0 - smooth((t - BLACK_END) / 2.4) };
        ui.fade(black);
        ui.letterbox(cine.max(self.window_view * 0.7));

        if self.hud {
            let mut p_alpha = 0.0;
            let mut prompt = None;
            if self.action.is_none()
                && let Some(i) = self.nearest_spot(w)
            {
                p_alpha = 1.0;
                prompt = Some(w.level.spots[i].spot);
            }
            self.prompt_alpha += (p_alpha - self.prompt_alpha) * 0.25;
            if let Some(s) = prompt {
                ui.prompt("E", spot_label(s), self.prompt_alpha);
            }
            let items = [(tr("s1.item.bed"), self.done[0]), (tr("s1.item.sink"), self.done[1]), (tr("s1.item.door"), self.done[2]), (tr("s1.item.window"), self.done[3])];
            match self.phase {
                Phase::RollCall | Phase::Done => {
                    let (title, hint) = if self.door_open < 1.0 { (tr("s1.obj.wait"), tr("s1.obj.wait_hint")) } else { (tr("s1.obj.leave"), tr("s1.obj.leave_hint")) };
                    ui.objective(&Objective { title, hint, items: &[], alpha: self.objective_alpha });
                }
                _ => ui.objective(&Objective { title: tr("s1.obj.explore"), hint: tr("s1.obj.explore_hint"), items: &items, alpha: self.objective_alpha }),
            }
            let hud_alpha = smooth(self.cam_blend * 1.5 - 0.3) * (1.0 - self.window_view);
            ui.key_hints(&[(tr("hud.move"), "W A S D"), (tr("hud.look"), tr("hud.mouse")), (tr("hud.interact"), "E"), (tr("hud.run"), "Shift")], hud_alpha);
            let p = self.chars[0].pos;
            let others: Vec<Vec2> = self.chars[1..].iter().filter(|c| c.pos.y < 1.0).map(|c| Vec2::new(c.pos.x, c.pos.z)).collect();
            ui.minimap(&w.minimap, Vec2::new(p.x, p.z), -self.chars[0].yaw + std::f32::consts::PI, &others, hud_alpha);
            if matches!(self.phase, Phase::Black | Phase::Intro) && t > 1.0 {
                let f = ui.fonts;
                ui.text(f.regular, ui.dw() - 260.0, 1080.0 - 88.0, 20.0, crate::hud::DIM, tr("hud.skip"));
            }
        }
        // Subtitles and thoughts.
        let mut sub = None;
        let mut thought = None;
        for l in &self.lines {
            if t >= l.start && t < l.start + l.dur {
                let a = smooth((t - l.start) / 0.25).min(smooth((l.start + l.dur - t) / 0.35));
                if l.thought {
                    thought = Some((&*l.text, a));
                } else {
                    sub = Some((l.speaker, &*l.text, a));
                }
            }
        }
        if let Some((text, a)) = thought {
            ui.thought(text, a);
        }
        if let Some((speaker, text, a)) = sub {
            ui.subtitle(speaker, text, a);
        }
        if self.phase == Phase::Done && self.phase_t > 0.8 {
            let a = smooth((self.phase_t - 0.8) / 0.8);
            let f = ui.fonts;
            let c = atlas::render::Color::WHITE.with_alpha((a * 255.0) as u8);
            ui.rect(0.0, 1080.0 * 0.70, ui.dw(), 130.0, atlas::render::Color::rgba(0, 0, 0, (a * 150.0) as u8));
            ui.centered(f.bold, 1080.0 * 0.70 + 22.0, 46.0, c, &trf("scene.complete", &[("n", &1), ("title", &tr("scene.1.title"))]));
            ui.centered(f.medium, 1080.0 * 0.70 + 84.0, 24.0, crate::hud::ACCENT.with_alpha((a * 255.0) as u8), tr("scene.press_n"));
        }
    }
}

/// Morning light through the south windows; interiors default to shade.
pub fn morning(sun_dir: Vec3) -> Environment {
    let (ambient_sky, ambient_ground) = (Vec3::new(0.19, 0.22, 0.29), Vec3::new(0.106, 0.089, 0.075));
    // Directional ambient: sunlight bounced off the floor by the windows
    // fills the side of a face or body turned toward them, warm.
    let mut sh = Sh9::gradient(ambient_sky, ambient_ground);
    let window = Vec3::new(sun_dir.x, 0.15, sun_dir.z).normalize_or_zero();
    sh.add_light(window, Vec3::new(0.12, 0.085, 0.055));
    Environment {
        sun_dir,
        sun_color: Vec3::new(1.0, 0.67, 0.38) * 8.0,
        sky_zenith: Vec3::new(0.18, 0.36, 0.78),
        sky_horizon: Vec3::new(0.95, 0.85, 0.7),
        ambient_sky,
        ambient_ground,
        fog_color: Vec3::new(0.53, 0.44, 0.33),
        // Light haze: the whole compound is out there now (was 0.018 when
        // the yard wall ended the world).
        fog_density: 0.008,
        exposure: 1.3,
        shadows: true,
        shadow_extent: 12.0,
        shadow_center: None,
        shadow_fallback: 0.0,
        irradiance: Some(sh),
    }
}
