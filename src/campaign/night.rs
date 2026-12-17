//! 21:00–06:00 in the cell: the night menu, actions that take time, guard
//! rounds with a two-minute warning, random night events, sleep
//! (story/01_daily_cycle.md).

use super::director;
use super::escape;
use super::flow::{Cmd, Ctx, Opt, Who, opt, opt_with, t};
use super::rules::rounds;
use super::state::DIG_GOAL;
use super::talk;
use crate::sim::clock::{DAY, hm};

/// Something to do at night. The number is stored while a round interrupts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Dig = 1,
    Cover,
    CraftChisel,
    CraftDetector,
    Study,
    Knock,
    Letter,
    Dummy,
    Wait,
}

impl Act {
    const ALL: [Act; 9] = [Act::Dig, Act::Cover, Act::CraftChisel, Act::CraftDetector, Act::Study, Act::Knock, Act::Letter, Act::Dummy, Act::Wait];

    fn from(n: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|a| *a as i32 == n)
    }

    pub fn minutes(self) -> u32 {
        match self {
            Act::Dig | Act::CraftChisel | Act::CraftDetector | Act::Study | Act::Wait => 60,
            Act::Letter | Act::Dummy => 30,
            Act::Cover | Act::Knock => 15,
        }
    }

    /// Chance a passing round notices this (before the dummy and suspicion).
    pub fn risk(self) -> f32 {
        match self {
            Act::Dig => 0.7,
            Act::CraftChisel | Act::CraftDetector => 0.35,
            Act::Knock => 0.2,
            Act::Study | Act::Letter => 0.06,
            Act::Dummy | Act::Cover => 0.1,
            Act::Wait => 0.0,
        }
    }
}

/// Hour clock for night lines: 23:40, 01:15 …
pub fn clock(now: f64) -> String {
    let t = now.rem_euclid(DAY) as u32;
    format!("{:02}:{:02}", t / 3600, t / 60 % 60)
}

/// The next round strictly after `from` and at or before `to`.
pub fn round_between(c: &Ctx, from: f64, to: f64) -> Option<f64> {
    if c.s.has("night.blackout") {
        return None;
    }
    let day0 = (from / DAY).floor() * DAY;
    // Rounds of the night that began on `day0` (22:00 … 04:00 next day),
    // and of the night before (for times after midnight).
    [day0 - DAY, day0].iter().flat_map(|&d| rounds(c.sus > 0.6).iter().map(move |&r| d + r)).filter(|&r| r > from && r <= to).fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.min(r))))
}

/// The 06:00 that ends tonight.
pub fn morning_after(now: f64) -> f64 {
    let day0 = (now / DAY).floor() * DAY;
    if now.rem_euclid(DAY) < hm(6, 0) { day0 + hm(6, 0) } else { day0 + DAY + hm(6, 0) }
}

// --- The menu ---------------------------------------------------------------------

/// The night menu: what Cal can do in the cell right now.
pub fn menu(c: &mut Ctx) {
    let mut opts: Vec<Opt> = Vec::new();
    opts.push(opt("c.night.sleep", sleep));
    // Escape routes that can start from the cell tonight come first.
    opts.extend(escape::night_options(c));
    let s = &*c.s;
    if s.item("chisel") && s.get("dig") < DIG_GOAL {
        opts.push(opt_with("c.night.dig", format!("{}/{}", s.get("dig"), DIG_GOAL), dig));
    }
    if s.has("hole_open") {
        opts.push(opt("c.night.cover", cover));
    }
    if s.item("spoon") && !s.item("chisel") {
        opts.push(opt("c.night.craft_chisel", craft_chisel));
    }
    if s.item("wire") && s.item("battery") && !s.item("detector") {
        opts.push(opt("c.night.craft_detector", craft_detector));
    }
    if let Some(sk) = book(c) {
        opts.push(opt_with("c.night.study", t(&format!("c.skill.{sk}")).to_owned(), study));
    }
    opts.push(opt("c.night.knock", knock));
    opts.push(opt("c.night.letter", letter));
    if !c.s.has("dummy") {
        opts.push(opt("c.night.dummy", dummy));
    }
    opts.push(opt("c.night.wait", wait));
    let prompt = format!("{} — {}", t("c.night.prompt"), clock(c.s.now));
    c.choice = Some(super::flow::Choice { prompt: prompt.into(), opts });
}

