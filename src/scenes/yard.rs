//! Scene 6, the yard: Walter's plan. What Walter says depends on what became
//! of the package; he hands over a note with the clue, and the player
//! studies the way out (tower, wire, utility building). Staring at the
//! fence is something the yard guards can see.

use atlas::i18n::tr;
use atlas::math::{Vec2, Vec3};
use atlas::render::Renderer;

use super::play::{CrowdCfg, Goal, Obj, Play, Spot, yaw_to};
use super::wakeup::{RIG_INMATE, World};
use super::{Cast, Cx, Script, cast, head, tick_item};
use crate::sim::Sim;
use crate::sim::events::{EventDesc, EventKind};
use crate::story::Package;

const WALTER: u32 = 1;
const VIEW: u32 = 10;
const VIEW_KEYS: [&str; 3] = ["s6.think.tower", "s6.think.wire", "s6.think.building"];

pub struct Clue {
    stage: u32,
    timer: f32,
    walter: usize,
    studying: Option<usize>,
    studied: u8,
}

impl Clue {
    pub fn new(p: &mut Play, r: &mut Renderer, w: &World, sim: &mut Sim) -> Self {
        let y = &w.areas.yard;
        p.ground = y.ground;
        p.spawn_player(r, w, sim, y.start, yaw_to(y.start, y.bench.stand));
        let id = cast(sim, Cast::Walter);
        let walter = p.spawn_actor(r, w, sim, RIG_INMATE, id, tr("speaker.walter"), y.bench.stand, y.bench.yaw);
        p.sit_now(w, walter, y.bench);
        p.crowd = Some(CrowdCfg {
            places: vec![sim.places.yard],
            max_inmates: 20,
            max_guards: 3,
            seats: Vec::new(),
            reserved: Vec::new(),
            exit: y.exit,
            patrol: y.patrol.clone(),
            ground: y.ground,
            bounds: (Vec2::new(-30.0, -20.5), Vec2::new(30.0, -5.0)),
        });
        // Talk from the front of the bench (Walter faces the fence, −z).
        p.spots.push(Spot { id: WALTER, pos: y.bench.stand - Vec3::new(0.0, 0.0, 0.4), radius: 1.6, label: tr("s6.spot.walter"), on: true });
        for (i, (stand, _)) in y.views.iter().enumerate() {
            p.spots.push(Spot { id: VIEW + i as u32, pos: *stand, radius: 1.6, label: tr("s6.spot.view"), on: false });
        }
        p.objective = Some(Obj { title: tr("s6.obj"), hint: tr("s6.obj_hint"), items: vec![(tr("s6.item.walter"), false)] });
        Self { stage: 0, timer: 0.0, walter, studying: None, studied: 0 }
    }
}

impl Script for Clue {
    fn update(&mut self, p: &mut Play, cx: &mut Cx<'_>, dt: f32) {
        let y = &cx.w.areas.yard;
        let walter = tr("speaker.walter");
        self.timer += dt;
        let used = p.take_used();
        match self.stage {
            0 => {
                if self.timer > 2.6 && self.timer - dt <= 2.6 {
                    p.think(tr("s6.think.sky"), 2.8);
                }
                if used == Some(WALTER) {
                    p.enable(WALTER, false);
                    tick_item(p, 0);
                    p.control = false;
                    p.look_at = Some(head(p, self.walter));
                    let key = match cx.story.package {
                        Package::Carried => "s6.walter.carried",
                        Package::Hidden => "s6.walter.hidden",
                        Package::Confiscated => {
                            cx.story.add_trust(-1);
                            "s6.walter.confiscated"
                        }
                        Package::None => "s6.walter.none",
                    };
                    p.say(walter, tr(key), 3.6);
                    if cx.story.trust <= 0 {
                        p.say(walter, tr("s6.walter.doubt"), 3.2);
                    }
                    p.say(walter, tr("s6.walter.tomorrow"), 3.0);
                    p.say(walter, tr("s6.walter.note"), 2.6);
                    self.stage = 1;
                }
            }
            1 => {
                if !p.busy() {
                    p.note = Some(tr("s6.note"));
                    self.stage = 2;
                }
            }
            2 => {
                if p.note.is_none() {
                    p.look_at = None;
                    p.control = true;
                    p.think(tr("s6.think.study"), 2.8);
                    let mut items: Vec<(&'static str, bool)> = vec![(tr("s6.item.tower"), false), (tr("s6.item.wire"), false), (tr("s6.item.building"), false)];
                    items.insert(0, (tr("s6.item.walter"), true));
                    p.objective = Some(Obj { title: tr("s6.obj2"), hint: tr("s6.obj2_hint"), items });
                    for i in 0..3 {
                        p.enable(VIEW + i, true);
                    }
                    self.stage = 3;
                }
            }
            3 => {
                if let Some(id) = used
                    && (VIEW..VIEW + 3).contains(&id)
                {
                    let i = (id - VIEW) as usize;
                    p.enable(id, false);
                    p.control = false;
                    p.look_at = Some(y.views[i].1);
                    p.think(tr(VIEW_KEYS[i]), 3.6);
                    tick_item(p, i + 1);
                    self.studied += 1;
                    cx.story.studied = self.studied;
                    // Lingering at the fence is visible.
                    let pos = p.player().pos;
                    cx.sim.emit(EventDesc::new(EventKind::Suspicious, cx.sim.places.yard, pos).by(cx.sim.player()));
                    self.studying = Some(i);
                    self.timer = 0.0;
                }
                if self.studying.is_some() && self.timer > 3.8 {
                    self.studying = None;
                    p.look_at = None;
                    p.control = true;
                    if self.studied >= 3 {
                        p.control = false;
                        p.think(tr("s6.think.done"), 3.2);
                        self.stage = 4;
                    }
                }
            }
            4
                if !p.busy() => {
                    p.finish();
                    self.stage = 5;
                }
            _ => {}
        }
        // Walter watches the fence.
        if self.stage < 1 {
            p.bodies[self.walter].goal = Goal::Sit(y.bench);
        }
    }
}
