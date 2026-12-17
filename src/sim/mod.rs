//! Prison population simulation: every inmate and guard of the prison,
//! all the time, at a level of detail that follows the player.
//!
//! Frame pipeline (`Sim::tick`):
//! 1. **clock** advances;
//! 2. **re-tier** (a few times a second): importance → tiers, rebuild the
//!    place occupancy index and the guard list (`lod`);
//! 3. **schedule**: pick the agents due to think, round-robin per tier
//!    within budget (`lod::Scheduler`);
//! 4. **think** (parallel, read-only): catch needs and travel up to now,
//!    pull perceivable events, run the brain → `Thought` (`brain`);
//! 5. **apply** (sequential, agent-id order): validate each intent against
//!    the rules, then write activities, memories, new events, fights,
//!    speech. Cross-agent effects happen only here;
//! 6. **external minds** get snapshots / deliver proposals (validated the
//!    same way) — the future AI-service slot.
//!
//! Bodies: the scene creates characters for the agents it shows, calls
//! `sync` with their positions each frame and reads `agent(id).activity`
//! to drive them (`embody`/`release` switch an agent between scene-moved
//! and graph-moved). See `docs/sim-architecture.md`.

// Parts of the API (fights, external minds, releasing bodies) are for the
// scenes still to be built.
#![allow(dead_code)]

pub mod agent;
pub mod bench;
pub mod brain;
pub mod clock;
pub mod events;
pub mod lod;
pub mod memory;
pub mod places;
pub mod schedule;
pub mod store;

use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Instant;

use atlas::i18n::{tr, trf};
use atlas::math::Vec3;

use agent::{Act, Activity, Agent, Body, Loc, Rng, Role, Traits};
use brain::{Brain, ExternalMind, Intent, Percept, Situation, Snapshot, UtilityBrain, View};
use clock::Clock;
use events::{EventDesc, EventKind, Events};
use lod::{Focus, LodConfig, Scheduler, TIERS, Tier};
use memory::{Fact, FactKind};
use places::{Layout, PlaceId, Places};
use schedule::Shift;
use store::{AgentId, Store};

/// Walking speed on the place graph (m/s).
const WALK: f32 = 1.3;
/// Below this many due agents, thinking stays on the calling thread.
const PARALLEL_MIN: usize = 256;

/// A line spoken by an agent this frame.
#[derive(Clone, Debug)]
pub struct Bark {
    pub speaker: AgentId,
    pub label: &'static str,
    pub text: Cow<'static, str>,
    pub pos: Vec3,
    pub tier: Tier,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub thinks: [u32; 4],
    pub retier_us: f32,
    pub think_us: f32,
    pub apply_us: f32,
    pub total_us: f32,
    pub fights: u32,
    pub separated: u32,
    pub rejected: u32,
}

struct Thought {
    id: AgentId,
    needs: agent::Needs,
    loc: Loc,
    pos: Vec3,
    seen: events::EventId,
    percepts: Vec<Percept>,
    intents: Vec<Intent>,
}

struct Mind {
    agent: AgentId,
    mind: Mutex<Box<dyn ExternalMind>>,
    last_post: f64,
}

