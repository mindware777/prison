//! Scene 4, the laundry: Walter's favor. The package is in the third dryer;
//! searching the dryers is something a guard can *see* (a `Suspicious`
//! event, perceived only by those facing it), and the laundry guard walks a
//! round, so the player has to pick their moments.

use std::f32::consts::PI;

use atlas::i18n::tr;
use atlas::math::{Vec2, Vec3};
use atlas::render::Renderer;

use super::play::{CrowdCfg, Goal, Obj, Play, Spot, yaw_to};
use super::wakeup::{RIG_GUARD, RIG_INMATE, World};
use super::{Cast, Cx, Script, cast, head, tick_item};
use crate::sim::Sim;
use crate::sim::agent::Act;
use crate::sim::events::{EventDesc, EventKind};
use crate::sim::store::AgentId;
use crate::story::Package;

const DRYER: u32 = 10;
/// The dryer with the package (the third).
const THE_DRYER: usize = 2;
const CART: u32 = 20;
const WALTER: u32 = 21;

pub struct Favor {
    stage: u32,
    timer: f32,
    walter: usize,
    guard: usize,
    guard_id: AgentId,
    waypoint: usize,
    checked: [bool; 6],
}

impl Favor {
    pub fn new(p: &mut Play, r: &mut Renderer, w: &World, sim: &mut Sim) -> Self {
        let l = &w.areas.laundry;
        p.spawn_player(r, w, sim, Vec3::new(29.5, 0.0, 21.3), 0.0);
        let id = cast(sim, Cast::Walter);
        let walter = p.spawn_actor(r, w, sim, RIG_INMATE, id, tr("speaker.walter"), l.walter, yaw_to(l.walter, Vec3::new(29.5, 0.0, 22.0)));
        p.bodies[walter].goal = Goal::Look(Vec3::new(29.5, 1.6, 21.3));
        let guard_id = cast(sim, Cast::LaundryGuard);
        let gp = l.patrol[0];
        let guard = p.spawn_actor(r, w, sim, RIG_GUARD, guard_id, tr("speaker.guard"), gp, PI * 0.5);
        p.crowd = Some(CrowdCfg {
            places: vec![sim.places.laundry],
            max_inmates: 8,
            max_guards: 0,
            seats: Vec::new(),
            reserved: Vec::new(),
            exit: l.exit,
            patrol: Vec::new(),
            ground: 0.0,
            bounds: (Vec2::new(23.0, 21.0), Vec2::new(36.5, 31.5)),
        });
        for (i, d) in l.dryers.iter().enumerate() {
            p.spots.push(Spot { id: DRYER + i as u32, pos: *d, radius: 1.1, label: tr("s4.spot.dryer"), on: false });
        }
        p.spots.push(Spot { id: CART, pos: l.cart + Vec3::new(0.0, 0.0, 1.0), radius: 1.3, label: tr("s4.spot.cart"), on: false });
        p.spots.push(Spot { id: WALTER, pos: l.walter - Vec3::new(1.2, 0.0, 0.0), radius: 1.5, label: tr("s4.spot.walter"), on: false });
        p.look_at = Some(head(p, walter));
        p.control = false;
        Self { stage: 0, timer: 0.0, walter, guard, guard_id, waypoint: 1, checked: [false; 6] }
    }

    /// The laundry guard walks his round; when the sim has him watching
    /// someone, he stops and looks at them.
    fn guard(&mut self, p: &mut Play, cx: &Cx<'_>) {
        let l = &cx.w.areas.laundry;
        let watching = cx.sim.agent(self.guard_id).filter(|a| a.activity.act == Act::Watch).and_then(|a| a.activity.at);
        let b = &mut p.bodies[self.guard];
        if let Some(at) = watching {
            b.goal = Goal::Look(at);
            return;
        }
        let wp = l.patrol[self.waypoint % l.patrol.len()];
        if Vec2::new(wp.x - b.ch.pos.x, wp.z - b.ch.pos.z).length() < 0.25 {
            self.waypoint += 1;
        }
        b.goal = Goal::Go { pos: l.patrol[self.waypoint % l.patrol.len()], face: None };
    }

