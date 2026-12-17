//! Conversations with the named characters (story/characters/): a greeting,
//! then topics that depend on the story so far. Each topic ends back at
//! the character's menu ("Leave" closes it).

use super::escape;
use super::flow::{Cmd, Ctx, Opt, Who, opt, opt_with};
use super::night;

/// The named characters Cal can walk up to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Npc {
    Walter,
    Moran,
    Lenny,
    Eli,
    Jarrell,
    Choate,
    Pike,
}

impl Npc {
    pub const ALL: [Npc; 7] = [Npc::Walter, Npc::Moran, Npc::Lenny, Npc::Eli, Npc::Jarrell, Npc::Choate, Npc::Pike];

    pub fn who(self) -> Who {
        match self {
            Npc::Walter => Who::Walter,
            Npc::Moran => Who::Moran,
            Npc::Lenny => Who::Lenny,
            Npc::Eli => Who::Eli,
            Npc::Jarrell => Who::Jarrell,
            Npc::Choate => Who::Choate,
            Npc::Pike => Who::Pike,
        }
    }

    pub fn talk(self) -> fn(&mut Ctx) {
        match self {
            Npc::Walter => walter,
            Npc::Moran => moran,
            Npc::Lenny => lenny,
            Npc::Eli => eli,
            Npc::Jarrell => jarrell,
            Npc::Choate => choate,
            Npc::Pike => pike,
        }
    }
}

fn leave(_: &mut Ctx) {}

fn with_leave(mut opts: Vec<Opt>) -> Vec<Opt> {
    opts.push(opt("c.talk.leave", leave));
    opts
}

fn clues(c: &Ctx) -> usize {
    ["clue.moran", "clue.choate", "clue.eli"].iter().filter(|k| c.s.has(k)).count()
}

// --- Walter "Pops" Greer ------------------------------------------------------------

fn walter(c: &mut Ctx) {
    if c.s.has("walter.back") && !c.s.has("walter.warned") {
        c.s.flag("walter.warned");
        c.say(Who::Walter, "c.walter.back1");
        c.say(Who::Walter, "c.walter.back2");
        c.say(Who::Walter, "c.walter.back3");
    } else if !c.s.has("act1.ambush") {
        c.say(Who::Walter, if c.s.has("in_on_it") { "c.walter.tonight" } else { "c.walter.thinking" });
    } else {
        c.say(Who::Walter, if c.s.get("trust.walter") >= 2 { "c.walter.hi_warm" } else { "c.walter.hi" });
    }
    walter_menu(c);
}

fn walter_menu(c: &mut Ctx) {
    let s = &*c.s;
    let mut o = Vec::new();
    if !s.has("act1.ambush") && !s.has("in_on_it") {
        o.push(opt("c.walter.opt.in", walter_in));
    }
    if s.has("act1.ambush") {
        o.push(opt("c.walter.opt.who", walter_who));
    }
    if !s.has("talked.walter") {
        o.push(opt("c.walter.opt.sit", walter_sit));
    }
    o.push(opt_with("c.walter.opt.cigs", "3".into(), walter_cigs));
    if s.has("walter.back") && s.get("trust.walter") >= 2 {
        o.push(opt("c.walter.opt.plan", walter_plan));
    }
    if s.has("walter.back") && s.get("trust.walter") >= 3 && !s.has("walter.invited") {
        o.push(opt("c.walter.opt.invite", walter_invite));
    }
    c.ask("c.talk.prompt", with_leave(o));
}

fn walter_in(c: &mut Ctx) {
    c.me("c.walter.me_in");
    c.say(Who::Walter, "c.walter.in");
    c.s.flag("in_on_it");
    c.s.add("trust.walter", 1);
    walter_menu(c);
}

fn walter_who(c: &mut Ctx) {
    c.me("c.walter.me_who");
    c.say(Who::Walter, "c.walter.who1");
    c.say(Who::Walter, "c.walter.who2");
    walter_menu(c);
}

fn walter_sit(c: &mut Ctx) {
    c.s.flag("talked.walter");
    c.think("c.walter.sat");
    if c.s.get("trust.walter") < 2 {
        c.s.add("trust.walter", 1);
    }
    c.spend(15);
    walter_menu(c);
}

fn walter_cigs(c: &mut Ctx) {
    if c.s.pay(3) {
        c.say(Who::Walter, "c.walter.thanks");
        c.s.add("trust.walter", 1);
    } else {
        c.think("c.broke");
    }
    walter_menu(c);
}