pub struct Sim {
    pub clock: Clock,
    pub places: Places,
    pub agents: Store<Agent>,
    pub events: Events,
    pub lod: LodConfig,
    pub stats: Stats,
    /// Threads for the think phase (1 = serial).
    pub threads: usize,
    sched: Scheduler,
    retier_in: f64,
    occupancy: Vec<Vec<AgentId>>,
    guards: Vec<AgentId>,
    brain: UtilityBrain,
    minds: Vec<Mind>,
    barks: Vec<Bark>,
    /// Lines spoken lately (time, where, text) to keep crowds from
    /// repeating each other.
    spoken: Vec<(f64, Vec3, Cow<'static, str>)>,
    player: AgentId,
    /// Recent notable happenings (debug overlay).
    pub log: VecDeque<String>,
}

const SURNAMES: usize = 16;

impl Sim {
    /// The whole prison, everyone where the timetable puts them at `clock`.
    pub fn prison(layout: &Layout, seed: u32, clock: Clock) -> Self {
        let places = Places::build(layout);
        let mut agents = Store::default();
        let mut rng = Rng::new(seed, 0);
        let pb = layout.player_block() as usize - 1;
        let player_cell = places.cells[pb][0];
        let mut player = Agent::new(tr("name.player").into(), Role::Player, Traits::default(), player_cell, places.get(player_cell).center, 0);
        player.pinned = true;
        player.body = Body::Embodied;
        let player = agents.insert(player);
        let mut number = 4100u32;
        for (b, cells) in places.cells.iter().enumerate() {
            for &cell in cells {
                if cell == player_cell {
                    continue;
                }
                number += 1 + rng.next() % 7;
                let traits = Traits { aggression: rng.f(), sociability: rng.f(), discipline: rng.f() };
                let s = rng.next();
                let mut a = Agent::new(trf("name.inmate", &[("number", &number)]), Role::Inmate { block: b as u8 + 1, cell }, traits, cell, places.get(cell).spot(s), s);
                a.needs.hunger = 0.4 + rng.f() * 0.2;
                a.needs.hygiene = rng.f() * 0.5;
                a.needs.social = rng.f() * 0.5;
                a.needs.stress = rng.f() * 0.4;
                agents.insert(a);
            }
        }
        // Guard posts: (place, day, night). Block 09's hall has the one
        // patrolling guard the first scene shows.
        let mut posts: Vec<(PlaceId, u32, u32)> = places.halls.iter().map(|&h| (h, if h == places.halls[pb] { 1 } else { 2 }, 1)).collect();
        posts.extend([
            (places.corridor, 2, 1),
            (places.mess, 3, 1),
            (places.yard, 3, 0),
            (places.workshop, 2, 0),
            (places.laundry, 1, 0),
            (places.showers, 1, 0),
            (places.infirmary, 1, 1),
            (places.security, 2, 2),
        ]);
        let mut n = 0;
        for (post, day, night) in posts {
            for (shift, count) in [(Shift::Day, day), (Shift::Night, night)] {
                for _ in 0..count {
                    n += 1;
                    let traits = Traits { aggression: rng.f() * 0.5, sociability: rng.f(), discipline: 0.5 + rng.f() * 0.5 };
                    let s = rng.next();
                    let name = trf("name.guard", &[("surname", &tr(&format!("surname.{}", s as usize % SURNAMES))), ("n", &format!("{n:03}"))]);
                    agents.insert(Agent::new(name, Role::Guard { post, shift }, traits, post, places.get(post).spot(s), s));
                }
            }
        }
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        let mut sim = Self {
            clock,
            places,
            agents,
            events: Events::default(),
            lod: LodConfig::default(),
            stats: Stats::default(),
            threads,
            sched: Scheduler::default(),
            retier_in: 0.0,
            occupancy: Vec::new(),
            guards: Vec::new(),
            brain: UtilityBrain,
            minds: Vec::new(),
            barks: Vec::new(),
            spoken: Vec::new(),
            player,
            log: VecDeque::new(),
        };
        sim.settle();
        sim
    }

    /// Everyone thinks once and is placed where they decided to be (no
    /// travel): the state "as if the day had been running".
    fn settle(&mut self) {
        self.reindex(None);
        let ids: Vec<AgentId> = self.agents.iter().map(|(id, _)| id).collect();
        let thoughts = self.think_all(&ids);
        for t in thoughts {
            self.apply(t);
        }
        for (_, a) in self.agents.iter_mut() {
            if a.body == Body::Abstract {
                a.loc = Loc::At(a.activity.place);
                a.pos = self.places.get(a.activity.place).spot(a.seed);
            }
        }
        self.barks.clear();
        self.reindex(None);
    }

    pub fn player(&self) -> AgentId {
        self.player
    }

    /// Jumps the clock to `now` (sleep, the hole, waiting): every body is
    /// released and everyone is where the timetable puts them then.
    pub fn jump(&mut self, now: f64) {
        self.clock.now = now;
        let player = self.player;
        for (id, a) in self.agents.iter_mut() {
            if id != player {
                a.pinned = false;
                a.body = Body::Abstract;
            }
            a.last_tick = now;
        }
        self.events.prune(now);
        self.settle();
    }

    pub fn agent(&self, id: AgentId) -> Option<&Agent> {
        self.agents.get(id)
    }

