//! The campaign: free roam through Harrow Ridge on the prison clock, day
//! after day, until one of the endings (story/).
//!
//! By day Cal walks one world: Cell Block 9, the main corridor and the mess
//! hall, the laundry, the yard, and past the crash gate the rest of the
//! corridor and the Blender-built facilities off it (workshop, infirmary,
//! chapel, library, visiting room, the control center). Doorways open and
//! lock on the timetable; barred gates buzz him through. The staff stand in
//! their rooms; fights are real (health, knockouts, guards who come running).
//! At 21:00 he is locked in his cell and the night is a menu of actions
//! that take time. Content lives in plain-function modules (`night`,
//! `talk`, `places`, `escape`, `director`) on top of `state` and `flow`;
//! this module is the glue to the 3D gameplay in `scenes::play`.

pub mod director;
pub mod escape;
pub mod fight;
pub mod flow;
pub mod night;
pub mod places;
pub mod rules;
pub mod state;
pub mod talk;

use std::borrow::Cow;
use std::f32::consts::{FRAC_PI_2, PI};

use atlas::i18n::{tr, trf};
use atlas::math::{Vec2, Vec3};
use atlas::render::Color;
use atlas::{Engine, Key};

use crate::hud::{ACCENT, DIM, PANEL, Ui};
use crate::level::{DOOR_Z, PITCH};
use crate::level::Aabb;
use crate::scenes::play::{CrowdCfg, Goal, MAX_HP, Play, Spot, yaw_to};
use crate::scenes::wakeup::{RIG_GUARD, RIG_INMATE, World};
use crate::scenes::{Cast, cast, head};
use crate::sim::Sim;
use crate::sim::agent::Role;
use crate::sim::clock::{Clock, DAY, hm};
use crate::sim::memory::{Fact, FactKind};
use crate::sim::places::Layout;
use crate::sim::schedule::Shift;
use crate::sim::store::AgentId;
use crate::story::Story;
use flow::{Beat, Cmd, Ctx, Step};
use rules::{Facility, Period, Zone};
use state::{Ending, State};
use talk::Npc;

/// World seconds per real second while roaming (1 game hour = 3 real
/// minutes). `PRISON_RATE` overrides it.
const RATE: f64 = 20.0;
/// Holding T runs the clock this much faster.
const FAST: f64 = 10.0;

// Interaction spot ids. Gates (Cal is buzzed through to the other side).
const G_BLOCK_OUT: u32 = 100;
const G_BLOCK_IN: u32 = 101;
const G_YARD_OUT: u32 = 102;
const G_YARD_IN: u32 = 103;
const G_LAUNDRY_OUT: u32 = 104;
const G_LAUNDRY_IN: u32 = 105;
const G_NORTH: u32 = 106;
const G_SOUTH: u32 = 107;
// Rooms (the staff, or the room itself).
const F_SHOWERS: u32 = 110;
const F_KITCHEN: u32 = 111;
const F_WORKSHOP: u32 = 112;
const F_LIBRARY: u32 = 113;
const F_CHAPEL: u32 = 114;
const F_INFIRMARY: u32 = 115;
const F_VISITATION: u32 = 116;
const F_ADMIN: u32 = 117;
const S_BUNK: u32 = 200;
const S_WORK: u32 = 201;
const S_CART: u32 = 202;
const S_COUNTER: u32 = 203;
const S_DUMP: u32 = 204;
const S_LOOT: u32 = 205;
const TALK: u32 = 1000;

/// Where a knocked-out Cal comes to: a cot in the infirmary.
const COT: Vec3 = Vec3::new(-4.0, 0.0, 187.0);

/// Cal's cell (block 9, cell 01), inside the bars.
fn in_cell(p: Vec3) -> bool {
    p.x > 0.05 && p.x < PITCH - 0.15 && p.z < DOOR_Z + 0.25 && p.z > -4.0
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Roam,
    Night,
    /// The ending card (seconds shown).
    Ending(Ending, f32),
}

/// Something that waits for the current lines and choices to finish, then
/// fades out and rebuilds the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
enum After {
    /// Into `zone` at its door from `from` (None: the zone's start).
    Enter(Zone, Option<Zone>),
    /// Same zone, same spot, later (a time skip).
    Refresh,
    /// Somewhere in particular (coming to in the infirmary).
    At(Vec3, f32),
    /// 06:00 in the cell (after sleep or the hole).
    Morning { hole: bool },
    /// 21:00: locked in.
    LockIn,
    End(Ending),
}

pub struct Campaign {
    pub play: Play,
    pub zone: Zone,
    pub s: State,
    mode: Mode,
    story: Story,
    /// Choice to open once the queued lines are shown.
    pending: Option<flow::Choice>,
    /// Steps of the open choice.
    steps: Vec<Step>,
    after: Option<After>,
    named: Vec<(AgentId, Npc)>,
    /// Body being talked to (the camera turns to it).
    talking: Option<usize>,
    period: Period,
    warned: [bool; 3],
    /// Game seconds spent where Cal shouldn't be.
    astray: f64,
    journal: bool,
    rate: f64,
    /// Fresh stage: run zone beats once the fade-in is under way.
    arrived: bool,
    /// The room Cal is in (its arrival event runs once per visit).
    facility: Option<Facility>,
    /// Which doors stand open (bit per facility door rule), and the
    /// bodies of the staff and named characters placed for this period.
    doors: u32,
    actors: Vec<usize>,
    staff: Vec<(u32, usize)>,
    brawl: Option<Brawl>,
    /// A fight content asked for, started once its lines are shown.
    pending_fight: Option<(u8, Step, Step)>,
    pub quit: bool,
}

/// A fight Cal is in.
struct Brawl {
    /// He threw the first punch (the guards' view of it).
    mine: bool,
    foes: Vec<usize>,
    /// Content's fight: what runs when he wins or loses.
    script: Option<(Step, Step)>,
    t: f32,
    guards: bool,
    /// Seconds out of the responding guards' reach.
    clear: f32,
}

impl Campaign {
    /// A new campaign (after the prologue, or straight in) at day 2, 06:00.
    pub fn new(e: &mut Engine, w: &World, sim: &mut Sim, s: State) -> Self {
        *sim = Sim::prison(&Layout::prison(), 9, Clock { now: s.now, rate: 0.0 });
        let rate = std::env::var("PRISON_RATE").ok().and_then(|v| v.parse().ok()).unwrap_or(RATE);
        let mut c = Self {
            play: Play::new(99, "", "", w),
            zone: Zone::Block,
            s,
            mode: Mode::Roam,
            story: Story::default(),
            pending: None,
            steps: Vec::new(),
            after: None,
            named: Vec::new(),
            talking: None,
            period: Period::Night,
            warned: [false; 3],
            astray: 0.0,
            // Debug: PRISON_JOURNAL opens the journal (stills).
            journal: std::env::var("PRISON_JOURNAL").is_ok(),
            rate,
            arrived: false,
            facility: None,
            doors: 0,
            actors: Vec::new(),
            staff: Vec::new(),
            brawl: None,
            pending_fight: None,
            quit: false,
        };
        // The guards remember the heat Cal had when the game was saved.
        let heat = c.s.get("sus") as f32 / 100.0;
        if heat > 0.0 {
            let p = sim.player();
            let guards: Vec<AgentId> = sim.agents.iter().filter(|(_, a)| a.is_guard()).map(|(id, _)| id).collect();
            for g in guards {
                sim.remember(g, Fact::new(p, FactKind::Disobeyed, heat));
            }
        }
        if let Some(end) = c.s.ending {
            c.mode = Mode::Ending(end, 0.0);
        }
        let tod = c.s.tod();
        if Period::at(tod) == Period::Night {
            c.build_night(e, w, sim);
        } else {
            // Debug: PRISON_CAMPAIGN_POS="x,z,yaw" starts Cal there.
            let at = std::env::var("PRISON_CAMPAIGN_POS").ok().map(|v| v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>());
            match at {
                Some(v) if v.len() >= 2 => c.build_at(e, w, sim, Vec3::new(v[0], 0.0, v[1]), v.get(2).copied().unwrap_or(0.0)),
                _ => c.build(e, w, sim, Zone::Block, None),
            }
            c.run(sim, director::morning);
            c.save(e, sim);
            // Debug: PRISON_FIGHT=n sends n men at Cal.
            if let Some(n) = std::env::var("PRISON_FIGHT").ok().and_then(|v| v.parse::<u8>().ok()) {
                c.pending_fight = Some((n, fight::won, fight::lost_them));
            }
        }
        c
    }

