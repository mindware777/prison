//! Scenes 2 and 3, the mess hall at breakfast: meeting Walter, then the
//! fight between Moran and Lenny. The crowd around the player is the
//! simulated population (block 9 eats first); the fight goes through the
//! simulation too, so witnesses shout and the mess guards respond on their
//! own.

use std::f32::consts::FRAC_PI_2;

use atlas::i18n::tr;
use atlas::math::{Vec2, Vec3};
use atlas::render::Renderer;

use super::play::{CrowdCfg, Goal, Obj, Play, Spot, yaw_to};
use super::wakeup::{RIG_INMATE, World};
use super::{Cast, Cx, Script, cast, head, nearest_guard, tick_item};
use crate::areas::Seat;
use crate::sim::Sim;
use crate::sim::agent::Act;
use crate::sim::events::{EventDesc, EventId, EventKind};
use crate::sim::memory::{Fact, FactKind};
use crate::sim::store::AgentId;
use crate::story::{FightChoice, MessTalk};

/// Index of the seat whose hips are nearest to (x, z).
pub fn seat_near(seats: &[Seat], x: f32, z: f32) -> usize {
    let d = |s: &Seat| Vec2::new(s.hips.x - x, s.hips.z - z).length();
    seats.iter().enumerate().min_by(|a, b| d(a.1).total_cmp(&d(b.1))).map(|(i, _)| i).expect("seats")
}

fn crowd(w: &World, sim: &Sim, reserved: Vec<usize>) -> CrowdCfg {
    let m = &w.areas.mess;
    CrowdCfg {
        places: vec![sim.places.mess],
        max_inmates: 22,
        max_guards: 3,
        seats: m.seats.clone(),
        reserved,
        exit: m.exit,
        patrol: m.patrol.clone(),
        ground: 0.0,
        bounds: (Vec2::new(23.0, -1.3), Vec2::new(45.0, 15.3)),
    }
}

// --- Scene 2: breakfast ----------------------------------------------------------

const TRAY: u32 = 1;
const SEAT: u32 = 2;

pub struct Breakfast {
    stage: u32,
    timer: f32,
    walter: usize,
}

impl Breakfast {
    pub fn new(p: &mut Play, r: &mut Renderer, w: &World, sim: &mut Sim) -> Self {
        let m = &w.areas.mess;
        p.spawn_player(r, w, sim, Vec3::new(23.6, 0.0, 6.0), FRAC_PI_2);
        let id = cast(sim, Cast::Walter);
        let bs = m.seats[m.walter_seat];
        let walter = p.spawn_actor(r, w, sim, RIG_INMATE, id, tr("speaker.walter"), bs.stand, bs.yaw);
        p.sit_now(w, walter, bs);
        p.crowd = Some(crowd(w, sim, vec![m.player_seat, m.walter_seat]));
        p.spots.push(Spot { id: TRAY, pos: m.counter, radius: 1.5, label: tr("s2.spot.tray"), on: true });
        p.spots.push(Spot { id: SEAT, pos: m.seats[m.player_seat].stand, radius: 1.3, label: tr("s2.spot.sit"), on: false });
        p.objective = Some(Obj { title: tr("s2.obj"), hint: tr("s2.obj_hint"), items: vec![(tr("s2.item.tray"), false), (tr("s2.item.seat"), false), (tr("s2.item.talk"), false)] });
        Self { stage: 0, timer: 0.0, walter }
    }
}

