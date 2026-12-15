//! The abstract agent: everything the simulation knows about a person,
//! whether or not a body exists for it in the scene. A body (`Character`)
//! is only a view that the scene creates for nearby agents and syncs back.

use atlas::math::Vec3;

use super::events::EventId;
use super::lod::Tier;
use super::memory::Memory;
use super::places::PlaceId;
use super::schedule::Shift;
use super::store::AgentId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Driven by input; never thinks, but is seen and remembered.
    Player,
    Inmate { block: u8, cell: PlaceId },
    Guard { post: PlaceId, shift: Shift },
}

/// Personality, 0..1, fixed at spawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Traits {
    pub aggression: f32,
    pub sociability: f32,
    /// Follows rules and orders; also how likely to report trouble.
    pub discipline: f32,
}

/// 0 = satisfied, 1 = urgent.
#[derive(Clone, Copy, Debug, Default)]
pub struct Needs {
    pub hunger: f32,
    pub fatigue: f32,
    pub hygiene: f32,
    pub social: f32,
    pub stress: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Sleep,
    Idle,
    Eat,
    Work,
    Exercise,
    Shower,
    Socialize,
    /// Standing at the cell door for a count.
    RollCall,
    /// Guard on post (walks the place).
    Patrol,
    /// Stop and look at `at` until `until`.
    Watch,
    /// Guard heading to `event` at `place`.
    Respond,
    /// Fighting `target`.
    Fight,
    /// Being taken to security.
    Escorted,
    /// Off shift (guards), outside the wall.
    OffDuty,
}

#[derive(Clone, Copy, Debug)]
pub struct Activity {
    pub act: Act,
    pub place: PlaceId,
    pub at: Option<Vec3>,
    pub target: Option<AgentId>,
    pub event: Option<EventId>,
    pub since: f64,
    pub until: f64,
}

impl Activity {
    pub fn new(act: Act, place: PlaceId) -> Self {
        Self { act, place, at: None, target: None, event: None, since: 0.0, until: f64::INFINITY }
    }

    pub fn until(mut self, t: f64) -> Self {
        self.until = t;
        self
    }
}

/// Where an abstract agent is on the place graph.
#[derive(Clone, Debug, PartialEq)]
pub enum Loc {
    At(PlaceId),
    /// Walking `route` (place ids, first = start); `along` meters into leg
    /// `leg` (route[leg] → route[leg + 1]).
    Travel { route: Vec<PlaceId>, leg: usize, along: f32 },
}

impl Loc {
    /// The place the agent is in or last left.
    pub fn place(&self) -> PlaceId {
        match self {
            Loc::At(p) => *p,
            Loc::Travel { route, leg, .. } => route[*leg],
        }
    }

    pub fn destination(&self) -> PlaceId {
        match self {
            Loc::At(p) => *p,
            Loc::Travel { route, .. } => *route.last().expect("route"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// Simulated on the place graph only.
    Abstract,
    /// The scene owns a body for it and reports its position every frame;
    /// the sim decides, the scene moves.
    Embodied,
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub name: String,
    pub role: Role,
    pub traits: Traits,
    pub needs: Needs,
    pub loc: Loc,
    pub pos: Vec3,
    /// Facing (yaw, radians; 0 = +Z) — known for embodied agents.
    pub facing: f32,
    pub activity: Activity,
    pub memory: Memory,
    pub body: Body,
    pub tier: Tier,
    pub importance: f32,
    /// Story relevance: the director keeps it at full detail.
    pub pinned: bool,
    /// Recently involved in an event (raises importance until then).
    pub hot_until: f64,
    pub last_tick: f64,
    /// Newest event already perceived.
    pub seen: EventId,
    pub seed: u32,
    /// Thinks done so far (feeds the per-agent RNG).
    pub thinks: u32,
}

impl Agent {
    pub fn new(name: String, role: Role, traits: Traits, home: PlaceId, pos: Vec3, seed: u32) -> Self {
        Self {
            name,
            role,
            traits,
            needs: Needs::default(),
            loc: Loc::At(home),
            pos,
            facing: 0.0,
            activity: Activity::new(Act::Idle, home),
            memory: Memory::default(),
            body: Body::Abstract,
            tier: Tier::Dormant,
            importance: 0.0,
            pinned: false,
            hot_until: 0.0,
            last_tick: f64::NEG_INFINITY,
            seen: EventId(0),
            seed,
            thinks: 0,
        }
    }

    pub fn is_guard(&self) -> bool {
        matches!(self.role, Role::Guard { .. })
    }

    pub fn is_inmate(&self) -> bool {
        matches!(self.role, Role::Inmate { .. })
    }
}

/// Small deterministic RNG (xorshift), seeded per agent and think so the
/// result does not depend on which thread thought.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32, n: u32) -> Self {
        let mut s = seed ^ n.wrapping_mul(0x85EB_CA6B) ^ 0x2545_F491;
        if s == 0 {
            s = 1;
        }
        let mut r = Self(s);
        r.next();
        r
    }

    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// 0..1
    pub fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
}
