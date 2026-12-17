//! Shared gameplay for scenes 2–7: the player's third-person controller and
//! camera, bodies for story characters and for the crowd the population
//! simulation puts around the player, interaction points, dialogue lines
//! and choices, objectives, the suspicion meter. A scene is a `Script` that
//! drives all of this.

use std::borrow::Cow;

use atlas::audio::{Listener, PlayParams, Voice};
use atlas::i18n::{tr, trf};
use atlas::math::{DVec3, Vec2, Vec3};
use atlas::render::{Camera, Color, Environment, Renderer};
use atlas::physics::Impact;
use atlas::{Engine, Key, MouseButton};

use crate::areas::Seat;
use crate::character::strike::{Capsule, Weapon};
use crate::character::{Character, Clip, Motion};
use crate::hud::{Objective, Ui};
use crate::level::Aabb;
use crate::scenes::nav::Nav;
use crate::scenes::wakeup::{RIG_GUARD, RIG_INMATE, RIG_PLAYER, World, morning};
use crate::sfx::BUS_AMBIENCE;
use crate::sim::Sim;
use crate::sim::agent::{Act, Role};
use crate::sim::memory::{Fact, FactKind};
use crate::sim::places::PlaceId;
use crate::sim::store::AgentId;
use crate::story::Story;

const WALK: f32 = 1.35;
const RUN: f32 = 3.0;
const RADIUS: f32 = 0.28;
/// Sitting down and standing up slide the body between the stand point and
/// the seat over this long (s) instead of snapping.
const SEAT_GLIDE: f32 = 0.55;
/// A walker re-plans its route this often (s), or when its target moves.
const REPLAN: f32 = 1.5;
/// Crowd bodies appear and vanish only outside this half-angle of the
/// camera's view (rad), or beyond `VIEW_FAR` m.
const VIEW_HALF_ANGLE: f32 = 1.05;
const VIEW_FAR: f32 = 45.0;
/// An attack (s): the swing's active part, when its strikers hit, and its
/// whole length, during which the body doesn't walk.
const ATTACK_ACTIVE: (f32, f32) = (0.12, 0.55);
/// The punch's arm extension peaks this far (s) into the attack.
const PUNCH_PEAK: f32 = 0.3;
const ATTACK_LEN: f32 = 0.9;
/// One hit per attacker and target within this long (s).
const HIT_COOLDOWN: f32 = 0.45;
/// Health: a body starts with this much; hits take some off (see
/// [`Play::strikes`]); at zero it is out cold.
pub const MAX_HP: f32 = 100.0;
/// Damage per knockdown's worth of hit momentum, and extra for a fall.
const DAMAGE: f32 = 34.0;
const FALL_DAMAGE: f32 = 8.0;
/// Out cold this long (s) before getting up (the player: until the
/// scene decides).
const KO_TIME: f32 = 25.0;
/// Health comes back after this long (s) without a hit, at this rate (/s).
const REGEN_AFTER: f32 = 6.0;
const REGEN: f32 = 4.0;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn angle_diff(a: f32, b: f32) -> f32 {
    let d = (b - a).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI { d - std::f32::consts::TAU } else { d }
}

pub fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(to.z - from.z)
}

/// What a body is trying to do; the body walks there and animates itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Idle,
    /// Walk to `pos`, then stand facing `face` (radians) if given.
    Go { pos: Vec3, face: Option<f32> },
    /// Walk to the seat, then sit.
    Sit(Seat),
    /// Stand where you are, facing a point.
    Look(Vec3),
    /// Fight another body (stay close, swing).
    Brawl(usize),
    /// Play a clip on the spot.
    Act(Clip),
}

pub struct Body {
    pub ch: Character,
    pub agent: Option<AgentId>,
    pub goal: Goal,
    pub run: bool,
    pub visible: bool,
    /// Managed by the crowd (sim-driven) rather than the script.
    crowd: bool,
    seat: Option<usize>,
    waypoint: usize,
    seated: bool,
    /// Story name shown on subtitles.
    pub name: Option<&'static str>,
    /// Idle clip (variety).
    pub idle: Clip,
    /// The seat it sits on (to stand up toward its stand point).
    sat: Option<Seat>,
    /// Sliding into or out of a seat.
    glide: Option<Glide>,
    route: Route,
    /// What it hits with, and how hard it swings (1 = average).
    pub weapon: Weapon,
    pub strength: f32,
    /// Time since its current attack started (`ATTACK_LEN`+ = not attacking).
    attack_t: f32,
    /// Striker positions last frame (for their speed).
    strike_prev: Vec<Vec3>,
    /// Recently hit bodies and the time left before they can be hit again.
    hit_cool: Vec<(usize, f32)>,
    /// Swings thrown (fists alternate left and right).
    punches: u32,
    /// Health (see [`MAX_HP`]); out cold time (0 = conscious).
    pub hp: f32,
    pub ko: f32,
    /// Guard up (hits from the front do a fifth of the damage, no stagger).
    pub blocking: bool,
    block_t: f32,
    /// Play time of the last hit taken (health bars, regeneration).
    pub hit_at: f32,
    /// Between an NPC's swings (s).
    cool: f32,
    /// The script owns the goal (the crowd leaves it alone).
    pub held: bool,
    /// A foe of the player's (always shows a health bar).
    pub hostile: bool,
    pub looted: bool,
}

impl Body {
    fn attacking(&self) -> bool {
        self.attack_t < ATTACK_LEN
    }

    /// Starts a swing (no-op while one is under way or while down).
    pub fn attack(&mut self) {
        if self.attacking() || self.seated || self.ch.react.down() {
            return;
        }
        self.attack_t = 0.0;
        self.punches += 1;
        self.ch.restart(Clip::Lib(Motion::Interact), 0.1);
    }

    pub fn out_cold(&self) -> bool {
        self.ko > 0.0
    }

    /// Back on its feet with some health (after a knockout).
    pub fn revive(&mut self, hp: f32) {
        self.ko = 0.0;
        self.hp = hp;
    }
}

#[derive(Clone, Copy, Debug)]
struct Glide {
    from: Vec3,
    to: Vec3,
    yaw_from: f32,
    yaw_to: f32,
    t: f32,
}

/// Waypoints toward a target (see [`Nav::path`]).
#[derive(Default)]
struct Route {
    to: Vec2,
    points: Vec<Vec2>,
    age: f32,
}

impl Route {
    /// The point to head for now on the way from `here` to `to`.
    fn next(&mut self, nav: &Nav, here: Vec2, to: Vec2, dt: f32, extra: &dyn Fn(Vec2) -> bool) -> Vec2 {
        self.age += dt;
        if self.points.is_empty() || self.to.distance(to) > 0.3 || self.age > REPLAN {
            self.points = nav.path(here, to, extra);
            self.to = to;
            self.age = 0.0;
        }
        while self.points.len() > 1 && self.points[0].distance(here) < 0.25 {
            self.points.remove(0);
        }
        self.points.first().copied().unwrap_or(to)
    }
}

/// The strip of floor behind a conversation, as framed by the camera:
/// crowd bodies route around it and hold still inside it, so nobody walks
/// through the background of a dialogue shot. (GTA's mission scripts do the
/// same with ped blocking areas around scripted scenes.)
#[derive(Clone, Copy, Debug)]
pub struct Hush {
    eye: Vec2,
    dir: Vec2,
    len: f32,
}

impl Hush {
    /// Reaches this far (m) past the camera's look point.
    const BEYOND: f32 = 8.0;

    fn new(eye: Vec3, target: Vec3) -> Option<Self> {
        let (eye, target) = (Vec2::new(eye.x, eye.z), Vec2::new(target.x, target.z));
        let d = target - eye;
        let len = d.length();
        (len > 0.1).then(|| Self { eye, dir: d / len, len: len + Self::BEYOND })
    }

    pub fn contains(&self, p: Vec2) -> bool {
        let rel = p - self.eye;
        let along = rel.dot(self.dir);
        // A wedge: 1 m half-width at the camera, opening about 17°.
        along > 0.0 && along < self.len && (rel.x * self.dir.y - rel.y * self.dir.x).abs() < 1.0 + 0.3 * along
    }
}

impl Body {
    pub fn arrived(&self) -> bool {
        match self.goal {
            Goal::Go { pos, .. } => Vec2::new(pos.x - self.ch.pos.x, pos.z - self.ch.pos.z).length() < 0.2,
            Goal::Sit(_) => self.seated,
            _ => true,
        }
    }
}

/// Walls for walking and the camera.
pub struct Walls {
    pub boxes: Vec<Aabb>,
    pub nav: Nav,
}

impl Walls {
    pub fn new(boxes: Vec<Aabb>) -> Self {
        let nav = Nav::new(&boxes, RADIUS);
        Self { boxes, nav }
    }

