//! World events: things that happened, kept for a short while so agents
//! can perceive them when they next think. Nothing is broadcast; each
//! agent *pulls* the events newer than the last one it saw and filters by
//! what it could hear or see from where it is (its tier decides how
//! precisely). Reactions create secondary events (a witness shouts, a guard
//! radios), which is how news spreads: fight → shout → guard → radio.

use std::collections::VecDeque;

use atlas::math::Vec3;

use super::places::PlaceId;
use super::store::AgentId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// Someone rattles cell bars (minor disturbance).
    DoorRattle,
    /// A fight starts (`source` attacks `subject`).
    Fight,
    /// Someone shouts about `subject`'s event (`about`).
    Shout,
    /// A guard calls an incident in; heard by every guard on duty.
    Radio,
    /// Someone doing something they shouldn't (searching where they don't
    /// belong). Only *seen*: it needs the observer to face it.
    Suspicious,
}

impl EventKind {
    /// Perceived by sight only (field of view), not by hearing.
    pub fn sight_only(self) -> bool {
        matches!(self, EventKind::Suspicious)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub id: EventId,
    pub kind: EventKind,
    pub at: f64,
    pub place: PlaceId,
    pub pos: Vec3,
    pub source: Option<AgentId>,
    pub subject: Option<AgentId>,
    /// The event this one is about (shouts, radio calls).
    pub about: Option<EventId>,
    /// Meters it can be heard (also seen) at.
    pub range: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EventDesc {
    pub kind: EventKind,
    pub place: PlaceId,
    pub pos: Vec3,
    pub source: Option<AgentId>,
    pub subject: Option<AgentId>,
    pub about: Option<EventId>,
    pub range: f32,
}

impl EventDesc {
    pub fn new(kind: EventKind, place: PlaceId, pos: Vec3) -> Self {
        let range = match kind {
            EventKind::DoorRattle => 8.0,
            EventKind::Fight => 25.0,
            EventKind::Shout => 40.0,
            EventKind::Radio => f32::INFINITY,
            EventKind::Suspicious => 9.0,
        };
        Self { kind, place, pos, source: None, subject: None, about: None, range }
    }

    pub fn by(mut self, source: AgentId) -> Self {
        self.source = Some(source);
        self
    }

    pub fn against(mut self, subject: AgentId) -> Self {
        self.subject = Some(subject);
        self
    }

    pub fn about(mut self, e: EventId) -> Self {
        self.about = Some(e);
        self
    }
}

/// Time-ordered ring of recent events.
pub struct Events {
    buf: VecDeque<Event>,
    next: u32,
    /// Seconds events stay perceivable.
    pub keep: f64,
}

impl Default for Events {
    fn default() -> Self {
        Self { buf: VecDeque::new(), next: 1, keep: 60.0 }
    }
}

impl Events {
    pub fn emit(&mut self, d: EventDesc, now: f64) -> EventId {
        let id = EventId(self.next);
        self.next += 1;
        self.buf.push_back(Event { id, kind: d.kind, at: now, place: d.place, pos: d.pos, source: d.source, subject: d.subject, about: d.about, range: d.range });
        id
    }

    /// Ids handed out so far are `< next()`.
    pub fn next(&self) -> EventId {
        EventId(self.next)
    }

    /// Events with an id greater than `seen`, oldest first.
    pub fn after(&self, seen: EventId) -> impl Iterator<Item = &Event> {
        let start = self.buf.partition_point(|e| e.id <= seen);
        self.buf.range(start..)
    }

    pub fn get(&self, id: EventId) -> Option<&Event> {
        let i = self.buf.binary_search_by_key(&id, |e| e.id).ok()?;
        self.buf.get(i)
    }

    pub fn prune(&mut self, now: f64) {
        while self.buf.front().is_some_and(|e| now - e.at > self.keep) {
            self.buf.pop_front();
        }
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn recent(&self) -> impl Iterator<Item = &Event> {
        self.buf.iter().rev()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pull_after_and_prune() {
        let mut ev = Events::default();
        let p = PlaceId(0);
        let a = ev.emit(EventDesc::new(EventKind::DoorRattle, p, Vec3::ZERO), 0.0);
        let b = ev.emit(EventDesc::new(EventKind::Fight, p, Vec3::ZERO), 30.0);
        assert_eq!(ev.after(EventId(0)).count(), 2);
        assert_eq!(ev.after(a).map(|e| e.id).collect::<Vec<_>>(), vec![b]);
        ev.prune(70.0);
        assert!(ev.get(a).is_none() && ev.get(b).is_some());
        assert_eq!(ev.after(EventId(0)).count(), 1);
    }
}