impl Script for Breakfast {
    fn update(&mut self, p: &mut Play, cx: &mut Cx<'_>, dt: f32) {
        let m = &cx.w.areas.mess;
        let walter = tr("speaker.walter");
        self.timer += dt;
        let used = p.take_used();
        match self.stage {
            0 => {
                if self.timer > 2.8 && self.timer - dt <= 2.8 {
                    p.think(tr("s2.think.hall"), 3.0);
                }
                if used == Some(TRAY) {
                    p.think(tr("s2.tray"), 2.6);
                    tick_item(p, 0);
                    p.enable(TRAY, false);
                    p.enable(SEAT, true);
                    self.stage = 1;
                }
            }
            1 => {
                if used == Some(SEAT) {
                    p.enable(SEAT, false);
                    p.player_goal = Some(Goal::Sit(m.seats[m.player_seat]));
                    p.control = false;
                    tick_item(p, 1);
                    self.stage = 2;
                }
            }
            2 => {
                if p.is_seated(0) {
                    p.look_at = Some(head(p, self.walter));
                    self.timer = 0.0;
                    self.stage = 3;
                }
            }
            3 => {
                if self.timer > 0.8 {
                    p.say(walter, tr("s2.walter.new"), 2.6);
                    p.say(walter, tr("s2.walter.stay"), 3.2);
                    self.stage = 4;
                }
            }
            4 => {
                if !p.busy() {
                    p.ask(tr("s2.ask"), &[tr("s2.opt.who"), tr("s2.opt.ignore"), tr("s2.opt.escape")]);
                    self.stage = 5;
                }
            }
            5 => {
                let Some(a) = p.take_answer() else { return };
                let me = tr("speaker.me");
                match a {
                    0 => {
                        cx.story.mess_talk = Some(MessTalk::AskedWho);
                        cx.story.add_trust(1);
                        p.say(me, tr("s2.me.who"), 2.0);
                        p.say(walter, tr("s2.walter.who1"), 3.2);
                        p.say(walter, tr("s2.walter.who2"), 3.4);
                    }
                    1 => {
                        cx.story.mess_talk = Some(MessTalk::Ignored);
                        p.think(tr("s2.think.ignore"), 2.4);
                        p.say(walter, tr("s2.walter.ignore"), 3.4);
                    }
                    _ => {
                        cx.story.mess_talk = Some(MessTalk::AskedEscape);
                        cx.story.add_trust(2);
                        p.say(me, tr("s2.me.escape"), 2.4);
                        p.say(walter, tr("s2.walter.escape1"), 3.0);
                        // Said too loud: the nearest guard heard something.
                        let pos = p.player().pos;
                        if let Some(g) = nearest_guard(cx.sim, cx.sim.places.mess, pos) {
                            Play::suspect(cx.sim, g, 0.2);
                            p.say(tr("speaker.guard"), tr("s2.guard.escape"), 2.6);
                        }
                        p.say(walter, tr("s2.walter.escape2"), 3.4);
                    }
                }
                tick_item(p, 2);
                self.stage = 6;
            }
            6 => {
                if !p.busy() {
                    p.say(walter, tr("s2.walter.eat"), 2.6);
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
    }
}

// --- Scene 3: the fight ----------------------------------------------------------

const DOOR: u32 = 3;

pub struct Fight {
    stage: u32,
    timer: f32,
    fight_t: f32,
    walter: usize,
    moran: usize,
    lenny: usize,
    moran_id: AgentId,
    lenny_id: AgentId,
    event: Option<EventId>,
    choice: Option<FightChoice>,
    door_seen: bool,
}

impl Fight {
    pub fn new(p: &mut Play, r: &mut Renderer, w: &World, sim: &mut Sim) -> Self {
        let m = &w.areas.mess;
        let ps = m.seats[m.player_seat];
        p.spawn_player(r, w, sim, ps.stand, ps.yaw);
        p.sit_now(w, 0, ps);
        p.player_goal = Some(Goal::Sit(ps));
        p.control = false;
        let id = cast(sim, Cast::Walter);
        let bs = m.seats[m.walter_seat];
        let walter = p.spawn_actor(r, w, sim, RIG_INMATE, id, tr("speaker.walter"), bs.stand, bs.yaw);
        p.sit_now(w, walter, bs);
        // Moran and Lenny across the aisle, at the next table.
        let (ms, ks) = (seat_near(&m.seats, 34.0, 7.66), seat_near(&m.seats, 34.0, 6.34));
        let moran_id = cast(sim, Cast::Moran);
        let lenny_id = cast(sim, Cast::Lenny);
        let moran = p.spawn_actor(r, w, sim, RIG_INMATE, moran_id, tr("speaker.moran"), m.seats[ms].stand, m.seats[ms].yaw);
        p.sit_now(w, moran, m.seats[ms]);
        let lenny = p.spawn_actor(r, w, sim, RIG_INMATE, lenny_id, tr("speaker.lenny"), m.seats[ks].stand, m.seats[ks].yaw);
        p.sit_now(w, lenny, m.seats[ks]);
        p.crowd = Some(crowd(w, sim, vec![m.player_seat, m.walter_seat, ms, ks]));
        p.spots.push(Spot { id: DOOR, pos: m.service_door - Vec3::new(0.0, 0.0, 0.9), radius: 1.4, label: tr("s3.spot.door"), on: false });
        p.look_at = Some(head(p, moran));
        Self { stage: 0, timer: 0.0, fight_t: 0.0, walter, moran, lenny, moran_id, lenny_id, event: None, choice: None, door_seen: false }
    }

    fn fighting(&self, cx: &Cx<'_>) -> bool {
        cx.sim.agent(self.moran_id).is_some_and(|a| a.activity.act == Act::Fight) || cx.sim.agent(self.lenny_id).is_some_and(|a| a.activity.act == Act::Fight)
    }
}

impl Script for Fight {
    fn update(&mut self, p: &mut Play, cx: &mut Cx<'_>, dt: f32) {
        let m = &cx.w.areas.mess;
        let (walter, me) = (tr("speaker.walter"), tr("speaker.me"));
        self.timer += dt;
        if p.take_used() == Some(DOOR) && !self.door_seen {
            // Poking around the kitchen door: anyone facing it sees it.
            self.door_seen = true;
            cx.story.knows_service_door = true;
            p.enable(DOOR, false);
            tick_item(p, 0);
            let pos = p.player().pos;
            cx.sim.emit(EventDesc::new(EventKind::Suspicious, cx.sim.places.mess, pos).by(cx.sim.player()));
            p.think(tr("s3.think.door1"), 3.0);
            p.think(tr("s3.think.door2"), 3.4);
        }
        match self.stage {
            0 => {
                if self.timer > 1.2 {
                    p.say(walter, tr("s3.walter.look"), 3.0);
                    p.say(walter, tr("s3.walter.moran"), 3.0);
                    self.stage = 1;
                }
            }
            1 => {
                if !p.busy() {
                    // Moran gets up and goes for Lenny.
                    let k = p.bodies[self.lenny].ch.pos;
                    p.bodies[self.moran].goal = Goal::Go { pos: Vec3::new(k.x, 0.0, k.z - 1.1), face: Some(0.0) };
                    p.shout(tr("speaker.moran"), tr("s3.moran.owe"), 2.6);
                    p.look_at = Some(head(p, self.lenny));
                    self.timer = 0.0;
                    self.stage = 2;
                }
            }
            2 => {
                if p.bodies[self.moran].arrived() || self.timer > 4.0 {
                    self.event = cx.sim.force_fight(self.moran_id, self.lenny_id);
                    cx.sim.force_fight(self.lenny_id, self.moran_id);
                    p.bodies[self.moran].goal = Goal::Brawl(self.lenny);
                    p.bodies[self.lenny].goal = Goal::Brawl(self.moran);
                    p.shout(tr("speaker.lenny"), tr("s3.lenny.hit"), 2.2);
                    // The player gets up.
                    let ps = m.seats[m.player_seat];
                    p.player_goal = Some(Goal::Go { pos: ps.stand, face: Some(yaw_to(ps.stand, p.bodies[self.moran].ch.pos)) });
                    self.timer = 0.0;
                    self.fight_t = 0.0;
                    self.stage = 3;
                }
            }
            3 => {
                if self.timer > 1.4 && p.bodies[0].arrived() {
                    p.player_goal = None;
                    p.control = true;
                    p.look_at = None;
                    p.ask(tr("s3.ask"), &[tr("s3.opt.break"), tr("s3.opt.help"), tr("s3.opt.door"), tr("s3.opt.watch")]);
                    self.stage = 4;
                }
            }
            4 => {
                let Some(a) = p.take_answer() else { return };
                let mid = (p.bodies[self.moran].ch.pos + p.bodies[self.lenny].ch.pos) * 0.5;
                let choice = [FightChoice::BrokeUp, FightChoice::Joined, FightChoice::Snooped, FightChoice::Watched][a.min(3)];
                self.choice = Some(choice);
                cx.story.fight = Some(choice);
                match choice {
                    FightChoice::BrokeUp => {
                        p.player_goal = Some(Goal::Go { pos: Vec3::new(mid.x + 1.0, 0.0, mid.z), face: Some(-FRAC_PI_2) });
                        p.bodies[0].run = true;
                        p.shout(me, tr("s3.me.break"), 2.2);
                    }
                    FightChoice::Joined => {
                        let player = cx.sim.player();
                        cx.sim.force_fight(player, self.moran_id);
                        p.player_goal = Some(Goal::Brawl(self.moran));
                        p.bodies[0].run = true;
                        p.shout(me, tr("s3.me.join"), 2.2);
                        // Every guard in the room saw that.
                        let guards: Vec<AgentId> = cx.sim.agents.iter().filter(|(_, x)| x.is_guard() && x.loc.place() == cx.sim.places.mess).map(|(id, _)| id).collect();
                        for g in guards {
                            cx.sim.remember(g, Fact::new(player, FactKind::Violence, 0.25));
                        }
                    }
                    FightChoice::Snooped => {
                        p.enable(DOOR, true);
                        p.auto_spot = Some(DOOR);
                        p.objective = Some(Obj { title: tr("s3.obj"), hint: tr("s3.obj_hint"), items: vec![(tr("s3.item.door"), false)] });
                        p.think(tr("s3.think.chance"), 2.8);
                    }
                    FightChoice::Watched => {
                        p.think(tr("s3.think.watch"), 2.8);
                    }
                }
                self.stage = 5;
            }
            5 => {
                // The fight runs until a guard separates them (or it burns out).
                self.fight_t += dt;
                if self.fight_t > 2.0 && (!self.fighting(cx) || self.fight_t > 24.0) {
                    if let Some(e) = self.event
                        && self.fighting(cx)
                    {
                        cx.sim.end_fight(e);
                        p.shout(tr("speaker.guard"), tr("bark.break_it_up"), 2.4);
                    }
                    for i in [self.moran, self.lenny] {
                        p.bodies[i].goal = Goal::Go { pos: m.exit, face: None };
                        p.bodies[i].run = false;
                    }
                    let player = cx.sim.player();
                    if self.choice == Some(FightChoice::Joined) {
                        cx.sim.set_activity(player, crate::sim::agent::Activity::new(Act::Idle, cx.sim.places.mess));
                        p.shout(tr("speaker.guard"), tr("s3.guard.you"), 2.8);
                    }
                    let ps = m.seats[m.player_seat];
                    p.player_goal = Some(Goal::Go { pos: ps.stand, face: Some(ps.yaw) });
                    p.bodies[0].run = false;
                    p.say(tr("speaker.guard"), tr("bark.sit_down"), 2.4);
                    self.timer = 0.0;
                    self.stage = 6;
                }
            }
            6 => {
                // Snooping: wait for the door to be checked (or let it go).
                let waiting = self.choice == Some(FightChoice::Snooped) && !self.door_seen && self.timer < 12.0;
                if waiting {
                    p.player_goal = None;
                    return;
                }
                if !p.busy() && (p.player_goal.is_none() || p.bodies[0].arrived()) {
                    let ps = m.seats[m.player_seat];
                    p.enable(DOOR, false);
                    p.player_goal = Some(Goal::Sit(ps));
                    p.control = false;
                    p.look_at = Some(head(p, self.walter));
                    let key = match self.choice {
                        Some(FightChoice::BrokeUp) => {
                            cx.story.add_trust(-1);
                            "s3.walter.broke"
                        }
                        Some(FightChoice::Joined) => {
                            cx.story.add_trust(1);
                            "s3.walter.joined"
                        }
                        Some(FightChoice::Snooped) if self.door_seen => {
                            cx.story.add_trust(1);
                            "s3.walter.snooped"
                        }
                        _ => "s3.walter.watched",
                    };
                    p.say(walter, tr(key), 3.6);
                    self.stage = 7;
                }
            }
            7
                if !p.busy() && p.is_seated(0) => {
                    p.finish();
                    self.stage = 8;
                }
            _ => {}
        }
        // The escorted pair leave the room.
        for i in [self.moran, self.lenny] {
            let b = &p.bodies[i];
            if self.stage >= 6 && b.visible && Vec2::new(b.ch.pos.x - m.exit.x, b.ch.pos.z - m.exit.z).length() < 0.4 {
                p.bodies[i].visible = false;
            }
        }
    }
}