    /// The prologue's choices carried into the campaign.
    pub fn from_story(st: &Story) -> State {
        let mut s = State::new(0x5eed ^ (st.trust as u32 * 31) ^ st.studied as u32);
        s.set("trust.walter", st.trust);
        s.set("sus", (st.suspicion * 100.0) as i32);
        s.set("studied", st.studied as i32);
        if st.in_on_it == Some(true) {
            s.flag("in_on_it");
        }
        if st.knows_service_door {
            s.flag("knows.service_door");
        }
        if st.package == crate::story::Package::Confiscated {
            s.add("threat", 5);
        }
        s
    }

    pub fn save_path(e: &Engine) -> std::path::PathBuf {
        e.data_dir().map_or_else(|| "campaign.sav".into(), |d| d.join("campaign.sav"))
    }

    pub fn load(e: &Engine) -> Option<State> {
        State::load(&std::fs::read_to_string(Self::save_path(e)).ok()?)
    }

    fn save(&mut self, e: &Engine, sim: &Sim) {
        self.s.set("sus", (self.heat(sim) * 100.0) as i32);
        let path = Self::save_path(e);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(&path, self.s.save()) {
            Ok(()) => atlas::info!("campaign saved: {}", path.display()),
            Err(err) => atlas::warn!("campaign save {}: {err}", path.display()),
        }
    }

    /// How hot Cal is with the guards (0..1): the lasting heat of the
    /// campaign, or the moment's suspicion, whichever is higher.
    fn heat(&self, sim: &Sim) -> f32 {
        (self.s.get("sus") as f32 / 100.0).max(sim.suspicion_of(sim.player()))
    }

    // --- Stages -----------------------------------------------------------------

    fn card(&self) -> (String, String) {
        let day = trf("c.hud.day", &[("n", &self.s.day()), ("weekday", &tr(&format!("c.weekday.{}", self.s.weekday())))]);
        (format!("{}  ·  {}", day, night::clock(self.s.now)), tr(self.zone.key()).to_owned())
    }

    /// Builds the day's stage: the whole walkable prison, with Cal at the
    /// start of `zone` (or where `from` leads in).
    fn build(&mut self, e: &mut Engine, w: &World, sim: &mut Sim, zone: Zone, from: Option<Zone>) {
        let y = &w.areas.yard;
        let (pos, yaw) = match (zone, from) {
            (Zone::Block, Some(_)) => (Vec3::new(13.4, 0.0, 5.0), -FRAC_PI_2),
            (Zone::Block, None) => (Vec3::new(1.25, 0.0, -1.2), 0.0),
            (Zone::Main, Some(Zone::Yard)) => (Vec3::new(18.6, 0.0, -0.8), 0.0),
            (Zone::Main, Some(Zone::Laundry)) => (Vec3::new(20.8, 0.0, 18.0), -FRAC_PI_2),
            (Zone::Main, _) => (Vec3::new(16.7, 0.0, 5.0), FRAC_PI_2),
            (Zone::Laundry, _) => (Vec3::new(23.3, 0.0, 18.0), FRAC_PI_2),
            (Zone::Yard, _) => (y.start, PI),
            (Zone::Compound, _) => (Vec3::new(18.6, 0.0, 36.4), 0.0),
        };
        self.build_at(e, w, sim, pos, yaw);
    }

    fn build_at(&mut self, e: &mut Engine, w: &World, sim: &mut Sim, pos: Vec3, yaw: f32) {
        let old = std::mem::replace(&mut self.play, Play::new(99, "", "", w));
        old.release_all(sim);
        old.dispose(e.renderer());
        if self.s.now > sim.clock.now + 1.0 {
            sim.jump(self.s.now);
        }
        sim.clock.rate = self.rate;
        let zone = zone_at(w, pos);
        self.zone = zone;
        self.mode = if let Mode::Ending(..) = self.mode { self.mode } else { Mode::Roam };
        self.talking = None;
        self.astray = 0.0;
        self.brawl = None;
        self.actors.clear();
        self.staff.clear();
        let (time, title) = self.card();
        let mut p = Play::new(99, time, title, w);
        // The autopilot is for the demo's recordings; here only on request.
        p.auto = std::env::var("PRISON_AUTO").is_ok();
        p.combat = true;
        let tod = self.s.tod();
        p.night = !(hm(6, 0)..hm(20, 0)).contains(&tod);
        let y = &w.areas.yard;
        let m = &w.areas.mess;
        let l = &w.areas.laundry;
        p.ground = 0.0;
        p.ground_out = Some(y.ground);
        let pos = Vec3::new(pos.x, p.ground_at(w, pos), pos.z);
        p.spawn_player(e.renderer(), w, sim, pos, yaw);
        // Who's who: the named characters among the simulated population.
        self.named = self.cast(sim);
        p.crowd = Some(self.crowd_for(zone, sim, w));
        // Places to use.
        p.spots.push(spot(S_BUNK, Vec3::new(1.3, 0.0, -2.4), 1.1, "c.spot.bunk"));
        p.spots.push(spot(S_WORK, Vec3::new(27.0, 0.0, 25.0), 1.4, "c.spot.work"));
        p.spots.push(spot(S_CART, l.cart + Vec3::new(0.0, 0.0, 1.0), 1.3, "c.spot.cart"));
        p.spots.push(spot(S_COUNTER, m.counter - Vec3::new(1.0, 0.0, 0.0), 1.6, "c.spot.counter"));
        p.spots.push(spot(S_DUMP, Vec3::new(-24.0, y.ground, -20.3), 1.6, "c.spot.dump"));
        for g in gates(w) {
            p.spots.push(spot(g.id, g.at, 1.4, g.label));
        }
        for (id, _, at, _, key) in STAFF {
            p.spots.push(spot(id, at, 1.7, key));
        }
        p.spots.push(Spot { id: S_LOOT, pos: Vec3::ZERO, radius: 1.8, label: tr("c.spot.loot"), on: false });
        for (i, &n) in Npc::ALL.iter().enumerate() {
            p.spots.push(Spot { id: TALK + i as u32, pos: Vec3::ZERO, radius: 1.7, label: tr(&format!("c.talk.to.{}", npc_key(n))), on: false });
        }
        self.play = p;
        self.doors = door_bits(&self.s);
        self.play.set_walls(walls(w, self.doors));
        self.place_actors(e, w, sim);
        self.facility = facility_at(pos);
        self.period = Period::at(tod);
        self.arrived = true;
    }

    /// The crowd around Cal in `zone`.
    fn crowd_for(&self, zone: Zone, sim: &Sim, w: &World) -> CrowdCfg {
        let y = &w.areas.yard;
        let m = &w.areas.mess;
        let l = &w.areas.laundry;
        let block = sim.places.halls.len() - 1;
        match zone {
            Zone::Block => {
                let mut places = vec![sim.places.halls[block]];
                places.extend(sim.places.cells[block].iter().copied().filter(|&c| sim.places.get(c).center.y < 1.0));
                CrowdCfg {
                    places,
                    max_inmates: 8,
                    max_guards: 1,
                    seats: Vec::new(),
                    reserved: Vec::new(),
                    exit: Vec3::new(14.6, 0.0, 5.0),
                    patrol: vec![Vec3::new(-10.0, 0.0, 5.0), Vec3::new(10.0, 0.0, 5.0)],
                    ground: 0.0,
                    bounds: (Vec2::new(-14.0, 1.0), Vec2::new(14.0, 9.0)),
                }
            }
            Zone::Main => CrowdCfg {
                places: vec![sim.places.mess, sim.places.corridor, sim.places.showers],
                max_inmates: 18,
                max_guards: 3,
                seats: m.seats.clone(),
                reserved: Vec::new(),
                exit: m.exit,
                patrol: m.patrol.clone(),
                ground: 0.0,
                bounds: (Vec2::new(6.5, -1.3), Vec2::new(45.0, 34.0)),
            },
            Zone::Laundry => CrowdCfg {
                places: vec![sim.places.laundry],
                max_inmates: 8,
                max_guards: 1,
                seats: Vec::new(),
                reserved: Vec::new(),
                exit: l.exit,
                patrol: l.patrol.clone(),
                ground: 0.0,
                bounds: (Vec2::new(23.0, 21.0), Vec2::new(36.5, 31.5)),
            },
            Zone::Yard => CrowdCfg {
                places: vec![sim.places.yard],
                max_inmates: 16,
                max_guards: 3,
                seats: Vec::new(),
                reserved: Vec::new(),
                exit: y.exit,
                patrol: y.patrol.clone(),
                ground: y.ground,
                bounds: (Vec2::new(-30.0, -20.5), Vec2::new(30.0, -5.0)),
            },
            Zone::Compound => {
                let mut places: Vec<_> = sim.places.spine.iter().skip(1).copied().collect();
                places.extend([sim.places.workshop, sim.places.infirmary]);
                CrowdCfg {
                    places,
                    max_inmates: 14,
                    max_guards: 3,
                    seats: Vec::new(),
                    reserved: Vec::new(),
                    exit: Vec3::new(18.6, 0.0, 36.8),
                    patrol: vec![Vec3::new(18.0, 0.0, 40.0), Vec3::new(18.0, 0.0, 120.0), Vec3::new(19.2, 0.0, 198.0), Vec3::new(19.2, 0.0, 120.0)],
                    ground: 0.0,
                    bounds: (Vec2::new(-52.0, 35.5), Vec2::new(96.0, 216.0)),
                }
            }
        }
    }

