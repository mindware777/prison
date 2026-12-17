//! The main story's timed beats (story/02_main_story.md): the Act I
//! ambush, the transfer notice, Walter's return, the warden's tour,
//! Strand's visit, the shower attack, threat and the transfer van.

use super::flow::{Cmd, Ctx, Step, Who, opt};
use super::night;
use super::rules::{Facility, Period, Zone};
use super::state::{Ending, State, TRANSFER_DAYS};
use crate::sim::clock::{DAY, hm};

/// Every morning at 06:00 (after sleep or the hole).
pub fn morning(c: &mut Ctx) {
    let day = c.s.day();
    // Once a day (a loaded save has had its morning).
    if c.s.get("morning_day") == day as i32 {
        return;
    }
    c.s.set("morning_day", day as i32);
    c.s.unflag("night.blackout");
    c.s.unflag("checked");
    c.s.unflag("helped.ruiz");
    c.s.unflag("prayed");
    c.s.unflag("showered");
    c.s.add("sus", -5);
    c.s.unflag("ate");
    c.s.unflag("worked.am");
    c.s.unflag("worked.pm");
    c.s.unflag("talked.walter");
    c.s.unflag("knocked");
    // The van.
    let td = c.s.transfer_day();
    if td > 0 && day >= td {
        van(c);
        return;
    }
    // A hole left open, debris under the bunk: the morning toss.
    if (c.s.has("hole_open") || c.s.get("debris") > 0) && c.s.chance(if c.s.has("hole_open") { 0.4 } else { 0.08 + c.sus * 0.3 }) {
        c.say(Who::Guard, "c.morning.toss");
        c.s.set("dig", 0);
        c.s.set("debris", 0);
        c.s.unflag("hole_open");
        c.suspicion(0.3);
        night::hole(c, 3);
        return;
    }
    // Cal missed Walter's night (the hole, ...): it happened without him.
    if !c.s.has("act1.ambush") && day >= 3 {
        c.s.flag("act1.ambush");
        c.s.flag("walter.hole");
        c.s.set("walter.back_day", day as i32 + 2);
        c.think("c.morning.ambush_missed");
    }
    if !c.s.has("notice") && day >= 3 {
        c.s.flag("notice");
        c.s.set("transfer_day", (day + TRANSFER_DAYS) as i32);
        c.note("c.notice");
        c.think("c.notice.think");
        return;
    }
    if c.s.has("walter.hole") && day as i32 >= c.s.get("walter.back_day") {
        c.s.unflag("walter.hole");
        c.s.flag("walter.back");
        c.think("c.morning.walter_back");
    }
    if c.s.has("notice") && informant_active(c.s) {
        c.s.add("threat", 2);
    }
    if c.s.get("threat") >= 75 && !c.s.has("moved_up") && td > 0 {
        c.s.flag("moved_up");
        let new = (day + 3).max(td.saturating_sub(5)).min(td);
        c.s.set("transfer_day", new as i32);
        c.note("c.morning.moved_up");
    }
    if c.s.has("notice") && c.s.transfer_day() > day {
        let left = c.s.transfer_day() - day;
        c.thinkf("c.morning.days_left", &[("n", &left)]);
    }
    if c.s.has("tired") {
        c.think("c.morning.tired");
    }
}

/// Lenny still reports to Orr.
pub fn informant_active(s: &State) -> bool {
    !s.has("lenny.resolved")
}

/// A story beat due during the night between `from` and `to`.
pub fn night_interrupt(s: &State, from: f64, to: f64) -> Option<(f64, Step)> {
    // Act I: the night after "Tomorrow night" (day 2), 23:30.
    let ambush = 2.0 * DAY + hm(23, 30);
    if !s.has("act1.ambush") && ambush > from && ambush <= to {
        return Some((ambush, act1_ambush));
    }
    None
}

// --- Act I ending ----------------------------------------------------------------

fn act1_ambush(c: &mut Ctx) {
    c.s.flag("act1.ambush");
    c.s.flag("walter.hole");
    c.s.set("walter.back_day", c.s.day() as i32 + 3);
    if c.s.has("in_on_it") {
        c.think("c.ambush.click");
        c.say(Who::Walter, "c.ambush.walter_go");
        c.ask("c.ambush.ask", vec![opt("c.ambush.go", ambush_go), opt("c.ambush.stay", ambush_stay)]);
    } else {
        c.think("c.ambush.heard");
        c.think("c.ambush.heard2");
        night::menu(c);
    }
}

fn ambush_go(c: &mut Ctx) {
    c.think("c.ambush.yard");
    c.say(Who::Orr, "c.ambush.orr");
    c.s.add("trust.walter", 1);
    c.s.flag("orr.met");
    // Earlier care (studied the way out, kept a low profile) leaves a gap.
    let studied = c.s.get("studied");
    if c.sus < 0.4 && studied >= 2 {
        c.ask("c.ambush.slip_ask", vec![opt("c.ambush.slip", ambush_slip), opt("c.ambush.surrender", ambush_caught)]);
    } else {
        ambush_caught(c);
    }
}