    pub fn collide(&self, pos: Vec2, radius: f32) -> Vec2 {
        let mut p = pos;
        for c in &self.boxes {
            let q = Vec2::new(p.x.clamp(c.min.x, c.max.x), p.y.clamp(c.min.y, c.max.y));
            let d = p - q;
            let dist = d.length();
            if dist < radius {
                if dist > 1e-5 {
                    p = q + d / dist * radius;
                } else {
                    let opts = [(p.x - c.min.x, Vec2::new(c.min.x - radius, p.y)), (c.max.x - p.x, Vec2::new(c.max.x + radius, p.y)), (p.y - c.min.y, Vec2::new(p.x, c.min.y - radius)), (c.max.y - p.y, Vec2::new(p.x, c.max.y + radius))];
                    p = opts.iter().min_by(|a, b| a.0.total_cmp(&b.0)).expect("sides").1;
                }
            }
        }
        p
    }

    /// Fraction of the segment that is free of (full-height) walls.
    pub fn ray(&self, from: Vec2, to: Vec2) -> f32 {
        let d = to - from;
        let mut best = 1.0f32;
        for c in self.boxes.iter().filter(|c| !c.low) {
            let (mut t0, mut t1) = (0.0f32, 1.0f32);
            let mut hit = true;
            for (o, dd, lo, hi) in [(from.x, d.x, c.min.x, c.max.x), (from.y, d.y, c.min.y, c.max.y)] {
                if dd.abs() < 1e-8 {
                    if o < lo || o > hi {
                        hit = false;
                    }
                    continue;
                }
                let (a, b) = ((lo - o) / dd, (hi - o) / dd);
                let (a, b) = if a < b { (a, b) } else { (b, a) };
                t0 = t0.max(a);
                t1 = t1.min(b);
            }
            if hit && t0 <= t1 && t0 > 0.0 {
                best = best.min(t0);
            }
        }
        best
    }
}

#[derive(Clone, Copy)]
pub struct Spot {
    pub id: u32,
    pub pos: Vec3,
    pub radius: f32,
    pub label: &'static str,
    pub on: bool,
}

struct Line {
    start: f32,
    dur: f32,
    speaker: &'static str,
    text: Cow<'static, str>,
    thought: bool,
    voiced: bool,
}

struct Ask {
    prompt: Cow<'static, str>,
    options: Vec<Cow<'static, str>>,
    selected: usize,
    opened: f32,
}

pub struct Obj {
    pub title: &'static str,
    pub hint: &'static str,
    pub items: Vec<(&'static str, bool)>,
}

/// Sim agents the scene shows as bodies.
/// At most this many crowd bodies in a scene, whatever the place holds
/// (the other agents still live in the sim, just without a body).
pub const GATHER_MAX: usize = 16;
/// And at most `CLOSE_MAX` of them within `CLOSE_RADIUS` m of the player,
/// where characters are drawn at full detail.
pub const CLOSE_MAX: usize = 8;
pub const CLOSE_RADIUS: f32 = 6.0;

pub struct CrowdCfg {
    pub places: Vec<PlaceId>,
    pub max_inmates: usize,
    pub max_guards: usize,
    pub seats: Vec<Seat>,
    /// Seats the crowd must leave free (story characters).
    pub reserved: Vec<usize>,
    pub exit: Vec3,
    pub patrol: Vec<Vec3>,
    pub ground: f32,
    /// Walkable box (XZ) to keep spots inside.
    pub bounds: (Vec2, Vec2),
}

pub struct Play {
    pub index: usize,
    pub t: f32,
    pub bodies: Vec<Body>,
    pub walls: Walls,
    pub spots: Vec<Spot>,
    used: Option<u32>,
    lines: Vec<Line>,
    ask: Option<Ask>,
    answer: Option<usize>,
    pub objective: Option<Obj>,
    pub done: bool,
    done_t: f32,
    pub control: bool,
    /// Scripted walk for the player (cutscenes, autopilot).
    pub player_goal: Option<Goal>,
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    cam_eye: Vec3,
    cam_target: Vec3,
    /// Turn the camera toward a point (viewpoints, conversations).
    pub look_at: Option<Vec3>,
    pub show_suspicion: bool,
    suspicion: f32,
    pub note: Option<&'static str>,
    pub fade: f32,
    pub fade_target: f32,
    pub night: bool,
    pub ground: f32,
    pub crowd: Option<CrowdCfg>,
    crowd_timer: f32,
    pub auto: bool,
    auto_wait: f32,
    /// Spot the autopilot heads for next (default: first enabled spot).
    pub auto_spot: Option<u32>,
    pub hud: bool,
    /// The player's HUD toggle (F1).
    pub show_hud: bool,
    ambience: Option<Voice>,
    pub prompt_alpha: f32,
    title: Cow<'static, str>,
    time: Cow<'static, str>,
    /// Show the opening time-and-title card.
    pub card: bool,
    /// Agents the crowd embodies first (named characters).
    pub vip: Vec<AgentId>,
    /// Fighting with health and knockouts (the campaign).
    pub combat: bool,
    /// Hits this frame for the scene: (attacker, target, knocked out).
    pub hits: Vec<(usize, usize, bool)>,
    /// Ground level outdoors when it differs from `ground` (the yard).
    pub ground_out: Option<f32>,
    cam_fwd: Vec3,
}

impl Play {
    pub fn new(index: usize, time: impl Into<Cow<'static, str>>, title: impl Into<Cow<'static, str>>, w: &World) -> Self {
        // Cell doors stand open outside scene 1.
        let boxes = Self::base_walls(w);
        Self {
            index,
            t: 0.0,
            bodies: Vec::new(),
            walls: Walls::new(boxes),
            spots: Vec::new(),
            used: None,
            lines: Vec::new(),
            ask: None,
            answer: None,
            objective: None,
            done: false,
            done_t: 0.0,
            control: true,
            player_goal: None,
            cam_yaw: 0.0,
            cam_pitch: 0.2,
            cam_eye: Vec3::ZERO,
            cam_target: Vec3::ZERO,
            look_at: None,
            show_suspicion: false,
            suspicion: 0.0,
            note: None,
            fade: 1.0,
            fade_target: 0.0,
            night: false,
            ground: 0.0,
            crowd: None,
            crowd_timer: 0.0,
            auto: crate::autoplay(),
            auto_wait: 0.0,
            auto_spot: None,
            hud: true,
            show_hud: true,
            ambience: None,
            prompt_alpha: 0.0,
            title: title.into(),
            time: time.into(),
            card: true,
            vip: Vec::new(),
            combat: false,
            hits: Vec::new(),
            ground_out: None,
            cam_fwd: Vec3::Z,
        }
    }

    // --- Bodies -------------------------------------------------------------

    pub fn spawn(&mut self, r: &mut Renderer, w: &World, rig: usize, pos: Vec3, yaw: f32, agent: Option<AgentId>) -> usize {
        let idle = idle_clip(w, rig, 0);
        let ch = Character::new(r, &w.rigs, &w.lib, rig, pos, yaw, idle).expect("character");
        self.bodies.push(Body { ch, agent, goal: Goal::Idle, run: false, visible: true, crowd: false, seat: None, waypoint: 0, seated: false, name: None, idle, sat: None, glide: None, route: Route::default(), weapon: Weapon::Fist, strength: 1.0, attack_t: ATTACK_LEN, strike_prev: Vec::new(), hit_cool: Vec::new(), punches: 0, hp: MAX_HP, ko: 0.0, blocking: false, block_t: 0.0, hit_at: -100.0, cool: 0.0, held: false, hostile: false, looted: false });
        self.bodies.len() - 1
    }

    /// Replaces the walls (scenes that open and close doors).
    pub fn set_walls(&mut self, boxes: Vec<Aabb>) {
        self.walls = Walls::new(boxes);
    }

    /// The walls every scene starts with (the level and the built areas,
    /// cell doors open).
    pub fn base_walls(w: &World) -> Vec<Aabb> {
        let mut boxes: Vec<Aabb> = w.level.colliders.iter().enumerate().filter(|(i, _)| *i != w.level.door_collider).map(|(_, c)| *c).collect();
        boxes.extend(w.areas.colliders.iter().copied());
        boxes
    }

    /// Floor height under `p`.
    pub fn ground_at(&self, w: &World, p: Vec3) -> f32 {
        match self.ground_out {
            Some(g) if w.areas.outdoors(p) => g,
            _ => self.ground,
        }
    }

    /// Body 0 is the player.
    pub fn spawn_player(&mut self, r: &mut Renderer, w: &World, sim: &mut Sim, pos: Vec3, yaw: f32) {
        let player = sim.player();
        let i = self.spawn(r, w, RIG_PLAYER, pos, yaw, Some(player));
        debug_assert_eq!(i, 0);
        self.cam_yaw = yaw;
        sim.sync(player, pos, yaw);
    }

    /// A story character bound to a sim agent (pinned, embodied).
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_actor(&mut self, r: &mut Renderer, w: &World, sim: &mut Sim, rig: usize, agent: AgentId, name: &'static str, pos: Vec3, yaw: f32) -> usize {
        sim.pin(agent, true);
        sim.embody(agent);
        sim.place_agent(agent, pos);
        sim.sync(agent, pos, yaw);
        let i = self.spawn(r, w, rig, pos, yaw, Some(agent));
        self.bodies[i].name = Some(name);
        i
    }

