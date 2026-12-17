//! What Cal can do at the places he walks up to: the bunk, the laundry
//! table, the mess counter, debris spots, and the text-only facilities
//! behind doors (workshop, library, chapel, infirmary, visitation,
//! showers, kitchen, the warden's office).

use super::director;
use super::escape;
use super::flow::{Cmd, Ctx, Opt, Who, opt, opt_with, t};
use super::rules::{Facility, Period};
use crate::sim::clock::{DAY, hm};

fn leave(_: &mut Ctx) {}

fn with_leave(mut o: Vec<Opt>) -> Vec<Opt> {
    o.push(opt("c.talk.leave", leave));
    o
}

// --- The bunk -------------------------------------------------------------------

pub fn bunk(c: &mut Ctx) {
    let mut o = vec![opt("c.bunk.wait30", |c| c.spend(30))];
    let p = Period::at(c.s.tod());
    if p != Period::Night {
        let next = t(Period::at(Period::ends(c.s.tod())).key());
        o.push(Opt { label: atlas::i18n::trf("c.bunk.until", &[("period", &next)]).into(), next: bunk_until });
    }
    c.ask("c.bunk.prompt", with_leave(o));
}

fn bunk_until(c: &mut Ctx) {
    let to = c.s.day() as f64 * DAY + Period::ends(c.s.tod());
    c.s.add("stamina", 10);
    c.s.now = to;
    c.cmd(Cmd::SkipTo(to));
}

// --- Laundry ----------------------------------------------------------------------

pub fn work(c: &mut Ctx) {
    let tod = c.s.tod();
    if Period::at(tod) != Period::Work {
        c.think("c.work.not_now");
        return;
    }
    let shift = if tod < hm(12, 0) { "worked.am" } else { "worked.pm" };
    if c.s.has(shift) {
        c.think("c.work.done_already");
        return;
    }
    c.s.flag(shift);
    c.think("c.work.shift");
    c.s.add("cig", 3);
    c.s.rep("shop", 2);
    c.s.add("shifts", 1);
    if c.s.get("shifts") % 3 == 0 && c.s.get("trust.jarrell") < 2 {
        c.s.add("trust.jarrell", 1);
        c.think("c.work.noticed");
    }
    c.suspicion(-0.1);
    c.s.add("stamina", -10);
    if c.s.item("wire") || !c.s.chance(0.3) {
        c.spend(((c.s.day() as f64 * DAY + Period::ends(tod) - c.s.now) / 60.0) as u32);
    } else {
        // A length of wire off the dryer repair.
        c.s.add("item.wire", 1);
        c.think("c.work.wire");
        c.spend(((c.s.day() as f64 * DAY + Period::ends(tod) - c.s.now) / 60.0) as u32);
    }
}

/// The laundry cart: Holt's pickups, and somewhere to lose debris.
pub fn cart(c: &mut Ctx) {
    let mut o = Vec::new();
    if c.s.has("job.qb") && !c.s.item("package") {
        o.push(opt("c.cart.pickup", cart_pickup));
    }
    if c.s.get("debris") > 0 {
        o.push(opt("c.cart.debris", dump_debris));
    }
    if o.is_empty() {
        c.think("c.cart.nothing");
        return;
    }
    c.ask("c.cart.prompt", with_leave(o));
}

fn cart_pickup(c: &mut Ctx) {
    c.s.add("item.package", 1);
    c.think("c.cart.picked");
}

/// Shaking tunnel dirt out of a pant leg (yard or laundry).
pub fn dump_debris(c: &mut Ctx) {
    if c.s.get("debris") <= 0 {
        c.think("c.debris.none");
        return;
    }
    c.s.set("debris", 0);
    if c.s.chance(0.12 + c.sus * 0.3) {
        c.think("c.debris.seen");
        c.suspicion(0.12);
    } else {
        c.think("c.debris.done");
    }
}