    /// Guards posted at `place` on `shift`.
    pub fn guards_at(&self, place: PlaceId, shift: Shift) -> impl Iterator<Item = AgentId> + '_ {
        self.agents.iter().filter(move |(_, a)| a.role == Role::Guard { post: place, shift }).map(|(id, _)| id)
    }

    /// Story control: pinned agents stay at full detail.
    pub fn pin(&mut self, id: AgentId, pinned: bool) {
        if let Some(a) = self.agents.get_mut(id) {
            a.pinned = pinned;
        }
        self.retier_in = 0.0;
    }

    /// The scene now owns a body for `id` and will `sync` it every frame.
    pub fn embody(&mut self, id: AgentId) {
        if let Some(a) = self.agents.get_mut(id) {
            a.body = Body::Embodied;
        }
    }

    /// The body is gone; the agent continues on the place graph from where
    /// the body was.
    pub fn release(&mut self, id: AgentId) {
        let Some(a) = self.agents.get(id) else { return };
        let place = self.places.locate(a.pos).unwrap_or(a.loc.place());
        let a = self.agents.get_mut(id).expect("live");
        a.body = Body::Abstract;
        a.loc = Loc::At(place);
    }

    /// Reports an embodied agent's position and facing (yaw).
    pub fn sync(&mut self, id: AgentId, pos: Vec3, facing: f32) {
        let place = self.places.locate(pos);
        if let Some(a) = self.agents.get_mut(id) {
            a.pos = pos;
            a.facing = facing;
            if let Some(p) = place {
                a.loc = Loc::At(p);
            }
        }
    }

    /// Something the scene caused (the player's actions).
    pub fn emit(&mut self, mut d: EventDesc) -> events::EventId {
        if let Some(p) = self.places.locate(d.pos) {
            d.place = p;
        }
        if let Some(a) = d.source.and_then(|s| self.agents.get_mut(s)) {
            a.hot_until = self.clock.now + 60.0;
        }
        self.events.emit(d, self.clock.now)
    }

    /// Lines spoken since the last call.
    pub fn take_barks(&mut self) -> Vec<Bark> {
        std::mem::take(&mut self.barks)
    }

    /// Hands `id`'s decisions to an external mind as well (see
    /// `brain::ExternalMind`).
    pub fn attach_mind(&mut self, id: AgentId, mind: Box<dyn ExternalMind>) {
        self.minds.push(Mind { agent: id, mind: Mutex::new(mind), last_post: f64::NEG_INFINITY });
    }

    /// Director: starts a fight between two inmates.
    pub fn start_fight(&mut self, a: AgentId, b: AgentId) {
        self.execute(a, Intent::Attack(b));
    }

    /// Director: `a` attacks `b` whatever their roles (the player joining a
    /// fight). Returns the fight event.
    pub fn force_fight(&mut self, a: AgentId, b: AgentId) -> Option<events::EventId> {
        let now = self.clock.now;
        let x = self.agents.get(a)?;
        let (place, pos) = (x.loc.place(), x.pos);
        // Join an ongoing fight of `b` if there is one.
        let e = match self.agents.get(b).map(|y| (y.activity.act, y.activity.event)) {
            Some((Act::Fight, Some(e))) => e,
            _ => self.events.emit(EventDesc::new(EventKind::Fight, place, pos).by(a).against(b), now),
        };
        let x = self.agents.get_mut(a)?;
        let mut f = Activity::new(Act::Fight, place);
        f.target = Some(b);
        f.event = Some(e);
        f.since = now;
        x.activity = f;
        x.hot_until = now + 120.0;
        self.stats.fights += 1;
        Some(e)
    }

    /// Director: ends a fight; its fighters go back to their routine.
    pub fn end_fight(&mut self, e: events::EventId) {
        let place = self.events.get(e).map(|ev| ev.place);
        for (_, x) in self.agents.iter_mut() {
            if x.activity.act == Act::Fight && x.activity.event == Some(e) {
                x.activity = Activity::new(Act::Idle, place.unwrap_or(x.activity.place));
                x.activity.since = self.clock.now;
            }
        }
    }

    /// Director: put an abstract agent somewhere (story setup).
    pub fn place_agent(&mut self, id: AgentId, pos: Vec3) {
        let place = self.places.locate(pos);
        if let Some(a) = self.agents.get_mut(id) {
            a.pos = pos;
            if let Some(p) = place {
                a.loc = Loc::At(p);
            }
        }
    }