    pub fn player(&self) -> &Character {
        &self.bodies[0].ch
    }

    pub fn is_seated(&self, i: usize) -> bool {
        self.bodies[i].seated
    }

    pub fn sit_now(&mut self, w: &World, i: usize, seat: Seat) {
        let b = &mut self.bodies[i];
        b.goal = Goal::Sit(seat);
        b.ch.pos = seat_origin(w, b.ch.rig, seat);
        b.ch.yaw = seat.yaw;
        b.seated = true;
        b.sat = Some(seat);
        b.glide = None;
        b.ch.restart(Clip::Lib(Motion::IdleSitting), 0.0);
    }

    /// The floor behind the current dialogue shot, while someone speaks
    /// (thoughts don't count) or a choice is open (see [`Hush`]).
    pub fn hush(&self) -> Option<Hush> {
        let talking = self.lines.iter().any(|l| !l.thought && l.start + l.dur > self.t);
        if !(talking || self.ask.is_some()) || self.cam_eye == Vec3::ZERO {
            return None;
        }
        Hush::new(self.cam_eye, self.cam_target)
    }

    // --- Dialogue -------------------------------------------------------------

    fn last_line_end(&self) -> f32 {
        self.lines.iter().map(|l| l.start + l.dur).fold(self.t, f32::max)
    }

    /// Queues a spoken line after the ones already queued.
    pub fn say(&mut self, speaker: &'static str, text: impl Into<Cow<'static, str>>, dur: f32) {
        let start = self.last_line_end() + 0.15;
        let text = text.into();
        let dur = dur.max(crate::voice::duration(&text) + 0.2);
        atlas::info!("line: {speaker}: {text}");
        self.lines.push(Line { start, dur, speaker, text, thought: false, voiced: false });
    }

    pub fn think(&mut self, text: impl Into<Cow<'static, str>>, dur: f32) {
        let start = self.last_line_end() + 0.15;
        let text = text.into();
        let dur = dur.max(crate::voice::duration(&text) + 0.2);
        atlas::info!("line: ({text})");
        self.lines.push(Line { start, dur, speaker: "", text, thought: true, voiced: false });
    }

    /// A line right now, regardless of the queue (barks, interruptions).
    pub fn shout(&mut self, speaker: &'static str, text: impl Into<Cow<'static, str>>, dur: f32) {
        let text = text.into();
        let dur = dur.max(crate::voice::duration(&text) + 0.2);
        atlas::info!("line! {speaker}: {text}");
        self.lines.push(Line { start: self.t, dur, speaker, text, thought: false, voiced: false });
    }

    /// Lines still to be shown.
    pub fn busy(&self) -> bool {
        self.last_line_end() > self.t
    }

    pub fn ask(&mut self, prompt: &'static str, options: &[&'static str]) {
        self.ask_dyn(prompt.into(), options.iter().map(|&o| o.into()).collect());
    }

    /// A choice with built text (labels with numbers in them).
    pub fn ask_dyn(&mut self, prompt: Cow<'static, str>, options: Vec<Cow<'static, str>>) {
        atlas::info!("choice: {prompt} {options:?}");
        self.ask = Some(Ask { prompt, options, selected: 0, opened: self.t });
        self.answer = None;
    }

    /// A choice is open.
    pub fn asking(&self) -> bool {
        self.ask.is_some()
    }

    pub fn take_answer(&mut self) -> Option<usize> {
        self.answer.take()
    }

    pub fn take_used(&mut self) -> Option<u32> {
        self.used.take()
    }

    pub fn spot(&mut self, id: u32) -> Option<&mut Spot> {
        self.spots.iter_mut().find(|s| s.id == id)
    }

    pub fn enable(&mut self, id: u32, on: bool) {
        if let Some(s) = self.spot(id) {
            s.on = on;
        }
    }

    pub fn finish(&mut self) {
        if !self.done {
            atlas::info!("scene {} done at {:.1}s", self.index + 1, self.t);
            self.done = true;
            self.done_t = 0.0;
        }
    }

    /// Adds to how much one guard distrusts the player.
    pub fn suspect(sim: &mut Sim, guard: AgentId, amount: f32) {
        let p = sim.player();
        sim.remember(guard, Fact::new(p, FactKind::Disobeyed, amount));
    }

    // --- Frame ------------------------------------------------------------------

    pub fn start_ambience(&mut self, e: &mut Engine, w: &World, volume: f32) {
        if self.ambience.is_none() {
            let p = PlayParams { volume, looping: true, bus: BUS_AMBIENCE, fade_in: 2.0, ..Default::default() };
            self.ambience = Some(e.audio().play(&w.sfx.room_tone, p));
        }
    }

    pub fn update(&mut self, e: &mut Engine, w: &World, sim: &mut Sim, story: &mut Story, dt: f32) {
        self.t += dt;
        if self.done {
            self.done_t += dt;
        }
        self.fade += (self.fade_target - self.fade).clamp(-dt / 1.2, dt / 1.2);
        let input = e.input();
        let (mdx, mdy) = input.mouse_delta();
        let interact = input.was_pressed(Key::E);
        let punch = input.was_pressed(Key::F) || input.was_mouse_pressed(MouseButton::Left);
        let fwd = input.axis(Key::S, Key::W);
        let side = input.axis(Key::A, Key::D);
        let run = input.is_down(Key::LeftShift);
        let block = self.combat && (input.is_mouse_down(MouseButton::Right) || input.is_down(Key::Q));
        let keys = [input.was_pressed(Key::Num1), input.was_pressed(Key::Num2), input.was_pressed(Key::Num3)];
        let (up, down, enter) = (input.was_pressed(Key::Up), input.was_pressed(Key::Down), input.was_pressed(Key::Enter));

        // Speech decided by the sim (bodies near the player).
        self.hear(sim);

        // Notes are read, then dismissed.
        if self.note.is_some() {
            if interact || enter || (self.auto && self.auto_wait > 2.5) {
                self.note = None;
                self.auto_wait = 0.0;
            } else {
                self.auto_wait += dt;
            }
        } else if let Some(a) = &mut self.ask {
            // Choice: 1/2/3, or ↑↓ and Enter/E.
            let n = a.options.len();
            if up {
                a.selected = (a.selected + n - 1) % n;
            }
            if down {
                a.selected = (a.selected + 1) % n;
            }
            let mut picked = keys.iter().take(n).position(|&k| k);
            if (enter || interact) && self.t - a.opened > 0.3 {
                picked = Some(a.selected);
            }
            if self.auto && self.t - a.opened > 1.6 {
                let want = std::env::var("PRISON_CHOICE").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(n - 1);
                if a.selected != want {
                    a.selected = want;
                    a.opened = self.t - 1.0;
                } else {
                    picked = Some(want);
                }
            }
            if let Some(i) = picked {
                atlas::info!("answer: {}", a.options[i]);
                self.answer = Some(i);
                self.ask = None;
            }
        } else {
            self.cam_yaw -= mdx * 0.0024;
            self.cam_pitch = (self.cam_pitch + mdy * 0.0022).clamp(-0.6, 0.9);
            self.control_player(w, dt, fwd, side, run, interact);
        }

        self.update_crowd(e.renderer(), w, sim, dt);
        self.drive_bodies(w, dt);
        self.separate();
        if let Some(b) = self.bodies.first_mut() {
            b.blocking = block && self.control && !b.out_cold();
        }
        if punch && !block && self.control && self.player_goal.is_none() && self.ask.is_none() && !self.bodies.is_empty() && !self.bodies[0].attacking() {
            // Soft lock: turn to the nearest body in front of the camera.
            let me = self.bodies[0].ch.pos;
            let fwd = Vec3::new(self.cam_yaw.sin(), 0.0, self.cam_yaw.cos());
            let target = self.bodies.iter().enumerate().skip(1).filter(|(_, b)| b.visible && !b.out_cold() && !b.seated).filter_map(|(i, b)| {
                let d = Vec3::new(b.ch.pos.x - me.x, 0.0, b.ch.pos.z - me.z);
                let len = d.length();
                (len < 2.6 && d.normalize_or_zero().dot(fwd) > 0.35).then_some((i, len))
            }).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = target {
                let to = self.bodies[i].ch.pos;
                self.bodies[0].ch.yaw = yaw_to(me, to);
                // NPCs read a coming punch: some put their guard up.
                let (t, seed) = (self.t, i as f32 * 1.37);
                let tb = &mut self.bodies[i];
                if self.combat && (tb.agent.is_some() || tb.hostile) && ((t * 7.3 + seed).sin() * 0.5 + 0.5) < 0.3 {
                    tb.block_t = 0.7;
                }
            }
            self.bodies[0].attack();
        }
        // Autopilot (recordings): hit back at whoever comes at the player.
        if self.auto && self.combat && !self.bodies.is_empty() && !self.bodies[0].attacking() && !self.bodies[0].out_cold() {
            let me = self.bodies[0].ch.pos;
            let foe = self.bodies.iter().skip(1).filter(|b| b.visible && b.hostile && !b.out_cold()).map(|b| b.ch.pos).find(|p| p.distance(me) < 1.4);
            if let Some(p) = foe {
                self.bodies[0].ch.yaw = yaw_to(me, p);
                self.bodies[0].attack();
            }
        }
        let player = self.bodies.first().map(|b| b.ch.pos);
        let now = self.t;
        let combat = self.combat;
        for (i, b) in self.bodies.iter_mut().enumerate().filter(|(_, b)| b.visible) {
            if combat {
                b.cool -= dt;
                if i > 0 {
                    b.block_t -= dt;
                    b.blocking = b.block_t > 0.0 && !b.out_cold();
                }
                if b.out_cold() {
                    b.ko += dt;
                    b.ch.react.hold();
                    if i > 0 && b.ko > KO_TIME {
                        b.revive(MAX_HP * 0.35);
                    }
                } else if now - b.hit_at > REGEN_AFTER {
                    b.hp = (b.hp + REGEN * dt).min(MAX_HP);
                }
            }
            b.ch.update(&w.rigs, &w.lib, dt);
            if b.blocking && !b.ch.react.down() {
                let f = b.ch.forward();
                let guard = b.ch.pos + Vec3::Y * 1.45 + f * 0.32;
                b.ch.reach(&w.rigs, true, guard + Vec3::new(f.z, 0.0, -f.x) * 0.08, 0.9);
                b.ch.reach(&w.rigs, false, guard - Vec3::new(f.z, 0.0, -f.x) * 0.08, 0.9);
            }
            // Bystanders turn their heads to the player walking close by.
            if i > 0 && let Some(p) = player {
                let near = 1.0 - atlas::math::smoothstep(2.0, 4.5, b.ch.pos.distance(p));
                b.ch.look_at(&w.rigs, p + Vec3::new(0.0, 1.6, 0.0), 0.7 * near, dt);
            }
            b.ch.update_cloth(e.renderer(), &w.rigs, dt);
        }
        self.aim_punches(w);
        self.strikes(w, sim, dt);
        self.voice_lines(e);
        for b in &self.bodies {
            if let Some(id) = b.agent {
                sim.sync(id, b.ch.pos, b.ch.yaw);
            }
        }
        let s = sim.suspicion_of(sim.player());
        self.suspicion += (s - self.suspicion) * (dt * 3.0).min(1.0);
        story.suspicion = s;
        self.camera(e, w, dt);
    }