fn walter_plan(c: &mut Ctx) {
    c.say(Who::Walter, "c.walter.plan1");
    c.say(Who::Walter, "c.walter.plan2");
    c.s.flag("gen.known");
    walter_menu(c);
}

fn walter_invite(c: &mut Ctx) {
    c.me("c.walter.me_invite");
    c.say(Who::Walter, "c.walter.invite");
    c.s.flag("walter.invited");
    walter_menu(c);
}

// --- Victor Moran (Quarry Boys) --------------------------------------------------------

fn moran(c: &mut Ctx) {
    c.say(Who::Moran, if c.s.get("rep.quarry") >= 30 { "c.moran.hi_ok" } else { "c.moran.hi" });
    moran_menu(c);
}

fn moran_menu(c: &mut Ctx) {
    let s = &*c.s;
    let mut o = Vec::new();
    if s.has("notice") && !s.has("clue.moran") && !s.has("lenny.resolved") {
        o.push(opt("c.moran.opt.lenny", moran_lenny));
    }
    if !s.has("qb.intro") {
        o.push(opt("c.moran.opt.work", moran_work));
    }
    if s.day() >= 4 && !s.has("choate.debt") {
        o.push(opt("c.moran.opt.choate", moran_choate));
    }
    c.ask("c.talk.prompt", with_leave(o));
}

fn moran_lenny(c: &mut Ctx) {
    c.me("c.moran.me_lenny");
    if c.s.get("rep.quarry") >= 10 || c.s.pay(5) {
        c.say(Who::Moran, "c.moran.lenny");
        c.s.flag("clue.moran");
    } else {
        c.say(Who::Moran, "c.moran.lenny_no");
    }
    moran_menu(c);
}

fn moran_work(c: &mut Ctx) {
    c.say(Who::Moran, "c.moran.work");
    c.s.flag("qb.intro");
    moran_menu(c);
}

fn moran_choate(c: &mut Ctx) {
    if c.s.get("rep.quarry") >= 20 {
        c.say(Who::Moran, "c.moran.choate");
        c.s.flag("choate.debt");
    } else {
        c.say(Who::Moran, "c.moran.choate_no");
    }
    moran_menu(c);
}

// --- Lenny Kowalski (the informant) ------------------------------------------------------

fn lenny(c: &mut Ctx) {
    if c.s.has("lenny.double") {
        c.say(Who::Lenny, "c.lenny.double_hi");
    } else if c.s.has("lenny.forgiven") {
        c.say(Who::Lenny, "c.lenny.forgiven_hi");
    } else {
        c.say(Who::Lenny, "c.lenny.hi");
    }
    lenny_menu(c);
}

fn lenny_menu(c: &mut Ctx) {
    let mut o = Vec::new();
    if !c.s.has("lenny.resolved") {
        if clues(c) >= 2 {
            o.push(opt("c.lenny.opt.confront", lenny_confront));
        } else if c.s.has("act1.ambush") {
            o.push(opt("c.lenny.opt.ambush", lenny_ambush));
        }
        o.push(opt("c.lenny.opt.daughter", lenny_daughter));
    } else if c.s.has("lenny.forgiven") && !c.s.has("gen.roster") {
        o.push(opt("c.lenny.opt.roster", lenny_roster));
    }
    c.ask("c.talk.prompt", with_leave(o));
}

fn lenny_ambush(c: &mut Ctx) {
    c.me("c.lenny.me_ambush");
    c.say(Who::Lenny, "c.lenny.ambush");
    c.think("c.lenny.ambush_think");
    lenny_menu(c);
}

fn lenny_daughter(c: &mut Ctx) {
    c.say(Who::Lenny, "c.lenny.daughter");
    lenny_menu(c);
}

fn lenny_confront(c: &mut Ctx) {
    c.me("c.lenny.me_confront");
    c.say(Who::Lenny, "c.lenny.confess1");
    c.say(Who::Lenny, "c.lenny.confess2");
    c.ask(
        "c.lenny.ask",
        vec![opt("c.lenny.forgive", lenny_forgive), opt("c.lenny.double", lenny_double), opt("c.lenny.expose", lenny_expose), opt("c.lenny.report", lenny_report)],
    );
}

fn lenny_forgive(c: &mut Ctx) {
    c.me("c.lenny.me_forgive");
    c.say(Who::Lenny, "c.lenny.forgiven");
    c.s.flag("lenny.resolved");
    c.s.flag("lenny.forgiven");
    c.s.add("trust.lenny", 3);
    c.s.add("trust.walter", -1);
}

