//! Scene 5, Block 09's hall after lunch: Officer Jarrell stops the player on
//! the way back to the cell. Introduces the suspicion meter: what the
//! guards remember (sim memory, carried between scenes in `Story`) decides
//! whether talking works, and a search finds the package if it is carried.

use std::f32::consts::FRAC_PI_2;

use atlas::i18n::tr;
use atlas::math::{Vec2, Vec3};
use atlas::render::Renderer;

use super::play::{CrowdCfg, Goal, Obj, Play, Spot};
use super::wakeup::{RIG_GUARD, World};
use super::{Cast, Cx, Script, cast, head, tick_item};
use crate::character::{Clip, Motion};
use crate::sim::Sim;
use crate::sim::store::AgentId;
use crate::story::{Package, Stop as StopChoice};

const CELL: u32 = 1;
/// Talking works below this suspicion.
const TALK_LIMIT: f32 = 0.45;

pub struct Stop {
    stage: u32,
    timer: f32,
    jarrell: usize,
    jarrell_id: AgentId,
}

impl Stop {
    pub fn new(p: &mut Play, r: &mut Renderer, w: &World, sim: &mut Sim) -> Self {
        p.spawn_player(r, w, sim, Vec3::new(13.8, 0.0, 5.0), -FRAC_PI_2);
        let jarrell_id = cast(sim, Cast::Jarrell);
        let jarrell = p.spawn_actor(r, w, sim, RIG_GUARD, jarrell_id, tr("speaker.jarrell"), Vec3::new(3.0, 0.0, 6.2), FRAC_PI_2);
        p.crowd = Some(CrowdCfg {
            places: vec![sim.places.halls[sim.places.halls.len() - 1]],
            max_inmates: 4,
            max_guards: 1,
            seats: Vec::new(),
            reserved: Vec::new(),
            exit: Vec3::new(14.6, 0.0, 5.0),
            patrol: vec![Vec3::new(-10.0, 0.0, 5.0), Vec3::new(10.0, 0.0, 5.0)],
            ground: 0.0,
            bounds: (Vec2::new(-14.0, 1.0), Vec2::new(14.0, 9.0)),
        });
        p.spots.push(Spot { id: CELL, pos: Vec3::new(0.62, 0.0, 0.9), radius: 1.2, label: tr("s5.spot.cell"), on: true });
        p.objective = Some(Obj { title: tr("s5.obj"), hint: tr("s5.obj_hint"), items: vec![(tr("s5.item.cell"), false)] });
        Self { stage: 0, timer: 0.0, jarrell, jarrell_id }
    }

    fn release(&mut self, p: &mut Play) {
        p.player_goal = None;
        p.control = true;
        p.look_at = None;
        p.enable(CELL, true);
        p.auto_spot = Some(CELL);
        self.stage = 7;
    }
}

impl Script for Stop {
    fn update(&mut self, p: &mut Play, cx: &mut Cx<'_>, dt: f32) {
        let (jarrell, me) = (tr("speaker.jarrell"), tr("speaker.me"));
        self.timer += dt;
        let used = p.take_used();
        let pp = p.player().pos;
        let jp = p.bodies[self.jarrell].ch.pos;
        match self.stage {
            0 => {
                p.bodies[self.jarrell].goal = Goal::Look(pp + Vec3::new(0.0, 1.6, 0.0));
                if self.timer > 2.5 && self.timer - dt <= 2.5 {
                    p.think(tr("s5.think.quiet"), 3.0);
                }
                if pp.distance(jp) < 5.0 || pp.x < 4.0 {
                    p.enable(CELL, false);
                    p.control = false;
                    p.shout(jarrell, tr("s5.jarrell.stop"), 2.4);
                    let to_player = Vec3::new(pp.x - jp.x, 0.0, pp.z - jp.z).normalize_or_zero();
                    let at = pp - to_player * 1.3;
                    p.bodies[self.jarrell].goal = Goal::Go { pos: at, face: Some(super::play::yaw_to(at, pp)) };
                    p.player_goal = Some(Goal::Look(jp + Vec3::new(0.0, 1.6, 0.0)));
                    p.look_at = Some(head(p, self.jarrell));
                    p.show_suspicion = true;
                    self.timer = 0.0;
                    self.stage = 1;
                }
            }
            1 => {
                p.player_goal = Some(Goal::Look(jp));
                if self.timer > 1.0 && (p.bodies[self.jarrell].arrived() || self.timer > 4.0) {
                    p.look_at = Some(head(p, self.jarrell));
                    p.think(tr("s5.think.meter"), 3.4);
                    p.say(jarrell, tr("s5.jarrell.where"), 2.8);
                    self.stage = 2;
                }
            }
            2 => {
                if !p.busy() {
                    p.ask(tr("s5.ask"), &[tr("s5.opt.talk"), tr("s5.opt.leave"), tr("s5.opt.search")]);
                    self.stage = 3;
                }
            }
            3 => {
                let Some(a) = p.take_answer() else { return };
                match a {
                    0 => {
                        p.say(me, tr("s5.me.talk"), 3.0);
                        if cx.story.suspicion < TALK_LIMIT {
                            cx.story.stop = Some(StopChoice::TalkedOut);
                            p.say(jarrell, tr("s5.jarrell.ok"), 3.2);
                            self.stage = 6;
                        } else {
                            p.say(jarrell, tr("s5.jarrell.nice_try"), 3.0);
                            self.stage = 4;
                        }
                    }
                    1 => {
                        cx.story.stop = Some(StopChoice::Fled);
                        Play::suspect(cx.sim, self.jarrell_id, 0.35);
                        p.shout(jarrell, tr("s5.jarrell.hey"), 2.4);
                        p.say(jarrell, tr("s5.jarrell.noted"), 3.2);
                        self.release(p);
                    }
                    _ => {
                        p.say(me, tr("s5.me.search"), 2.0);
                        self.stage = 4;
                    }
                }
                self.timer = 0.0;
            }
            4 => {
                if !p.busy() {
                    // The pat-down.
                    cx.story.stop = Some(StopChoice::Searched);
                    p.bodies[self.jarrell].goal = Goal::Act(Clip::Lib(Motion::Interact));
                    p.say(jarrell, tr("s5.jarrell.arms"), 2.2);
                    self.timer = 0.0;
                    self.stage = 5;
                }
            }
            5 => {
                if self.timer > 3.0 {
                    p.bodies[self.jarrell].goal = Goal::Look(pp + Vec3::new(0.0, 1.6, 0.0));
                    if cx.story.package == Package::Carried {
                        cx.story.package = Package::Confiscated;
                        Play::suspect(cx.sim, self.jarrell_id, 0.5);
                        p.say(jarrell, tr("s5.jarrell.found"), 3.4);
                        p.think(tr("s5.think.walter"), 2.8);
                    } else {
                        p.say(jarrell, tr("s5.jarrell.clean"), 3.0);
                    }
                    self.stage = 6;
                }
            }
            6 => {
                if !p.busy() {
                    self.release(p);
                }
            }
            7 => {
                // Jarrell watches the player walk off.
                p.bodies[self.jarrell].goal = Goal::Look(pp + Vec3::new(0.0, 1.6, 0.0));
                if used == Some(CELL) {
                    tick_item(p, 0);
                    p.enable(CELL, false);
                    p.control = false;
                    p.think(tr("s5.think.end"), 3.0);
                    self.stage = 8;
                }
            }
            8
                if !p.busy() => {
                    p.finish();
                    self.stage = 9;
                }
            _ => {}
        }
    }
}
