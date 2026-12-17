//! The demo's scenes. Each is playable on its own and `N` always skips
//! ahead (the demo exists to be recorded as a video); played in order, the
//! choices of one scene carry into the next (`Story`).
//!
//! Scene 1 is its own module (`wakeup`); scenes 2–7 are scripts on the
//! shared gameplay in `play`.

pub mod hall;
pub mod laundry;
pub mod mess;
pub mod nav;
pub mod night;
pub mod play;
pub mod viewer;
pub mod wakeup;
pub mod yard;

use atlas::Engine;
use atlas::i18n::tr;
use atlas::math::Vec3;
use atlas::render::Renderer;

use crate::hud::Ui;
use crate::level::PITCH;
use crate::sim::Sim;
use crate::sim::agent::Role;
use crate::sim::clock::hm;
use crate::sim::memory::{Fact, FactKind};
use crate::sim::schedule::Shift;
use crate::sim::store::AgentId;
use crate::story::Story;
use play::Play;
use wakeup::World;

pub struct SceneInfo {
    /// Demo time code.
    pub time: &'static str,
    /// Text key of the title.
    pub title: &'static str,
    /// Prison clock when the scene starts.
    pub clock: f64,
}

impl SceneInfo {
    pub fn title(&self) -> &'static str {
        tr(self.title)
    }
}

pub const SCENES: &[SceneInfo] = &[
    SceneInfo { time: "00:00", title: "scene.1.title", clock: hm(6, 0) },
    SceneInfo { time: "01:00", title: "scene.2.title", clock: hm(6, 35) },
    SceneInfo { time: "02:30", title: "scene.3.title", clock: hm(6, 45) },
    SceneInfo { time: "04:00", title: "scene.4.title", clock: hm(9, 10) },
    SceneInfo { time: "06:00", title: "scene.5.title", clock: hm(12, 5) },
    SceneInfo { time: "08:00", title: "scene.6.title", clock: hm(13, 20) },
    SceneInfo { time: "09:30", title: "scene.7.title", clock: hm(20, 32) },
];

/// What a scene script gets each frame besides the shared gameplay.
pub struct Cx<'a> {
    pub w: &'a World,
    pub sim: &'a mut Sim,
    pub story: &'a mut Story,
}

pub trait Script {
    fn update(&mut self, p: &mut Play, cx: &mut Cx<'_>, dt: f32);
}

/// Scenes 2–7: shared gameplay plus the scene's script.
pub struct PlayScene {
    pub play: Play,
    script: Box<dyn Script>,
}

impl PlayScene {
    pub fn new(index: usize, r: &mut Renderer, w: &World, sim: &mut Sim, story: &mut Story) -> Self {
        let info = &SCENES[index];
        // The guards remember what the player did in earlier scenes.
        let player = sim.player();
        let guards: Vec<AgentId> = sim.agents.iter().filter(|(_, a)| a.is_guard()).map(|(id, _)| id).collect();
        for g in guards {
            sim.remember(g, Fact::new(player, FactKind::Disobeyed, story.suspicion));
        }
        let mut p = Play::new(index, info.time, info.title(), w);
        let script: Box<dyn Script> = match index {
            1 => Box::new(mess::Breakfast::new(&mut p, r, w, sim)),
            2 => Box::new(mess::Fight::new(&mut p, r, w, sim)),
            3 => Box::new(laundry::Favor::new(&mut p, r, w, sim)),
            4 => Box::new(hall::Stop::new(&mut p, r, w, sim)),
            5 => Box::new(yard::Clue::new(&mut p, r, w, sim)),
            _ => Box::new(night::Count::new(&mut p, r, w, sim)),
        };
        Self { play: p, script }
    }

    pub fn update(&mut self, e: &mut Engine, w: &World, sim: &mut Sim, story: &mut Story, dt: f32) {
        self.play.start_ambience(e, w, if self.play.night { 0.18 } else { 0.3 });
        self.play.update(e, w, sim, story, dt);
        let mut cx = Cx { w, sim, story };
        self.script.update(&mut self.play, &mut cx, dt);
    }

    pub fn draw(&mut self, e: &mut Engine, w: &World) {
        self.play.draw(e, w);
    }

    pub fn draw_ui(&mut self, ui: &mut Ui<'_>) {
        self.play.draw_ui(ui);
    }

    pub fn done(&self) -> bool {
        self.play.done
    }

    pub fn done_for(&self) -> f32 {
        self.play.auto_done_wait()
    }

    pub fn dispose(self, r: &mut Renderer) {
        self.play.dispose(r);
    }
}

/// The story's recurring characters, taken from the simulated population.
#[derive(Clone, Copy)]
pub enum Cast {
    /// The old-timer in the cell next to the player's.
    Walter,
    /// Block 09's day-shift hall guard.
    Jarrell,
    /// Block 09's night-shift hall guard.
    NightGuard,
    Moran,
    Lenny,
    /// The guard posted in the laundry.
    LaundryGuard,
}

pub fn cast(sim: &mut Sim, who: Cast) -> AgentId {
    let block = sim.places.halls.len();
    let hall = sim.places.halls[block - 1];
    let inmate_in = |sim: &Sim, k: f32| {
        let cell = sim.places.locate(Vec3::new(k * PITCH, 0.0, -2.0)).expect("cell");
        sim.agents.iter().find(|(_, a)| a.role == Role::Inmate { block: block as u8, cell }).map(|(id, _)| id).expect("inmate")
    };
    let (id, name) = match who {
        Cast::Walter => (inmate_in(sim, 1.0), "speaker.walter"),
        Cast::Moran => (inmate_in(sim, -2.0), "speaker.moran"),
        Cast::Lenny => (inmate_in(sim, -3.0), "speaker.lenny"),
        Cast::Jarrell => (sim.guards_at(hall, Shift::Day).next().expect("guard"), "speaker.jarrell"),
        Cast::NightGuard => (sim.guards_at(hall, Shift::Night).next().expect("guard"), "speaker.guard"),
        Cast::LaundryGuard => (sim.guards_at(sim.places.laundry, Shift::Day).next().expect("guard"), "speaker.guard"),
    };
    sim.rename(id, tr(name));
    id
}

/// Head height point of a body, for the camera to turn to.
pub fn head(p: &Play, i: usize) -> Vec3 {
    let b = &p.bodies[i];
    b.ch.pos + Vec3::new(0.0, if p.is_seated(i) { 1.1 } else { 1.6 }, 0.0)
}

/// Marks objective item `i` done.
pub fn tick_item(p: &mut Play, i: usize) {
    if let Some(o) = &mut p.objective
        && let Some(it) = o.items.get_mut(i)
    {
        it.1 = true;
    }
}

/// The guard on duty nearest to `pos` among those `sim` places in `place`.
pub fn nearest_guard(sim: &Sim, place: crate::sim::places::PlaceId, pos: Vec3) -> Option<AgentId> {
    sim.agents
        .iter()
        .filter(|(_, a)| a.is_guard() && a.loc.place() == place && !matches!(a.activity.act, crate::sim::agent::Act::OffDuty))
        .min_by(|a, b| a.1.pos.distance(pos).total_cmp(&b.1.pos.distance(pos)))
        .map(|(id, _)| id)
}
