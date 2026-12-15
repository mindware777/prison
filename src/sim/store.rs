//! Generational ids and slot storage for agents. Ids stay unique for the
//! whole run, so a stale id (an agent released or transferred) never
//! aliases a newer one. (Engine candidate: generic, game-agnostic.)

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AgentId {
    index: u32,
    generation: u32,
}

impl AgentId {
    pub fn index(self) -> usize {
        self.index as usize
    }
}

struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

pub struct Store<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
    len: usize,
}

impl<T> Default for Store<T> {
    fn default() -> Self {
        Self { slots: Vec::new(), free: Vec::new(), len: 0 }
    }
}

impl<T> Store<T> {
    pub fn insert(&mut self, value: T) -> AgentId {
        self.len += 1;
        if let Some(i) = self.free.pop() {
            let s = &mut self.slots[i as usize];
            s.value = Some(value);
            return AgentId { index: i, generation: s.generation };
        }
        self.slots.push(Slot { generation: 0, value: Some(value) });
        AgentId { index: self.slots.len() as u32 - 1, generation: 0 }
    }

    pub fn remove(&mut self, id: AgentId) -> Option<T> {
        let s = self.slots.get_mut(id.index as usize)?;
        if s.generation != id.generation || s.value.is_none() {
            return None;
        }
        s.generation += 1;
        self.free.push(id.index);
        self.len -= 1;
        s.value.take()
    }

    pub fn get(&self, id: AgentId) -> Option<&T> {
        self.slots.get(id.index as usize).filter(|s| s.generation == id.generation).and_then(|s| s.value.as_ref())
    }

    pub fn get_mut(&mut self, id: AgentId) -> Option<&mut T> {
        self.slots.get_mut(id.index as usize).filter(|s| s.generation == id.generation).and_then(|s| s.value.as_mut())
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn iter(&self) -> impl Iterator<Item = (AgentId, &T)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.value.as_ref().map(|v| (AgentId { index: i as u32, generation: s.generation }, v)))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (AgentId, &mut T)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(i, s)| s.value.as_mut().map(|v| (AgentId { index: i as u32, generation: s.generation }, v)))
    }
}

#[cfg(test)]
impl AgentId {
    /// Some valid-looking id (slot 1) for tests.
    pub fn default_for_tests() -> Self {
        Self { index: 1, generation: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_ids_do_not_alias() {
        let mut s = Store::default();
        let a = s.insert("a");
        assert_eq!(s.remove(a), Some("a"));
        let b = s.insert("b");
        assert_eq!(a.index(), b.index());
        assert!(s.get(a).is_none());
        assert_eq!(s.get(b), Some(&"b"));
        assert_eq!(s.len(), 1);
    }
}