fn lenny_double(c: &mut Ctx) {
    c.me("c.lenny.me_double");
    c.say(Who::Lenny, "c.lenny.doubled");
    c.s.flag("lenny.resolved");
    c.s.flag("lenny.double");
    c.s.add("threat", -20);
}

fn lenny_expose(c: &mut Ctx) {
    c.think("c.lenny.exposed");
    c.s.flag("lenny.resolved");
    c.s.flag("lenny.gone");
    c.s.rep("quarry", 15);
    c.s.add("trust.walter", -1);
}

fn lenny_report(c: &mut Ctx) {
    c.think("c.lenny.reported");
    c.s.flag("lenny.resolved");
    c.s.flag("lenny.gone");
    c.s.add("trust.jarrell", 2);
    c.s.rep("quarry", -10);
    c.suspicion(0.05);
}

fn lenny_roster(c: &mut Ctx) {
    c.say(Who::Lenny, "c.lenny.roster");
    c.s.flag("gen.roster");
    lenny_menu(c);
}

// --- Eli Navarro (next cell) ------------------------------------------------------------

fn eli(c: &mut Ctx) {
    c.say(Who::Eli, if c.s.get("trust.eli") >= 2 { "c.eli.hi_warm" } else { "c.eli.hi" });
    eli_menu(c);
}

fn eli_topics(c: &Ctx, after_night: bool) -> Vec<Opt> {
    let s = &*c.s;
    let mut o = Vec::new();
    let back = if after_night { eli_logs_night as fn(&mut Ctx) } else { eli_logs };
    if s.has("notice") && s.day() >= 6 && !s.has("clue.eli") && !s.has("lenny.resolved") && s.get("trust.eli") >= 1 {
        o.push(opt("c.eli.opt.logs", back));
    }
    if s.get("trust.eli") >= 2 && !s.has("eli.phone") {
        o.push(opt("c.eli.opt.phone", if after_night { eli_phone_night } else { eli_phone }));
    }
    if s.has("eli.phone") && !s.has("ev.trail") && s.day() as i32 >= s.get("eli.trail_day") {
        o.push(opt("c.eli.opt.trail", if after_night { eli_trail_night } else { eli_trail }));
    }
    o
}

fn eli_menu(c: &mut Ctx) {
    let o = eli_topics(c, false);
    c.ask("c.talk.prompt", with_leave(o));
}

fn eli_logs_do(c: &mut Ctx) {
    c.say(Who::Eli, "c.eli.logs");
    c.s.flag("clue.eli");
}
fn eli_logs(c: &mut Ctx) {
    eli_logs_do(c);
    eli_menu(c);
}
fn eli_logs_night(c: &mut Ctx) {
    eli_logs_do(c);
    night::after(c);
}

fn eli_phone_do(c: &mut Ctx) {
    if c.s.item("phone") {
        c.s.add("item.phone", -1);
        c.s.flag("eli.phone");
        c.s.flag("eli.cameras");
        c.s.set("eli.trail_day", c.s.day() as i32 + 2);
        c.say(Who::Eli, "c.eli.phone_given");
    } else {
        c.say(Who::Eli, "c.eli.phone_ask");
    }
}
fn eli_phone(c: &mut Ctx) {
    eli_phone_do(c);
    eli_menu(c);
}
fn eli_phone_night(c: &mut Ctx) {
    eli_phone_do(c);
    night::after(c);
}

fn eli_trail_do(c: &mut Ctx) {
    c.say(Who::Eli, "c.eli.trail");
    c.s.flag("ev.trail");
    c.s.add("threat", 20);
}
fn eli_trail(c: &mut Ctx) {
    eli_trail_do(c);
    eli_menu(c);
}
fn eli_trail_night(c: &mut Ctx) {
    eli_trail_do(c);
    night::after(c);
}

/// Knocking on the wall at night: a few words with Eli.
pub fn eli_night(c: &mut Ctx) {
    if !c.s.has("knocked") {
        c.s.flag("knocked");
        if c.s.get("trust.eli") < 3 {
            c.s.add("trust.eli", 1);
        }
    }
    let n = (c.s.day() + c.s.get("trust.eli") as u32) % 4;
    c.say(Who::Eli, ["c.eli.night0", "c.eli.night1", "c.eli.night2", "c.eli.night3"][n as usize]);
    let mut o = eli_topics(c, true);
    if o.is_empty() {
        night::after(c);
        return;
    }
    o.push(opt("c.eli.opt.night", night::after));
    c.ask("c.talk.prompt", o);
}