/// The library book Cal has out, if any.
fn book(c: &Ctx) -> Option<&'static str> {
    ["electrical", "plumbing", "medicine", "law"].into_iter().find(|k| c.s.has(&format!("book.{k}")))
}

fn sleep(c: &mut Ctx) {
    let wake = morning_after(c.s.now);
    // Something happens tonight before morning (a story event).
    if let Some((at, step)) = director::night_interrupt(c.s, c.s.now, wake) {
        c.s.now = at;
        c.cmd(Cmd::SkipTo(at));
        c.thinkf("c.night.woken", &[("time", &clock(at))]);
        step(c);
        return;
    }
    let hours = ((wake - c.s.now) / 3600.0) as f32;
    c.s.set("stamina", (hours * 12.5).round() as i32);
    if hours < 6.0 {
        c.s.flag("tired");
    } else {
        c.s.unflag("tired");
    }
    c.s.now = wake;
    c.cmd(Cmd::Morning);
}

fn begin(c: &mut Ctx, act: Act) {
    let end = c.s.now + act.minutes() as f64 * 60.0;
    if let Some(r) = round_between(c, c.s.now, end) {
        if act.risk() > 0.0 {
            c.s.set("night.pending", act as i32);
            let warn = (r - 120.0).max(c.s.now);
            c.s.now = warn;
            c.cmd(Cmd::SkipTo(warn));
            c.thinkf("c.night.footsteps", &[("time", &clock(warn))]);
            c.ask("c.night.round_ask", vec![opt("c.night.round_hide", round_hide), opt("c.night.round_risk", round_risk)]);
            return;
        }
        // Harmless: the round passes while Cal waits.
        if passive_check(c, r) {
            return;
        }
    }
    finish(c, act, end);
}

/// Cal freezes in the bunk while the flashlight goes by.
fn round_hide(c: &mut Ctx) {
    let Some(act) = Act::from(c.s.get("night.pending")) else { return menu(c) };
    c.s.set("night.pending", 0);
    let r = round_between(c, c.s.now, c.s.now + 300.0).unwrap_or(c.s.now + 120.0);
    c.s.now = r + 300.0;
    c.cmd(Cmd::SkipTo(c.s.now));
    if passive_check(c, r) {
        return;
    }
    c.think("c.night.round_passed");
    let _ = act;
    after(c);
}

/// Cal keeps at it and hopes.
fn round_risk(c: &mut Ctx) {
    let Some(act) = Act::from(c.s.get("night.pending")) else { return menu(c) };
    c.s.set("night.pending", 0);
    let dummy = if c.s.has("dummy") { 0.45 } else { 1.0 };
    let p = act.risk() * dummy * (0.6 + c.sus);
    if c.s.chance(p) {
        caught(c, act);
        return;
    }
    c.think("c.night.round_missed");
    let end = c.s.now + act.minutes() as f64 * 60.0;
    finish(c, act, end);
}

/// A round sweeps the cell: an open hole can be seen. True if Cal is done
/// for the night.
fn passive_check(c: &mut Ctx, _at: f64) -> bool {
    if c.s.has("hole_open") && c.s.chance(0.5) {
        c.say(Who::Guard, "c.night.guard_hole");
        caught(c, Act::Dig);
        return true;
    }
    false
}

fn caught(c: &mut Ctx, act: Act) {
    match act {
        Act::Dig | Act::Cover => {
            c.say(Who::Guard, "c.night.caught_dig");
            c.s.set("dig", 0);
            c.s.set("debris", 0);
            c.s.unflag("hole_open");
            c.s.add("threat", 10);
            c.suspicion(0.3);
            hole(c, 3);
        }
        Act::CraftChisel | Act::CraftDetector => {
            c.say(Who::Guard, "c.night.caught_craft");
            c.suspicion(0.2);
            hole(c, 1);
        }
        _ => {
            c.say(Who::Guard, "c.night.caught_minor");
            c.suspicion(0.06);
            after(c);
        }
    }
}

/// Sends Cal to the hole for `days` (the third time is the end).
pub fn hole(c: &mut Ctx, days: u32) {
    c.s.add("hole_count", 1);
    c.s.unflag("dummy");
    let lost = c.s.lose_contraband();
    if !lost.is_empty() {
        let names: Vec<&str> = lost.iter().map(|k| super::flow::item_name(k)).collect();
        c.thinkf("c.hole.lost", &[("items", &names.join(", "))]);
    }
    if c.s.get("hole_count") >= 3 {
        c.cmd(Cmd::End(super::state::Ending::Hole));
        return;
    }
    c.cmd(Cmd::Hole(days));
}