    /// The staff in their rooms and the named characters where they spend
    /// this part of the day (again when the doors change).
    fn place_actors(&mut self, e: &mut Engine, w: &World, sim: &mut Sim) {
        let p = &mut self.play;
        for &i in &self.actors {
            let b = &mut p.bodies[i];
            if let Some(id) = b.agent.take() {
                sim.pin(id, false);
                sim.release(id);
            }
            b.visible = false;
        }
        self.actors.clear();
        self.staff.clear();
        let tod = self.s.tod();
        let y = &w.areas.yard;
        let hidden = |n: Npc, s: &State| match n {
            Npc::Walter => s.has("walter.hole"),
            Npc::Lenny => s.has("lenny.gone"),
            _ => false,
        };
        let named = |n: Npc| self.named.iter().find(|x| x.1 == n).map(|x| x.0);
        // Walter on his bench, Pike at the weight pile (yard hours).
        if Zone::Yard.open(tod) {
            if let Some(id) = named(Npc::Walter)
                && !hidden(Npc::Walter, &self.s)
            {
                let i = p.spawn_actor(e.renderer(), w, sim, RIG_INMATE, id, tr("speaker.walter"), y.bench.stand, y.bench.yaw);
                p.sit_now(w, i, y.bench);
                self.actors.push(i);
            }
            if let Some(id) = named(Npc::Pike) {
                let i = p.spawn_actor(e.renderer(), w, sim, RIG_INMATE, id, tr("speaker.pike"), Vec3::new(-7.0, y.ground, -13.3), 0.0);
                self.actors.push(i);
            }
        }
        // Choate stands his post in the corridor by day.
        if Period::at(tod) != Period::Night
            && let Some(id) = named(Npc::Choate)
        {
            let i = p.spawn_actor(e.renderer(), w, sim, RIG_GUARD, id, tr("speaker.choate"), Vec3::new(20.6, 0.0, 12.0), -FRAC_PI_2);
            self.actors.push(i);
        }
        // Named characters away (the hole, the infirmary) aren't drawn.
        for &(id, n) in &self.named {
            if hidden(n, &self.s) {
                sim.pin(id, true);
            }
        }
        p.vip = self.named.iter().filter(|(_, n)| !hidden(*n, &self.s)).map(|n| n.0).collect();
        // The staff, while their rooms are open.
        for (id, f, _, body, _) in STAFF {
            let open = f.open(tod) && match id {
                F_VISITATION => visitor_due(&self.s),
                _ => true,
            };
            if let Some(s) = p.spot(id) {
                s.on = open || id == F_ADMIN;
            }
            if let Some((pos, yaw, rig, who)) = body
                && (open || id == F_ADMIN)
            {
                let i = p.spawn(e.renderer(), w, rig, pos, yaw, None);
                p.bodies[i].name = Some(tr(who));
                p.bodies[i].ch.tint = crate::scenes::play::tint_of(id * 7919);
                self.actors.push(i);
                self.staff.push((id, i));
            }
        }
        // Readers in the library, the faithful in the chapel.
        if Facility::Library.open(tod) {
            for (k, at) in [Vec3::new(-18.9, 0.0, 188.05), Vec3::new(-14.9, 0.0, 191.05), Vec3::new(-16.9, 0.0, 192.95)].into_iter().enumerate() {
                let seat = crate::areas::Seat { hips: at + Vec3::new(0.0, 0.5, 0.0), yaw: if k == 2 { PI } else { 0.0 }, stand: at - Vec3::new(0.0, 0.0, if k == 2 { -0.5 } else { 0.5 }) };
                let i = p.spawn(e.renderer(), w, RIG_INMATE, seat.stand, seat.yaw, None);
                p.sit_now(w, i, seat);
                p.bodies[i].ch.tint = crate::scenes::play::tint_of(k as u32 * 31 + 5);
                self.actors.push(i);
            }
        }
        if Facility::Chapel.open(tod) {
            for (k, at) in [Vec3::new(-28.4, 0.0, 184.85), Vec3::new(-24.0, 0.0, 186.0), Vec3::new(-23.4, 0.0, 189.45)].into_iter().enumerate() {
                let seat = crate::areas::Seat { hips: at + Vec3::new(0.0, 0.5, 0.0), yaw: PI, stand: at - Vec3::new(0.0, 0.0, 0.55) };
                let i = p.spawn(e.renderer(), w, RIG_INMATE, seat.stand, seat.yaw, None);
                p.sit_now(w, i, seat);
                p.bodies[i].ch.tint = crate::scenes::play::tint_of(k as u32 * 17 + 3);
                self.actors.push(i);
            }
        }
    }

    /// The night stage: Cal in his cell, the menu.
    fn build_night(&mut self, e: &mut Engine, w: &World, sim: &mut Sim) {
        let old = std::mem::replace(&mut self.play, Play::new(99, "", "", w));
        old.release_all(sim);
        old.dispose(e.renderer());
        if self.s.now > sim.clock.now + 1.0 {
            sim.jump(self.s.now);
        }
        sim.clock.rate = 0.0;
        self.zone = Zone::Block;
        self.mode = Mode::Night;
        self.talking = None;
        let mut p = Play::new(99, night::clock(self.s.now), tr("c.night.title"), w);
        p.auto = std::env::var("PRISON_AUTO").is_ok();
        p.night = true;
        p.card = false;
        p.control = false;
        p.spawn_player(e.renderer(), w, sim, Vec3::new(1.3, 0.0, -1.0), PI);
        p.cam_yaw = 0.0;
        p.cam_pitch = 0.35;
        self.play = p;
        self.named = self.cast(sim);
        self.arrived = false;
        self.run(sim, night::menu);
    }

    /// Names the story's characters in the sim and returns them.
    fn cast(&self, sim: &mut Sim) -> Vec<(AgentId, Npc)> {
        let block = sim.places.halls.len();
        let inmate_in = |sim: &Sim, b: usize, k: f32| -> Option<AgentId> {
            let ox = if b == block { 0.0 } else { return None };
            let cell = sim.places.locate(Vec3::new(ox + k * PITCH, 0.0, -2.0))?;
            sim.agents.iter().find(|(_, a)| a.role == Role::Inmate { block: b as u8, cell }).map(|(id, _)| id)
        };
        let mut out = vec![(cast(sim, Cast::Walter), Npc::Walter), (cast(sim, Cast::Moran), Npc::Moran), (cast(sim, Cast::Lenny), Npc::Lenny), (cast(sim, Cast::Jarrell), Npc::Jarrell)];
        if let Some(id) = inmate_in(sim, block, -1.0) {
            sim.rename(id, tr("speaker.eli"));
            out.push((id, Npc::Eli));
        }
        // Pike: an inmate from another block (Red Hand runs the yard).
        let pike = sim.agents.iter().find(|(_, a)| matches!(a.role, Role::Inmate { block: b, .. } if b as usize == block - 1)).map(|(id, _)| id);
        if let Some(id) = pike {
            sim.rename(id, tr("speaker.pike"));
            out.push((id, Npc::Pike));
        }
        let choate = sim.guards_at(sim.places.corridor, Shift::Day).next();
        if let Some(id) = choate {
            sim.rename(id, tr("speaker.choate"));
            out.push((id, Npc::Choate));
        }
        out
    }

    // --- Content ------------------------------------------------------------------