    /// Director: override an agent's activity (story characters).
    pub fn set_activity(&mut self, id: AgentId, mut act: Activity) {
        act.since = self.clock.now;
        if let Some(a) = self.agents.get_mut(id) {
            a.activity = act;
        }
    }

    /// Director: plant a memory.
    pub fn remember(&mut self, id: AgentId, f: Fact) {
        let now = self.clock.now;
        if let Some(a) = self.agents.get_mut(id) {
            a.memory.remember(f, now);
        }
    }

    pub fn rename(&mut self, id: AgentId, name: &str) {
        if let Some(a) = self.agents.get_mut(id) {
            a.name = name.to_owned();
        }
    }

    /// How much the most suspicious guard distrusts `id` (0..1).
    pub fn suspicion_of(&self, id: AgentId) -> f32 {
        let now = self.clock.now;
        self.guards.iter().filter_map(|g| self.agents.get(*g)).map(|g| g.memory.suspicion(id, now)).fold(0.0, f32::max)
    }

    pub fn tick(&mut self, dt: f64, focus: Focus) {
        let t0 = Instant::now();
        self.clock.advance(dt);
        self.retier_in -= dt;
        if self.retier_in <= 0.0 {
            self.retier_in = self.lod.retier;
            self.reindex(Some(focus));
            self.stats.retier_us = t0.elapsed().as_secs_f32() * 1e6;
        }
        let mut due = Vec::new();
        self.sched.due(&self.agents, self.clock.now, &self.lod, &mut due);
        let mut thinks = [0; 4];
        for &id in &due {
            thinks[self.agents.get(id).expect("live").tier as usize] += 1;
        }
        let t1 = Instant::now();
        let mut thoughts = self.think_all(&due);
        let t2 = Instant::now();
        thoughts.sort_by_key(|t| t.id);
        for t in thoughts {
            self.apply(t);
        }
        self.run_minds();
        self.events.prune(self.clock.now);
        let t3 = Instant::now();
        self.stats.thinks = thinks;
        self.stats.think_us = (t2 - t1).as_secs_f32() * 1e6;
        self.stats.apply_us = (t3 - t2).as_secs_f32() * 1e6;
        self.stats.total_us = (t3 - t0).as_secs_f32() * 1e6;
    }

    fn reindex(&mut self, focus: Option<Focus>) {
        let now = self.clock.now;
        if let Some(f) = focus {
            let places = &self.places;
            for (_, a) in self.agents.iter_mut() {
                a.importance = lod::importance(a, &f, |x, y| places.adjacent(x, y), now);
            }
        }
        self.sched.retier(&mut self.agents, &self.lod);
        self.occupancy.clear();
        self.occupancy.resize_with(self.places.len(), Vec::new);
        self.guards.clear();
        for (id, a) in self.agents.iter() {
            self.occupancy[a.loc.place().0 as usize].push(id);
            if a.is_guard() {
                self.guards.push(id);
            }
        }
    }