    fn voice_lines(&mut self, e: &mut Engine) {
        for line in &mut self.lines {
            if !line.voiced && self.t >= line.start {
                line.voiced = true;
                crate::voice::trigger(e, self.index + 1, line.start, &line.text);
            }
        }
    }

    fn hear(&mut self, sim: &mut Sim) {
        let p = self.bodies.first().map_or(Vec3::ZERO, |b| b.ch.pos);
        for bark in sim.take_barks() {
            if bark.pos.distance(p) > 14.0 {
                continue;
            }
            let named = self.bodies.iter().find(|b| b.agent == Some(bark.speaker)).and_then(|b| b.name);
            let label = named.unwrap_or(bark.label);
            self.shout(label, bark.text, 2.6);
        }
    }

    fn control_player(&mut self, w: &World, dt: f32, fwd: f32, side: f32, run: bool, interact: bool) {
        if self.bodies.is_empty() {
            return;
        }
        // Interaction prompt.
        let near = self.nearest_spot();
        if interact && let Some(i) = near {
            self.used = Some(self.spots[i].id);
        }
        // Autopilot: walk to the next spot and use it.
        if self.auto && self.player_goal.is_none() && self.control && self.lines.iter().all(|l| l.start + l.dur < self.t + 0.5) {
            let target = self.auto_spot.and_then(|id| self.spots.iter().position(|s| s.id == id && s.on)).or_else(|| self.spots.iter().position(|s| s.on));
            if let Some(i) = target {
                let s = self.spots[i];
                let p = self.bodies[0].ch.pos;
                let d = Vec2::new(s.pos.x - p.x, s.pos.z - p.z);
                if d.length() < s.radius * 0.6 {
                    self.auto_wait += dt;
                    if self.auto_wait > 0.6 {
                        self.used = Some(s.id);
                        self.auto_wait = 0.0;
                    }
                } else {
                    let here = Vec2::new(p.x, p.z);
                    let next = self.bodies[0].route.next(&self.walls.nav, here, Vec2::new(s.pos.x, s.pos.z), dt, &|_| false);
                    let step = (next - here).normalize_or_zero() * WALK * dt;
                    self.move_player(w, step, dt, false);
                    self.cam_yaw += angle_diff(self.cam_yaw, self.bodies[0].ch.yaw) * (dt * 1.5).min(1.0);
                }
                return;
            }
        }
        if self.player_goal.is_some() || !self.control {
            return;
        }
        let cf = Vec3::new(self.cam_yaw.sin(), 0.0, self.cam_yaw.cos());
        let cr = Vec3::new(-self.cam_yaw.cos(), 0.0, self.cam_yaw.sin());
        let dir = cf * fwd + cr * side;
        let speed = if run { RUN } else { WALK };
        let step = Vec2::new(dir.x, dir.z).normalize_or_zero() * speed * dt;
        if step.length() > 0.0 {
            self.move_player(w, step, dt, run);
        } else {
            let b = &mut self.bodies[0];
            if !b.seated && !b.attacking() && !b.ch.react.down() {
                b.ch.play(b.idle, 0.3);
            }
        }
    }

    fn move_player(&mut self, w: &World, step: Vec2, dt: f32, run: bool) {
        let ground_out = self.ground_out.filter(|_| w.areas.outdoors(self.bodies[0].ch.pos));
        let b = &mut self.bodies[0];
        if b.seated || b.attacking() || b.ch.react.down() {
            return;
        }
        let step = if b.blocking { step * 0.35 } else { step };
        let run = run && !b.blocking;
        let p = b.ch.pos;
        let np = self.walls.collide(Vec2::new(p.x + step.x, p.z + step.y), RADIUS);
        b.ch.pos = Vec3::new(np.x, ground_out.unwrap_or(self.ground), np.y);
        let want = step.x.atan2(step.y);
        b.ch.yaw += angle_diff(b.ch.yaw, want) * (dt * 10.0).min(1.0);
        b.ch.play(if run { Clip::Lib(Motion::Jog) } else { walk_clip(w, b.ch.rig) }, 0.2);
    }