    /// Runs a content step and puts what it produced on screen.
    fn run(&mut self, sim: &mut Sim, step: Step) {
        let heat = self.heat(sim);
        let mut c = Ctx::new(&mut self.s, heat);
        step(&mut c);
        let Ctx { beats, choice, cmds, .. } = c;
        for b in beats {
            match b {
                Beat::Say(who, text) => self.play.say(who.speaker(), text, 2.6),
                Beat::Think(text) => self.play.think(text, 2.6),
                Beat::Note(text) => {
                    self.play.note = Some(match text {
                        Cow::Borrowed(s) => s,
                        Cow::Owned(s) => Box::leak(s.into_boxed_str()),
                    })
                }
            }
        }
        if let Some(ch) = choice {
            self.pending = Some(ch);
        }
        for cmd in cmds {
            self.apply(sim, cmd);
        }
    }

    fn apply(&mut self, sim: &mut Sim, cmd: Cmd) {
        match cmd {
            Cmd::SkipTo(t) => {
                if self.mode == Mode::Night {
                    sim.clock.now = sim.clock.now.max(t);
                } else if t - sim.clock.now > 600.0 {
                    self.after.get_or_insert(After::Refresh);
                } else {
                    sim.clock.now = sim.clock.now.max(t);
                }
            }
            Cmd::Morning => self.after = Some(After::Morning { hole: false }),
            Cmd::Hole(days) => {
                self.s.now = (self.s.day() + days) as f64 * DAY + hm(6, 0);
                self.s.set("sus", 30);
                self.play.think(trf("c.hole.days", &[("n", &days)]), 3.0);
                self.after = Some(After::Morning { hole: true });
            }
            Cmd::End(e) => {
                self.s.ending = Some(e);
                self.after = Some(After::End(e));
            }
            Cmd::Suspicion(d) => {
                self.s.add("sus", (d * 100.0) as i32);
                if d > 0.0 {
                    let p = sim.player();
                    let guards: Vec<AgentId> = sim.agents.iter().filter(|(_, a)| a.is_guard()).map(|(id, _)| id).collect();
                    for g in guards {
                        sim.remember(g, Fact::new(p, FactKind::Disobeyed, d));
                    }
                }
            }
            Cmd::Go(z) => self.after = Some(After::Enter(z, None)),
            Cmd::LockIn => {}
            Cmd::Fight { foes, win, lose } => self.pending_fight = Some((foes, win, lose)),
        }
    }

    /// Whether lines, a note or a choice are still in the way.
    fn busy(&self) -> bool {
        self.play.busy() || self.play.asking() || self.pending.is_some() || self.play.note.is_some()
    }

    // --- Frame --------------------------------------------------------------------

    pub fn update(&mut self, e: &mut Engine, w: &World, sim: &mut Sim, dt: f32) {
        if let Mode::Ending(end, t) = &mut self.mode {
            *t += dt;
            let input = e.input();
            if *t > 2.0 && (input.was_pressed(Key::Enter) || input.was_pressed(Key::E) || input.was_pressed(Key::Space)) {
                self.quit = true;
            }
            let _ = end;
            self.play.update(e, w, sim, &mut self.story, dt);
            return;
        }
        // Keys of the campaign.
        let input = e.input();
        if input.was_pressed(Key::J) || input.was_pressed(Key::Tab) {
            self.journal = !self.journal;
        }
        let fast = input.is_down(Key::T) && self.mode == Mode::Roam && !self.busy() && self.after.is_none();
        if self.mode == Mode::Roam {
            sim.clock.rate = if fast { self.rate * FAST } else if self.busy() { self.rate * 0.25 } else { self.rate };
        }
        if self.after.is_none() {
            self.s.now = sim.clock.now;
        }
        self.play.update(e, w, sim, &mut self.story, dt);

        // A choice was made.
        if let Some(i) = self.play.take_answer() {
            let step = self.steps.get(i).copied();
            self.steps.clear();
            if let Some(step) = step {
                self.run(sim, step);
            }
        }
        // Open the next choice once its lines are shown.
        if !self.play.busy() && !self.play.asking() && self.play.note.is_none()
            && let Some(ch) = self.pending.take()
        {
            self.steps = ch.opts.iter().map(|o| o.next).collect();
            self.play.ask_dyn(ch.prompt, ch.opts.into_iter().map(|o| o.label).collect());
        }
        if self.talking.is_some() && !self.busy() {
            self.talking = None;
            self.play.look_at = None;
            self.play.control = true;
        }
        // Deferred stage changes.
        if let Some(a) = self.after
            && !self.busy()
        {
            self.play.fade_target = 1.0;
            self.play.control = false;
            if self.play.fade > 0.97 {
                self.after = None;
                self.execute(e, w, sim, a);
                return;
            }
        }
        if self.mode == Mode::Roam {
            self.roam(e, w, sim, dt);
        }
    }

    fn execute(&mut self, e: &mut Engine, w: &World, sim: &mut Sim, a: After) {
        match a {
            After::Enter(z, from) => {
                self.build(e, w, sim, z, from);
                self.run(sim, zone_step(z));
            }
            After::Refresh => {
                let pos = self.play.player().pos;
                let yaw = self.play.player().yaw;
                if Period::at(self.s.tod()) == Period::Night {
                    self.lock_in(e, w, sim);
                    return;
                }
                self.build_at(e, w, sim, pos, yaw);
            }
            After::At(pos, yaw) => {
                if Period::at(self.s.tod()) == Period::Night {
                    self.lock_in(e, w, sim);
                    return;
                }
                self.build_at(e, w, sim, pos, yaw);
            }
            After::Morning { hole } => {
                if self.s.tod() < hm(6, 0) || self.s.tod() >= hm(21, 0) {
                    self.s.now = night::morning_after(self.s.now);
                }
                self.build(e, w, sim, Zone::Block, None);
                if hole {
                    self.play.think(tr("c.hole.out"), 3.0);
                }
                self.run(sim, director::morning);
                // A save every morning that isn't the end.
                if self.s.ending.is_none() && self.after.is_none() {
                    self.save(e, sim);
                }
            }
            After::LockIn => self.lock_in(e, w, sim),
            After::End(end) => {
                // The morning save stays: Continue retries from there.
                let pos = self.play.player().pos;
                let yaw = self.play.player().yaw;
                self.build_at(e, w, sim, pos, yaw);
                self.play.control = false;
                self.play.card = false;
                self.play.hud = false;
                self.mode = Mode::Ending(end, 0.0);
            }
        }
    }

    fn lock_in(&mut self, e: &mut Engine, w: &World, sim: &mut Sim) {
        let lock = self.s.day() as f64 * DAY + hm(21, 0);
        if self.s.now < lock && self.s.tod() >= hm(6, 0) {
            self.s.now = lock;
        }
        self.build_night(e, w, sim);
        self.play.think(tr("c.lockin.slam"), 2.6);
    }