pub fn yard_dump(c: &mut Ctx) {
    if c.s.get("debris") > 0 {
        dump_debris(c);
    } else {
        c.think("c.debris.none");
    }
}

// --- Mess hall --------------------------------------------------------------------

pub fn counter(c: &mut Ctx) {
    let p = Period::at(c.s.tod());
    let meal = matches!(p, Period::Breakfast | Period::Lunch) || (p == Period::Free && (hm(17, 0)..hm(18, 30)).contains(&c.s.tod()));
    if !meal {
        c.think("c.mess.closed");
        return;
    }
    let mut o = Vec::new();
    if !c.s.has("ate") {
        o.push(opt("c.mess.eat", eat));
    }
    if !c.s.item("spoon") && !c.s.item("chisel") {
        o.push(opt("c.mess.spoon", spoon));
    }
    if o.is_empty() {
        c.think("c.mess.full");
        return;
    }
    c.ask("c.mess.prompt", with_leave(o));
}

fn eat(c: &mut Ctx) {
    c.s.flag("ate");
    c.s.add("stamina", 25);
    c.think("c.mess.ate");
    c.spend(20);
}

fn spoon(c: &mut Ctx) {
    if c.s.chance(0.2 * (0.5 + c.sus)) {
        c.say(Who::Guard, "c.mess.spoon_caught");
        c.suspicion(0.15);
    } else {
        c.s.add("item.spoon", 1);
        c.think("c.mess.spoon_got");
    }
}

// --- Facilities ---------------------------------------------------------------------

/// Walking into a facility.
pub fn visit(c: &mut Ctx, f: Facility) {
    if !f.open(c.s.tod()) {
        c.thinkf("c.fac.closed", &[("place", &t(f.key())), ("when", &t(f.opens_key()))]);
        return;
    }
    if director::facility_event(c, f) {
        return;
    }
    match f {
        Facility::Workshop => workshop(c),
        Facility::Library => library(c),
        Facility::Chapel => chapel(c),
        Facility::Infirmary => infirmary(c),
        Facility::Visitation => visitation(c),
        Facility::Showers => showers(c),
        Facility::Kitchen => kitchen(c),
        Facility::Admin => admin(c),
    }
}

/// Going through the pockets of a man out cold.
pub fn loot(c: &mut Ctx) {
    let n = (c.s.roll() * 4.0) as i32;
    if n == 0 {
        c.think("c.loot.nothing");
    } else {
        c.s.add("cig", n);
        c.thinkf("c.loot.found", &[("n", &n)]);
    }
    if !c.s.item("shank") && c.s.chance(0.08) {
        c.s.add("item.shank", 1);
        c.think("c.loot.shank");
    }
    c.suspicion(0.03);
}

// Workshop — Earl "Hammer" Gunderson, The Shop.

fn workshop(c: &mut Ctx) {
    c.say(Who::Gunderson, if c.s.get("rep.shop") >= 20 { "c.shop.hi_ok" } else { "c.shop.hi" });
    workshop_menu(c);
}

fn buy(c: &mut Ctx, price: i32, item: &str) {
    if c.s.pay(price) {
        c.s.add(item, 1);
        c.thinkf("c.shop.bought", &[("item", &super::flow::item_name(item))]);
    } else {
        c.think("c.broke");
    }
}