fn ambush_slip(c: &mut Ctx) {
    if c.s.chance(0.65) {
        c.think("c.ambush.slipped");
        c.s.add("threat", 5);
        night::menu(c);
    } else {
        ambush_caught(c);
    }
}

fn ambush_caught(c: &mut Ctx) {
    c.think("c.ambush.caught");
    c.s.flag("ambush.caught");
    c.s.add("threat", 10);
    c.suspicion(0.3);
    night::hole(c, 2);
}

fn ambush_stay(c: &mut Ctx) {
    c.think("c.ambush.stay_done");
    c.s.flag("ambush.stayed");
    night::menu(c);
}

// --- Day beats on entering a zone or a facility -------------------------------------

/// A beat that plays when Cal walks into `zone`; true if one started.
pub fn zone_event(c: &mut Ctx, zone: Zone) -> bool {
    let day = c.s.day();
    let p = Period::at(c.s.tod());
    match zone {
        Zone::Yard if day >= 5 && p == Period::Yard && c.s.has("notice") && !c.s.has("clue.choate") && !c.s.has("lenny.resolved") => {
            c.s.flag("clue.choate");
            c.think("c.ev.choate_lenny");
            c.think("c.ev.choate_lenny2");
            true
        }
        Zone::Block if day >= 8 && p == Period::Free && !c.s.has("warden.tour") => {
            warden_tour(c);
            true
        }
        Zone::Main if day >= 12 && p == Period::Free && !c.s.has("attack.done") => {
            c.think("c.ev.steered");
            shower_attack(c);
            true
        }
        _ => false,
    }
}

/// A beat that replaces a facility visit; true if one started.
pub fn facility_event(c: &mut Ctx, f: Facility) -> bool {
    let day = c.s.day();
    match f {
        Facility::Showers if day >= 10 && !c.s.has("attack.done") => {
            shower_attack(c);
            true
        }
        Facility::Visitation if day >= 9 && !c.s.has("strand.met") => {
            strand(c);
            true
        }
        _ => false,
    }
}

fn warden_tour(c: &mut Ctx) {
    c.s.flag("warden.tour");
    c.think("c.ev.tour");
    c.say(Who::Whitfield, "c.ev.tour.whitfield");
    c.say(Who::Orr, "c.ev.tour.orr");
    c.ask("c.ev.tour.ask", vec![opt("c.ev.tour.speak", tour_speak), opt("c.ev.tour.quiet", tour_quiet)]);
}

fn tour_speak(c: &mut Ctx) {
    c.me("c.ev.tour.me");
    if c.s.evidence() >= 1 {
        c.say(Who::Whitfield, "c.ev.tour.interest");
        c.s.flag("warden.interest");
        c.s.add("threat", 15);
    } else {
        c.say(Who::Orr, "c.ev.tour.brushed");
        c.suspicion(0.1);
        c.s.add("threat", 5);
    }
}

fn tour_quiet(c: &mut Ctx) {
    c.think("c.ev.tour.quiet_done");
}

fn strand(c: &mut Ctx) {
    c.s.flag("strand.met");
    c.think("c.ev.strand");
    c.say(Who::Strand, "c.ev.strand.1");
    c.say(Who::Strand, "c.ev.strand.2");
    c.ask("c.ev.strand.ask", vec![opt("c.ev.strand.sign", strand_sign), opt("c.ev.strand.refuse", strand_refuse)]);
}

fn strand_sign(c: &mut Ctx) {
    c.s.flag("strand.deal");
    c.s.add("threat", -30);
    c.say(Who::Strand, "c.ev.strand.signed");
    c.think("c.ev.strand.signed_think");
}

fn strand_refuse(c: &mut Ctx) {
    c.me("c.ev.strand.me_refuse");
    c.say(Who::Strand, "c.ev.strand.refused");
    c.s.add("threat", 10);
}

/// The midpoint: Orr's "accident". Who helps depends on who Cal earned.
pub fn shower_attack(c: &mut Ctx) {
    c.s.flag("attack.done");
    c.s.add("threat", 5);
    c.think("c.ev.attack");
    if c.s.has("walter.back") && c.s.get("trust.walter") >= 3 {
        c.say(Who::Walter, "c.ev.attack.walter");
        c.think("c.ev.attack.saved");
        c.s.add("trust.walter", 1);
    } else if c.s.get("rep.quarry") >= 40 {
        c.say(Who::Moran, "c.ev.attack.moran");
        c.think("c.ev.attack.saved");
        c.s.rep("quarry", 5);
    } else if c.s.get("trust.jarrell") >= 2 {
        c.say(Who::Jarrell, "c.ev.attack.jarrell");
        c.think("c.ev.attack.saved");
        c.s.add("trust.jarrell", 1);
    } else if c.s.item("shank") {
        c.ask("c.ev.attack.shank_ask", vec![opt("c.ev.attack.use", attack_shank), opt("c.ev.attack.fists", attack_fists)]);
    } else {
        attack_fists(c);
    }
}