    /// Daytime rules: the timetable, the count, lock-in, doors, spots,
    /// fights.
    fn roam(&mut self, e: &mut Engine, w: &World, sim: &mut Sim, dt: f32) {
        let tod = self.s.tod();
        let period = Period::at(tod);
        if period != self.period {
            self.period = period;
            self.s.unflag("ate");
            self.warned = [false; 3];
            self.play.shout(tr("speaker.pa"), tr(match period {
                Period::Breakfast | Period::Lunch => "c.pa.meal",
                Period::Work => "c.pa.work",
                Period::Yard => "c.pa.yard",
                Period::Free => "c.pa.free",
                Period::EveningCount => "c.pa.count",
                _ => "c.pa.lights",
            }), 3.0);
        }
        // Doors open and lock on the timetable (not on Cal inside a room).
        let doors = door_bits(&self.s);
        if doors != self.doors {
            let pos = self.play.player().pos;
            let inside = facility_at(pos);
            let mut bits = doors;
            if let Some(f) = inside {
                bits |= f.bit();
            }
            if bits != self.doors {
                self.doors = bits;
                self.play.set_walls(walls(w, bits));
                self.place_actors(e, w, sim);
            }
        }
        // Time to be home.
        if (hm(20, 55)..hm(21, 0)).contains(&tod) && !self.warned[0] {
            self.warned[0] = true;
            self.play.shout(tr("speaker.pa"), tr("c.pa.five"), 3.0);
        }
        let pos = self.play.player().pos;
        if period == Period::Night && self.after.is_none() {
            if in_cell(pos) {
                self.after = Some(After::LockIn);
            } else {
                self.run(sim, late_for_lockin);
                if self.after.is_none() {
                    self.after = Some(After::LockIn);
                }
            }
            return;
        }
        // Walking from one part of the prison into another.
        let z = zone_at(w, pos);
        if z != self.zone {
            self.zone = z;
            self.play.crowd = Some(self.crowd_for(z, sim, w));
            self.astray = 0.0;
            if !self.busy() && self.brawl.is_none() {
                self.run(sim, zone_step(z));
            }
        }
        let f = facility_at(pos);
        if f != self.facility {
            self.facility = f;
            if let Some(f) = f
                && !self.busy()
                && self.brawl.is_none()
            {
                self.run(sim, fac_enter(f));
            }
        }
        // A fight content asked for starts once its lines are read.
        if !self.busy()
            && let Some((n, win, lose)) = self.pending_fight.take()
        {
            self.start_scripted_fight(e, w, n, win, lose);
        }
        self.fights(sim, dt);
        // Where Cal should be, and isn't.
        let wrong = match period.required() {
            Some(z) => z != self.zone && tod > period_start(tod) + 900.0,
            None => !self.zone.open(tod),
        };
        if wrong && !self.busy() {
            self.astray += dt as f64 * sim.clock.rate;
            if self.astray > 600.0 {
                self.astray = 0.0;
                let guard_sees = self.play.bodies.iter().skip(1).any(|b| b.visible && b.ch.rig == RIG_GUARD && b.ch.pos.distance(pos) < 14.0);
                if guard_sees || self.zone == Zone::Block {
                    self.play.shout(tr("speaker.guard"), tr(if period == Period::Work { "c.astray.work" } else { "c.astray.where" }), 2.6);
                    self.s.add("sus", 4);
                }
            }
        }
        // Talk spots follow the named characters' bodies.
        let mut near_named: Vec<(Npc, usize)> = Vec::new();
        for (i, b) in self.play.bodies.iter_mut().enumerate().skip(1) {
            let Some(id) = b.agent else { continue };
            if let Some(&(_, n)) = self.named.iter().find(|x| x.0 == id) {
                b.name = Some(n.who().speaker());
                if b.visible && !b.out_cold() {
                    near_named.push((n, i));
                }
            }
        }
        for (k, n) in Npc::ALL.iter().enumerate() {
            let found = near_named.iter().find(|x| x.0 == *n).map(|x| x.1);
            let pos = found.map(|i| self.play.bodies[i].ch.pos);
            let fighting = self.brawl.is_some();
            if let Some(s) = self.play.spot(TALK + k as u32) {
                s.on = pos.is_some() && !fighting && !(*n == Npc::Walter && self.s.has("walter.hole"));
                if let Some(p) = pos {
                    s.pos = p;
                }
            }
        }
        // Someone out cold within reach: go through his pockets.
        let loot = self.play.bodies.iter().enumerate().skip(1).find(|(_, b)| b.visible && b.out_cold() && !b.looted && b.ch.rig != RIG_GUARD && b.ch.pos.distance(pos) < 1.8).map(|(i, b)| (i, b.ch.pos));
        if let Some(s) = self.play.spot(S_LOOT) {
            s.on = loot.is_some();
            if let Some((_, p)) = loot {
                s.pos = p;
            }
        }
        if self.arrived {
            self.arrived = false;
        }
        // Spots.
        if let Some(id) = self.play.take_used() {
            if self.busy() || self.after.is_some() {
                return;
            }
            if id == S_LOOT {
                if let Some((i, _)) = loot {
                    self.play.bodies[i].looted = true;
                    self.run(sim, places::loot);
                }
                return;
            }
            self.use_spot(w, sim, id, &near_named);
        }
    }

    fn use_spot(&mut self, w: &World, sim: &mut Sim, id: u32, near: &[(Npc, usize)]) {
        let tod = self.s.tod();
        if let Some(g) = gates(w).into_iter().find(|g| g.id == id) {
            if g.to_zone.open(tod) || g.to_zone == Zone::Block {
                self.play.think(tr("c.gate.buzz"), 1.6);
                let to = Vec3::new(g.to.x, self.play.ground_at(w, g.to), g.to.z);
                let b = &mut self.play.bodies[0];
                b.ch.pos = to;
                b.ch.yaw = g.yaw;
                self.play.cam_yaw = g.yaw;
                self.play.fade = 0.8;
                self.play.fade_target = 0.0;
                sim.sync(sim.player(), to, g.yaw);
            } else {
                self.play.think(trf("c.door.locked", &[("place", &tr(g.to_zone.key()))]), 2.4);
            }
            return;
        }
        if let Some((_, f, ..)) = STAFF.iter().find(|x| x.0 == id) {
            // The staff turn to Cal.
            if let Some(&(_, i)) = self.staff.iter().find(|x| x.0 == id) {
                self.talking = Some(i);
                self.play.look_at = Some(head(&self.play, i));
                let me = self.play.player().pos;
                let b = &mut self.play.bodies[i];
                b.goal = Goal::Look(me + Vec3::new(0.0, 1.6, 0.0));
            }
            self.run(sim, fac_step(*f));
            return;
        }
        match id {
            F_SHOWERS => self.run(sim, fac_step(Facility::Showers)),
            F_LIBRARY => self.run(sim, fac_step(Facility::Library)),
            S_BUNK => self.run(sim, places::bunk),
            S_WORK => self.run(sim, places::work),
            S_CART => self.run(sim, places::cart),
            S_COUNTER => self.run(sim, places::counter),
            S_DUMP => self.run(sim, places::yard_dump),
            _ if id >= TALK => {
                let k = (id - TALK) as usize;
                let n = Npc::ALL[k.min(Npc::ALL.len() - 1)];
                if let Some(&(_, i)) = near.iter().find(|x| x.0 == n) {
                    self.talking = Some(i);
                    self.play.look_at = Some(head(&self.play, i));
                    let me = self.play.player().pos;
                    if !self.play.is_seated(i) {
                        let b = &mut self.play.bodies[i];
                        b.goal = Goal::Look(me + Vec3::new(0.0, 1.6, 0.0));
                        b.ch.yaw = yaw_to(b.ch.pos, me);
                    }
                }
                self.run(sim, n.talk());
            }
            _ => {}
        }
    }

    // --- Fights -------------------------------------------------------------------------

    /// Men come at Cal (content's fight: the shower attack, Pike's test).
    fn start_scripted_fight(&mut self, e: &mut Engine, w: &World, n: u8, win: Step, lose: Step) {
        let me = self.play.player().pos;
        let mut foes = Vec::new();
        for k in 0..n {
            let a = k as f32 * 2.4 + 0.6;
            let want = me + Vec3::new(a.sin() * 2.6, 0.0, a.cos() * 2.6);
            let q = self.play.walls.collide(Vec2::new(want.x, want.z), 0.3);
            let at = Vec3::new(q.x, me.y, q.y);
            let i = self.play.spawn(e.renderer(), w, RIG_INMATE, at, yaw_to(at, me), None);
            let b = &mut self.play.bodies[i];
            b.name = Some(tr("speaker.thug"));
            b.hostile = true;
            b.held = true;
            b.run = true;
            b.goal = Goal::Brawl(0);
            b.strength = 1.1;
            b.ch.tint = crate::scenes::play::tint_of(900 + k as u32);
            foes.push(i);
        }
        if self.s.has("fight.armed") {
            self.play.bodies[0].strength = 2.2;
        }
        self.brawl = Some(Brawl { mine: false, foes, script: Some((win, lose)), t: 0.0, guards: true, clear: 0.0 });
    }