    fn nearest_spot(&self) -> Option<usize> {
        let p = self.bodies.first()?.ch.pos;
        self.spots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.on && Vec2::new(s.pos.x - p.x, s.pos.z - p.z).length() < s.radius)
            .min_by(|a, b| {
                let da = Vec2::new(a.1.pos.x - p.x, a.1.pos.z - p.z).length();
                let db = Vec2::new(b.1.pos.x - p.x, b.1.pos.z - p.z).length();
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
    }

    /// Moves and animates every body toward its goal. Walkers follow grid
    /// routes around walls and furniture; crowd bodies also keep clear of a
    /// dialogue shot's background ([`Play::hush`]).
    fn drive_bodies(&mut self, w: &World, dt: f32) {
        if let Some(g) = self.player_goal
            && let Some(b) = self.bodies.first_mut()
        {
            b.goal = g;
        }
        let positions: Vec<Vec3> = self.bodies.iter().map(|b| b.ch.pos).collect();
        let cold: Vec<bool> = self.bodies.iter().map(|b| b.out_cold() || !b.visible).collect();
        let combat = self.combat;
        let t_now = self.t;
        let ground_out = self.ground_out;
        let outdoors = |p: Vec2| w.areas.outdoors(Vec3::new(p.x, 0.0, p.y));
        let ground_of = |p: Vec2| match ground_out {
            Some(g) if outdoors(p) => g,
            _ => self.ground,
        };
        let walls = &self.walls;
        let hush = self.hush();
        let hushed = |p: Vec2| hush.is_some_and(|h| h.contains(p));
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if !b.visible {
                continue;
            }
            // Sliding into or out of a seat.
            if let Some(g) = &mut b.glide {
                g.t += dt / SEAT_GLIDE;
                let k = smooth(g.t);
                b.ch.pos = g.from.lerp(g.to, k);
                b.ch.yaw = g.yaw_from + angle_diff(g.yaw_from, g.yaw_to) * k;
                if g.t >= 1.0 {
                    b.glide = None;
                }
                continue;
            }
            if i == 0 && self.player_goal.is_none() {
                continue;
            }
            // Nobody to fight any more: stand down.
            if let Goal::Brawl(j) = b.goal
                && cold.get(j).copied().unwrap_or(true)
            {
                b.goal = Goal::Idle;
                b.run = false;
            }
            // Knocked down: lie there; mid-swing: finish it.
            if b.ch.react.down() || (b.attacking() && !matches!(b.goal, Goal::Brawl(_))) {
                continue;
            }
            let here = Vec2::new(b.ch.pos.x, b.ch.pos.z);
            // A crowd body in the shot's background holds still (seated
            // ones stay seated) until the dialogue ends; guards running to
            // a fight and brawlers carry on.
            let yields = b.crowd && !b.run && !matches!(b.goal, Goal::Brawl(_));
            if yields && hushed(here) {
                if !b.seated {
                    b.ch.play(b.idle, 0.4);
                }
                continue;
            }
            // Leaving a seat: slide back to its stand point.
            if b.seated && !matches!(b.goal, Goal::Sit(_)) {
                b.seated = false;
                b.seat = None;
                let to = match b.sat.take() {
                    Some(s) => Vec3::new(s.stand.x, 0.0, s.stand.z),
                    None => b.ch.pos - b.ch.forward() * 0.6,
                };
                let gy = ground_of(Vec2::new(to.x, to.z));
                b.glide = Some(Glide { from: b.ch.pos, to: Vec3::new(to.x, gy, to.z), yaw_from: b.ch.yaw, yaw_to: b.ch.yaw, t: 0.0 });
                b.ch.restart(b.idle, SEAT_GLIDE);
                continue;
            }
            let target = match b.goal {
                Goal::Go { pos, .. } => Some(pos),
                Goal::Sit(s) if !b.seated => Some(s.stand),
                Goal::Brawl(j) => {
                    let o = positions.get(j).copied().unwrap_or(b.ch.pos);
                    let away = Vec3::new(b.ch.pos.x - o.x, 0.0, b.ch.pos.z - o.z).normalize_or_zero();
                    Some(o + if away == Vec3::ZERO { Vec3::X * 0.7 } else { away * 0.7 })
                }
                _ => None,
            };
            if let Some(t) = target {
                let goal = Vec2::new(t.x, t.z);
                let len = goal.distance(here);
                if len > 0.15 {
                    let speed = if b.run { RUN } else { WALK };
                    // Brawlers circle each other at arm's length: no routing.
                    let next = if matches!(b.goal, Goal::Brawl(_)) {
                        goal
                    } else if yields {
                        b.route.next(&walls.nav, here, goal, dt, &hushed)
                    } else {
                        b.route.next(&walls.nav, here, goal, dt, &|_| false)
                    };
                    let d = next - here;
                    // As close as it gets (the target is inside furniture, or
                    // across the dialogue strip): stand there instead.
                    let stuck = d.length() < 0.02;
                    let step = d.normalize_or_zero() * (speed * dt).min(d.length());
                    let mut np = here + step;
                    // Crowd bodies and the player keep out of walls and
                    // furniture; story characters go where the script puts
                    // them (their routes already avoid obstacles).
                    if b.crowd || i == 0 {
                        np = walls.collide(np, RADIUS);
                    }
                    b.ch.pos = Vec3::new(np.x, ground_of(np), np.y);
                    if d.length_squared() > 1e-6 {
                        b.ch.yaw += angle_diff(b.ch.yaw, d.x.atan2(d.y)) * (dt * 8.0).min(1.0);
                    }
                    if !stuck {
                        b.ch.play(if b.run { Clip::Lib(Motion::Jog) } else { walk_clip(w, b.ch.rig) }, 0.25);
                        continue;
                    }
                }
            }
            match b.goal {
                Goal::Sit(s) => {
                    if !b.seated {
                        b.seated = true;
                        b.sat = Some(s);
                        b.glide = Some(Glide { from: b.ch.pos, to: seat_origin(w, b.ch.rig, s), yaw_from: b.ch.yaw, yaw_to: s.yaw, t: 0.0 });
                        b.ch.play(Clip::Lib(Motion::IdleSitting), SEAT_GLIDE);
                    }
                }
                Goal::Go { face, .. } => {
                    if let Some(f) = face {
                        b.ch.yaw += angle_diff(b.ch.yaw, f) * (dt * 5.0).min(1.0);
                    }
                    b.ch.play(b.idle, 0.35);
                }
                Goal::Look(at) => {
                    b.ch.yaw += angle_diff(b.ch.yaw, yaw_to(b.ch.pos, at)) * (dt * 5.0).min(1.0);
                    b.ch.play(b.idle, 0.35);
                }
                Goal::Brawl(j) => {
                    let o = positions.get(j).copied().unwrap_or(b.ch.pos);
                    b.ch.yaw += angle_diff(b.ch.yaw, yaw_to(b.ch.pos, o)) * (dt * 10.0).min(1.0);
                    // With health in play, fighters pace their swings (and
                    // keep their guard up between them now and then).
                    if !b.attacking() && (!combat || b.cool <= 0.0) && !b.blocking {
                        b.attack();
                        let r = ((t_now * 13.7 + i as f32 * 2.1).sin() * 0.5 + 0.5).fract();
                        b.cool = ATTACK_LEN + 0.25 + r * 0.9;
                    } else if combat && !b.attacking() && b.block_t < -1.5 && ((t_now * 3.1 + i as f32).sin()) > 0.97 {
                        b.block_t = 0.8;
                    }
                    if !b.attacking() && !b.blocking {
                        b.ch.play(b.idle, 0.3);
                    }
                }
                Goal::Act(c) => b.ch.play(c, 0.3),
                Goal::Idle => b.ch.play(b.idle, 0.35),
            }
        }
    }

