//! The eight ways out (story/03_escapes.md). Each route has requirements
//! (shown in the journal), a window when it can start, and a run: a few
//! choices and checks where what Cal gathered counts. Success ends the
//! game; failure costs.

use super::flow::{Cmd, Ctx, Opt, Who, opt, t};
use super::night;
use super::rules::Period;
use super::state::{DIG_GOAL, Ending, State};
use crate::sim::clock::hm;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Dig,
    Truck,
    Generator,
    Alarm,
    Infirmary,
    Uniform,
    Riot,
    Retrial,
}

impl Route {
    pub const ALL: [Route; 8] = [Route::Dig, Route::Truck, Route::Generator, Route::Alarm, Route::Infirmary, Route::Uniform, Route::Riot, Route::Retrial];

    pub fn key(self) -> &'static str {
        match self {
            Route::Dig => "c.route.dig",
            Route::Truck => "c.route.truck",
            Route::Generator => "c.route.generator",
            Route::Alarm => "c.route.alarm",
            Route::Infirmary => "c.route.infirmary",
            Route::Uniform => "c.route.uniform",
            Route::Riot => "c.route.riot",
            Route::Retrial => "c.route.retrial",
        }
    }

    /// Requirements as (text key, met).
    pub fn needs(self, s: &State) -> Vec<(&'static str, bool)> {
        match self {
            Route::Dig => vec![("c.need.chisel", s.item("chisel") || s.get("dig") > 0), ("c.need.drain", s.has("drain.known")), ("c.need.tunnel", s.get("dig") >= DIG_GOAL)],
            Route::Truck => vec![("c.need.qb_jobs", s.get("qb.jobs") >= 3), ("c.need.truck", s.has("qb.truck")), ("c.need.cart", s.has("qb.cart"))],
            Route::Generator => vec![("c.need.walter", s.has("walter.back") && s.get("trust.walter") >= 2), ("c.need.gen_plan", s.has("gen.known")), ("c.need.roster", s.has("gen.roster")), ("c.need.rat", s.has("lenny.resolved"))],
            Route::Alarm => vec![("c.need.electrical", s.get("skill.electrical") >= 2), ("c.need.traced", s.has("alarm.traced")), ("c.need.detector", s.item("detector")), ("c.need.cameras", s.has("eli.cameras"))],
            Route::Infirmary => vec![("c.need.ruiz", s.get("trust.ruiz") >= 3 || s.item("pills")), ("c.need.car", s.has("qb.car") || s.has("megan.car"))],
            Route::Uniform => vec![("c.need.uniform", s.item("uniform") && s.item("keycard"))],
            Route::Riot => vec![("c.need.rumor", s.has("riot.rumor")), ("c.need.shank", s.item("shank"))],
            Route::Retrial => vec![("c.need.evidence", s.evidence() >= 3), ("c.need.card", s.has("ev.card")), ("c.need.testimony", s.has("ev.testimony")), ("c.need.warden", s.has("warden.interest")), ("c.need.no_deal", !s.has("strand.deal"))],
        }
    }

    pub fn ready(self, s: &State) -> bool {
        self.needs(s).iter().all(|n| n.1)
    }

    /// Worth showing in the journal (Cal has heard of it).
    pub fn known(self, s: &State) -> bool {
        match self {
            Route::Dig => s.item("spoon") || s.item("chisel") || s.get("dig") > 0 || s.has("drain.known"),
            Route::Truck => s.has("qb.intro") || s.get("qb.jobs") > 0,
            Route::Generator => s.has("act1.ambush"),
            Route::Alarm => s.has("alarm.traced") || s.get("skill.electrical") > 0,
            Route::Infirmary => s.has("ruiz.met"),
            Route::Uniform => s.get("trust.choate") > 0 || s.has("choate.debt"),
            Route::Riot => s.get("rep.red") >= 20 || s.has("riot.rumor"),
            Route::Retrial => s.has("notice"),
        }
    }

    /// When and where it starts (journal text).
    pub fn window_key(self) -> &'static str {
        match self {
            Route::Dig => "c.window.dig",
            Route::Truck => "c.window.truck",
            Route::Generator => "c.window.generator",
            Route::Alarm => "c.window.alarm",
            Route::Infirmary => "c.window.infirmary",
            Route::Uniform => "c.window.uniform",
            Route::Riot => "c.window.riot",
            Route::Retrial => "c.window.retrial",
        }
    }
}

/// Whether Walter comes along: invited, trusted, out of the hole.
fn walter_along(s: &State) -> bool {
    s.has("walter.invited") && s.has("walter.back") && s.get("trust.walter") >= 3
}