    fn think_all(&self, due: &[AgentId]) -> Vec<Thought> {
        let view = View { places: &self.places, agents: &self.agents, events: &self.events, occupancy: &self.occupancy, guards: &self.guards };
        let threads = self.threads.max(1);
        if threads == 1 || due.len() < PARALLEL_MIN {
            return due.iter().map(|&id| self.think(&view, id)).collect();
        }
        // TODO(engine): a persistent job system instead of scoped threads.
        let chunk = due.len().div_ceil(threads);
        let view = &view;
        std::thread::scope(|s| {
            let jobs: Vec<_> = due.chunks(chunk).map(|c| s.spawn(move || c.iter().map(|&id| self.think(view, id)).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().expect("think thread")).collect()
        })
    }

    fn think(&self, view: &View, id: AgentId) -> Thought {
        let a = self.agents.get(id).expect("live");
        let now = self.clock.now;
        let elapsed = if a.last_tick.is_finite() { (now - a.last_tick).max(0.0) } else { 0.0 };
        let needs = brain::integrate(a.needs, a.activity.act, elapsed);
        let mut percepts = Vec::new();
        let mut seen = a.seen;
        for e in self.events.after(a.seen) {
            seen = e.id;
            if e.source == Some(id) || a.tier == Tier::Dormant {
                continue;
            }
            let dist = a.pos.distance(e.pos);
            let place = a.loc.place();
            let near = self.places.adjacent(place, e.place);
            // Same rule for every awake tier for now; Full will add line of
            // sight / occlusion from the scene, Far may drop to place-level.
            let heard = match e.kind {
                EventKind::Radio => a.is_guard(),
                // Sight: only embodied agents have a known facing; ±60°.
                k if k.sight_only() => {
                    let to = (e.pos - a.pos).normalize_or_zero();
                    let fwd = Vec3::new(a.facing.sin(), 0.0, a.facing.cos());
                    a.body == Body::Embodied && dist <= e.range && near && (dist < 1.5 || to.x * fwd.x + to.z * fwd.z > 0.5)
                }
                _ => dist <= e.range && near,
            };
            if heard {
                percepts.push(Percept { event: e.id, kind: e.kind, source: e.source, subject: e.subject, about: e.about, place: e.place, pos: e.pos, dist });
            }
        }
        let mut intents = Vec::new();
        if a.role != Role::Player {
            let s = Situation { id, me: a, needs, now, tod: self.clock.time_of_day(), percepts: &percepts, view };
            self.brain.think(&s, &mut Rng::new(a.seed, a.thinks), &mut intents);
        }
        let target = intents.iter().rev().find_map(|i| if let Intent::Do(act) = i { Some(act.place) } else { None }).unwrap_or(a.activity.place);
        let (loc, pos) = if a.body == Body::Embodied { (a.loc.clone(), a.pos) } else { self.travel(a, elapsed, target) };
        Thought { id, needs, loc, pos, seen, percepts, intents }
    }

    /// Advances an abstract agent along its route by `elapsed`, then heads
    /// for `target`.
    fn travel(&self, a: &Agent, elapsed: f64, target: PlaceId) -> (Loc, Vec3) {
        let mut loc = a.loc.clone();
        let mut left = elapsed as f32 * WALK;
        if let Loc::Travel { route, leg, along } = &mut loc {
            loop {
                let len = self.leg(route[*leg], route[*leg + 1]);
                if *along + left < len {
                    *along += left;
                    break;
                }
                left -= len - *along;
                *leg += 1;
                *along = 0.0;
                if *leg + 1 >= route.len() {
                    break;
                }
            }
        }
        if let Loc::Travel { route, leg, .. } = &loc
            && *leg + 1 >= route.len()
        {
            loc = Loc::At(route[*leg]);
        }
        if loc.destination() != target {
            loc = match loc {
                Loc::At(p) => {
                    let route = self.places.route(p, target);
                    if route.len() > 1 { Loc::Travel { route, leg: 0, along: 0.0 } } else { Loc::At(p) }
                }
                Loc::Travel { route, leg, along } => {
                    // Finish the current leg, then the new way.
                    let mut r = vec![route[leg]];
                    r.extend(self.places.route(route[leg + 1], target));
                    Loc::Travel { route: r, leg: 0, along }
                }
            };
        }
        let pos = match &loc {
            Loc::At(p) => {
                let pl = self.places.get(*p);
                if pl.contains(a.pos) && a.loc == Loc::At(*p) { a.pos } else { pl.spot(a.seed) }
            }
            Loc::Travel { route, leg, along } => {
                let (f, t) = (self.places.get(route[*leg]).center, self.places.get(route[*leg + 1]).center);
                f.lerp(t, (*along / self.leg(route[*leg], route[*leg + 1])).min(1.0))
            }
        };
        (loc, pos)
    }

    fn leg(&self, a: PlaceId, b: PlaceId) -> f32 {
        self.places.get(a).links.iter().find(|l| l.0 == b).map_or(1.0, |l| l.1.max(1.0))
    }

    fn apply(&mut self, t: Thought) {
        let now = self.clock.now;
        let has_mind = self.minds.iter().any(|m| m.agent == t.id);
        let Some(a) = self.agents.get_mut(t.id) else { return };
        a.needs = t.needs;
        a.loc = t.loc;
        a.pos = t.pos;
        a.seen = t.seen;
        a.last_tick = now;
        a.thinks = a.thinks.wrapping_add(1);
        if has_mind && !t.percepts.is_empty() {
            self.post_snapshot(t.id, &t.percepts);
        }
        for i in t.intents {
            self.execute(t.id, i);
        }
    }

    /// The rules: what an agent may do at all, checked for built-in and
    /// external decisions alike.
    fn validate(&self, id: AgentId, i: &Intent) -> Result<(), &'static str> {
        let a = self.agents.get(id).ok_or("gone")?;
        match i {
            Intent::Do(act) => {
                if act.place.0 as usize >= self.places.len() {
                    return Err("no such place");
                }
                let ok = match a.role {
                    Role::Player => false,
                    Role::Guard { .. } => matches!(act.act, Act::Patrol | Act::Watch | Act::Respond | Act::OffDuty | Act::Idle),
                    Role::Inmate { .. } => !matches!(act.act, Act::Patrol | Act::Respond | Act::OffDuty | Act::Fight | Act::Escorted),
                };
                ok.then_some(()).ok_or("activity not allowed for role")
            }
            Intent::Say(text) => (text.chars().count() <= 120).then_some(()).ok_or("line too long"),
            Intent::Remember(_) => Ok(()),
            Intent::Raise(d) => match d.kind {
                EventKind::Shout => Ok(()),
                EventKind::Radio if a.is_guard() => Ok(()),
                _ => Err("event not allowed"),
            },
            Intent::Attack(t) => {
                let b = self.agents.get(*t).ok_or("no target")?;
                let free = |x: &Agent| !matches!(x.activity.act, Act::Fight | Act::Escorted);
                (a.is_inmate() && b.is_inmate() && *t != id && free(a) && free(b) && a.loc.place() == b.loc.place()).then_some(()).ok_or("cannot attack")
            }
            Intent::Separate(e) => {
                let ev = self.events.get(*e).ok_or("no such event")?;
                let fighters: Vec<&Agent> = [ev.source, ev.subject].into_iter().flatten().filter_map(|f| self.agents.get(f)).filter(|x| x.activity.act == Act::Fight && x.activity.event == Some(*e)).collect();
                // Embodied guards must actually reach a fighter.
                let close = if a.body == Body::Embodied { fighters.iter().any(|f| f.pos.distance(a.pos) < 2.5) } else { a.loc.place() == ev.place };
                (a.is_guard() && ev.kind == EventKind::Fight && !fighters.is_empty() && close).then_some(()).ok_or("cannot separate")
            }
        }
    }