    /// Throws each swinging arm at the opponent: the brawl target, or
    /// whoever is closest in front. Alternate punches go for the face.
    fn aim_punches(&mut self, w: &World) {
        let at: Vec<(Vec3, bool)> = self.bodies.iter().map(|b| (b.ch.pos, b.visible)).collect();
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if !b.visible || !b.attacking() || b.ch.react.down() {
                continue;
            }
            let fwd = b.ch.forward();
            let target = match b.goal {
                Goal::Brawl(j) if j != i => Some(j),
                _ => at
                    .iter()
                    .enumerate()
                    .filter(|&(j, &(p, vis))| {
                        let d = Vec3::new(p.x - b.ch.pos.x, 0.0, p.z - b.ch.pos.z);
                        j != i && vis && d.length() < 1.4 && d.normalize_or_zero().dot(fwd) > 0.5
                    })
                    .min_by(|x, y| x.1.0.distance(b.ch.pos).total_cmp(&y.1.0.distance(b.ch.pos)))
                    .map(|(j, _)| j),
            };
            let Some(j) = target else { continue };
            let height = if b.punches % 2 == 0 { 1.62 } else { 1.32 };
            let aim = at[j].0 + Vec3::Y * height;
            let phase = (b.attack_t / PUNCH_PEAK).min((ATTACK_LEN - b.attack_t) / (ATTACK_LEN - PUNCH_PEAK)).clamp(0.0, 1.0);
            let w8 = phase * phase * (3.0 - 2.0 * phase);
            let right = b.weapon != Weapon::Fist || b.punches % 2 == 1;
            b.ch.reach(&w.rigs, right, aim, w8);
        }
    }

    /// Resolves swings: every attacking body's strikers against every other
    /// body nearby (whoever is in the way gets hit, not only the target),
    /// then moves staggered bodies.
    fn strikes(&mut self, w: &World, sim: &mut Sim, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        for b in &mut self.bodies {
            b.attack_t += dt;
            b.hit_cool.retain_mut(|c| {
                c.1 -= dt;
                c.1 > 0.0
            });
        }
        let mut caps: Vec<Option<Vec<Capsule>>> = vec![None; self.bodies.len()];
        let mut hits: Vec<(usize, usize, usize, Impact)> = Vec::new();
        let mut points = Vec::new();
        for a in 0..self.bodies.len() {
            let b = &self.bodies[a];
            if !b.visible || !b.attacking() {
                continue;
            }
            b.ch.strikers(&w.rigs, b.weapon, &mut points);
            let prev = if b.strike_prev.len() == points.len() { b.strike_prev.clone() } else { points.clone() };
            let active = b.attack_t >= ATTACK_ACTIVE.0 && b.attack_t <= ATTACK_ACTIVE.1 && !b.ch.react.down();
            if active {
                let striker = b.weapon.striker();
                let swing = b.weapon.swing() * b.strength;
                'targets: for t in 0..self.bodies.len() {
                    let tb = &self.bodies[t];
                    if t == a || !tb.visible || tb.ch.pos.distance(b.ch.pos) > 2.2 || b.hit_cool.iter().any(|c| c.0 == t) {
                        continue;
                    }
                    let list = caps[t].get_or_insert_with(|| {
                        let mut v = Vec::new();
                        tb.ch.capsules(&w.rigs, &mut v);
                        v
                    });
                    for (k, &p) in points.iter().enumerate() {
                        for c in list.iter() {
                            let q = c.axis_point(p);
                            let d = p - q;
                            if d.length() >= c.radius + striker.radius {
                                continue;
                            }
                            // The animation's own hand speed, or the swing's
                            // committed speed, whichever is faster.
                            let anim = (p - prev[k]) / dt;
                            let dir = if anim.length() > 1.0 { anim.normalize_or_zero() } else { (q - (b.ch.pos + Vec3::Y * 1.3)).normalize_or_zero() };
                            let point = q + d.normalize_or_zero() * c.radius;
                            hits.push((a, t, c.part, Impact::new(striker, point, dir * anim.length().max(swing))));
                            continue 'targets;
                        }
                    }
                }
            }
            self.bodies[a].strike_prev = points.clone();
        }
        self.hits.clear();
        for (a, t, part, mut impact) in hits {
            // (`impact` is scaled down below when the target blocks.)
            self.bodies[a].hit_cool.push((t, HIT_COOLDOWN));
            // A raised guard facing the swing soaks most of it.
            let from = self.bodies[a].ch.pos - self.bodies[t].ch.pos;
            let blocked = self.combat && self.bodies[t].blocking && self.bodies[t].ch.forward().dot(Vec3::new(from.x, 0.0, from.z).normalize_or_zero()) > 0.2;
            if blocked {
                impact.momentum *= 0.3;
            }
            let momentum = impact.momentum;
            let down = self.bodies[t].ch.take_hit(&w.rigs, part, &impact);
            if self.combat {
                let tb = &mut self.bodies[t];
                let mut dmg = DAMAGE * momentum / 55.0 * if part == 0 { 1.5 } else { 1.0 };
                if blocked {
                    dmg *= 0.2;
                }
                if down {
                    dmg += FALL_DAMAGE;
                }
                tb.hp -= dmg;
                tb.hit_at = self.t;
                let ko = tb.hp <= 0.0 && !tb.out_cold();
                if ko {
                    tb.hp = 0.0;
                    tb.ko = 1e-3;
                    tb.ch.react.fell(-from);
                }
                self.hits.push((a, t, ko));
            }
            atlas::info!("hit: {a} -> {t} part {part}, {:.0} N·s{}", impact.momentum, if down { ", down" } else { "" });
            // The player throwing the first punch starts a fight in the sim
            // (the victim fights back, guards respond).
            if a == 0
                && let (Some(me), Some(them)) = (self.bodies[0].agent, self.bodies[t].agent)
                && sim.agent(them).is_some_and(|x| x.activity.act != Act::Fight)
            {
                sim.start_fight(me, them);
            }
        }
        // Stagger: slide where the hits pushed, keeping out of walls.
        for b in self.bodies.iter_mut().filter(|b| b.visible && !b.seated) {
            let push = b.ch.react.push;
            if push.length_squared() > 1e-6 {
                let p = b.ch.pos;
                let np = self.walls.collide(Vec2::new(p.x + push.x * dt, p.z + push.z * dt), RADIUS);
                b.ch.pos = Vec3::new(np.x, p.y, np.y);
            }
        }
    }

    /// Standing crowd bodies don't overlap each other (or the player).
    fn separate(&mut self) {
        const GAP: f32 = 0.6;
        let n = self.bodies.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let (a, b) = (&self.bodies[i], &self.bodies[j]);
                if !a.visible || !b.visible || a.seated || b.seated || !(a.crowd || b.crowd) {
                    continue;
                }
                let d = Vec2::new(b.ch.pos.x - a.ch.pos.x, b.ch.pos.z - a.ch.pos.z);
                let len = d.length();
                if len >= GAP {
                    continue;
                }
                let dir = if len > 1e-4 { d / len } else { Vec2::new(((i * 7 + j) as f32).sin(), ((i * 7 + j) as f32).cos()) };
                let push = dir * (GAP - len);
                // Only crowd bodies yield; the player and actors hold their place.
                let (ka, kb) = match (a.crowd, b.crowd) {
                    (true, true) => (0.5, 0.5),
                    (true, false) => (1.0, 0.0),
                    _ => (0.0, 1.0),
                };
                let pa = self.bodies[i].ch.pos;
                let pa = self.walls.collide(Vec2::new(pa.x - push.x * ka, pa.z - push.y * ka), RADIUS);
                self.bodies[i].ch.pos.x = pa.x;
                self.bodies[i].ch.pos.z = pa.y;
                let pb = self.bodies[j].ch.pos;
                let pb = self.walls.collide(Vec2::new(pb.x + push.x * kb, pb.z + push.y * kb), RADIUS);
                self.bodies[j].ch.pos.x = pb.x;
                self.bodies[j].ch.pos.z = pb.y;
            }
        }
    }

    // --- Crowd ------------------------------------------------------------------

    fn update_crowd(&mut self, r: &mut Renderer, w: &World, sim: &mut Sim, dt: f32) {
        let Some(cfg) = self.crowd.take() else { return };
        self.crowd_with(r, w, sim, dt, &cfg);
        self.crowd = Some(cfg);
    }

    fn crowd_with(&mut self, r: &mut Renderer, w: &World, sim: &mut Sim, dt: f32, cfg: &CrowdCfg) {
        self.crowd_timer -= dt;
        let player = self.bodies.first().map_or(Vec3::ZERO, |b| b.ch.pos);
        if self.crowd_timer <= 0.0 {
            self.crowd_timer = 0.3;
            // Bodies appear and vanish only where the camera doesn't look
            // (anywhere at the scene's start, to fill the room at once).
            let (eye, fwd) = (self.cam_eye, (self.cam_target - self.cam_eye).normalize_or_zero());
            let fresh = self.t < 1.0 || eye == Vec3::ZERO;
            let hidden = |p: Vec3| {
                let to = p + Vec3::Y - eye;
                let d = to.length();
                fresh || d >= VIEW_FAR || (d >= 1.5 && to.dot(fwd) <= d * VIEW_HALF_ANGLE.cos())
            };
            // Who may have a body: awake agents in these places.
            let mut inmates = Vec::new();
            let mut guards = Vec::new();
            for (id, a) in sim.agents.iter() {
                if a.pinned || a.role == Role::Player || !cfg.places.contains(&a.loc.place()) {
                    continue;
                }
                if matches!(a.activity.act, Act::Sleep | Act::OffDuty) {
                    continue;
                }
                let d = if self.vip.contains(&id) { -1.0 } else { a.pos.distance(player) };
                if a.is_guard() { guards.push((d, id)) } else { inmates.push((d, id)) }
            }
            inmates.sort_by(|a, b| a.0.total_cmp(&b.0));
            guards.sort_by(|a, b| a.0.total_cmp(&b.0));
            // Within the gathering caps (bodies are the costliest thing to
            // draw, and a crowd packed around the camera is all full-detail
            // meshes): first everyone who already has a body, so the set
            // doesn't churn as the player moves, then guards (there are
            // few), then the nearest inmates.
            let cap_guards = cfg.max_guards.min(GATHER_MAX);
            let cap_total = (cap_guards + cfg.max_inmates).min(GATHER_MAX);
            let embodied: Vec<AgentId> = self.bodies.iter().filter(|b| b.crowd).filter_map(|b| b.agent).collect();
            let mut want: Vec<AgentId> = Vec::new();
            let (mut n_guards, mut close) = (0, 0);
            for keep in [true, false] {
                for (is_guard, list) in [(true, &guards), (false, &inmates)] {
                    for &(d, id) in list.iter() {
                        if embodied.contains(&id) != keep || want.len() >= cap_total || (is_guard && n_guards >= cap_guards) {
                            continue;
                        }
                        if d < CLOSE_RADIUS {
                            if !keep && close >= CLOSE_MAX {
                                continue;
                            }
                            close += 1;
                        }
                        n_guards += is_guard as usize;
                        want.push(id);
                    }
                }
            }
            // Release bodies no longer wanted (or whose agent left), once out
            // of sight.
            for b in self.bodies.iter_mut().filter(|b| b.crowd && b.agent.is_some()) {
                let id = b.agent.expect("agent");
                if !want.contains(&id) && hidden(b.ch.pos) {
                    sim.release(id);
                    b.agent = None;
                    b.visible = false;
                    b.seat = None;
                    b.seated = false;
                    b.sat = None;
                    b.glide = None;
                }
            }
            let mut count = self.bodies.iter().filter(|b| b.crowd && b.agent.is_some()).count();
            for id in want {
                if count >= cap_total || self.bodies.iter().any(|b| b.agent == Some(id)) {
                    continue;
                }
                let a = sim.agent(id).expect("agent");
                let rig = if a.is_guard() { RIG_GUARD } else { RIG_INMATE };
                let mut pos = a.pos;
                pos.y = cfg.ground;
                let p = self.walls.collide(Vec2::new(pos.x, pos.z), RADIUS);
                pos = Vec3::new(p.x, cfg.ground, p.y);
                if !hidden(pos) {
                    continue;
                }
                count += 1;
                let seed = a.seed;
                let i = match self.bodies.iter().position(|b| b.crowd && b.agent.is_none() && b.ch.rig == rig) {
                    Some(i) => i,
                    None => {
                        let i = self.spawn(r, w, rig, pos, 0.0, None);
                        self.bodies[i].crowd = true;
                        i
                    }
                };
                let b = &mut self.bodies[i];
                b.agent = Some(id);
                b.visible = true;
                b.ch.pos = pos;
                b.ch.yaw = (seed % 628) as f32 / 100.0;
                b.idle = idle_clip(w, rig, seed);
                b.ch.restart(b.idle, 0.0);
                b.waypoint = seed as usize % cfg.patrol.len().max(1);
                b.goal = Goal::Idle;
                b.seated = false;
                b.sat = None;
                b.glide = None;
                b.route = Route::default();
                b.weapon = if rig == RIG_GUARD { Weapon::Baton } else { Weapon::Fist };
                b.ch.react = Default::default();
                b.hp = MAX_HP;
                b.ko = 0.0;
                b.held = false;
                b.hostile = false;
                b.looted = false;
                b.hit_at = -100.0;
                b.ch.tint = tint_of(seed);
                sim.embody(id);
            }
        }
        // Goals from what each agent is doing.
        let mut taken: Vec<bool> = vec![false; cfg.seats.len()];
        for &s in &cfg.reserved {
            if let Some(t) = taken.get_mut(s) {
                *t = true;
            }
        }
        for b in &self.bodies {
            if let Some(s) = b.seat {
                taken[s] = true;
            }
        }
        let index_of: Vec<(AgentId, usize)> = self.bodies.iter().enumerate().filter_map(|(i, b)| b.agent.map(|a| (a, i))).collect();
        let mut release = Vec::new();
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if !b.crowd || !b.visible || b.held {
                continue;
            }
            let (b_seat, b_waypoint, b_pos) = (b.seat, b.waypoint, b.ch.pos);
            let Some(id) = b.agent else { continue };
            let Some(a) = sim.agent(id) else { continue };
            let act = a.activity;
            let here = cfg.places.contains(&act.place);
            let spot_of = |place: PlaceId| {
                let s = sim.places.get(place).spot(a.seed);
                Vec3::new(s.x.clamp(cfg.bounds.0.x, cfg.bounds.1.x), cfg.ground, s.z.clamp(cfg.bounds.0.y, cfg.bounds.1.y))
            };
            let mut run = false;
            let goal = match act.act {
                Act::Eat if here => {
                    let seat = b_seat.or_else(|| {
                        let s = taken.iter().position(|t| !t)?;
                        taken[s] = true;
                        Some(s)
                    });
                    self.bodies[i].seat = seat;
                    match seat {
                        Some(s) => Goal::Sit(cfg.seats[s]),
                        None => Goal::Go { pos: spot_of(act.place), face: None },
                    }
                }
                Act::Watch => match act.at {
                    Some(at) => {
                        // Onlookers spread around what they watch: each
                        // keeps to its own side, at its own distance.
                        let side = (a.pos.z - at.z).atan2(a.pos.x - at.x) + ((a.seed % 7) as f32 - 3.0) * 0.22;
                        let ring = 2.0 + (a.seed % 3) as f32 * 0.6;
                        if a.is_guard() { Goal::Look(at) } else { Goal::Go { pos: Vec3::new(at.x + side.cos() * ring, cfg.ground, at.z + side.sin() * ring), face: Some(yaw_to(a.pos, at)) } }
                    }
                    None => Goal::Idle,
                },
                Act::Fight => match act.target.and_then(|t| index_of.iter().find(|x| x.0 == t)) {
                    Some(&(_, j)) => Goal::Brawl(j),
                    None => Goal::Act(Clip::Lib(Motion::Interact)),
                },
                Act::Respond => {
                    run = true;
                    let fighter = act.event.and_then(|e| sim.events.get(e)).and_then(|ev| ev.source).and_then(|f| index_of.iter().find(|x| x.0 == f)).map(|&(_, j)| self.bodies[j].ch.pos);
                    let at = fighter.or(act.at).unwrap_or(a.pos);
                    Goal::Go { pos: Vec3::new(at.x - 1.0, cfg.ground, at.z), face: Some(yaw_to(a.pos, at)) }
                }
                Act::Patrol if here && !cfg.patrol.is_empty() => {
                    let wp = cfg.patrol[b_waypoint % cfg.patrol.len()];
                    if Vec2::new(wp.x - b_pos.x, wp.z - b_pos.z).length() < 0.3 {
                        self.bodies[i].waypoint += 1;
                    }
                    Goal::Go { pos: wp, face: None }
                }
                Act::Escorted | Act::Sleep | Act::OffDuty => Goal::Go { pos: cfg.exit, face: None },
                _ if !here => Goal::Go { pos: cfg.exit, face: None },
                Act::Socialize => Goal::Go { pos: spot_of(act.place), face: None },
                _ => Goal::Go { pos: spot_of(act.place), face: None },
            };
            if matches!(goal, Goal::Go { pos, .. } if pos == cfg.exit) && Vec2::new(cfg.exit.x - b_pos.x, cfg.exit.z - b_pos.z).length() < 0.5 {
                release.push(i);
            }
            if !matches!(goal, Goal::Sit(_)) {
                self.bodies[i].seat = None;
            }
            let b = &mut self.bodies[i];
            b.goal = goal;
            b.run = run;
            b.idle = if act.act == Act::Socialize { Clip::Lib(Motion::IdleTalking) } else { idle_clip(w, b.ch.rig, a.seed) };
        }
        for i in release {
            let b = &mut self.bodies[i];
            if let Some(id) = b.agent.take() {
                sim.release(id);
            }
            b.visible = false;
            b.seat = None;
            b.seated = false;
            b.sat = None;
            b.glide = None;
        }
    }

    // --- Camera -------------------------------------------------------------------

    fn camera(&mut self, e: &mut Engine, w: &World, dt: f32) {
        let Some(p) = self.bodies.first().map(|b| b.ch.pos) else { return };
        if let Some(at) = self.look_at {
            let pivot = p + Vec3::new(0.0, 1.5, 0.0);
            let d = at - pivot;
            let want_yaw = d.x.atan2(d.z);
            let want_pitch = (-d.y).atan2(Vec2::new(d.x, d.z).length()).clamp(-0.6, 0.9);
            self.cam_yaw += angle_diff(self.cam_yaw, want_yaw) * (dt * 2.0).min(1.0);
            self.cam_pitch += (want_pitch - self.cam_pitch) * (dt * 2.0).min(1.0);
        }
        let (sy, cy) = self.cam_yaw.sin_cos();
        let (sp, cp) = self.cam_pitch.sin_cos();
        let f = Vec3::new(sy * cp, -sp, cy * cp);
        let right = Vec3::new(-cy, 0.0, sy);
        let seated = self.bodies[0].seated;
        let pivot = p + Vec3::new(0.0, if seated { 1.15 } else { 1.55 }, 0.0) + right * 0.35;
        let want_eye = pivot - f * 3.0;
        let k = self.walls.ray(Vec2::new(pivot.x, pivot.z), Vec2::new(want_eye.x, want_eye.z));
        let mut eye = pivot + (want_eye - pivot) * (k - 0.06).max(0.1);
        eye.y = eye.y.max(self.ground + 0.3);
        let target = pivot + f * 2.0;
        // Debug: PRISON_CAM="ex,ey,ez,tx,ty,tz" pins the camera (as in scene 1).
        let (eye, target) = match std::env::var("PRISON_CAM").ok().map(|v| v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>()) {
            Some(v) if v.len() == 6 => (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5])),
            _ => (eye, target),
        };
        if self.cam_eye == Vec3::ZERO {
            self.cam_eye = eye;
            self.cam_target = target;
        }
        let a = (dt * 12.0).min(1.0);
        self.cam_eye = self.cam_eye.lerp(eye, a);
        self.cam_target = self.cam_target.lerp(target, a);
        let fwd = (self.cam_target - self.cam_eye).normalize_or_zero();
        self.cam_fwd = fwd;
        e.audio().set_listener(Listener { position: DVec3::from_vec3(self.cam_eye), forward: fwd, up: Vec3::Y });
        let r = e.renderer();
        r.set_camera(Camera { position: DVec3::from_vec3(self.cam_eye), forward: fwd, fov_y: 62f32.to_radians(), near: 0.05 });
        let mut env = if self.night { night(w.level.sun_dir) } else { morning(w.level.sun_dir) };
        let focus = self.cam_eye + fwd * 6.0;
        env.shadow_center = Some(DVec3::from_vec3(focus));
        env.shadow_extent = 16.0;
        if w.areas.indoors(self.cam_eye) {
            env.fog_density *= 0.25;
        } else if w.areas.outdoors(self.cam_eye) && !self.night {
            // Full sun on pale asphalt and concrete: expose for it.
            env.exposure *= 0.72;
        }
        // Debug: PRISON_FOG=density overrides the haze (0 = none).
        if let Some(f) = std::env::var("PRISON_FOG").ok().and_then(|v| v.parse::<f32>().ok()) {
            env.fog_density = f;
        }
        r.set_environment(env);
    }

    pub fn draw(&mut self, e: &mut Engine, w: &World) {
        let r = e.renderer();
        r.draw_batch(&w.level.batch);
        r.draw_batch(&w.level.yard);
        r.draw_batch(&w.level.compound);
        r.draw_batch(&w.areas.batch);
        for &(mesh, mat) in &w.level.door {
            r.draw_mesh(mesh, mat, DVec3::ZERO, atlas::math::Mat4::from_translation(Vec3::new(crate::level::DOOR_X0, 0.0, crate::level::DOOR_Z)), atlas::render::DrawParams::default());
        }
        let dim = if self.night { 0.25 } else { 1.0 };
        for l in w.level.lights.iter().chain(&w.areas.lights) {
            let mut l = *l;
            l.color *= dim;
            r.add_light(l);
        }
        let eye = self.cam_eye;
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if !b.visible {
                continue;
            }
            if i == 0 && (eye - (b.ch.pos + Vec3::new(0.0, 1.0, 0.0))).length() < 0.5 {
                continue;
            }
            b.ch.draw(r, &w.rigs);
        }
    }

    pub fn draw_ui(&mut self, ui: &mut Ui<'_>) {
        let t = self.t;
        if self.hud && self.show_hud {
            if let Some(o) = &self.objective {
                ui.objective(&Objective { title: o.title, hint: o.hint, items: &o.items, alpha: smooth((t - 2.5) / 0.6) });
            }
            let near = if self.ask.is_none() && self.note.is_none() && self.control { self.nearest_spot() } else { None };
            self.prompt_alpha += (if near.is_some() { 1.0 } else { 0.0 } - self.prompt_alpha) * 0.25;
            if let Some(i) = near {
                ui.prompt("E", self.spots[i].label, self.prompt_alpha);
            }
            if self.show_suspicion {
                ui.meter(tr("hud.suspicion"), self.suspicion, 1.0);
            }
            let hint_alpha = smooth((t - 2.5) / 0.6) * if self.ask.is_some() { 0.0 } else { 1.0 };
            ui.key_hints(&[(tr("hud.move"), "W A S D"), (tr("hud.look"), tr("hud.mouse")), (tr("hud.interact"), "E"), (tr("hud.run"), "Shift")], hint_alpha * 0.8);
        }
        if self.combat && self.hud && self.show_hud {
            self.health_bars(ui);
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
        if let Some(a) = &self.ask {
            let options: Vec<&str> = a.options.iter().map(|o| &**o).collect();
            ui.choices(&a.prompt, &options, a.selected, smooth((t - a.opened) / 0.3));
        }
        if let Some(n) = self.note {
            ui.note(n, 1.0);
        }
        ui.fade(self.fade);
        // Opening card: time and title.
        let card = (1.0 - smooth((t - 2.2) / 0.8)).min(smooth(t / 0.4));
        if card > 0.0 && self.card {
            let f = ui.fonts;
            let al = (card * 255.0) as u8;
            ui.centered(f.bold, 430.0, 34.0, crate::hud::ACCENT.with_alpha(al), &self.time);
            ui.centered(f.bold, 480.0, 72.0, Color::WHITE.with_alpha(al), &self.title);
        }
        if self.done && self.done_t > 0.8 {
            let a = smooth((self.done_t - 0.8) / 0.8);
            let f = ui.fonts;
            let c = Color::WHITE.with_alpha((a * 255.0) as u8);
            ui.rect(0.0, 1080.0 * 0.70, ui.dw(), 130.0, Color::rgba(0, 0, 0, (a * 150.0) as u8));
            ui.centered(f.bold, 1080.0 * 0.70 + 22.0, 46.0, c, &trf("scene.complete", &[("n", &(self.index + 1)), ("title", &&*self.title)]));
            // Autoplay (and video mode) moves on by itself: no key hint.
            if !self.auto {
                ui.centered(f.medium, 1080.0 * 0.70 + 84.0, 24.0, crate::hud::ACCENT.with_alpha((a * 255.0) as u8), tr("scene.press_n"));
            }
        }
    }

    /// Where a world point lands on the UI (virtual 1080-high pixels), if
    /// in front of the camera.
    pub fn to_screen(&self, ui: &Ui<'_>, p: Vec3) -> Option<(f32, f32)> {
        let f = self.cam_fwd;
        let right = f.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(f);
        let d = p - self.cam_eye;
        let z = d.dot(f);
        if z < 0.2 {
            return None;
        }
        let th = (62f32.to_radians() * 0.5).tan();
        let aspect = ui.dw() / 1080.0;
        let (x, y) = (d.dot(right) / (z * th * aspect), d.dot(up) / (z * th));
        Some(((x * 0.5 + 0.5) * ui.dw(), (0.5 - y * 0.5) * 1080.0))
    }

    /// The player's health, and bars over whoever was hit lately.
    fn health_bars(&self, ui: &mut Ui<'_>) {
        let Some(me) = self.bodies.first() else { return };
        let show_me = me.hp < MAX_HP - 0.5 || self.t - me.hit_at < 8.0;
        if show_me {
            let (x, y, w) = (40.0, 1080.0 - 70.0, 360.0);
            ui.rect(x - 4.0, y - 4.0, w + 8.0, 26.0, Color::rgba(0, 0, 0, 170));
            let k = (me.hp / MAX_HP).clamp(0.0, 1.0);
            let c = if k > 0.5 { Color::rgba(90, 200, 110, 230) } else if k > 0.25 { Color::rgba(230, 180, 60, 230) } else { Color::rgba(220, 70, 60, 240) };
            ui.rect(x, y, w * k, 18.0, c);
            let f = ui.fonts;
            ui.text(f.bold, x, y - 34.0, 20.0, Color::WHITE, tr("hud.health"));
        }
        for b in self.bodies.iter().skip(1) {
            if !b.visible || !(b.hostile || self.t - b.hit_at < 8.0) {
                continue;
            }
            let Some((sx, sy)) = self.to_screen(ui, b.ch.pos + Vec3::Y * 2.05) else { continue };
            let dist = (b.ch.pos - self.cam_eye).length();
            if dist > 18.0 {
                continue;
            }
            let w = 90.0;
            ui.rect(sx - w * 0.5 - 2.0, sy - 2.0, w + 4.0, 11.0, Color::rgba(0, 0, 0, 160));
            let k = (b.hp / MAX_HP).clamp(0.0, 1.0);
            let c = if b.out_cold() { Color::rgba(120, 120, 120, 220) } else if b.hostile { Color::rgba(220, 70, 60, 230) } else { Color::rgba(230, 200, 90, 230) };
            ui.rect(sx - w * 0.5, sy, w * k.max(0.02), 7.0, c);
            if let Some(n) = b.name {
                let f = ui.fonts;
                ui.text(f.medium, sx - w * 0.5, sy - 26.0, 18.0, Color::WHITE, n);
            }
        }
    }

    /// Hands every body's agent back to the sim (before `dispose`, when the
    /// sim lives on).
    pub fn release_all(&self, sim: &mut Sim) {
        for b in self.bodies.iter().skip(1) {
            if let Some(id) = b.agent {
                sim.pin(id, false);
                sim.release(id);
            }
        }
    }

    pub fn dispose(self, r: &mut Renderer) {
        for b in self.bodies {
            b.ch.dispose(r);
        }
    }

    pub fn auto_done_wait(&self) -> f32 {
        if self.busy() { 0.0 } else { self.done_t }
    }
}