// --- Officer Frank Jarrell ------------------------------------------------------------

fn jarrell(c: &mut Ctx) {
    c.say(Who::Jarrell, match c.s.get("trust.jarrell") {
        t if t >= 3 => "c.jarrell.hi_trust",
        t if t >= 1 => "c.jarrell.hi_ok",
        _ => "c.jarrell.hi",
    });
    jarrell_menu(c);
}

fn jarrell_menu(c: &mut Ctx) {
    let s = &*c.s;
    let mut o = Vec::new();
    if s.has("notice") && !s.has("jarrell.orr") {
        o.push(opt("c.jarrell.opt.orr", jarrell_orr));
    }
    if s.evidence() >= 2 && !s.has("ev.testimony") {
        o.push(opt("c.jarrell.opt.evidence", jarrell_evidence));
    }
    if escape::retrial_ready(c.s) {
        o.push(opt("c.jarrell.opt.retrial", escape::retrial));
    }
    c.ask("c.talk.prompt", with_leave(o));
}

fn jarrell_orr(c: &mut Ctx) {
    c.s.flag("jarrell.orr");
    c.me("c.jarrell.me_orr");
    c.say(Who::Jarrell, if c.s.get("trust.jarrell") >= 1 { "c.jarrell.orr_ok" } else { "c.jarrell.orr" });
    jarrell_menu(c);
}

fn jarrell_evidence(c: &mut Ctx) {
    c.me("c.jarrell.me_evidence");
    if c.s.get("trust.jarrell") >= 3 {
        c.say(Who::Jarrell, "c.jarrell.testify");
        c.s.flag("ev.testimony");
        c.s.add("threat", 10);
    } else {
        c.say(Who::Jarrell, "c.jarrell.not_yet");
        c.s.add("trust.jarrell", 1);
    }
    jarrell_menu(c);
}

// --- Officer Brandon Choate -------------------------------------------------------------

fn choate(c: &mut Ctx) {
    c.say(Who::Choate, if c.s.has("choate.blackmail") { "c.choate.hi_sour" } else { "c.choate.hi" });
    choate_menu(c);
}

fn choate_menu(c: &mut Ctx) {
    let s = &*c.s;
    let mut o = vec![opt_with("c.choate.opt.bribe", "10".into(), choate_bribe)];
    if s.has("choate.debt") && !s.has("choate.blackmail") {
        o.push(opt("c.choate.opt.blackmail", choate_blackmail));
    }
    if s.get("trust.choate") >= 1 && !s.has("gen.roster") {
        o.push(opt_with("c.choate.opt.roster", "8".into(), choate_roster));
    }
    if (s.get("trust.choate") >= 2 || s.has("choate.blackmail")) && !s.item("uniform") {
        o.push(opt_with("c.choate.opt.uniform", if s.has("choate.blackmail") { "0".into() } else { "30".into() }, choate_uniform));
    }
    c.ask("c.talk.prompt", with_leave(o));
}

fn choate_bribe(c: &mut Ctx) {
    if c.s.pay(10) {
        c.say(Who::Choate, "c.choate.bribed");
        c.s.add("trust.choate", 1);
        c.suspicion(-0.08);
    } else {
        c.think("c.broke");
    }
    choate_menu(c);
}

fn choate_blackmail(c: &mut Ctx) {
    c.me("c.choate.me_blackmail");
    c.say(Who::Choate, "c.choate.blackmailed");
    c.s.flag("choate.blackmail");
    c.s.add("trust.choate", -1);
    choate_menu(c);
}

fn choate_roster(c: &mut Ctx) {
    if c.s.pay(8) {
        c.say(Who::Choate, "c.choate.roster");
        c.s.flag("gen.roster");
    } else {
        c.think("c.broke");
    }
    choate_menu(c);
}

fn choate_uniform(c: &mut Ctx) {
    if c.s.has("choate.blackmail") || c.s.pay(30) {
        c.say(Who::Choate, "c.choate.uniform");
        c.s.add("item.uniform", 1);
        c.s.add("item.keycard", 1);
    } else {
        c.think("c.broke");
    }
    choate_menu(c);
}

// --- Jesse Pike (Red Hand) ------------------------------------------------------------

