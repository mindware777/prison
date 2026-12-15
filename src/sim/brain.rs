//! Decision making. A brain reads a `Situation` (the agent, what it just
//! perceived, a read-only view of the world) and writes `Intent`s. It never
//! mutates anything: intents are validated and applied afterwards, in a
//! fixed order, by the simulation. That keeps thinking parallel and
//! deterministic, and means a brain cannot break the rules of the world —
//! the same holds for minds outside the process (`ExternalMind`).
//!
//! The built-in `UtilityBrain`: the timetable gives the default, utility
//! scores pick free-time activities, and perceived events interrupt both.

use std::borrow::Cow;

use atlas::i18n::tr;
use atlas::math::Vec3;

use super::agent::{Act, Activity, Agent, Needs, Rng, Role};
use super::events::{EventDesc, EventId, EventKind, Events};
use super::lod::Tier;
use super::memory::{Fact, FactKind};
use super::places::{Kind, PlaceId, Places};
use super::schedule::{self, Duty};
use super::store::{AgentId, Store};

/// Something an agent noticed since it last thought.
#[derive(Clone, Copy, Debug)]
pub struct Percept {
    pub event: EventId,
    pub kind: EventKind,
    pub source: Option<AgentId>,
    pub subject: Option<AgentId>,
    pub about: Option<EventId>,
    pub place: PlaceId,
    pub pos: Vec3,
    pub dist: f32,
}

/// Read-only world for brains (shared by all threads while thinking).
pub struct View<'a> {
    pub places: &'a Places,
    pub agents: &'a Store<Agent>,
    pub events: &'a Events,
    /// Agents per place (index = place id), rebuilt at each re-tier.
    pub occupancy: &'a [Vec<AgentId>],
    pub guards: &'a [AgentId],
}

pub struct Situation<'a> {
    pub id: AgentId,
    pub me: &'a Agent,
    /// Needs already advanced to `now`.
    pub needs: Needs,
    pub now: f64,
    pub tod: f64,
    pub percepts: &'a [Percept],
    pub view: &'a View<'a>,
}

#[derive(Clone, Debug)]
pub enum Intent {
    /// Switch to (or keep) an activity.
    Do(Activity),
    /// A line of speech, heard by whoever is near (subtitles if embodied).
    Say(Cow<'static, str>),
    Remember(Fact),
    /// Shout, radio call (not fights; see `Attack`).
    Raise(EventDesc),
    /// Start a fight with an inmate in the same place.
    Attack(AgentId),
    /// Guard: break up the fight `EventId`; the fighters are escorted out.
    Separate(EventId),
}

pub trait Brain: Send + Sync {
    fn think(&self, s: &Situation, rng: &mut Rng, out: &mut Vec<Intent>);
}

/// Slot for a mind outside the frame loop — e.g. an AI service driving one
/// guard when the player supplies an API key. Not designed yet beyond this
/// contract:
/// - the sim posts a `Snapshot` when the agent perceives something (or
///   periodically) and polls for proposals; neither call may block;
/// - the agent's default brain keeps acting until a proposal arrives, and
///   is the fallback when the mind is slow, offline or wrong;
/// - proposals are ordinary `Intent`s and pass the same validation as
///   built-in decisions (an invalid one is dropped and counted).
pub trait ExternalMind: Send {
    fn post(&mut self, snapshot: Snapshot);
    fn poll(&mut self) -> Option<Vec<Intent>>;
}

/// Plain-data description of an agent's situation for an external mind
/// (text fields so it can become a prompt or a JSON payload).
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub agent: AgentId,
    pub name: String,
    pub role: &'static str,
    pub time: String,
    pub place: String,
    pub activity: String,
    pub percepts: Vec<String>,
    pub memory: Vec<String>,
}

pub struct UtilityBrain;

