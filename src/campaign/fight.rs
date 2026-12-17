//! How Cal's fights end (the fighting itself is `scenes::play`; the glue in
//! `campaign` decides which of these runs).

use super::flow::{Ctx, Who};
use super::night;

/// The guards got him, and he threw the first punch: the hole.
pub fn hole(c: &mut Ctx) {
    c.say(Who::Guard, "c.fight.down");
    c.think("c.fight.hole");
    c.s.add("fights", 1);
    c.suspicion(0.2);
    night::hole(c, 1);
}

/// The guards broke it up; he didn't start it.
pub fn escorted(c: &mut Ctx) {
    c.say(Who::Guard, "c.fight.escort");
    c.s.add("fights", 1);
    c.suspicion(0.05);
}

/// Beaten unconscious: a cot in the infirmary, a couple of hours gone,
/// pockets lighter.
pub fn ko(c: &mut Ctx) {
    c.think("c.fight.ko");
    let lost = c.s.get("cig").min(3);
    c.s.add("cig", -lost);
    c.s.set("stamina", 30);
    c.s.flag("ruiz.met");
    let back = c.s.now + 7200.0;
    c.s.now = back;
    c.cmd(super::flow::Cmd::SkipTo(back));
}

/// He ran, and the guards lost him (they'll remember the face).
pub fn lost_them(c: &mut Ctx) {
    c.think("c.fight.lost");
    c.suspicion(0.15);
}

pub fn won(c: &mut Ctx) {
    c.think("c.fight.won");
    c.s.add("fights.won", 1);
}

/// Won, with an officer watching.
pub fn won_seen(c: &mut Ctx) {
    c.think("c.fight.won");
    c.say(Who::Guard, "c.fight.seen");
    c.s.add("fights.won", 1);
    c.suspicion(0.1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::flow::run;
    use crate::campaign::state::State;

    #[test]
    fn knocked_out_costs_time_and_cigarettes() {
        let mut s = State::new(3);
        s.set("cig", 5);
        let t = s.now;
        let (_, _, _) = run(&mut s, 0.0, ko);
        assert_eq!(s.get("cig"), 2);
        assert!(s.now >= t + 7000.0);
    }
}