    fn execute(&mut self, id: AgentId, i: Intent) {
        if let Err(why) = self.validate(id, &i) {
            self.stats.rejected += 1;
            if self.minds.iter().any(|m| m.agent == id) {
                self.note(trf("log.rejected", &[("intent", &format!("{i:?}")), ("why", &why)]));
            }
            return;
        }
        let now = self.clock.now;
        match i {
            Intent::Do(mut act) => {
                let a = self.agents.get_mut(id).expect("live");
                let c = a.activity;
                if (c.act, c.place, c.target, c.event) != (act.act, act.place, act.target, act.event) || act.at != c.at {
                    act.since = now;
                    a.activity = act;
                }
            }
            Intent::Say(text) => {
                let a = self.agents.get(id).expect("live");
                // One voice per reaction: if someone close by just said the
                // same thing, the others keep quiet.
                self.spoken.retain(|s| now - s.0 < 5.0);
                if self.spoken.iter().any(|s| s.2 == text && s.1.distance(a.pos) < 15.0) {
                    return;
                }
                self.spoken.push((now, a.pos, text.clone()));
                if a.tier <= Tier::Near {
                    let label = if a.is_guard() { tr("speaker.guard") } else { tr("speaker.inmate") };
                    let (line, pos, tier) = (format!("{}: {text}", a.name), a.pos, a.tier);
                    self.note(line);
                    self.barks.push(Bark { speaker: id, label, text, pos, tier });
                }
            }
            Intent::Remember(f) => self.agents.get_mut(id).expect("live").memory.remember(f, now),
            Intent::Raise(d) => {
                self.events.emit(d, now);
                self.agents.get_mut(id).expect("live").hot_until = now + 60.0;
            }
            Intent::Attack(t) => {
                let a = self.agents.get(id).expect("live");
                let (place, pos) = (a.loc.place(), a.pos);
                let e = self.events.emit(EventDesc::new(EventKind::Fight, place, pos).by(id).against(t), now);
                for (me, other) in [(id, t), (t, id)] {
                    let x = self.agents.get_mut(me).expect("live");
                    let mut f = Activity::new(Act::Fight, place);
                    f.target = Some(other);
                    f.event = Some(e);
                    f.since = now;
                    x.activity = f;
                    x.hot_until = now + 120.0;
                    x.memory.remember(Fact::new(other, FactKind::Hostile, 0.5), now);
                }
                self.stats.fights += 1;
                let (na, nb) = (self.agents.get(id).expect("live").name.clone(), self.agents.get(t).expect("live").name.clone());
                let pname = self.places.get(place).name.clone();
                self.note(trf("log.fight", &[("place", &pname), ("a", &na), ("b", &nb)]));
            }
            Intent::Separate(e) => {
                let ev = *self.events.get(e).expect("validated");
                let security = self.places.security;
                for f in [ev.source, ev.subject].into_iter().flatten() {
                    let Some(x) = self.agents.get_mut(f) else { continue };
                    if x.activity.act == Act::Fight && x.activity.event == Some(e) {
                        let mut esc = Activity::new(Act::Escorted, security).until(now + 600.0);
                        esc.since = now;
                        x.activity = esc;
                    }
                    self.agents.get_mut(id).expect("live").memory.remember(Fact::new(f, FactKind::Violence, 0.6), now);
                }
                self.stats.separated += 1;
                let name = self.agents.get(id).expect("live").name.clone();
                self.note(trf("log.separated", &[("name", &name)]));
            }
        }
    }