/// Completes an action at `end` and applies what it does.
fn finish(c: &mut Ctx, act: Act, end: f64) {
    c.s.now = end;
    c.cmd(Cmd::SkipTo(end));
    if apply(c, act) {
        after(c);
    }
}

/// What an action does; false if it goes on in a conversation or choice.
fn apply(c: &mut Ctx, act: Act) -> bool {
    match act {
        Act::Dig => {
            c.s.add("stamina", -15);
            c.s.flag("hole_open");
            c.s.add("debris", 1);
            if !c.s.has("drain.known") && c.s.get("dig") >= 12 {
                c.think("c.night.dig_blind");
            } else {
                c.s.add("dig", 1);
                let d = c.s.get("dig");
                if d >= DIG_GOAL {
                    c.think("c.night.dig_through");
                } else {
                    c.thinkf("c.night.dig_done", &[("n", &d), ("goal", &DIG_GOAL)]);
                }
            }
        }
        Act::Cover => {
            c.s.unflag("hole_open");
            c.think("c.night.covered");
        }
        Act::CraftChisel => {
            c.s.add("item.spoon", -1);
            c.s.add("item.chisel", 1);
            c.think("c.night.chisel_done");
        }
        Act::CraftDetector => {
            c.s.add("item.wire", -1);
            c.s.add("item.battery", -1);
            c.s.add("item.detector", 1);
            c.think("c.night.detector_done");
        }
        Act::Study => {
            let sk = book(c).unwrap_or("law");
            let k = format!("study.{sk}");
            c.s.add(&k, 1);
            let level = (c.s.get(&k) / 2).min(3);
            let key = format!("skill.{sk}");
            if level > c.s.get(&key) {
                c.s.set(&key, level);
                c.thinkf("c.night.skill_up", &[("skill", &t(&format!("c.skill.{sk}"))), ("n", &level)]);
            } else {
                c.think("c.night.studied");
            }
        }
        Act::Knock => {
            talk::eli_night(c);
            return false;
        }
        Act::Letter => {
            c.ask("c.letter.ask", vec![opt("c.letter.plain", letter_plain), opt("c.letter.direct", letter_direct)]);
            return false;
        }
        Act::Dummy => {
            c.s.flag("dummy");
            c.think("c.night.dummy_done");
        }
        Act::Wait => c.think("c.night.waited"),
    }
    true
}

/// After an action: maybe a night event, then the menu again (or morning).
pub fn after(c: &mut Ctx) {
    if c.s.now >= morning_after(c.s.now - 1.0) && c.s.tod() >= hm(6, 0) && c.s.tod() < hm(21, 0) {
        c.think("c.night.dawn");
        c.s.set("stamina", 10);
        c.s.flag("tired");
        c.cmd(Cmd::Morning);
        return;
    }
    if let Some((at, step)) = director::night_interrupt(c.s, c.s.now - 3600.0, c.s.now) {
        let _ = at;
        step(c);
        return;
    }
    if c.s.chance(0.12) {
        night_event(c);
        return;
    }
    menu(c);
}

fn night_event(c: &mut Ctx) {
    let r = c.s.roll();
    if r < 0.25 + c.sus * 0.4 {
        // Cell toss.
        c.say(Who::Guard, "c.night.toss");
        if c.s.has("hole_open") || c.s.get("debris") > 0 {
            caught(c, Act::Dig);
            return;
        }
        let stash = c.s.item("stash");
        let lost = c.s.lose_contraband();
        if lost.is_empty() {
            c.think("c.night.toss_clean");
        } else {
            let names: Vec<&str> = lost.iter().map(|k| super::flow::item_name(k)).collect();
            c.thinkf("c.night.toss_lost", &[("items", &names.join(", "))]);
            c.suspicion(0.15);
            if stash {
                c.s.rep("red", -15);
                c.s.unflag("job.red");
            }
        }
    } else if r < 0.55 {
        c.s.flag("night.blackout");
        c.think("c.night.blackout");
    } else if r < 0.8 && c.s.day() >= 5 && !c.s.has("choate.debt") {
        c.s.flag("choate.debt");
        c.note("c.night.note_choate");
    } else {
        c.think("c.night.scream");
    }
    menu(c);
}

