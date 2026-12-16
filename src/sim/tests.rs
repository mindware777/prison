use super::*;
use crate::sim::clock::hm;

fn sim(threads: usize, at: f64) -> Sim {
    let mut s = Sim::prison(&Layout::prison(), 7, Clock::at(1, at));
    s.threads = threads;
    s
}

fn focus_on_player(s: &Sim) -> Focus {
    let p = s.agent(s.player()).expect("player");
    Focus { pos: p.pos, place: Some(p.loc.place()) }
}

fn run(s: &mut Sim, seconds: f64, dt: f64) {
    let steps = (seconds / dt) as usize;
    for _ in 0..steps {
        let f = focus_on_player(s);
        s.tick(dt, f);
    }
}

fn block09_guard(s: &Sim) -> AgentId {
    let hall = s.places.halls[8];
    s.guards_at(hall, Shift::Day).next().expect("guard")
}

#[test]
fn population_and_settle() {
    let s = sim(1, hm(6, 0));
    let inmates = s.agents.iter().filter(|(_, a)| a.is_inmate()).count();
    assert!(inmates > 1200, "{inmates}");
    // 06:00 roll call: inmates in their cells.
    let in_cell = s.agents.iter().filter(|(_, a)| matches!(a.role, Role::Inmate { cell, .. } if a.loc == Loc::At(cell))).count();
    assert_eq!(in_cell, inmates);
    let night_guards_off = s.agents.iter().filter(|(_, a)| matches!(a.role, Role::Guard { shift: Shift::Night, .. })).all(|(_, a)| a.activity.act == Act::OffDuty);
    assert!(night_guards_off);
}

#[test]
fn lod_tiers_and_hysteresis() {
    let mut s = sim(1, hm(6, 0));
    run(&mut s, 2.0, 1.0 / 30.0);
    let t = s.tiers();
    assert!(t[0] <= s.lod.full_max && t[0] > 0, "{t:?}");
    assert!(t[1] > 0 && t[1] <= s.lod.near_max);
    // Block 09 neighbours (2.8 m away) are at full detail; far blocks' sleepers not.
    let cell = s.places.locate(Vec3::new(crate::level::PITCH, 0.0, -2.0)).expect("next cell");
    let next_door = s.agents.iter().find(|(_, a)| a.role == Role::Inmate { block: 9, cell }).map(|(_, a)| a.tier);
    assert_eq!(next_door, Some(Tier::Full));
    // An agent right on the Full/Near boundary keeps its tier while
    // importance wobbles less than the stickiness.
    let id = s.sched.lists[Tier::Full as usize].iter().copied().min_by(|a, b| s.agents.get(*a).unwrap().importance.total_cmp(&s.agents.get(*b).unwrap().importance)).unwrap();
    let (full_min, lod) = (s.lod.full_min, s.lod);
    for k in 0..10 {
        let a = s.agents.get_mut(id).unwrap();
        a.importance = full_min + if k % 2 == 0 { -0.03 } else { 0.03 };
        s.sched.retier(&mut s.agents, &lod);
        assert_eq!(s.agents.get(id).unwrap().tier, Tier::Full);
    }
}

#[test]
fn rattle_warns_then_escalates() {
    let mut s = sim(1, hm(6, 0));
    let g = block09_guard(&s);
    s.pin(g, true);
    s.embody(g);
    let player = s.player();
    s.sync(player, Vec3::new(0.6, 0.0, -0.3), 0.0);
    s.sync(g, Vec3::new(2.0, 0.0, 3.0), 0.0);
    run(&mut s, 0.5, 0.05);
    s.take_barks();
    let door = Vec3::new(0.6, 1.2, 0.11);
    let here = s.places.cells[8][0];
    s.emit(EventDesc::new(EventKind::DoorRattle, here, door).by(player));
    run(&mut s, 0.5, 0.05);
    let barks = s.take_barks();
    let first: Vec<_> = barks.iter().filter(|b| b.speaker == g).collect();
    assert_eq!(first.len(), 1, "{barks:?}");
    assert_eq!(first[0].text, atlas::i18n::tr("bark.warn_bars"));
    assert_eq!(s.agent(g).unwrap().activity.act, Act::Watch);
    run(&mut s, 5.0, 0.05);
    assert_eq!(s.agent(g).unwrap().activity.act, Act::Patrol);
    s.emit(EventDesc::new(EventKind::DoorRattle, here, door).by(player));
    run(&mut s, 0.5, 0.05);
    let again = s.take_barks().into_iter().find(|b| b.speaker == g).expect("second warning");
    assert_eq!(again.text, atlas::i18n::tr("bark.warn_bars_again"));
    assert!(s.agent(g).unwrap().memory.suspicion(player, s.clock.now) > 0.5);
}

