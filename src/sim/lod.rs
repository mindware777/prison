//! Simulation level of detail. Every agent always exists, but how often it
//! thinks and how precisely it perceives depends on how much it matters
//! right now (distance to the focus, story pins, recent involvement).
//!
//! | tier    | think every | perception            | movement            |
//! |---------|-------------|-----------------------|---------------------|
//! | Full    | 0.1 s       | exact distances       | scene body (navmesh)|
//! | Near    | 0.5 s       | exact distances       | place graph         |
//! | Far     | 3 s         | same / adjacent place | place graph         |
//! | Dormant | 60 s        | none (timetable only) | snap to timetable   |
//!
//! Tiers are reassigned a few times a second with hysteresis so agents on
//! a boundary don't flicker. Within a tier, due agents are served
//! round-robin up to a per-frame count budget; whoever was skipped is just
//! a little late, and the elapsed time is caught up on the next think.

use atlas::math::Vec3;

use super::agent::{Act, Agent, Role};
use super::places::PlaceId;
use super::store::{AgentId, Store};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Full,
    Near,
    Far,
    Dormant,
}

pub const TIERS: [Tier; 4] = [Tier::Full, Tier::Near, Tier::Far, Tier::Dormant];

#[derive(Clone, Copy, Debug)]
pub struct LodConfig {
    /// Max agents per tier (Full, Near); the rest are Far or Dormant.
    pub full_max: usize,
    pub near_max: usize,
    /// Minimum importance for Full / Near.
    pub full_min: f32,
    pub near_min: f32,
    /// Bonus an agent keeps for its current tier (hysteresis).
    pub stickiness: f32,
    /// Think interval per tier (world seconds).
    pub interval: [f64; 4],
    /// Max thinks per frame per tier.
    pub budget: [usize; 4],
    /// Real seconds between tier reassignments.
    pub retier: f64,
}

impl Default for LodConfig {
    fn default() -> Self {
        Self {
            full_max: 32,
            near_max: 200,
            full_min: 0.45,
            near_min: 0.12,
            stickiness: 0.08,
            interval: [0.1, 0.5, 3.0, 60.0],
            budget: [usize::MAX, 120, 120, 40],
            retier: 0.25,
        }
    }
}

/// What the player (camera) is looking at.
#[derive(Clone, Copy, Debug)]
pub struct Focus {
    pub pos: Vec3,
    pub place: Option<PlaceId>,
}

pub fn importance(a: &Agent, focus: &Focus, adjacent: impl Fn(PlaceId, PlaceId) -> bool, now: f64) -> f32 {
    if a.pinned {
        return 10.0;
    }
    let d = a.pos.distance(focus.pos);
    let mut s = 4.0 / (4.0 + d); // 1 at the focus, 0.29 at 10 m, 0.06 at 60 m
    let place = a.loc.place();
    if let Some(f) = focus.place {
        if place == f {
            s += 0.25;
        } else if adjacent(place, f) {
            s += 0.1;
        }
    }
    if a.hot_until > now {
        s += 0.3;
    }
    // Asleep or off-site and far away: nothing to simulate.
    if matches!(a.activity.act, Act::Sleep | Act::OffDuty) && s < 0.1 {
        s *= 0.25;
    }
    s
}

#[derive(Default)]
pub struct Scheduler {
    pub lists: [Vec<AgentId>; 4],
    cursor: [usize; 4],
}

impl Scheduler {
    /// Reassigns tiers from importance (already computed on the agents).
    pub fn retier(&mut self, agents: &mut Store<crate::sim::agent::Agent>, cfg: &LodConfig) {
        let mut ranked: Vec<(f32, AgentId)> = agents
            .iter()
            .filter(|(_, a)| a.role != Role::Player)
            .map(|(id, a)| {
                let sticky = match a.tier {
                    Tier::Full => 2.0,
                    Tier::Near => 1.0,
                    _ => 0.0,
                };
                (a.importance + sticky * cfg.stickiness, id)
            })
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for l in &mut self.lists {
            l.clear();
        }
        for (rank, &(score, id)) in ranked.iter().enumerate() {
            let a = agents.get_mut(id).expect("live");
            let raw = a.importance;
            a.tier = if a.pinned || (rank < cfg.full_max && score >= cfg.full_min) {
                Tier::Full
            } else if rank < cfg.full_max + cfg.near_max && score >= cfg.near_min {
                Tier::Near
            } else if raw > 0.02 || !matches!(a.activity.act, Act::Sleep | Act::OffDuty) {
                Tier::Far
            } else {
                Tier::Dormant
            };
            self.lists[a.tier as usize].push(id);
        }
        for (c, l) in self.cursor.iter_mut().zip(&self.lists) {
            if *c >= l.len() {
                *c = 0;
            }
        }
    }

    /// Agents due to think now, round-robin within each tier's budget.
    pub fn due(&mut self, agents: &Store<Agent>, now: f64, cfg: &LodConfig, out: &mut Vec<AgentId>) {
        for t in 0..4 {
            let list = &self.lists[t];
            let n = list.len();
            let mut taken = 0;
            let mut i = 0;
            while i < n && taken < cfg.budget[t] {
                let id = list[(self.cursor[t] + i) % n];
                i += 1;
                if let Some(a) = agents.get(id)
                    && now - a.last_tick >= cfg.interval[t]
                {
                    out.push(id);
                    taken += 1;
                }
            }
            if n > 0 {
                self.cursor[t] = (self.cursor[t] + i) % n;
            }
        }
    }

    pub fn count(&self, t: Tier) -> usize {
        self.lists[t as usize].len()
    }
}