    fn give_spots(&self, p: &mut Play, on: bool) {
        for (i, checked) in self.checked.iter().enumerate() {
            p.enable(DRYER + i as u32, on && !checked);
        }
    }
}

impl Script for Favor {
    fn update(&mut self, p: &mut Play, cx: &mut Cx<'_>, dt: f32) {
        let walter = tr("speaker.walter");
        self.timer += dt;
        self.guard(p, cx);
        let used = p.take_used();
        // Searching a dryer, at any stage while they are open.
        if let Some(id) = used
            && (DRYER..DRYER + 6).contains(&id)
        {
            let i = (id - DRYER) as usize;
            self.checked[i] = true;
            p.enable(id, false);
            let pos = p.player().pos;
            cx.sim.emit(EventDesc::new(EventKind::Suspicious, cx.sim.places.laundry, pos).by(cx.sim.player()));
            if i == THE_DRYER {
                self.give_spots(p, false);
                tick_item(p, 0);
                p.think(tr("s4.think.found"), 3.0);
                self.stage = 3;
            } else {
                p.think(tr("s4.think.lint"), 2.0);
            }
        }
        match self.stage {
            0 => {
                if self.timer > 0.8 {
                    p.say(walter, tr("s4.walter.listen"), 3.0);
                    p.say(walter, tr("s4.walter.dryer"), 3.6);
                    p.say(walter, tr("s4.walter.guard"), 3.0);
                    self.stage = 1;
                }
            }
            1 => {
                if !p.busy() {
                    p.look_at = None;
                    p.control = true;
                    p.objective = Some(Obj { title: tr("s4.obj"), hint: tr("s4.obj_hint"), items: vec![(tr("s4.item.find"), false), (tr("s4.item.bring"), false)] });
                    self.give_spots(p, true);
                    p.auto_spot = Some(DRYER + THE_DRYER as u32);
                    self.stage = 2;
                }
            }
            3 => {
                if !p.busy() {
                    p.ask(tr("s4.ask"), &[tr("s4.opt.keep"), tr("s4.opt.cart")]);
                    self.stage = 4;
                }
            }
            4 => {
                let Some(a) = p.take_answer() else { return };
                if a == 0 {
                    cx.story.package = Package::Carried;
                    p.think(tr("s4.think.keep"), 2.6);
                    p.enable(WALTER, true);
                    p.auto_spot = Some(WALTER);
                    self.stage = 6;
                } else {
                    p.think(tr("s4.think.cart"), 2.6);
                    p.enable(CART, true);
                    p.auto_spot = Some(CART);
                    self.stage = 5;
                }
            }
            5 => {
                if used == Some(CART) {
                    cx.story.package = Package::Hidden;
                    p.enable(CART, false);
                    let pos = p.player().pos;
                    cx.sim.emit(EventDesc::new(EventKind::Suspicious, cx.sim.places.laundry, pos).by(cx.sim.player()));
                    p.think(tr("s4.think.hidden"), 2.6);
                    p.enable(WALTER, true);
                    p.auto_spot = Some(WALTER);
                    self.stage = 6;
                }
            }
            6 => {
                if used == Some(WALTER) {
                    p.enable(WALTER, false);
                    tick_item(p, 1);
                    p.control = false;
                    p.look_at = Some(head(p, self.walter));
                    let me = tr("speaker.me");
                    p.say(me, tr("s4.me.done"), 2.0);
                    if cx.story.package == Package::Hidden {
                        cx.story.add_trust(1);
                        p.say(walter, tr("s4.walter.cart"), 3.6);
                        if cx.story.knows_service_door {
                            p.think(tr("s4.think.route"), 3.2);
                        }
                    } else {
                        p.say(walter, tr("s4.walter.keep"), 3.6);
                    }
                    if cx.story.suspicion > 0.3 {
                        p.say(walter, tr("s4.walter.seen"), 3.2);
                    }
                    self.stage = 7;
                }
            }
            7
                if !p.busy() => {
                    p.finish();
                    self.stage = 8;
                }
            _ => {}
        }
        // Walter keeps an eye on the player.
        let at = p.player().pos + Vec3::new(0.0, 1.6, 0.0);
        p.bodies[self.walter].goal = Goal::Look(at);
    }
}