/// Out: with or without Walter.
fn free(c: &mut Ctx) {
    if c.s.has("run.walter") {
        c.think("c.run.free_two");
        c.cmd(Cmd::End(Ending::TwoMenOut));
    } else {
        c.think("c.run.free_alone");
        c.cmd(Cmd::End(Ending::Alone));
    }
}

/// Before a run: ask about Walter if he could come.
fn start(c: &mut Ctx, step: usize) {
    c.s.unflag("run.walter");
    let go = ROUTES_STEPS[step];
    if walter_along(c.s) {
        c.s.set("run.next", step as i32);
        c.ask("c.run.walter_ask", vec![opt("c.run.walter_yes", walter_yes), opt("c.run.walter_no", walter_no)]);
    } else {
        go(c);
    }
}

const ROUTES_STEPS: [fn(&mut Ctx); 6] = [dig_run, truck_run, gen_run, alarm_run, infirmary_run, uniform_run];

fn walter_yes(c: &mut Ctx) {
    c.s.flag("run.walter");
    c.say(Who::Walter, "c.run.walter_comes");
    ROUTES_STEPS[c.s.get("run.next") as usize % ROUTES_STEPS.len()](c);
}

fn walter_no(c: &mut Ctx) {
    c.think("c.run.walter_left");
    ROUTES_STEPS[c.s.get("run.next") as usize % ROUTES_STEPS.len()](c);
}

/// Walter's lungs: a check on the hard part of a run.
fn walter_holds(c: &mut Ctx) -> bool {
    if !c.s.has("run.walter") {
        return true;
    }
    let p = 0.7 + 0.05 * c.s.get("trust.walter") as f32;
    if c.s.chance(p) {
        true
    } else {
        c.say(Who::Walter, "c.run.walter_falls");
        false
    }
}

fn walter_fell_ask(c: &mut Ctx) {
    c.ask("c.run.walter_fell_ask", vec![opt("c.run.walter_back_for", walter_back_for), opt("c.run.walter_leave", walter_leave)]);
}

fn walter_back_for(c: &mut Ctx) {
    if c.s.chance(0.5) {
        c.think("c.run.walter_carried");
        free(c);
    } else {
        c.think("c.run.both_caught");
        c.suspicion(0.4);
        night::hole(c, 3);
    }
}

fn walter_leave(c: &mut Ctx) {
    c.s.unflag("run.walter");
    c.think("c.run.walter_gone");
    free(c);
}

/// Shared ending of a run's last check.
fn finale(c: &mut Ctx) {
    if walter_holds(c) {
        free(c);
    } else {
        walter_fell_ask(c);
    }
}

// --- Night options ------------------------------------------------------------------

/// Routes that start from the cell, offered in the night menu.
pub fn night_options(c: &Ctx) -> Vec<Opt> {
    let s = &*c.s;
    let tod = s.tod();
    let mut o = Vec::new();
    if Route::Dig.ready(s) {
        o.push(opt("c.run.dig", |c| start(c, 0)));
    }
    // Wednesdays, 23:00–23:40: Walter's signal.
    if s.weekday() == 3 && (hm(23, 0)..hm(23, 40)).contains(&tod) && Route::Generator.ready(s) {
        o.push(opt("c.run.generator", |c| start(c, 2)));
    }
    if Route::Alarm.ready(s) {
        o.push(opt("c.run.alarm", |c| start(c, 3)));
    }
    if (hm(21, 0)..hm(22, 0)).contains(&tod) && Route::Uniform.ready(s) {
        o.push(opt("c.run.uniform", |c| start(c, 5)));
    }
    o
}

// --- 1. Dig -----------------------------------------------------------------------

fn dig_run(c: &mut Ctx) {
    c.think("c.run.dig1");
    if c.s.get("stamina") < 30 {
        c.think("c.run.dig_tired");
        night::menu(c);
        return;
    }
    c.think("c.run.dig2");
    if c.s.item("cutters") {
        c.think("c.run.dig_cut");
    } else if c.s.get("skill.plumbing") >= 2 {
        c.think("c.run.dig_bolts");
    } else {
        c.think("c.run.dig_stuck");
        c.s.add("stamina", -30);
        night::menu(c);
        return;
    }
    c.think("c.run.dig3");
    finale(c);
}

// --- 2. Laundry cart → truck --------------------------------------------------------

/// Offered at the kitchen on Tuesday and Friday mornings.
pub fn truck_option(s: &State) -> Option<Opt> {
    let day_ok = matches!(s.weekday(), 2 | 5) && Period::at(s.tod()) == Period::Breakfast;
    (day_ok && Route::Truck.ready(s)).then(|| opt("c.run.truck", |c| start(c, 1)))
}