fn workshop_menu(c: &mut Ctx) {
    let s = &*c.s;
    let mut o = Vec::new();
    if !s.item("chisel") {
        if s.item("spoon") {
            o.push(opt_with("c.shop.chisel_trade", "4".into(), |c| {
                if c.s.pay(4) {
                    c.s.add("item.spoon", -1);
                    c.s.add("item.chisel", 1);
                    c.say(Who::Gunderson, "c.shop.chisel_done");
                } else {
                    c.think("c.broke");
                }
                workshop_menu(c);
            }));
        } else {
            o.push(opt_with("c.shop.chisel", "10".into(), |c| {
                buy(c, 10, "item.chisel");
                workshop_menu(c);
            }));
        }
    }
    o.push(opt_with("c.shop.wire", "3".into(), |c| {
        buy(c, 3, "item.wire");
        workshop_menu(c);
    }));
    o.push(opt_with("c.shop.battery", "4".into(), |c| {
        buy(c, 4, "item.battery");
        workshop_menu(c);
    }));
    if !s.item("shank") {
        o.push(opt_with("c.shop.shank", "8".into(), |c| {
            buy(c, 8, "item.shank");
            workshop_menu(c);
        }));
    }
    if !s.item("cutters") {
        o.push(opt_with("c.shop.cutters", "12".into(), |c| {
            if c.s.get("rep.shop") >= 20 {
                buy(c, 12, "item.cutters");
            } else {
                c.say(Who::Gunderson, "c.shop.cutters_no");
            }
            workshop_menu(c);
        }));
    }
    o.push(opt("c.shop.bench", |c| {
        c.think("c.shop.bench_done");
        c.s.rep("shop", 6);
        c.s.add("cig", 3);
        c.spend(60);
    }));
    c.ask("c.talk.prompt", with_leave(o));
}

// Library.

fn library(c: &mut Ctx) {
    c.think("c.lib.enter");
    let s = &*c.s;
    let mut o = Vec::new();
    for sk in ["electrical", "plumbing", "medicine", "law"] {
        if !s.has(&format!("book.{sk}")) {
            o.push(Opt { label: format!("{} — {}", t("c.lib.borrow"), t(&format!("c.skill.{sk}"))).into(), next: book_step(sk) });
        }
    }
    if !s.has("ev.blueprints") {
        o.push(opt("c.lib.blueprints", blueprints));
    } else if !s.has("alarm.traced") && s.get("skill.electrical") >= 1 {
        o.push(opt("c.lib.schematic", schematic));
    }
    c.ask("c.lib.prompt", with_leave(o));
}

fn book_step(sk: &str) -> fn(&mut Ctx) {
    match sk {
        "electrical" => |c| borrow(c, "electrical"),
        "plumbing" => |c| borrow(c, "plumbing"),
        "medicine" => |c| borrow(c, "medicine"),
        _ => |c| borrow(c, "law"),
    }
}

fn borrow(c: &mut Ctx, sk: &str) {
    for k in ["electrical", "plumbing", "medicine", "law"] {
        c.s.unflag(&format!("book.{k}"));
    }
    c.s.flag(&format!("book.{sk}"));
    c.thinkf("c.lib.borrowed", &[("skill", &t(&format!("c.skill.{sk}")))]);
}

fn blueprints(c: &mut Ctx) {
    c.think("c.lib.bp1");
    c.think("c.lib.bp2");
    c.s.flag("drain.known");
    c.s.flag("ev.blueprints");
    c.s.add("threat", 5);
    if c.s.get("skill.electrical") >= 1 {
        c.s.flag("alarm.traced");
        c.think("c.lib.bp_alarm");
    } else {
        c.think("c.lib.bp_alarm_no");
    }
    c.spend(60);
}

fn schematic(c: &mut Ctx) {
    c.s.flag("alarm.traced");
    c.think("c.lib.bp_alarm");
    c.spend(45);
}

// Chapel — Chaplain Isaiah Booker.

fn chapel(c: &mut Ctx) {
    c.say(Who::Booker, "c.chapel.hi");
    let s = &*c.s;
    let mut o = Vec::new();
    if !s.has("prayed") {
        o.push(opt("c.chapel.sit", |c| {
            c.s.flag("prayed");
            c.s.add("stamina", 10);
            c.suspicion(-0.05);
            c.think("c.chapel.sat");
            c.spend(30);
        }));
    }
    if s.evidence() >= 3 && !s.has("warden.interest") {
        o.push(opt("c.chapel.letter", |c| {
            c.say(Who::Booker, "c.chapel.letter_done");
            c.s.flag("warden.interest");
            c.s.add("threat", 10);
        }));
    }
    o.push(opt("c.chapel.talk", |c| {
        c.say(Who::Booker, if c.s.has("notice") { "c.chapel.talk2" } else { "c.chapel.talk1" });
    }));
    c.ask("c.talk.prompt", with_leave(o));
}