mod lines {
    //! Text keys (see `lang/*.lang`).
    pub const WARN_BARS: &str = "bark.warn_bars";
    pub const WARN_BARS_AGAIN: &str = "bark.warn_bars_again";
    pub const NEIGHBOUR_NOISE: &str = "bark.neighbour_noise";
    pub const FIGHT_SHOUT: &str = "bark.fight_shout";
    pub const BREAK_IT_UP: &str = "bark.break_it_up";
    pub const RADIO: &str = "bark.radio";
    pub const HEY_YOU: &str = "bark.hey_you";
}

const RESPONDERS: usize = 3;

impl Brain for UtilityBrain {
    fn think(&self, s: &Situation, rng: &mut Rng, out: &mut Vec<Intent>) {
        match s.me.role {
            Role::Player => {}
            Role::Guard { post, shift } => guard(s, post, schedule::on_shift(shift, s.tod), rng, out),
            Role::Inmate { block, cell } => inmate(s, block, cell, rng, out),
        }
    }
}

fn act(a: Act, place: PlaceId) -> Activity {
    Activity::new(a, place)
}

/// Whether the fight `e` still has someone fighting in it.
fn fight_on(v: &View, e: EventId) -> bool {
    let Some(ev) = v.events.get(e) else { return false };
    [ev.source, ev.subject].into_iter().flatten().any(|f| v.agents.get(f).is_some_and(|a| a.activity.act == Act::Fight && a.activity.event == Some(e)))
}

fn guard(s: &Situation, post: PlaceId, on_shift: bool, rng: &mut Rng, out: &mut Vec<Intent>) {
    let v = s.view;
    let me = s.me;
    let now = s.now;
    let cur = me.activity;
    if !on_shift {
        if cur.act != Act::OffDuty && cur.act != Act::Respond {
            out.push(Intent::Do(act(Act::OffDuty, v.places.staff)));
        }
        return;
    }
    for p in s.percepts {
        match p.kind {
            EventKind::DoorRattle => {
                let Some(who) = p.source else { continue };
                if cur.act == Act::Respond {
                    continue;
                }
                let warned = me.memory.strength(who, FactKind::Disturbance, now);
                if warned < 0.25 {
                    out.push(Intent::Say(tr(lines::WARN_BARS).into()));
                } else {
                    out.push(Intent::Say(tr(lines::WARN_BARS_AGAIN).into()));
                    out.push(Intent::Remember(Fact::new(who, FactKind::Disobeyed, 0.4)));
                }
                out.push(Intent::Remember(Fact::new(who, FactKind::Disturbance, 0.3)));
                let mut w = act(Act::Watch, cur.place).until(now + 4.0);
                w.at = Some(p.pos);
                w.target = Some(who);
                out.push(Intent::Do(w));
            }
            EventKind::Suspicious => {
                let Some(who) = p.source else { continue };
                if matches!(cur.act, Act::Respond) || (cur.act == Act::Watch && cur.target == Some(who) && now < cur.until) {
                    continue;
                }
                out.push(Intent::Say(tr(lines::HEY_YOU).into()));
                out.push(Intent::Remember(Fact::new(who, FactKind::Disturbance, 0.5)));
                let mut w = act(Act::Watch, cur.place).until(now + 6.0);
                w.at = Some(p.pos);
                w.target = Some(who);
                out.push(Intent::Do(w));
            }
            EventKind::Fight | EventKind::Shout | EventKind::Radio => {
                let fight = if p.kind == EventKind::Fight { Some(p.event) } else { p.about };
                let Some(fight) = fight else { continue };
                if cur.act == Act::Respond || !fight_on(v, fight) {
                    continue;
                }
                let Some(ev) = v.events.get(fight) else { continue };
                // Only the nearest few on-duty guards go; the others hold
                // their posts. Every guard computes the same ranking.
                let mut near: Vec<(f32, AgentId)> = v
                    .guards
                    .iter()
                    .filter_map(|&g| v.agents.get(g).filter(|a| a.activity.act != Act::OffDuty).map(|a| (a.pos.distance(ev.pos), g)))
                    .collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                if !near.iter().take(RESPONDERS).any(|&(_, g)| g == s.id) {
                    continue;
                }
                let mut r = act(Act::Respond, ev.place);
                r.event = Some(fight);
                r.at = Some(ev.pos);
                out.push(Intent::Do(r));
                if p.kind != EventKind::Radio {
                    if p.dist < 25.0 {
                        out.push(Intent::Say(tr(lines::BREAK_IT_UP).into()));
                    }
                    let radioed = v.events.after(EventId(fight.0 - 1)).any(|e| e.kind == EventKind::Radio && e.about == Some(fight));
                    if !radioed {
                        out.push(Intent::Say(tr(lines::RADIO).into()));
                        out.push(Intent::Raise(EventDesc::new(EventKind::Radio, ev.place, ev.pos).by(s.id).about(fight)));
                    }
                }
                return;
            }
        }
    }
    match cur.act {
        Act::Respond => {
            let e = cur.event.expect("respond event");
            if !fight_on(v, e) {
                out.push(Intent::Do(act(Act::Patrol, post)));
            } else {
                let arrived = if me.body == super::agent::Body::Embodied {
                    v.events.get(e).is_some_and(|ev| [ev.source, ev.subject].into_iter().flatten().filter_map(|f| v.agents.get(f)).any(|f| f.pos.distance(me.pos) < 2.2))
                } else {
                    me.loc == super::agent::Loc::At(cur.place)
                };
                if arrived {
                    out.push(Intent::Separate(e));
                }
            }
        }
        Act::Watch if now < cur.until => {}
        Act::Patrol if cur.place == post => {}
        _ => out.push(Intent::Do(act(Act::Patrol, post))),
    }
    let _ = rng;
}