fn truck_run(c: &mut Ctx) {
    c.think("c.run.truck1");
    let p = 0.25 + c.sus * 0.5 - if c.s.get("rep.quarry") >= 60 { 0.15 } else { 0.0 };
    if c.s.chance(p) {
        c.say(Who::Guard, "c.run.truck_caught");
        c.s.rep("quarry", -40);
        c.suspicion(0.4);
        night::hole(c, 3);
        return;
    }
    c.think("c.run.truck2");
    finale(c);
}

// --- 3. The generator window ---------------------------------------------------------

fn gen_run(c: &mut Ctx) {
    c.s.flag("run.walter");
    c.say(Who::Walter, "c.run.gen1");
    if !c.s.has("lenny.resolved") || (c.s.has("lenny.double") && c.s.chance(0.2)) {
        c.think("c.run.gen_ambush");
        c.say(Who::Orr, "c.run.gen_orr");
        c.s.flag("walter.hole");
        c.s.unflag("walter.back");
        c.s.set("walter.back_day", c.s.day() as i32 + 5);
        c.suspicion(0.4);
        night::hole(c, 3);
        return;
    }
    c.think("c.run.gen2");
    let tower = c.s.get("studied") >= 2 || c.s.has("gen.roster");
    if !tower && c.s.chance(0.5) {
        c.think("c.run.gen_light");
        c.suspicion(0.3);
        night::hole(c, 2);
        return;
    }
    c.think("c.run.gen3");
    finale(c);
}

// --- 4. Fire alarm ----------------------------------------------------------------

fn alarm_run(c: &mut Ctx) {
    c.think("c.run.alarm1");
    c.think("c.run.alarm_freeze");
    c.ask("c.run.alarm_ask", vec![opt("c.run.alarm_breathe", alarm_breathe), opt("c.run.alarm_blind", alarm_blind)]);
}

fn alarm_breathe(c: &mut Ctx) {
    c.think("c.run.alarm_calm");
    alarm_smoke(c);
}

fn alarm_blind(c: &mut Ctx) {
    if c.s.chance(0.5) {
        c.think("c.run.alarm_panic");
        c.s.add("item.detector", -1);
        c.suspicion(0.25);
        c.cmd(Cmd::LockIn);
        night::menu(c);
        return;
    }
    alarm_smoke(c);
}

fn alarm_smoke(c: &mut Ctx) {
    c.think("c.run.alarm_spark");
    c.ask("c.run.alarm_fire_ask", vec![opt("c.run.alarm_put_out", alarm_put_out), opt("c.run.alarm_go", alarm_go)]);
}

fn alarm_put_out(c: &mut Ctx) {
    c.think("c.run.alarm_out");
    c.s.add("item.detector", -1);
    c.s.flag("fire.saved");
    c.suspicion(0.2);
    night::menu(c);
}

fn alarm_go(c: &mut Ctx) {
    c.s.flag("fire.real");
    c.think("c.run.alarm_yard");
    finale(c);
}

// --- 5. Infirmary transfer -------------------------------------------------------------

/// Offered at the infirmary.
pub fn infirmary_option(s: &State) -> Option<Opt> {
    Route::Infirmary.ready(s).then(|| opt("c.run.infirmary", |c| start(c, 4)))
}

fn infirmary_run(c: &mut Ctx) {
    c.think("c.run.inf1");
    let faked = c.s.get("trust.ruiz") >= 3 || (c.s.item("pills") && (c.s.get("skill.medicine") >= 1 || c.s.chance(0.6)));
    if !faked {
        c.think("c.run.inf_hurt");
        c.s.add("item.pills", -1);
        c.s.set("stamina", 10);
        c.suspicion(0.3);
        return;
    }
    c.say(Who::Ruiz, "c.run.inf_ruiz");
    c.think("c.run.inf2");
    finale(c);
}

// --- 6. Guard uniform -------------------------------------------------------------

fn uniform_run(c: &mut Ctx) {
    c.say(Who::Choate, "c.run.uni1");
    let flips = (c.s.has("choate.blackmail") && c.s.get("threat") >= 40) || (c.s.get("trust.choate") < 1 && c.s.get("threat") >= 50);
    if flips {
        c.think("c.run.uni_trap");
        c.say(Who::Orr, "c.run.uni_orr");
        c.suspicion(0.5);
        night::hole(c, 3);
        return;
    }
    c.think("c.run.uni2");
    if c.s.get("trust.jarrell") >= 2 {
        c.say(Who::Jarrell, "c.run.uni_jarrell");
    } else if c.s.chance(0.35) {
        c.say(Who::Guard, "c.run.uni_spotted");
        c.suspicion(0.4);
        night::hole(c, 3);
        return;
    }
    finale(c);
}