// Infirmary — Nurse Hannah Ruiz.

fn infirmary(c: &mut Ctx) {
    c.s.flag("ruiz.met");
    c.say(Who::Ruiz, if c.s.get("trust.ruiz") >= 2 { "c.ruiz.hi_ok" } else { "c.ruiz.hi" });
    infirmary_menu(c);
}

fn infirmary_menu(c: &mut Ctx) {
    let s = &*c.s;
    let mut o = Vec::new();
    if !s.has("checked") {
        o.push(opt("c.ruiz.checkup", |c| {
            c.s.flag("checked");
            c.s.add("stamina", 30);
            c.s.unflag("tired");
            c.say(Who::Ruiz, "c.ruiz.checked");
            c.spend(30);
        }));
    }
    if s.get("skill.medicine") >= 1 && !s.has("helped.ruiz") {
        o.push(opt("c.ruiz.help", |c| {
            c.s.flag("helped.ruiz");
            c.s.add("trust.ruiz", 1);
            c.say(Who::Ruiz, "c.ruiz.helped");
            c.spend(60);
        }));
    }
    if !s.has("ev.records") && s.get("trust.ruiz") >= 2 && (s.has("ruiz.saw_injury") || s.get("trust.ruiz") >= 3) {
        o.push(opt("c.ruiz.records", |c| {
            c.say(Who::Ruiz, "c.ruiz.records_done");
            c.s.flag("ev.records");
            c.s.add("threat", 10);
        }));
    }
    if let Some(x) = escape::infirmary_option(s) {
        o.push(x);
    }
    c.ask("c.talk.prompt", with_leave(o));
}

// Visitation — Megan, and on day 9, Gil Strand.

fn visitation(c: &mut Ctx) {
    let due = c.s.has("megan.letter") && c.s.day() as i32 >= c.s.get("megan.visit_day");
    if !due {
        c.think("c.visit.nobody");
        return;
    }
    c.think("c.visit.megan");
    let n = c.s.get("megan.visits");
    c.s.add("megan.visits", 1);
    c.say(Who::Megan, if n == 0 { "c.megan.first" } else { "c.megan.again" });
    let mut o = Vec::new();
    if !c.s.has("ev.card") {
        o.push(opt("c.megan.opt.card", |c| {
            if c.s.has("megan.card_asked") || c.s.get("megan.visits") >= 2 {
                c.say(Who::Megan, "c.megan.card");
                c.s.flag("ev.card");
                c.s.add("threat", 10);
            } else {
                c.say(Who::Megan, "c.megan.card_later");
                c.s.flag("megan.card_asked");
            }
        }));
    }
    if !c.s.has("megan.car") {
        o.push(opt("c.megan.opt.car", |c| {
            c.say(Who::Megan, "c.megan.car");
            c.s.flag("megan.car");
        }));
    }
    o.push(opt("c.megan.opt.home", |c| c.say(Who::Megan, "c.megan.home")));
    // Next visit in a few days.
    c.s.set("megan.visit_day", c.s.day() as i32 + 3);
    c.ask("c.talk.prompt", o);
}

// Showers.

fn showers(c: &mut Ctx) {
    if c.s.has("showered") {
        c.think("c.showers.again");
        return;
    }
    c.s.flag("showered");
    c.s.add("stamina", 10);
    c.think("c.showers.done");
    c.spend(20);
}

// Kitchen — Raymond "Deacon" Holt, the Quarry Boys.