/// Activity and place the timetable asks of an inmate right now; free time
/// is chosen by utility.
fn duty_activity(s: &Situation, block: u8, cell: PlaceId, rng: &mut Rng) -> Activity {
    let v = s.view;
    let n = s.needs;
    let t = &s.me.traits;
    let hall = v.places.halls[block as usize - 1];
    match schedule::inmate(block, s.tod) {
        Duty::Sleep => act(Act::Sleep, cell),
        Duty::RollCall => act(Act::RollCall, cell),
        Duty::LockIn => act(Act::Idle, cell),
        Duty::Meal => act(Act::Eat, v.places.mess),
        Duty::Work => act(Act::Work, if s.me.seed.is_multiple_of(3) { v.places.laundry } else { v.places.workshop }),
        Duty::Yard => act(if n.social * t.sociability > 0.35 { Act::Socialize } else { Act::Exercise }, v.places.yard),
        Duty::Free => {
            let cur = s.me.activity;
            // Inertia: the current choice gets a bonus so agents don't
            // flip between close scores.
            let keep = |a: Act, p: PlaceId| if (a, p) == (cur.act, cur.place) { 0.15 } else { 0.0 };
            let options = [
                (Act::Socialize, hall, n.social * (0.6 + t.sociability)),
                (Act::Shower, v.places.showers, n.hygiene * 1.2),
                (Act::Idle, cell, n.fatigue * 0.22),
                (Act::Idle, hall, 0.2 + rng.f() * 0.05),
            ];
            let best = options.iter().max_by(|a, b| (a.2 + keep(a.0, a.1)).total_cmp(&(b.2 + keep(b.0, b.1)))).expect("options");
            act(best.0, best.1)
        }
    }
}

