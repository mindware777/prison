//! How campaign content talks to the game: a content step gets the state
//! and writes lines to show, an optional choice (each option names the step
//! that runs when picked) and commands for the world (skip time, the hole,
//! an ending). Steps are plain functions, so the content is testable
//! without a window.

use std::borrow::Cow;

use atlas::i18n::{tr, trf};

use super::rules::Zone;
use super::state::{Ending, State};

pub type Step = fn(&mut Ctx);

/// Who speaks a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Me,
    Walter,
    Moran,
    Lenny,
    Eli,
    Holt,
    Pike,
    Gunderson,
    Jarrell,
    Orr,
    Choate,
    Ruiz,
    Booker,
    Whitfield,
    Megan,
    Strand,
    Guard,
}

impl Who {
    pub fn speaker(self) -> &'static str {
        tr(match self {
            Who::Me => "speaker.me",
            Who::Walter => "speaker.walter",
            Who::Moran => "speaker.moran",
            Who::Lenny => "speaker.lenny",
            Who::Eli => "speaker.eli",
            Who::Holt => "speaker.holt",
            Who::Pike => "speaker.pike",
            Who::Gunderson => "speaker.gunderson",
            Who::Jarrell => "speaker.jarrell",
            Who::Orr => "speaker.orr",
            Who::Choate => "speaker.choate",
            Who::Ruiz => "speaker.ruiz",
            Who::Booker => "speaker.booker",
            Who::Whitfield => "speaker.whitfield",
            Who::Megan => "speaker.megan",
            Who::Strand => "speaker.strand",
            Who::Guard => "speaker.guard",
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    Say(Who, Cow<'static, str>),
    /// Cal's thoughts, and narration.
    Think(Cow<'static, str>),
    /// A paper note / notice (dismissed with E).
    Note(Cow<'static, str>),
}

/// What content asks of the world.
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    /// Jump the clock forward to this absolute time.
    SkipTo(f64),
    /// Sleep until 06:00 (the morning routine runs).
    Morning,
    /// Days in the hole (skipped), contraband lost.
    Hole(u32),
    End(Ending),
    /// The guards' suspicion of Cal (+/−, 0..1 scale).
    Suspicion(f32),
    /// Walk Cal through a door into another zone.
    Go(Zone),
    /// Back in the cell, locked in (lock-in, a run called off).
    LockIn,
    /// A real fight on the spot: `foes` men come at Cal; `win` runs when
    /// they're all down, `lose` when he is.
    Fight { foes: u8, win: Step, lose: Step },
}

/// Fights compare by size (steps are functions).
impl PartialEq for Cmd {
    fn eq(&self, o: &Self) -> bool {
        use Cmd::*;
        match (self, o) {
            (SkipTo(a), SkipTo(b)) => a == b,
            (Morning, Morning) | (LockIn, LockIn) => true,
            (Hole(a), Hole(b)) => a == b,
            (End(a), End(b)) => a == b,
            (Suspicion(a), Suspicion(b)) => a == b,
            (Go(a), Go(b)) => a == b,
            (Fight { foes: a, .. }, Fight { foes: b, .. }) => a == b,
            _ => false,
        }
    }
}

pub struct Opt {
    pub label: Cow<'static, str>,
    pub next: Step,
}

pub struct Choice {
    pub prompt: Cow<'static, str>,
    pub opts: Vec<Opt>,
}

pub struct Ctx<'a> {
    pub s: &'a mut State,
    /// The guards' current suspicion (0..1), read-only.
    pub sus: f32,
    pub beats: Vec<Beat>,
    pub choice: Option<Choice>,
    pub cmds: Vec<Cmd>,
}

pub fn t(key: &str) -> &'static str {
    tr(key)
}

pub fn opt(key: &str, next: Step) -> Opt {
    Opt { label: tr(key).into(), next }
}

/// An option with a cost or detail after the label ("Buy a chisel — 10 cigs").
pub fn opt_with(key: &str, detail: String, next: Step) -> Opt {
    Opt { label: format!("{}  ({detail})", tr(key)).into(), next }
}

impl<'a> Ctx<'a> {
    pub fn new(s: &'a mut State, sus: f32) -> Self {
        Self { s, sus, beats: Vec::new(), choice: None, cmds: Vec::new() }
    }

    pub fn say(&mut self, who: Who, key: &str) {
        self.beats.push(Beat::Say(who, tr(key).into()));
    }

    pub fn me(&mut self, key: &str) {
        self.say(Who::Me, key);
    }

    pub fn think(&mut self, key: &str) {
        self.beats.push(Beat::Think(tr(key).into()));
    }

    pub fn note(&mut self, key: &str) {
        self.beats.push(Beat::Note(tr(key).into()));
    }

    /// A placeholder-filled narration line.
    pub fn thinkf(&mut self, key: &str, args: &[(&str, &dyn std::fmt::Display)]) {
        self.beats.push(Beat::Think(trf(key, args).into()));
    }

    pub fn ask(&mut self, prompt: &str, opts: Vec<Opt>) {
        self.choice = Some(Choice { prompt: tr(prompt).into(), opts });
    }

    pub fn cmd(&mut self, c: Cmd) {
        self.cmds.push(c);
    }

    pub fn suspicion(&mut self, d: f32) {
        self.cmd(Cmd::Suspicion(d));
    }

    /// Moves the clock forward `minutes` (actions that take time).
    pub fn spend(&mut self, minutes: u32) {
        let to = self.s.now + minutes as f64 * 60.0;
        self.s.now = to;
        self.cmd(Cmd::SkipTo(to));
    }
}

/// Runs a step against `s` and returns what it produced (tests).
#[cfg(test)]
pub fn run(s: &mut State, sus: f32, step: Step) -> (Vec<Beat>, Option<Choice>, Vec<Cmd>) {
    let mut c = Ctx::new(s, sus);
    step(&mut c);
    (c.beats, c.choice, c.cmds)
}

/// Text of an item (`item.chisel` → its name).
pub fn item_name(key: &str) -> &'static str {
    tr(&format!("c.{key}"))
}
