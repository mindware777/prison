//! Everything the campaign remembers: the clock, flags, numbers (items,
//! reputation, trust, skills, progress) and how it ended. Saved as plain
//! `key=value` lines.
//!
//! Numbers and flags are named by strings (`"rep.quarry"`, `"item.chisel"`)
//! so the content files read like the story docs; `tests` checks the names.

use std::collections::{BTreeMap, BTreeSet};

use crate::sim::clock::{DAY, hm};

/// How a playthrough ends (story/02_main_story.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// Out; Walter left behind.
    Alone,
    /// Out with Walter.
    TwoMenOut,
    /// The evidence gets out; Orr and Halvorsen go down (true ending).
    Retrial,
    /// Out through a crew war.
    Riot,
    /// The transfer van (bad ending).
    Coldwater,
    /// Long-term solitary.
    Hole,
}

impl Ending {
    pub const ALL: [Ending; 6] = [Ending::Alone, Ending::TwoMenOut, Ending::Retrial, Ending::Riot, Ending::Coldwater, Ending::Hole];

    pub fn key(self) -> &'static str {
        match self {
            Ending::Alone => "alone",
            Ending::TwoMenOut => "two",
            Ending::Retrial => "retrial",
            Ending::Riot => "riot",
            Ending::Coldwater => "coldwater",
            Ending::Hole => "hole",
        }
    }
}

/// Items that a cell toss or the hole takes away.
pub const CONTRABAND: &[&str] = &["item.chisel", "item.shank", "item.pills", "item.phone", "item.keycard", "item.uniform", "item.detector", "item.cutters", "item.package", "item.stash"];

/// The tunnel is through after this many hours of digging.
pub const DIG_GOAL: i32 = 36;
/// Days from the transfer notice to the van.
pub const TRANSFER_DAYS: u32 = 21;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// World seconds since day 0 (as `sim::clock`).
    pub now: f64,
    pub flags: BTreeSet<String>,
    pub vals: BTreeMap<String, i32>,
    pub rng: u32,
    pub ending: Option<Ending>,
}

impl State {
    /// A new campaign the morning after the prologue (day 2, 06:00).
    pub fn new(seed: u32) -> Self {
        let mut s = Self { now: 2.0 * DAY + hm(6, 0), rng: seed.max(1), ..Default::default() };
        s.set("cig", 6);
        s.set("stamina", 80);
        s.set("trust.walter", 0);
        s
    }

    // --- Flags and numbers ------------------------------------------------------

    pub fn has(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }

    pub fn flag(&mut self, flag: &str) {
        self.flags.insert(flag.to_owned());
    }

    pub fn unflag(&mut self, flag: &str) {
        self.flags.remove(flag);
    }

    pub fn get(&self, key: &str) -> i32 {
        self.vals.get(key).copied().unwrap_or(0)
    }

    pub fn set(&mut self, key: &str, v: i32) {
        let v = clamp_for(key, v);
        if v == 0 && !key.starts_with("trust.") && !key.starts_with("rep.") {
            self.vals.remove(key);
        } else {
            self.vals.insert(key.to_owned(), v);
        }
    }

    pub fn add(&mut self, key: &str, d: i32) {
        self.set(key, self.get(key) + d);
    }

    /// Reputation with one crew; its rival loses a third as much.
    pub fn rep(&mut self, crew: &str, d: i32) {
        self.add(&format!("rep.{crew}"), d);
        if d > 0
            && let Some(rival) = match crew {
                "quarry" => Some("red"),
                "red" => Some("quarry"),
                _ => None,
            }
        {
            self.add(&format!("rep.{rival}"), -(d / 3).max(1));
        }
    }

    pub fn item(&self, name: &str) -> bool {
        self.get(&format!("item.{name}")) > 0
    }

    /// Spends `n` cigarettes if there are that many.
    pub fn pay(&mut self, n: i32) -> bool {
        if self.get("cig") >= n {
            self.add("cig", -n);
            true
        } else {
            false
        }
    }

    // --- Time -------------------------------------------------------------------

    pub fn day(&self) -> u32 {
        (self.now / DAY) as u32
    }

    pub fn tod(&self) -> f64 {
        self.now.rem_euclid(DAY)
    }

    /// Day 1 is a Monday: 0 = Sunday … 6 = Saturday.
    pub fn weekday(&self) -> u32 {
        self.day() % 7
    }

    /// The next `h:m` strictly after now (today or tomorrow).
    #[cfg(test)]
    pub fn next_at(&self, h: u32, m: u32) -> f64 {
        let today = self.day() as f64 * DAY + hm(h, m);
        if today > self.now { today } else { today + DAY }
    }

