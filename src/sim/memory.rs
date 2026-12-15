//! Per-agent memory: a small fixed set of facts about other agents that
//! fade over time. Repeats reinforce a fact instead of adding a new one, so
//! the set stays small no matter how long the agent lives. A guard's
//! suspicion of someone is read from it, not stored separately.

use super::store::AgentId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactKind {
    /// Made noise / trouble (rattled bars, shouted).
    Disturbance,
    /// Ignored a warning.
    Disobeyed,
    /// Took part in a fight.
    Violence,
    /// Got on well.
    Friendly,
    /// Grudge.
    Hostile,
}

impl FactKind {
    /// Seconds for the strength to halve.
    fn half_life(self) -> f64 {
        match self {
            FactKind::Disturbance => 300.0,
            FactKind::Disobeyed => 1800.0,
            FactKind::Violence => 86_400.0,
            FactKind::Friendly | FactKind::Hostile => 3.0 * 86_400.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Fact {
    pub about: AgentId,
    pub kind: FactKind,
    pub strength: f32,
    pub at: f64,
}

impl Fact {
    pub fn new(about: AgentId, kind: FactKind, strength: f32) -> Self {
        Self { about, kind, strength, at: 0.0 }
    }

    fn now(&self, now: f64) -> f32 {
        self.strength * 0.5f64.powf((now - self.at).max(0.0) / self.kind.half_life()) as f32
    }
}

pub const CAPACITY: usize = 12;

#[derive(Clone, Debug, Default)]
pub struct Memory {
    facts: Vec<Fact>,
}

impl Memory {
    pub fn remember(&mut self, mut f: Fact, now: f64) {
        f.at = now;
        if let Some(old) = self.facts.iter_mut().find(|o| o.about == f.about && o.kind == f.kind) {
            f.strength += old.now(now);
            *old = f;
            return;
        }
        if self.facts.len() < CAPACITY {
            self.facts.push(f);
        } else if let Some(weakest) = self.facts.iter_mut().min_by(|a, b| a.now(now).total_cmp(&b.now(now)))
            && weakest.now(now) < f.strength
        {
            *weakest = f;
        }
    }

    pub fn strength(&self, about: AgentId, kind: FactKind, now: f64) -> f32 {
        self.facts.iter().find(|f| f.about == about && f.kind == kind).map_or(0.0, |f| f.now(now))
    }

    /// How much a guard distrusts `about` (0..1).
    pub fn suspicion(&self, about: AgentId, now: f64) -> f32 {
        let s = |k| self.strength(about, k, now);
        (s(FactKind::Disturbance) * 0.5 + s(FactKind::Disobeyed) + s(FactKind::Violence) * 1.5).min(1.0)
    }

    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::store::Store;

    #[test]
    fn reinforce_decay_and_evict() {
        let mut ids = Store::default();
        let a = ids.insert(());
        let mut m = Memory::default();
        m.remember(Fact::new(a, FactKind::Disturbance, 0.3), 0.0);
        m.remember(Fact::new(a, FactKind::Disturbance, 0.3), 0.0);
        assert!((m.strength(a, FactKind::Disturbance, 0.0) - 0.6).abs() < 1e-4);
        assert!((m.strength(a, FactKind::Disturbance, 300.0) - 0.3).abs() < 1e-3);
        assert!(m.suspicion(a, 0.0) > 0.29);
        for _ in 0..CAPACITY + 4 {
            let b = ids.insert(());
            m.remember(Fact::new(b, FactKind::Friendly, 0.5), 10.0);
        }
        assert_eq!(m.facts().len(), CAPACITY);
    }
}
