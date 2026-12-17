//! Scene 7, the night count: the night guard walks the row (and has heard
//! about the player's day), Walter asks the question, the radio crackles,
//! lights out.

use std::f32::consts::PI;

use atlas::i18n::tr;
use atlas::math::Vec3;
use atlas::render::Renderer;

use super::play::{Goal, Play};
use super::wakeup::{RIG_GUARD, RIG_INMATE, World};
use super::{Cast, Cx, Script, cast, head};
use crate::level::PITCH;
use crate::sim::Sim;
use crate::story::Package;

/// Just inside the cell doors, where the inmates stand for the count.
const DOOR_Z: f32 = -0.45;
const WALK_Z: f32 = 2.2;

pub struct Count {
    stage: u32,
    timer: f32,
    walter: usize,
    guard: usize,
}

impl Count {
    pub fn new(p: &mut Play, r: &mut Renderer, w: &World, sim: &mut Sim) -> Self {
        p.night = true;
        p.spawn_player(r, w, sim, Vec3::new(0.62, 0.0, DOOR_Z), 0.0);
        p.cam_yaw = 0.5;
        let id = cast(sim, Cast::Walter);
        let walter = p.spawn_actor(r, w, sim, RIG_INMATE, id, tr("speaker.walter"), Vec3::new(PITCH + 0.62, 0.0, DOOR_Z), 0.0);
        let gid = cast(sim, Cast::NightGuard);
        let guard = p.spawn_actor(r, w, sim, RIG_GUARD, gid, tr("speaker.guard"), Vec3::new(12.5, 0.0, WALK_Z), -PI * 0.5);
        // The rest of the row, standing at their doors.
        for k in [-4.0f32, -3.0, -2.0, -1.0, 2.0, 3.0, 4.0] {
            let i = p.spawn(r, w, RIG_INMATE, Vec3::new(k * PITCH + 0.62, 0.0, DOOR_Z), 0.0, None);
            p.bodies[i].goal = Goal::Idle;
        }
        p.control = false;
        Self { stage: 0, timer: 0.0, walter, guard }
    }
}

impl Script for Count {
    fn update(&mut self, p: &mut Play, cx: &mut Cx<'_>, dt: f32) {
        let (walter, guard) = (tr("speaker.walter"), tr("speaker.guard"));
        self.timer += dt;
        match self.stage {
            0 => {
                if self.timer > 1.4 {
                    p.shout(tr("speaker.pa"), tr("s7.pa.count"), 3.0);
                    p.bodies[self.guard].goal = Goal::Go { pos: Vec3::new(0.62, 0.0, WALK_Z), face: Some(PI) };
                    p.look_at = Some(Vec3::new(8.0, 1.6, WALK_Z));
                    self.stage = 1;
                }
            }
            1 => {
                let g = head(p, self.guard);
                p.look_at = Some(g);
                if p.bodies[self.guard].arrived() {
                    let s = cx.story.suspicion;
                    let key = if cx.story.package == Package::Confiscated {
                        "s7.guard.package"
                    } else if s >= 0.5 {
                        "s7.guard.high"
                    } else if s >= 0.25 {
                        "s7.guard.mid"
                    } else {
                        "s7.guard.low"
                    };
                    p.say(guard, tr(key), 3.4);
                    self.stage = 2;
                }
            }
            2 => {
                if !p.busy() {
                    p.bodies[self.guard].goal = Goal::Go { pos: Vec3::new(-13.0, 0.0, WALK_Z), face: None };
                    p.look_at = Some(head(p, self.walter));
                    p.bodies[self.walter].goal = Goal::Look(head(p, 0));
                    p.say(walter, tr("s7.walter.psst"), 2.2);
                    p.say(walter, tr("s7.walter.ask"), 3.2);
                    self.stage = 3;
                }
            }
            3 => {
                if !p.busy() {
                    p.ask(tr("s7.ask"), &[tr("s7.opt.in"), tr("s7.opt.think")]);
                    self.stage = 4;
                }
            }
            4 => {
                let Some(a) = p.take_answer() else { return };
                let me = tr("speaker.me");
                if a == 0 {
                    cx.story.in_on_it = Some(true);
                    cx.story.add_trust(1);
                    p.say(me, tr("s7.me.in"), 1.8);
                    p.say(walter, tr("s7.walter.in"), 3.0);
                } else {
                    cx.story.in_on_it = Some(false);
                    p.say(me, tr("s7.me.think"), 2.2);
                    p.say(walter, tr("s7.walter.think"), 3.2);
                }
                self.stage = 5;
            }
            5 => {
                if !p.busy() {
                    let key = if cx.story.suspicion >= 0.4 { "s7.radio.watch" } else { "s7.radio" };
                    p.say(tr("speaker.radio"), tr(key), 3.6);
                    p.look_at = Some(Vec3::new(0.62, 6.0, 8.0));
                    self.stage = 6;
                }
            }
            6 => {
                if !p.busy() {
                    // Lights out.
                    p.fade_target = 1.0;
                    p.hud = false;
                    self.timer = 0.0;
                    self.stage = 7;
                }
            }
            7 => {
                if self.timer > 1.6 {
                    p.think(tr("s7.think.last"), 3.4);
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