    fn note(&mut self, s: String) {
        if self.log.len() >= 8 {
            self.log.pop_front();
        }
        self.log.push_back(format!("[{}] {s}", self.clock.label()));
    }

    fn snapshot(&self, id: AgentId, percepts: &[Percept]) -> Snapshot {
        let a = self.agents.get(id).expect("live");
        let name = |x: Option<AgentId>| x.and_then(|x| self.agents.get(x)).map_or("?".to_string(), |x| x.name.clone());
        Snapshot {
            agent: id,
            name: a.name.clone(),
            role: match a.role {
                Role::Player => "player",
                Role::Inmate { .. } => "inmate",
                Role::Guard { .. } => "guard",
            },
            time: self.clock.label(),
            place: self.places.get(a.loc.place()).name.clone(),
            activity: format!("{:?}", a.activity.act),
            percepts: percepts.iter().map(|p| format!("{:?} by {} ({:.0} m)", p.kind, name(p.source), p.dist)).collect(),
            memory: a.memory.facts().iter().map(|f| format!("{:?} {} {:.2}", f.kind, name(Some(f.about)), f.strength)).collect(),
        }
    }

    fn post_snapshot(&mut self, id: AgentId, percepts: &[Percept]) {
        let snap = self.snapshot(id, percepts);
        let now = self.clock.now;
        if let Some(m) = self.minds.iter_mut().find(|m| m.agent == id) {
            m.last_post = now;
            m.mind.get_mut().expect("mind").post(snap);
        }
    }

    fn run_minds(&mut self) {
        const PERIOD: f64 = 10.0;
        let now = self.clock.now;
        for i in 0..self.minds.len() {
            let id = self.minds[i].agent;
            if now - self.minds[i].last_post >= PERIOD && self.agents.get(id).is_some() {
                self.post_snapshot(id, &[]);
            }
            let proposal = self.minds[i].mind.get_mut().expect("mind").poll();
            for intent in proposal.into_iter().flatten() {
                self.execute(id, intent);
            }
        }
    }

    /// Order-independent digest of the simulation state (determinism checks).
    pub fn digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x100_0000_01b3);
        };
        for (id, a) in self.agents.iter() {
            eat(id.index() as u64);
            eat(a.pos.x.to_bits() as u64 ^ (a.pos.z.to_bits() as u64) << 32);
            eat(a.activity.act as u64 ^ (a.activity.place.0 as u64) << 8);
            eat(a.needs.stress.to_bits() as u64);
        }
        eat(self.events.next().0 as u64);
        h
    }

    pub fn tiers(&self) -> [usize; 4] {
        TIERS.map(|t| self.sched.count(t))
    }
}

#[cfg(test)]
mod tests;