/// Nobody's coming: fight them (a real fight; see `campaign::fight`).
fn attack_fists(c: &mut Ctx) {
    c.think("c.ev.attack.fight");
    c.cmd(Cmd::Fight { foes: 2, win: attack_won, lose: attack_beaten });
}

fn attack_won(c: &mut Ctx) {
    c.think("c.ev.attack.won");
    c.s.rep("red", -10);
    c.s.rep("quarry", 5);
    c.s.add("fights.won", 1);
}

/// The shank in hand: he hits much harder, and it's a stabbing.
fn attack_shank(c: &mut Ctx) {
    c.think("c.ev.attack.draw");
    c.s.add("item.shank", -1);
    c.s.flag("fight.armed");
    c.cmd(Cmd::Fight { foes: 2, win: attack_shank_won, lose: attack_beaten });
}

fn attack_shank_won(c: &mut Ctx) {
    c.think("c.ev.attack.shank");
    c.s.rep("red", -20);
    c.suspicion(0.25);
    c.s.add("hurt_red", 1);
}

fn attack_beaten(c: &mut Ctx) {
    c.think("c.ev.attack.beaten");
    c.say(Who::Ruiz, "c.ev.attack.ruiz");
    c.s.flag("ruiz.met");
    c.s.flag("ruiz.saw_injury");
    c.s.add("trust.ruiz", 1);
    c.s.set("stamina", 20);
    // A night in the infirmary: back to the block for the count.
    let back = c.s.day() as f64 * DAY + hm(20, 35);
    if back > c.s.now {
        c.s.now = back;
        c.cmd(Cmd::SkipTo(back));
    }
    c.cmd(Cmd::Go(Zone::Block));
}

// --- The van ---------------------------------------------------------------------

fn van(c: &mut Ctx) {
    c.note("c.van.note");
    c.say(Who::Orr, "c.van.orr");
    let mut opts = vec![];
    if c.s.has("qb.car") && c.s.get("rep.quarry") >= 60 {
        opts.push(opt("c.van.car", van_car));
    }
    opts.push(opt("c.van.fight", van_fight));
    opts.push(opt("c.van.quiet", van_quiet));
    c.ask("c.van.ask", opts);
}

fn van_car(c: &mut Ctx) {
    c.think("c.van.car_done");
    c.cmd(Cmd::End(Ending::Alone));
}

fn van_fight(c: &mut Ctx) {
    let p = 0.12 + if c.s.item("shank") { 0.15 } else { 0.0 } + c.s.get("stamina") as f32 / 600.0;
    if c.s.chance(p) {
        c.think("c.van.fight_won");
        c.cmd(Cmd::End(Ending::Alone));
    } else {
        c.think("c.van.fight_lost");
        c.cmd(Cmd::End(Ending::Coldwater));
    }
}

fn van_quiet(c: &mut Ctx) {
    c.think("c.van.quiet_done");
    c.cmd(Cmd::End(Ending::Coldwater));
}

#[cfg(test)]
mod tests {
    use super::super::flow::run;
    use super::*;

    #[test]
    fn notice_on_day_three() {
        let mut s = State::new(5);
        s.now = 3.0 * DAY + hm(6, 0);
        run(&mut s, 0.0, morning);
        assert!(s.has("notice"));
        assert_eq!(s.transfer_day(), 3 + TRANSFER_DAYS);
    }

    #[test]
    fn ambush_interrupts_day_two_sleep() {
        let s = State::new(5);
        let from = 2.0 * DAY + hm(21, 0);
        let (at, _) = night_interrupt(&s, from, from + 9.0 * 3600.0).expect("ambush");
        assert_eq!(at, 2.0 * DAY + hm(23, 30));
    }

    #[test]
    fn van_ends_the_game() {
        let mut s = State::new(5);
        s.flag("notice");
        s.set("transfer_day", 10);
        s.now = 10.0 * DAY + hm(6, 0);
        let (_, choice, _) = run(&mut s, 0.0, morning);
        let choice = choice.expect("van choice");
        let quiet = choice.opts.last().expect("quiet").next;
        let (_, _, cmds) = run(&mut s, 0.0, quiet);
        assert_eq!(cmds, vec![Cmd::End(Ending::Coldwater)]);
    }

    #[test]
    fn threat_moves_the_date() {
        let mut s = State::new(5);
        s.flag("notice");
        s.set("transfer_day", 24);
        s.set("threat", 80);
        s.now = 10.0 * DAY + hm(6, 0);
        run(&mut s, 0.0, morning);
        assert_eq!(s.transfer_day(), 19);
    }
}