// --- 7. Riot ----------------------------------------------------------------------

pub fn riot_ready(s: &State) -> bool {
    Period::at(s.tod()) == Period::Yard && Route::Riot.ready(s)
}

pub fn riot(c: &mut Ctx) {
    c.say(Who::Pike, "c.run.riot1");
    c.think("c.run.riot2");
    c.s.add("item.shank", -1);
    if c.s.chance(0.25) {
        c.think("c.run.riot_hurt");
        c.suspicion(0.5);
        night::hole(c, 3);
        return;
    }
    c.think("c.run.riot3");
    c.cmd(Cmd::End(Ending::Riot));
}

// --- 8. Retrial -------------------------------------------------------------------

pub fn retrial_ready(s: &State) -> bool {
    Route::Retrial.ready(s)
}

pub fn retrial(c: &mut Ctx) {
    c.say(Who::Whitfield, "c.run.retrial1");
    c.say(Who::Whitfield, "c.run.retrial2");
    c.think("c.run.retrial3");
    c.cmd(Cmd::End(Ending::Retrial));
}

/// Journal lines for the routes Cal knows of.
pub fn journal(s: &State) -> Vec<String> {
    let mut out = Vec::new();
    for r in Route::ALL.into_iter().filter(|r| r.known(s)) {
        let needs = r.needs(s);
        let done = needs.iter().filter(|n| n.1).count();
        let mark = if r.ready(s) { "●" } else { "○" };
        out.push(format!("{mark} {}  {done}/{}  — {}", t(r.key()), needs.len(), t(r.window_key())));
        let missing: Vec<&str> = needs.iter().filter(|n| !n.1).map(|n| t(n.0)).collect();
        if !missing.is_empty() {
            out.push(format!("      {}", missing.join(" · ")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::flow::run;
    use super::*;
    use crate::sim::clock::DAY;

    fn ready_dig(s: &mut State) {
        s.add("item.chisel", 1);
        s.flag("drain.known");
        s.set("dig", DIG_GOAL);
        s.add("item.cutters", 1);
        s.set("stamina", 100);
    }

    #[test]
    fn dig_route_ends_alone() {
        let mut s = State::new(11);
        ready_dig(&mut s);
        assert!(Route::Dig.ready(&s));
        let (_, _, cmds) = run(&mut s, 0.0, |c| start(c, 0));
        assert_eq!(cmds, vec![Cmd::End(Ending::Alone)]);
    }

    #[test]
    fn walter_can_come() {
        let mut s = State::new(11);
        ready_dig(&mut s);
        s.flag("walter.invited");
        s.flag("walter.back");
        s.set("trust.walter", 5);
        let (_, choice, _) = run(&mut s, 0.0, |c| start(c, 0));
        let yes = choice.expect("ask").opts.remove(0).next;
        let (_, choice, cmds) = run(&mut s, 0.0, yes);
        // Either out together, or Walter fell and Cal decides.
        assert!(cmds.contains(&Cmd::End(Ending::TwoMenOut)) || choice.is_some(), "{cmds:?}");
    }

    #[test]
    fn generator_with_the_rat_is_an_ambush() {
        let mut s = State::new(11);
        s.flag("walter.back");
        s.set("trust.walter", 2);
        s.flag("gen.known");
        s.flag("gen.roster");
        let (_, _, cmds) = run(&mut s, 0.0, gen_run);
        assert!(matches!(cmds.last(), Some(Cmd::Hole(3))), "{cmds:?}");
    }

    #[test]
    fn generator_only_on_wednesday_nights() {
        let mut s = State::new(11);
        s.flag("walter.back");
        s.set("trust.walter", 2);
        s.flag("gen.known");
        s.flag("gen.roster");
        s.flag("lenny.resolved");
        s.now = 3.0 * DAY + hm(23, 10); // day 3 = Wednesday
        let c = Ctx::new(&mut s, 0.0);
        assert_eq!(night_options(&c).len(), 1);
        let mut s2 = State::new(11);
        s2.now = 4.0 * DAY + hm(23, 10);
        let c = Ctx::new(&mut s2, 0.0);
        assert!(night_options(&c).is_empty());
    }

    #[test]
    fn retrial_needs_everything() {
        let mut s = State::new(11);
        for f in ["ev.card", "ev.trail", "ev.records", "ev.testimony", "warden.interest"] {
            s.flag(f);
        }
        assert!(retrial_ready(&s));
        s.flag("strand.deal");
        assert!(!retrial_ready(&s));
    }
}