#[test]
fn far_guard_does_not_hear_the_rattle() {
    let mut s = sim(1, hm(6, 0));
    let g = block09_guard(&s);
    s.pin(g, true);
    s.embody(g);
    s.sync(g, Vec3::new(-11.0, 0.0, 3.0), 0.0);
    run(&mut s, 0.5, 0.05);
    let here = s.places.cells[8][0];
    let p = s.player();
    s.emit(EventDesc::new(EventKind::DoorRattle, here, Vec3::new(0.6, 1.2, 0.11)).by(p));
    run(&mut s, 1.0, 0.05);
    assert!(s.take_barks().iter().all(|b| b.speaker != g));
}

#[test]
fn fight_is_reported_and_broken_up() {
    // 13:00, yard time; the fight happens far from the player (abstract).
    let mut s = sim(1, hm(13, 0));
    run(&mut s, 5.0, 0.5);
    let yard = s.places.yard;
    let in_yard: Vec<_> = s.agents.iter().filter(|(_, a)| a.is_inmate() && a.loc == Loc::At(yard) && a.activity.act != Act::Fight).map(|(id, _)| id).collect();
    let (a, b) = (in_yard[0], in_yard[1]);
    let fights = s.stats.fights;
    s.start_fight(a, b);
    assert_eq!(s.stats.fights, fights + 1);
    let mut radioed = false;
    for _ in 0..600 {
        run(&mut s, 1.0, 0.5);
        radioed |= s.events.recent().any(|e| e.kind == EventKind::Radio);
        if s.agent(a).unwrap().activity.act == Act::Escorted {
            break;
        }
    }
    assert!(radioed, "no radio call");
    assert_eq!(s.agent(a).unwrap().activity.act, Act::Escorted);
    assert_eq!(s.agent(b).unwrap().activity.act, Act::Escorted);
    assert!(s.stats.separated >= 1);
}

#[test]
fn deterministic_across_thread_counts() {
    let mut a = sim(1, hm(11, 20));
    let mut b = sim(4, hm(11, 20));
    a.lod.budget = [usize::MAX; 4];
    b.lod.budget = [usize::MAX; 4];
    for _ in 0..240 {
        let f = focus_on_player(&a);
        a.tick(0.5, f);
        b.tick(0.5, f);
    }
    assert_eq!(a.digest(), b.digest());
}

#[test]
fn a_day_in_the_prison() {
    let mut s = sim(4, hm(5, 0));
    s.clock.rate = 1.0;
    // A coarse day: big steps, every agent thinking each step.
    s.lod.budget = [usize::MAX; 4];
    let mut ate = std::collections::HashSet::new();
    let steps = (19.0 * 3600.0 / 5.0) as usize;
    for _ in 0..steps {
        let f = focus_on_player(&s);
        s.tick(5.0, f);
        for (id, a) in s.agents.iter() {
            if a.activity.act == Act::Eat && a.loc == Loc::At(s.places.mess) {
                ate.insert(id);
            }
        }
    }
    // 00:00 next day: locked in, asleep.
    let inmates: Vec<_> = s.agents.iter().filter(|(_, a)| a.is_inmate()).collect();
    let fed = inmates.iter().filter(|(id, _)| ate.contains(id)).count();
    assert!(fed * 100 >= inmates.len() * 95, "{fed}/{}", inmates.len());
    let home = inmates.iter().filter(|(_, a)| matches!(a.role, Role::Inmate { cell, .. } if a.loc == Loc::At(cell))).count();
    assert!(home * 100 >= inmates.len() * 95, "{home}/{}", inmates.len());
    let hungry = inmates.iter().filter(|(_, a)| a.needs.hunger > 0.9).count();
    assert!(hungry * 100 < inmates.len() * 5, "{hungry}");
}

#[derive(Default)]
struct Scripted {
    posted: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    sent: bool,
}

impl ExternalMind for Scripted {
    fn post(&mut self, _: Snapshot) {
        self.posted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn poll(&mut self) -> Option<Vec<Intent>> {
        if self.sent || self.posted.load(std::sync::atomic::Ordering::Relaxed) == 0 {
            return None;
        }
        self.sent = true;
        // One fine, one against the rules (a guard can't start a fight).
        Some(vec![Intent::Say("Morning, fresh meat.".into()), Intent::Attack(AgentId::default_for_tests())])
    }
}

#[test]
fn external_mind_is_validated() {
    let mut s = sim(1, hm(6, 0));
    let g = block09_guard(&s);
    s.pin(g, true);
    let mind = Scripted::default();
    let posted = mind.posted.clone();
    s.attach_mind(g, Box::new(mind));
    let rejected = s.stats.rejected;
    run(&mut s, 1.0, 0.05);
    assert!(posted.load(std::sync::atomic::Ordering::Relaxed) >= 1);
    assert!(s.take_barks().iter().any(|b| b.speaker == g && b.text == "Morning, fresh meat."));
    assert_eq!(s.stats.rejected, rejected + 1);
}