fn dig(c: &mut Ctx) {
    if c.s.get("stamina") < 15 {
        c.think("c.night.too_tired");
        return menu(c);
    }
    begin(c, Act::Dig);
}
fn cover(c: &mut Ctx) {
    begin(c, Act::Cover);
}
fn craft_chisel(c: &mut Ctx) {
    begin(c, Act::CraftChisel);
}
fn craft_detector(c: &mut Ctx) {
    if c.s.get("skill.electrical") < 2 {
        c.think("c.night.detector_skill");
        return menu(c);
    }
    begin(c, Act::CraftDetector);
}
fn study(c: &mut Ctx) {
    begin(c, Act::Study);
}
fn knock(c: &mut Ctx) {
    begin(c, Act::Knock);
}
fn letter(c: &mut Ctx) {
    begin(c, Act::Letter);
}
fn dummy(c: &mut Ctx) {
    begin(c, Act::Dummy);
}
fn wait(c: &mut Ctx) {
    begin(c, Act::Wait);
}

fn letter_plain(c: &mut Ctx) {
    c.think("c.letter.plain_done");
    if !c.s.has("megan.letter") {
        c.s.flag("megan.letter");
        c.s.set("megan.visit_day", c.s.day() as i32 + 3);
    }
    after(c);
}

fn letter_direct(c: &mut Ctx) {
    c.think("c.letter.direct_done");
    c.s.add("threat", 15);
    if !c.s.has("megan.letter") {
        c.s.flag("megan.letter");
        c.s.flag("megan.card_asked");
        c.s.set("megan.visit_day", c.s.day() as i32 + 2);
    }
    after(c);
}

#[cfg(test)]
mod tests {
    use super::super::flow::run;
    use super::super::state::State;
    use super::*;

    fn at(s: &mut State, h: u32, m: u32) {
        s.now = s.day() as f64 * DAY + hm(h, m);
    }

    #[test]
    fn sleep_goes_to_morning() {
        let mut s = State::new(3);
        s.flag("act1.ambush");
        at(&mut s, 21, 0);
        let (_, _, cmds) = run(&mut s, 0.0, sleep);
        assert_eq!(cmds, vec![Cmd::Morning]);
        assert_eq!(s.get("stamina"), 100);
        assert_eq!(s.tod(), hm(6, 0));
        assert_eq!(s.day(), 3);
    }

    #[test]
    fn late_sleep_is_tiring() {
        let mut s = State::new(3);
        s.flag("act1.ambush");
        s.now = 3.0 * DAY + hm(2, 30);
        run(&mut s, 0.0, sleep);
        assert!(s.has("tired"));
        assert_eq!(s.day(), 3);
    }

    #[test]
    fn rounds_warn_before_risky_work() {
        let mut s = State::new(3);
        s.add("item.chisel", 1);
        at(&mut s, 21, 30);
        let (beats, choice, _) = run(&mut s, 0.0, dig);
        assert!(choice.is_some(), "{beats:?}");
        assert_eq!(s.tod(), hm(21, 58));
        // Hiding lets the round pass without digging.
        let (_, _, _) = run(&mut s, 0.0, round_hide);
        assert_eq!(s.get("dig"), 0);
        assert!(s.tod() > hm(22, 0));
    }

    #[test]
    fn digging_needs_the_drain_after_twelve() {
        let mut s = State::new(3);
        s.flag("act1.ambush");
        s.add("item.chisel", 1);
        s.set("dig", 12);
        s.set("stamina", 100);
        at(&mut s, 22, 10);
        run(&mut s, 0.0, |c| {
            apply(c, Act::Dig);
        });
        assert_eq!(s.get("dig"), 12);
        assert_eq!(s.get("debris"), 1);
        s.flag("drain.known");
        run(&mut s, 0.0, |c| {
            apply(c, Act::Dig);
        });
        assert_eq!(s.get("dig"), 13);
    }

    #[test]
    fn third_hole_ends_it() {
        let mut s = State::new(3);
        s.set("hole_count", 2);
        s.add("item.chisel", 1);
        let (_, _, cmds) = run(&mut s, 0.0, |c| hole(c, 3));
        assert_eq!(cmds, vec![Cmd::End(super::super::state::Ending::Hole)]);
        assert!(!s.item("chisel"));
    }

    #[test]
    fn round_times() {
        let mut s = State::new(3);
        at(&mut s, 23, 30);
        let c = Ctx::new(&mut s, 0.0);
        let now = c.s.now;
        let r = round_between(&c, now, now + 3600.0).expect("midnight round");
        assert_eq!(r.rem_euclid(DAY), 0.0);
        assert!(round_between(&c, now, now + 600.0).is_none());
    }
}