/// Skin tone variety for crowd bodies (they all wear the hero's body).
pub fn tint_of(seed: u32) -> [f32; 4] {
    let k = (seed.wrapping_mul(2654435761) >> 24) as f32 / 255.0;
    let tones = [[1.0, 1.0, 1.0], [0.62, 0.5, 0.42], [0.82, 0.72, 0.62], [0.42, 0.33, 0.27], [1.08, 1.0, 0.94]];
    let t = tones[(k * tones.len() as f32) as usize % tones.len()];
    [t[0], t[1], t[2], 1.0]
}

pub fn walk_clip(w: &World, rig: usize) -> Clip {
    if rig == RIG_GUARD {
        w.rigs[RIG_GUARD].own_clip("Walking").map_or(Clip::Lib(Motion::WalkFormal), Clip::Own)
    } else {
        Clip::Lib(Motion::Walk)
    }
}

pub fn idle_clip(w: &World, rig: usize, seed: u32) -> Clip {
    if rig == RIG_GUARD {
        return w.rigs[RIG_GUARD].own_clip("Idle").map_or(Clip::Lib(Motion::IdleRelaxed), Clip::Own);
    }
    match seed % 3 {
        0 => Clip::Lib(Motion::IdleArmsFolded),
        _ => Clip::Lib(Motion::IdleRelaxed),
    }
}

/// Feet origin for a body sitting on `seat`.
pub fn seat_origin(w: &World, rig: usize, seat: Seat) -> Vec3 {
    let offset = if rig == RIG_PLAYER { w.seat_offset } else { w.inmate_offset };
    World::seat_from_offset(seat.hips, seat.yaw, offset)
}

/// Lights-out: moonlight and the block's dimmed lamps.
pub fn night(sun_dir: Vec3) -> Environment {
    let mut e = morning(sun_dir);
    e.sun_color = Vec3::new(0.35, 0.45, 0.8) * 0.6;
    e.sky_zenith = Vec3::new(0.01, 0.015, 0.04);
    e.sky_horizon = Vec3::new(0.03, 0.04, 0.08);
    e.ambient_sky = Vec3::new(0.05, 0.06, 0.1);
    e.ambient_ground = Vec3::new(0.03, 0.03, 0.04);
    e.irradiance = None;
    e.fog_color = Vec3::new(0.02, 0.025, 0.05);
    e.exposure = 2.2;
    e
}