fn kitchen(c: &mut Ctx) {
    c.say(Who::Holt, if c.s.get("rep.quarry") >= 30 { "c.holt.hi_ok" } else { "c.holt.hi" });
    kitchen_menu(c);
}

fn kitchen_menu(c: &mut Ctx) {
    let s = &*c.s;
    let mut o = Vec::new();
    if s.item("package") {
        o.push(opt("c.holt.deliver", |c| {
            c.s.add("item.package", -1);
            c.s.unflag("job.qb");
            c.s.add("qb.jobs", 1);
            c.s.rep("quarry", 12);
            c.s.add("cig", 6);
            c.say(Who::Holt, "c.holt.paid");
            kitchen_menu(c);
        }));
    } else if !s.has("job.qb") {
        o.push(opt("c.holt.job", |c| {
            c.say(Who::Holt, "c.holt.job_given");
            c.s.flag("job.qb");
            kitchen_menu(c);
        }));
    }
    if s.get("qb.jobs") >= 3 && !s.has("qb.truck") {
        o.push(opt("c.holt.trucks", |c| {
            c.say(Who::Holt, "c.holt.trucks_done");
            c.s.flag("qb.truck");
            kitchen_menu(c);
        }));
    }
    if s.has("qb.truck") && !s.has("qb.cart") {
        o.push(opt_with("c.holt.cart", "20".into(), |c| {
            if c.s.pay(20) {
                c.s.flag("qb.cart");
                c.say(Who::Holt, "c.holt.cart_done");
            } else {
                c.think("c.broke");
            }
            kitchen_menu(c);
        }));
    }
    if s.get("rep.quarry") >= 60 && !s.has("qb.car") {
        o.push(opt_with("c.holt.car", "30".into(), |c| {
            if c.s.pay(30) {
                c.s.flag("qb.car");
                c.say(Who::Holt, "c.holt.car_done");
            } else {
                c.think("c.broke");
            }
            kitchen_menu(c);
        }));
    }
    if !s.item("phone") && !s.has("eli.phone") {
        o.push(opt_with("c.holt.phone", "15".into(), |c| {
            buy(c, 15, "item.phone");
            kitchen_menu(c);
        }));
    }
    if let Some(x) = escape::truck_option(s) {
        o.push(x);
    }
    c.ask("c.talk.prompt", with_leave(o));
}

// The warden's office.

fn admin(c: &mut Ctx) {
    if !c.s.has("warden.interest") {
        c.say(Who::Guard, "c.admin.no");
        c.suspicion(0.05);
        return;
    }
    c.say(Who::Whitfield, "c.admin.hi");
    if escape::retrial_ready(c.s) {
        c.ask("c.talk.prompt", with_leave(vec![opt("c.admin.lay_out", escape::retrial)]));
    } else {
        c.say(Who::Whitfield, "c.admin.more");
    }
}

#[cfg(test)]
mod tests {
    use super::super::flow::run;
    use super::super::state::State;
    use super::*;

    #[test]
    fn work_pays_and_skips_to_shift_end() {
        let mut s = State::new(2);
        s.now = 3.0 * DAY + hm(8, 0);
        run(&mut s, 0.0, work);
        assert_eq!(s.get("cig"), 9);
        assert_eq!(s.tod(), hm(11, 30));
        let (beats, _, _) = run(&mut s, 0.0, work);
        assert_eq!(beats.len(), 1);
    }

    #[test]
    fn closed_doors_say_so() {
        let mut s = State::new(2);
        s.now = 3.0 * DAY + hm(9, 0);
        let (beats, choice, _) = run(&mut s, 0.0, |c| visit(c, Facility::Library));
        assert_eq!(beats.len(), 1);
        assert!(choice.is_none());
    }

    #[test]
    fn blueprints_find_the_drain() {
        let mut s = State::new(2);
        s.now = 3.0 * DAY + hm(17, 0);
        run(&mut s, 0.0, blueprints);
        assert!(s.has("drain.known") && s.has("ev.blueprints"));
    }
}