    /// Hits, knockouts, the guards coming, and how a fight ends.
    fn fights(&mut self, sim: &mut Sim, dt: f32) {
        let hits = std::mem::take(&mut self.play.hits);
        let guards: Vec<bool> = self.play.bodies.iter().map(|b| b.ch.rig == RIG_GUARD).collect();
        let guard = |i: usize| guards.get(i).copied().unwrap_or(false);
        for &(a, t, _) in &hits {
            if a == 0 && t != 0 {
                match &mut self.brawl {
                    None => {
                        // Cal threw the first punch. On an officer: that's
                        // assault, and the heat it brings.
                        if guard(t) {
                            self.apply(sim, Cmd::Suspicion(0.35));
                        } else if self.guard_near(10.0) {
                            self.apply(sim, Cmd::Suspicion(0.12));
                        }
                        self.brawl = Some(Brawl { mine: true, foes: vec![t], script: None, t: 0.0, guards: false, clear: 0.0 });
                        if guard(t) {
                            let b = &mut self.play.bodies[t];
                            b.held = true;
                            b.goal = Goal::Brawl(0);
                        }
                    }
                    Some(br) => {
                        if !br.foes.contains(&t) && !guard(t) && br.script.is_none() {
                            br.foes.push(t);
                        }
                    }
                }
            } else if t == 0 && a != 0 {
                match &mut self.brawl {
                    None => self.brawl = Some(Brawl { mine: false, foes: vec![a], script: None, t: 0.0, guards: false, clear: 0.0 }),
                    Some(br) => {
                        if !br.foes.contains(&a) && !guard(a) {
                            br.foes.push(a);
                        }
                    }
                }
            }
        }
        let Some(br) = &mut self.brawl else { return };
        br.t += dt;
        let me = self.play.player().pos;
        let down = self.play.bodies[0].out_cold();
        let guard_hit_me = hits.iter().any(|&(a, t, _)| t == 0 && self.play.bodies[a].ch.rig == RIG_GUARD);
        // Content's fight: won when they're all down, lost when he is.
        if let Some((win, lose)) = br.script {
            let all_down = br.foes.iter().all(|&i| self.play.bodies[i].out_cold());
            if all_down || down {
                self.end_brawl(sim);
                if down {
                    self.play.bodies[0].revive(MAX_HP * 0.3);
                }
                self.run(sim, if all_down && !down { win } else { lose });
            }
            return;
        }
        // The guards come running (a few seconds in).
        if br.t > 2.0 && !br.guards {
            br.guards = true;
            let mut any = false;
            for b in self.play.bodies.iter_mut().skip(1) {
                if b.visible && b.ch.rig == RIG_GUARD && !b.out_cold() && b.ch.pos.distance(me) < 28.0 {
                    b.held = true;
                    b.run = true;
                    b.goal = Goal::Brawl(0);
                    any = true;
                }
            }
            if any {
                self.play.shout(tr("speaker.guard"), tr("c.fight.guards"), 2.4);
            }
        }
        let br = self.brawl.as_mut().expect("brawl");
        // Out of their reach long enough: lost them (they remember him).
        let chasing: Vec<Vec3> = self.play.bodies.iter().skip(1).filter(|b| b.held && b.ch.rig == RIG_GUARD && b.visible && !b.out_cold()).map(|b| b.ch.pos).collect();
        if br.guards && !chasing.is_empty() {
            if chasing.iter().all(|p| p.distance(me) > 22.0) {
                br.clear += dt;
            } else {
                br.clear = 0.0;
            }
        }
        let foes_down = br.foes.iter().all(|&i| self.play.bodies[i].out_cold() || !self.play.bodies[i].visible);
        let mine = br.mine;
        if guard_hit_me || (down && !chasing.is_empty()) {
            // Subdued.
            self.end_brawl(sim);
            self.play.bodies[0].revive(MAX_HP * 0.4);
            self.run(sim, if mine { fight::hole } else { fight::escorted });
        } else if down {
            // Beaten unconscious: he comes to in the infirmary.
            self.end_brawl(sim);
            self.run(sim, fight::ko);
            self.after = Some(After::At(COT, FRAC_PI_2));
        } else if br.clear > 8.0 {
            self.end_brawl(sim);
            self.run(sim, fight::lost_them);
        } else if foes_down && chasing.is_empty() {
            let seen = self.guard_near(14.0);
            self.end_brawl(sim);
            self.run(sim, if seen { fight::won_seen } else { fight::won });
        }
    }

    fn guard_near(&self, r: f32) -> bool {
        let me = self.play.player().pos;
        self.play.bodies.iter().skip(1).any(|b| b.visible && b.ch.rig == RIG_GUARD && b.ch.pos.distance(me) < r)
    }

    /// The fight's over: everyone stands down.
    fn end_brawl(&mut self, sim: &mut Sim) {
        let Some(br) = self.brawl.take() else { return };
        let mut events = Vec::new();
        if let Some(e) = sim.agent(sim.player()).and_then(|a| a.activity.event) {
            events.push(e);
        }
        for (i, b) in self.play.bodies.iter_mut().enumerate().skip(1) {
            if b.ch.rig == RIG_GUARD && b.held {
                b.held = false;
                b.run = false;
                b.goal = Goal::Idle;
            }
            if br.foes.contains(&i) {
                if let Some(id) = b.agent
                    && let Some(e) = sim.agent(id).and_then(|a| a.activity.event)
                {
                    events.push(e);
                }
                if !b.out_cold() {
                    b.goal = Goal::Idle;
                    b.held = b.hostile;
                }
            }
        }
        for e in events {
            sim.end_fight(e);
        }
        self.play.bodies[0].strength = 1.0;
        self.s.unflag("fight.armed");
    }

    // --- Drawing ----------------------------------------------------------------------

    pub fn draw(&mut self, e: &mut Engine, w: &World) {
        self.play.draw(e, w);
    }

    pub fn draw_ui(&mut self, u: &mut Ui<'_>, hud: bool, sim: &Sim) {
        self.play.show_hud = hud && !self.journal;
        self.play.draw_ui(u);
        if let Mode::Ending(end, t) = self.mode {
            ending_card(u, &self.s, end, t);
            return;
        }
        if !hud {
            return;
        }
        if !self.journal {
            u.meter(tr("hud.suspicion"), self.heat(sim), 1.0);
        }
        let f = u.fonts;
        // Clock panel (top left).
        let tod = self.s.tod();
        let period = Period::at(tod);
        let (x, y) = (40.0, 36.0);
        u.rect(x - 16.0, y - 12.0, 430.0, 150.0, PANEL);
        let day = trf("c.hud.day", &[("n", &self.s.day()), ("weekday", &tr(&format!("c.weekday.{}", self.s.weekday())))]);
        u.text(f.bold, x, y, 30.0, Color::WHITE, &format!("{}  {}", night::clock(self.s.now), day));
        u.text(f.medium, x, y + 42.0, 22.0, ACCENT, tr(period.key()));
        if let Some(z) = period.required()
            && z != self.zone
            && self.mode == Mode::Roam
        {
            u.text(f.medium, x + 200.0, y + 42.0, 20.0, Color::rgba(235, 120, 90, 255), &trf("c.hud.be_in", &[("place", &tr(z.key()))]));
        }
        let td = self.s.transfer_day();
        let line = if td > 0 {
            trf("c.hud.status_transfer", &[("cig", &self.s.get("cig")), ("stamina", &self.s.get("stamina")), ("days", &td.saturating_sub(self.s.day()))])
        } else {
            trf("c.hud.status", &[("cig", &self.s.get("cig")), ("stamina", &self.s.get("stamina"))])
        };
        u.text(f.regular, x, y + 78.0, 20.0, DIM, &line);
        let heat = self.heat(sim);
        u.text(f.regular, x, y + 106.0, 18.0, DIM, &trf("c.hud.keys", &[("heat", &format!("{:.0}", heat * 100.0))]));
        if self.journal {
            journal(u, &self.s);
        }
    }

    pub fn dispose(self, e: &mut Engine, sim: &mut Sim) {
        self.play.release_all(sim);
        self.play.dispose(e.renderer());
    }

    // --- Developer panel --------------------------------------------------------------

    /// Skips ahead `minutes` (developer panel).
    pub fn dev_skip(&mut self, sim: &mut Sim, minutes: u32) {
        if self.mode != Mode::Roam || self.after.is_some() {
            return;
        }
        self.s.now = sim.clock.now + minutes as f64 * 60.0;
        self.after = Some(After::Refresh);
    }

    pub fn dev_text(&self) -> String {
        let s = &self.s;
        format!("day {} {}  zone {:?}  mode {:?}  dig {} debris {}  threat {}  ev {}", s.day(), night::clock(s.now), self.zone, self.mode, s.get("dig"), s.get("debris"), s.get("threat"), s.evidence())
    }
}

fn spot(id: u32, pos: Vec3, radius: f32, key: &str) -> Spot {
    Spot { id, pos, radius, label: tr(key), on: true }
}

fn npc_key(n: Npc) -> &'static str {
    match n {
        Npc::Walter => "walter",
        Npc::Moran => "moran",
        Npc::Lenny => "lenny",
        Npc::Eli => "eli",
        Npc::Jarrell => "jarrell",
        Npc::Choate => "choate",
        Npc::Pike => "pike",
    }
}

fn fac_step(f: Facility) -> Step {
    match f {
        Facility::Showers => |c| places::visit(c, Facility::Showers),
        Facility::Kitchen => |c| places::visit(c, Facility::Kitchen),
        Facility::Workshop => |c| places::visit(c, Facility::Workshop),
        Facility::Library => |c| places::visit(c, Facility::Library),
        Facility::Chapel => |c| places::visit(c, Facility::Chapel),
        Facility::Infirmary => |c| places::visit(c, Facility::Infirmary),
        Facility::Visitation => |c| places::visit(c, Facility::Visitation),
        Facility::Admin => |c| places::visit(c, Facility::Admin),
    }
}