    /// Day of the transfer van (0 = no notice yet).
    pub fn transfer_day(&self) -> u32 {
        self.get("transfer_day").max(0) as u32
    }

    // --- Dice -------------------------------------------------------------------

    /// 0..1, deterministic per save (xorshift).
    pub fn roll(&mut self) -> f32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// True with probability `p`.
    pub fn chance(&mut self, p: f32) -> bool {
        self.roll() < p.clamp(0.0, 1.0)
    }

    /// Takes the contraband (the hole, a cell toss); returns what was lost.
    pub fn lose_contraband(&mut self) -> Vec<&'static str> {
        let mut lost = Vec::new();
        for &k in CONTRABAND {
            if self.get(k) > 0 {
                self.set(k, 0);
                lost.push(k);
            }
        }
        lost
    }

    /// Pieces of evidence for the retrial (0..5).
    pub fn evidence(&self) -> i32 {
        ["ev.card", "ev.trail", "ev.records", "ev.blueprints", "ev.testimony"].iter().filter(|k| self.has(k)).count() as i32
    }

    // --- Save -------------------------------------------------------------------

    pub fn save(&self) -> String {
        let mut out = String::from("# prison campaign save\n");
        out += &format!("now={}\nrng={}\n", self.now, self.rng);
        if let Some(e) = self.ending {
            out += &format!("ending={}\n", e.key());
        }
        for f in &self.flags {
            out += &format!("flag={f}\n");
        }
        for (k, v) in &self.vals {
            out += &format!("val.{k}={v}\n");
        }
        out
    }

    pub fn load(text: &str) -> Option<Self> {
        let mut s = Self::default();
        let mut has_now = false;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (k, v) = line.split_once('=')?;
            match k {
                "now" => {
                    s.now = v.parse().ok()?;
                    has_now = true;
                }
                "rng" => s.rng = v.parse().ok()?,
                "ending" => s.ending = Ending::ALL.into_iter().find(|e| e.key() == v),
                "flag" => s.flag(v),
                _ => {
                    let key = k.strip_prefix("val.")?;
                    s.vals.insert(key.to_owned(), v.parse().ok()?);
                }
            }
        }
        has_now.then_some(s)
    }
}

/// Range of each kind of number.
fn clamp_for(key: &str, v: i32) -> i32 {
    match key {
        _ if key.starts_with("rep.") => v.clamp(-100, 100),
        _ if key.starts_with("trust.") => v.clamp(-3, 5),
        _ if key.starts_with("skill.") => v.clamp(0, 3),
        "stamina" | "threat" | "sus" => v.clamp(0, 100),
        "dig" => v.clamp(0, DIG_GOAL),
        _ => v.max(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_round_trip() {
        let mut s = State::new(7);
        s.flag("act1.ambush");
        s.rep("quarry", 30);
        s.add("item.chisel", 1);
        s.ending = Some(Ending::Retrial);
        let back = State::load(&s.save()).expect("load");
        assert_eq!(back, s);
    }

    #[test]
    fn rivals_lose_standing() {
        let mut s = State::new(1);
        s.rep("red", 12);
        assert_eq!(s.get("rep.red"), 12);
        assert_eq!(s.get("rep.quarry"), -4);
        s.rep("shop", 10);
        assert_eq!(s.get("rep.quarry"), -4);
    }

    #[test]
    fn clamps() {
        let mut s = State::new(1);
        s.add("trust.walter", 99);
        assert_eq!(s.get("trust.walter"), 5);
        s.add("dig", 999);
        assert_eq!(s.get("dig"), DIG_GOAL);
        s.add("cig", -50);
        assert_eq!(s.get("cig"), 0);
    }

    #[test]
    fn calendar() {
        let mut s = State::new(1);
        assert_eq!(s.day(), 2);
        assert_eq!(s.weekday(), 2); // Tuesday
        assert!((s.next_at(21, 0) - (2.0 * DAY + hm(21, 0))).abs() < 1e-6);
        s.now = 2.0 * DAY + hm(22, 0);
        assert!((s.next_at(6, 0) - (3.0 * DAY + hm(6, 0))).abs() < 1e-6);
    }

    #[test]
    fn dice_are_deterministic() {
        let (mut a, mut b) = (State::new(42), State::new(42));
        for _ in 0..100 {
            let x = a.roll();
            assert!((0.0..1.0).contains(&x));
            assert_eq!(x, b.roll());
        }
    }
}
