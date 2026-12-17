//! What the player has done so far: choices and their consequences, carried
//! from scene to scene. Every scene can also be started on its own (N/B),
//! in which case the defaults below stand in for the scenes skipped.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessTalk {
    AskedWho,
    Ignored,
    AskedEscape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightChoice {
    BrokeUp,
    Joined,
    Snooped,
    Watched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    /// Not found yet.
    None,
    /// On the player.
    Carried,
    /// Hidden in the laundry cart.
    Hidden,
    /// Found by the guards in a search.
    Confiscated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    TalkedOut,
    Searched,
    Fled,
}

#[derive(Clone, Debug)]
pub struct Story {
    /// How much Walter trusts the player (−2..3).
    pub trust: i32,
    /// How closely the guards watch the player (0..1); the guards' memory
    /// is seeded from it at the start of each scene.
    pub suspicion: f32,
    pub mess_talk: Option<MessTalk>,
    pub fight: Option<FightChoice>,
    /// Saw the kitchen service door (route of the laundry carts).
    pub knows_service_door: bool,
    pub package: Package,
    pub stop: Option<Stop>,
    /// Viewpoints studied in the yard (tower, wire, utility building).
    pub studied: u8,
    pub in_on_it: Option<bool>,
}

impl Default for Story {
    fn default() -> Self {
        Self {
            trust: 0,
            suspicion: 0.1,
            mess_talk: None,
            fight: None,
            knows_service_door: false,
            package: Package::None,
            stop: None,
            studied: 0,
            in_on_it: None,
        }
    }
}

impl Story {
    /// State expected at the start of scene `index` (0-based) when the
    /// scenes before it were skipped: fills what is still unknown.
    pub fn assume_before(&mut self, index: usize) {
        if index > 1 && self.mess_talk.is_none() {
            self.mess_talk = Some(MessTalk::AskedWho);
            self.trust = self.trust.max(1);
        }
        if index > 2 && self.fight.is_none() {
            self.fight = Some(FightChoice::Watched);
        }
        if index > 3 && self.package == Package::None {
            self.package = Package::Carried;
        }
        if index > 4 && self.stop.is_none() {
            self.stop = Some(Stop::TalkedOut);
        }
    }

    pub fn add_trust(&mut self, d: i32) {
        self.trust = (self.trust + d).clamp(-2, 3);
    }
}