fn zone_step(z: Zone) -> Step {
    match z {
        Zone::Block => |c| {
            director::zone_event(c, Zone::Block);
        },
        Zone::Main => |c| {
            director::zone_event(c, Zone::Main);
        },
        Zone::Laundry => |c| {
            director::zone_event(c, Zone::Laundry);
        },
        Zone::Yard => |c| {
            director::zone_event(c, Zone::Yard);
        },
        Zone::Compound => |c| {
            director::zone_event(c, Zone::Compound);
        },
    }
}

/// Walking into a room: its event, if one is due.
fn fac_enter(f: Facility) -> Step {
    match f {
        Facility::Showers => |c| {
            director::facility_event(c, Facility::Showers);
        },
        Facility::Visitation => |c| {
            director::facility_event(c, Facility::Visitation);
        },
        _ => |_| {},
    }
}

/// Which part of the prison `p` is in.
fn zone_at(w: &World, p: Vec3) -> Zone {
    if w.areas.outdoors(p) {
        Zone::Yard
    } else if p.z > crate::plan::SPINE_RUST_END {
        Zone::Compound
    } else if p.x < 15.3 && p.z < 15.0 {
        Zone::Block
    } else if p.x > 21.9 && p.z > 16.2 {
        Zone::Laundry
    } else {
        Zone::Main
    }
}

/// The room `p` is in, if any.
fn facility_at(p: Vec3) -> Option<Facility> {
    let site = |key: &str| crate::plan::SITES.iter().find(|s| s.0 == key).is_some_and(|&(_, x, z, hx, hz)| (p.x - x).abs() < hx && (p.z - z).abs() < hz);
    [("showers", Facility::Showers), ("infirmary", Facility::Infirmary), ("chapel", Facility::Chapel), ("library", Facility::Library), ("workshop", Facility::Workshop), ("visitation", Facility::Visitation)]
        .into_iter()
        .find(|(k, _)| site(k))
        .map(|(_, f)| f)
        .or_else(|| (p.x > 46.7 && p.x < 50.0 && p.z > -2.0 && p.z < 16.0).then_some(Facility::Kitchen))
}

/// A barred gate or a locked door Cal is buzzed through.
struct Gate {
    id: u32,
    at: Vec3,
    to: Vec3,
    yaw: f32,
    label: &'static str,
    to_zone: Zone,
}

fn gates(w: &World) -> [Gate; 8] {
    let y = &w.areas.yard;
    let g = |id, at, to, yaw, label, to_zone| Gate { id, at, to, yaw, label, to_zone };
    [
        g(G_BLOCK_OUT, Vec3::new(14.0, 0.0, 5.0), Vec3::new(16.5, 0.0, 5.0), FRAC_PI_2, "c.spot.to_corridor", Zone::Main),
        g(G_BLOCK_IN, Vec3::new(16.1, 0.0, 5.0), Vec3::new(13.5, 0.0, 5.0), -FRAC_PI_2, "c.spot.to_block", Zone::Block),
        g(G_YARD_OUT, Vec3::new(18.6, 0.0, -1.1), y.start, PI, "c.spot.to_yard", Zone::Yard),
        g(G_YARD_IN, Vec3::new(-4.0, y.ground, -5.0), Vec3::new(18.6, 0.0, -0.6), 0.0, "c.spot.to_corridor", Zone::Main),
        g(G_LAUNDRY_OUT, Vec3::new(21.1, 0.0, 18.0), Vec3::new(23.3, 0.0, 18.0), FRAC_PI_2, "c.spot.to_laundry", Zone::Laundry),
        g(G_LAUNDRY_IN, Vec3::new(22.7, 0.0, 18.0), Vec3::new(20.8, 0.0, 18.0), -FRAC_PI_2, "c.spot.to_corridor", Zone::Main),
        g(G_NORTH, Vec3::new(18.6, 0.0, 33.8), Vec3::new(18.6, 0.0, 36.5), 0.0, "c.spot.gate", Zone::Compound),
        g(G_SOUTH, Vec3::new(18.6, 0.0, 36.0), Vec3::new(18.6, 0.0, 33.3), PI, "c.spot.to_corridor", Zone::Main),
    ]
}