fn pike(c: &mut Ctx) {
    c.say(Who::Pike, if c.s.get("rep.red") >= 30 { "c.pike.hi_ok" } else { "c.pike.hi" });
    pike_menu(c);
}

fn pike_menu(c: &mut Ctx) {
    let s = &*c.s;
    let mut o = Vec::new();
    if s.has("job.red") {
        o.push(opt("c.pike.opt.return", pike_return));
    } else {
        o.push(opt("c.pike.opt.job", pike_job));
    }
    o.push(opt_with("c.pike.opt.pills", "5".into(), pike_pills));
    if !s.has("pike.tested") {
        o.push(opt("c.pike.opt.fight", pike_fight));
    }
    if s.has("notice") && s.get("rep.red") >= 30 && !s.has("riot.rumor") {
        o.push(opt("c.pike.opt.rumor", pike_rumor));
    }
    if escape::riot_ready(c.s) {
        o.push(opt("c.pike.opt.riot", escape::riot));
    }
    c.ask("c.talk.prompt", with_leave(o));
}

/// "Show me you can stand up": one of his men, here, now.
fn pike_fight(c: &mut Ctx) {
    c.say(Who::Pike, "c.pike.fight");
    c.cmd(Cmd::Fight { foes: 1, win: pike_won, lose: pike_lost });
}

fn pike_won(c: &mut Ctx) {
    c.s.flag("pike.tested");
    c.say(Who::Pike, "c.pike.fight.won");
    c.s.rep("red", 12);
    c.s.add("cig", 4);
}

fn pike_lost(c: &mut Ctx) {
    c.say(Who::Pike, "c.pike.fight.lost");
    c.s.rep("red", -3);
}

fn pike_job(c: &mut Ctx) {
    c.say(Who::Pike, "c.pike.job");
    c.s.flag("job.red");
    c.s.set("job.red_day", c.s.day() as i32);
    c.s.add("item.stash", 1);
    pike_menu(c);
}

fn pike_return(c: &mut Ctx) {
    if c.s.item("stash") && c.s.day() as i32 > c.s.get("job.red_day") {
        c.say(Who::Pike, "c.pike.paid");
        c.s.add("item.stash", -1);
        c.s.unflag("job.red");
        c.s.rep("red", 12);
        c.s.add("cig", 5);
    } else if c.s.item("stash") {
        c.say(Who::Pike, "c.pike.tomorrow");
    } else {
        c.say(Who::Pike, "c.pike.lost");
        c.s.unflag("job.red");
    }
    pike_menu(c);
}

fn pike_pills(c: &mut Ctx) {
    if c.s.pay(5) {
        c.s.add("item.pills", 1);
        c.say(Who::Pike, "c.pike.pills");
    } else {
        c.think("c.broke");
    }
    pike_menu(c);
}

fn pike_rumor(c: &mut Ctx) {
    c.me("c.pike.me_rumor");
    c.say(Who::Pike, "c.pike.rumor");
    c.s.flag("riot.rumor");
    pike_menu(c);
}

#[cfg(test)]
mod tests {
    use super::super::flow::run;
    use super::super::state::State;
    use super::*;

    #[test]
    fn lenny_needs_two_clues() {
        let mut s = State::new(9);
        s.flag("act1.ambush");
        s.flag("notice");
        let (_, choice, _) = run(&mut s, 0.0, lenny);
        let labels: Vec<String> = choice.expect("menu").opts.iter().map(|o| o.label.to_string()).collect();
        assert!(!labels.iter().any(|l| l.contains("c.lenny.opt.confront") || l == atlas::i18n::tr("c.lenny.opt.confront")));
        s.flag("clue.moran");
        s.flag("clue.choate");
        let (_, choice, _) = run(&mut s, 0.0, lenny);
        let first = choice.expect("menu").opts.remove(0).next;
        let (_, choice, _) = run(&mut s, 0.0, first);
        let report = choice.expect("branch").opts.remove(3).next;
        run(&mut s, 0.0, report);
        assert!(s.has("lenny.resolved") && s.has("lenny.gone"));
        assert_eq!(s.get("trust.jarrell"), 2);
    }

    #[test]
    fn every_npc_has_a_menu() {
        for n in Npc::ALL {
            let mut s = State::new(1);
            let (beats, choice, _) = run(&mut s, 0.0, n.talk());
            assert!(!beats.is_empty(), "{n:?}");
            assert!(choice.is_some(), "{n:?}");
        }
    }
}