fn inmate(s: &Situation, block: u8, cell: PlaceId, rng: &mut Rng, out: &mut Vec<Intent>) {
    let v = s.view;
    let me = s.me;
    let now = s.now;
    let cur = me.activity;
    match cur.act {
        Act::Escorted if now < cur.until => return,
        Act::Fight => {
            if now - cur.since > 45.0 {
                if let Some(t) = cur.target {
                    out.push(Intent::Remember(Fact::new(t, FactKind::Hostile, 0.6)));
                }
                out.push(Intent::Do(duty_activity(s, block, cell, rng)));
            }
            return;
        }
        _ => {}
    }
    for p in s.percepts {
        match p.kind {
            EventKind::Fight if p.subject != Some(s.id) => {
                if let Some(f) = p.source {
                    out.push(Intent::Remember(Fact::new(f, FactKind::Violence, 0.5)));
                }
                if me.traits.discipline > 0.6 && rng.f() < 0.7 {
                    out.push(Intent::Say(tr(lines::FIGHT_SHOUT).into()));
                    out.push(Intent::Raise(EventDesc::new(EventKind::Shout, p.place, me.pos).by(s.id).about(p.event)));
                } else if me.traits.aggression > 0.5 {
                    let mut w = act(Act::Watch, p.place).until(now + 30.0);
                    w.at = Some(p.pos);
                    out.push(Intent::Do(w));
                    return;
                }
            }
            EventKind::DoorRattle if me.tier <= Tier::Near && cur.act != Act::Sleep && me.traits.aggression > 0.45 && rng.f() < 0.6 => {
                out.push(Intent::Say(tr(lines::NEIGHBOUR_NOISE).into()));
            }
            _ => {}
        }
    }
    if cur.act == Act::Watch && now < cur.until {
        return;
    }
    let want = duty_activity(s, block, cell, rng);
    // Trouble: in a crowd, stressed aggressive inmates (more so with a
    // grudge against someone present) start fights.
    let crowd = v.places.get(me.loc.place()).kind;
    if me.loc == super::agent::Loc::At(want.place) && matches!(crowd, Kind::Yard | Kind::Mess | Kind::Hall) {
        let others = &v.occupancy[want.place.0 as usize];
        if others.len() > 1 {
            let target = others[rng.next() as usize % others.len()];
            let grudge = me.memory.strength(target, FactKind::Hostile, now);
            let dt = (now - me.last_tick).clamp(0.0, 10.0) as f32;
            let a = me.traits.aggression;
            let p = 8e-6 * a * a * a * (0.3 + s.needs.stress) * (1.0 + grudge * 30.0) * dt;
            if target != s.id && v.agents.get(target).is_some_and(Agent::is_inmate) && rng.f() < p {
                out.push(Intent::Attack(target));
                return;
            }
        }
    }
    let c = me.activity;
    if c.act != want.act || c.place != want.place {
        out.push(Intent::Do(want));
    }
}

/// Needs drift with time and are satisfied by activities (per hour rates).
pub fn integrate(n: Needs, a: Act, seconds: f64) -> Needs {
    let h = (seconds / 3600.0) as f32;
    let mut n = n;
    let up = |v: &mut f32, rate: f32| *v = (*v + rate * h).clamp(0.0, 1.0);
    let mut stress = 0.03;
    match a {
        Act::Eat => up(&mut n.hunger, -2.5),
        _ => up(&mut n.hunger, 1.0 / 7.0),
    }
    match a {
        Act::Sleep => up(&mut n.fatigue, -1.0 / 6.0),
        Act::Exercise | Act::Work | Act::Fight => up(&mut n.fatigue, 1.0 / 14.0),
        _ => up(&mut n.fatigue, 1.0 / 20.0),
    }
    match a {
        Act::Shower => up(&mut n.hygiene, -4.0),
        Act::Work | Act::Exercise | Act::Fight => up(&mut n.hygiene, 1.0 / 10.0),
        _ => up(&mut n.hygiene, 1.0 / 24.0),
    }
    match a {
        Act::Socialize => up(&mut n.social, -1.5),
        Act::Eat => up(&mut n.social, -0.4),
        _ => up(&mut n.social, 1.0 / 10.0),
    }
    match a {
        Act::Exercise | Act::Socialize | Act::Sleep => stress -= 0.25,
        Act::Fight => stress += 2.0,
        Act::Idle => stress += 0.03,
        _ => {}
    }
    stress += (n.hunger - 0.7).max(0.0) * 0.5;
    up(&mut n.stress, stress);
    n
}