/// Who stands where in each room: (spot, room, spot position, body
/// (position, facing, rig, speaker key), label).
type Staff = (u32, Facility, Vec3, Option<(Vec3, f32, usize, &'static str)>, &'static str);
const STAFF: [Staff; 8] = [
    (F_WORKSHOP, Facility::Workshop, Vec3::new(24.6, 0.0, 185.0), Some((Vec3::new(24.6, 0.0, 184.0), -FRAC_PI_2, RIG_GUARD, "speaker.gunderson")), "c.spot.workshop"),
    (F_INFIRMARY, Facility::Infirmary, Vec3::new(11.3, 0.0, 188.2), Some((Vec3::new(9.4, 0.0, 188.2), FRAC_PI_2, RIG_GUARD, "speaker.ruiz")), "c.spot.infirmary"),
    (F_CHAPEL, Facility::Chapel, Vec3::new(-26.2, 0.0, 182.3), Some((Vec3::new(-26.2, 0.0, 181.5), 0.0, RIG_GUARD, "speaker.booker")), "c.spot.chapel"),
    (F_VISITATION, Facility::Visitation, Vec3::new(42.1, 0.0, 208.9), Some((Vec3::new(43.7, 0.0, 208.9), -FRAC_PI_2, RIG_GUARD, "speaker.megan")), "c.spot.visitation"),
    (F_KITCHEN, Facility::Kitchen, Vec3::new(44.6, 0.0, 14.4), Some((Vec3::new(45.2, 0.0, 15.0), -FRAC_PI_2, RIG_INMATE, "speaker.holt")), "c.spot.kitchen"),
    (F_ADMIN, Facility::Admin, Vec3::new(18.5, 0.0, 205.9), Some((Vec3::new(18.5, 0.0, 209.6), PI, RIG_GUARD, "speaker.guard")), "c.spot.admin"),
    (F_LIBRARY, Facility::Library, Vec3::new(-17.0, 0.0, 186.9), Some((Vec3::new(-14.5, 0.0, 194.9), PI, RIG_INMATE, "speaker.clerk")), "c.spot.library"),
    (F_SHOWERS, Facility::Showers, Vec3::new(13.3, 0.0, 25.5), None, "c.spot.showers"),
];

/// Someone is booked to visit (Megan's letter).
fn visitor_due(s: &State) -> bool {
    (s.has("megan.letter") && s.day() as i32 >= s.get("megan.visit_day")) || (s.day() >= 9 && !s.has("strand.met"))
}

/// Facility doors open now, as bits.
fn door_bits(s: &State) -> u32 {
    let tod = s.tod();
    let mut bits = 0;
    for f in [Facility::Showers, Facility::Infirmary, Facility::Chapel, Facility::Library, Facility::Workshop, Facility::Visitation] {
        if f.open(tod) {
            bits |= f.bit();
        }
    }
    if Zone::Compound.open(tod) {
        bits |= 1 << 16;
    }
    bits
}

/// The walls for the day: the built areas, the compound, doors locked
/// where `open` hasn't their bit.
fn walls(w: &World, open: u32) -> Vec<Aabb> {
    let mut boxes = Play::base_walls(w);
    // The bathhouse doorway (closed off by the built corridor): the
    // compound's door rule takes over.
    let bath = (Vec2::new(14.8, 23.8), Vec2::new(15.8, 27.2));
    boxes.retain(|b| !(b.min.x >= bath.0.x && b.max.x <= bath.1.x && b.min.y >= bath.0.y && b.max.y <= bath.1.y));
    boxes.extend(w.walk.boxes.iter().copied());
    for (key, rect) in &w.walk.doors {
        let bit = match key.as_str() {
            "bathhouse" => Facility::Showers.bit(),
            "infirmary" => Facility::Infirmary.bit(),
            "chapel" => Facility::Chapel.bit(),
            "library" => Facility::Library.bit(),
            "industries" => Facility::Workshop.bit(),
            "visitation" => Facility::Visitation.bit(),
            "control" => 1 << 16,
            _ => 0,
        };
        if open & bit == 0 {
            boxes.push(*rect);
        }
    }
    boxes
}

/// When the current period began.
fn period_start(tod: f64) -> f64 {
    const EDGES: [f64; 10] = [0.0, hm(6, 0), hm(6, 30), hm(7, 30), hm(11, 30), hm(12, 30), hm(14, 30), hm(16, 30), hm(20, 30), hm(21, 0)];
    EDGES.iter().copied().filter(|&e| e <= tod).fold(0.0, f64::max)
}

/// 21:00 and Cal isn't in his cell.
fn late_for_lockin(c: &mut Ctx) {
    c.say(flow::Who::Guard, "c.lockin.late");
    c.suspicion(0.25);
    if c.sus > 0.6 || c.s.chance(0.3) {
        let days = 1 + (c.s.roll() * 3.0) as u32 % 3;
        c.think("c.lockin.hole");
        night::hole(c, days);
    } else {
        c.think("c.lockin.escorted");
    }
}

fn journal(u: &mut Ui<'_>, s: &State) {
    let f = u.fonts;
    let (x, y, w, h) = (u.dw() * 0.5 - 620.0, 130.0, 1240.0, 820.0);
    u.rect(x, y, w, h, Color::rgba(8, 10, 14, 230));
    u.text(f.bold, x + 40.0, y + 28.0, 36.0, Color::WHITE, tr("c.journal.title"));
    let mut left: Vec<String> = Vec::new();
    let td = s.transfer_day();
    if td > 0 {
        left.push(trf("c.journal.transfer", &[("day", &td), ("n", &td.saturating_sub(s.day()))]));
    }
    left.push(trf("c.journal.rep", &[("q", &s.get("rep.quarry")), ("r", &s.get("rep.red")), ("s", &s.get("rep.shop"))]));
    let trust: Vec<String> = ["walter", "jarrell", "eli", "ruiz", "choate", "lenny"].iter().filter(|k| s.vals.contains_key(&format!("trust.{k}"))).map(|k| format!("{} {}", tr(&format!("speaker.{k}")), s.get(&format!("trust.{k}")))).collect();
    if !trust.is_empty() {
        left.push(format!("{}: {}", tr("c.journal.trust"), trust.join(" · ")));
    }
    let skills: Vec<String> = ["electrical", "plumbing", "medicine", "law"].iter().filter(|k| s.get(&format!("skill.{k}")) > 0).map(|k| format!("{} {}", tr(&format!("c.skill.{k}")), s.get(&format!("skill.{k}")))).collect();
    if !skills.is_empty() {
        left.push(format!("{}: {}", tr("c.journal.skills"), skills.join(" · ")));
    }
    let items: Vec<String> = s.vals.iter().filter(|(k, v)| k.starts_with("item.") && **v > 0).map(|(k, v)| if *v > 1 { format!("{} ×{v}", flow::item_name(k)) } else { flow::item_name(k).to_owned() }).collect();
    left.push(format!("{}: {}", tr("c.journal.items"), if items.is_empty() { "—".to_owned() } else { items.join(", ") }));
    if s.get("dig") > 0 || s.get("debris") > 0 {
        left.push(trf("c.journal.dig", &[("n", &s.get("dig")), ("goal", &state::DIG_GOAL), ("debris", &s.get("debris"))]));
    }
    left.push(trf("c.journal.evidence", &[("n", &s.evidence())]));
    left.push(String::new());
    left.push(tr("c.journal.leads").to_owned());
    for (flag, key) in LEADS {
        if s.has(flag) {
            left.push(format!("· {}", tr(key)));
        }
    }
    let mut yy = y + 90.0;
    for l in &left {
        u.text(f.regular, x + 40.0, yy, 22.0, Color::WHITE, l);
        yy += 32.0;
    }
    let mut yy = y + 90.0;
    u.text(f.bold, x + 660.0, yy, 24.0, ACCENT, tr("c.journal.routes"));
    yy += 40.0;
    let routes = escape::journal(s);
    if routes.is_empty() {
        u.text(f.regular, x + 660.0, yy, 21.0, DIM, tr("c.journal.no_routes"));
    }
    for l in routes {
        u.text(f.regular, x + 660.0, yy, 21.0, if l.starts_with(' ') { DIM } else { Color::WHITE }, &l);
        yy += 30.0;
    }
    u.text(f.regular, x + 40.0, y + h - 44.0, 20.0, DIM, tr("c.journal.close"));
}

/// Story threads as the journal lists them: (flag, text key).
const LEADS: &[(&str, &str)] = &[
    ("in_on_it", "c.lead.in_on_it"),
    ("walter.hole", "c.lead.walter_hole"),
    ("walter.warned", "c.lead.no_paperwork"),
    ("clue.moran", "c.lead.clue_moran"),
    ("clue.choate", "c.lead.clue_choate"),
    ("clue.eli", "c.lead.clue_eli"),
    ("lenny.resolved", "c.lead.lenny_done"),
    ("qb.intro", "c.lead.qb_intro"),
    ("job.qb", "c.lead.job_qb"),
    ("job.red", "c.lead.job_red"),
    ("qb.truck", "c.lead.truck"),
    ("choate.debt", "c.lead.choate_debt"),
    ("gen.known", "c.lead.gen"),
    ("drain.known", "c.lead.drain"),
    ("megan.letter", "c.lead.megan"),
    ("warden.interest", "c.lead.warden"),
    ("strand.deal", "c.lead.strand_deal"),
];

fn ending_card(u: &mut Ui<'_>, s: &State, end: Ending, t: f32) {
    let a = (t / 1.5).clamp(0.0, 1.0);
    let al = (a * 255.0) as u8;
    let f = u.fonts;
    u.fade(0.88 * a);
    u.centered(f.medium, 220.0, 28.0, ACCENT.with_alpha(al), tr("c.end.header"));
    u.centered(f.bold, 270.0, 78.0, Color::WHITE.with_alpha(al), tr(&format!("c.end.{}.title", end.key())));
    let mut y = 400.0;
    for i in 1..=3 {
        let mut text = tr(&format!("c.end.{}.{i}", end.key())).to_owned();
        if i == 3 && s.has("fire.real") && matches!(end, Ending::Alone | Ending::TwoMenOut) {
            text = tr("c.end.fire").to_owned();
        }
        u.centered(f.regular, y, 28.0, Color::WHITE.with_alpha((a * 230.0) as u8), &text);
        y += 50.0;
    }
    y += 30.0;
    let stats = trf("c.end.stats", &[("day", &s.day()), ("ev", &s.evidence()), ("hole", &s.get("hole_count")), ("walter", &s.get("trust.walter"))]);
    u.centered(f.medium, y, 24.0, DIM.with_alpha(al), &stats);
    if t > 2.0 {
        u.centered(f.regular, 1000.0, 22.0, DIM.with_alpha(al), tr("c.end.keys"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `c.` text key the campaign uses is in the base language file.
    #[test]
    fn text_keys_exist() {
        let lang = include_str!("../../lang/en.lang");
        let keys: std::collections::HashSet<&str> = lang.lines().filter_map(|l| l.split_once(" = ").map(|(k, _)| k.trim())).collect();
        let sources = [
            include_str!("mod.rs"),
            include_str!("night.rs"),
            include_str!("director.rs"),
            include_str!("talk.rs"),
            include_str!("places.rs"),
            include_str!("escape.rs"),
            include_str!("rules.rs"),
            include_str!("flow.rs"),
            include_str!("fight.rs"),
        ];
        let mut missing = Vec::new();
        for src in sources {
            let mut rest = src;
            while let Some(i) = rest.find("\"c.") {
                let tail = &rest[i + 1..];
                let end = tail.find('"').unwrap_or(0);
                let key = &tail[..end];
                // Keys built with format! end in a dot or contain braces.
                if !key.ends_with('.') && !key.contains('{') && !keys.contains(key) {
                    missing.push(key.to_owned());
                }
                rest = &tail[end..];
            }
        }
        // Built keys: every item, skill, weekday, talk prompt and ending.
        for k in state::CONTRABAND.iter().chain(&["item.spoon", "item.wire", "item.battery"]) {
            let key = format!("c.{k}");
            if !keys.contains(key.as_str()) {
                missing.push(key);
            }
        }
        for sk in ["electrical", "plumbing", "medicine", "law"] {
            missing.extend([format!("c.skill.{sk}")].into_iter().filter(|k| !keys.contains(k.as_str())));
        }
        for d in 0..7 {
            missing.extend([format!("c.weekday.{d}")].into_iter().filter(|k| !keys.contains(k.as_str())));
        }
        for n in Npc::ALL {
            missing.extend([format!("c.talk.to.{}", npc_key(n))].into_iter().filter(|k| !keys.contains(k.as_str())));
        }
        for e in Ending::ALL {
            for part in ["title", "1", "2", "3"] {
                missing.extend([format!("c.end.{}.{part}", e.key())].into_iter().filter(|k| !keys.contains(k.as_str())));
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "missing text keys:\n{}", missing.join("\n"));
    }
}
