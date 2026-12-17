//! The prison's rules for the player: what part of the day it is, where
//! Cal has to be, which doors are open (story/01_daily_cycle.md).

use crate::sim::clock::hm;

/// Part of the day, as the player lives it (Block 9 eats at the first
/// sitting).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Night,
    MorningCount,
    Breakfast,
    Work,
    Lunch,
    Yard,
    Free,
    EveningCount,
}

impl Period {
    pub fn at(tod: f64) -> Self {
        match tod {
            t if t < hm(6, 0) => Period::Night,
            t if t < hm(6, 30) => Period::MorningCount,
            t if t < hm(7, 30) => Period::Breakfast,
            t if t < hm(11, 30) => Period::Work,
            t if t < hm(12, 30) => Period::Lunch,
            t if t < hm(14, 30) => Period::Yard,
            t if t < hm(16, 30) => Period::Work,
            t if t < hm(20, 30) => Period::Free,
            t if t < hm(21, 0) => Period::EveningCount,
            _ => Period::Night,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Period::Night => "c.period.night",
            Period::MorningCount => "c.period.count_am",
            Period::Breakfast => "c.period.breakfast",
            Period::Work => "c.period.work",
            Period::Lunch => "c.period.lunch",
            Period::Yard => "c.period.yard",
            Period::Free => "c.period.free",
            Period::EveningCount => "c.period.count_pm",
        }
    }

    /// Where Cal must be (None: anywhere open).
    pub fn required(self) -> Option<Zone> {
        match self {
            Period::MorningCount | Period::EveningCount | Period::Night => Some(Zone::Block),
            Period::Work => Some(Zone::Laundry),
            _ => None,
        }
    }

    /// When this period ends (seconds after midnight).
    pub fn ends(tod: f64) -> f64 {
        const EDGES: [f64; 9] = [hm(6, 0), hm(6, 30), hm(7, 30), hm(11, 30), hm(12, 30), hm(14, 30), hm(16, 30), hm(20, 30), hm(21, 0)];
        EDGES.iter().copied().find(|&e| e > tod).unwrap_or(hm(24, 0) + hm(6, 0))
    }
}

/// The parts of the prison, as the rules see them (one walkable world;
/// the zone is wherever Cal stands).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// Cell Block 9: the hall and the cells.
    Block,
    /// The main corridor and the mess hall.
    Main,
    /// The service corridor and the laundry.
    Laundry,
    Yard,
    /// North of the crash gate: the rest of the main corridor and the
    /// facilities off it (workshop, infirmary, chapel, library, visiting).
    Compound,
}

impl Zone {
    pub fn key(self) -> &'static str {
        match self {
            Zone::Block => "c.zone.block",
            Zone::Main => "c.zone.main",
            Zone::Laundry => "c.zone.laundry",
            Zone::Yard => "c.zone.yard",
            Zone::Compound => "c.zone.compound",
        }
    }

    /// Whether inmates may be here at `tod`.
    pub fn open(self, tod: f64) -> bool {
        let p = Period::at(tod);
        match self {
            Zone::Block => true,
            Zone::Main | Zone::Compound => !matches!(p, Period::Night | Period::MorningCount | Period::EveningCount),
            Zone::Laundry => matches!(p, Period::Work | Period::Free),
            Zone::Yard => p == Period::Yard || (p == Period::Free && tod < hm(18, 30)),
        }
    }
}

/// Rooms with something to do: walked into (the warden's office only by
/// appointment, through the control center).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facility {
    Workshop,
    Library,
    Chapel,
    Infirmary,
    Visitation,
    Showers,
    Kitchen,
    Admin,
}

impl Facility {
    pub fn key(self) -> &'static str {
        match self {
            Facility::Workshop => "c.fac.workshop",
            Facility::Library => "c.fac.library",
            Facility::Chapel => "c.fac.chapel",
            Facility::Infirmary => "c.fac.infirmary",
            Facility::Visitation => "c.fac.visitation",
            Facility::Showers => "c.fac.showers",
            Facility::Kitchen => "c.fac.kitchen",
            Facility::Admin => "c.fac.admin",
        }
    }

    pub fn open(self, tod: f64) -> bool {
        let p = Period::at(tod);
        match self {
            Facility::Workshop => matches!(p, Period::Work | Period::Free),
            Facility::Library | Facility::Chapel | Facility::Showers => p == Period::Free,
            Facility::Visitation => p == Period::Free && (hm(17, 0)..hm(19, 30)).contains(&tod),
            Facility::Infirmary => !matches!(p, Period::Night | Period::MorningCount | Period::EveningCount),
            Facility::Kitchen => matches!(p, Period::Breakfast | Period::Lunch | Period::Free | Period::Work),
            // Only by appointment (story events open it).
            Facility::Admin => matches!(p, Period::Work | Period::Free),
        }
    }

    /// Its door's bit in the open-doors mask.
    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    /// When it opens next, for the "closed" message.
    pub fn opens_key(self) -> &'static str {
        match self {
            Facility::Workshop => "c.opens.workshop",
            Facility::Library | Facility::Chapel | Facility::Showers => "c.opens.free",
            Facility::Visitation => "c.opens.visits",
            Facility::Infirmary => "c.opens.day",
            Facility::Kitchen => "c.opens.kitchen",
            Facility::Admin => "c.opens.workshop",
        }
    }
}

/// Evening rounds through the tiers (more when the guards are wary).
pub fn rounds(suspicious: bool) -> &'static [f64] {
    const NORMAL: [f64; 4] = [hm(22, 0), hm(24, 0), hm(26, 0), hm(28, 0)];
    const WARY: [f64; 7] = [hm(22, 0), hm(23, 0), hm(24, 0), hm(25, 0), hm(26, 0), hm(27, 0), hm(28, 0)];
    if suspicious { &WARY } else { &NORMAL }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods() {
        assert_eq!(Period::at(hm(5, 59)), Period::Night);
        assert_eq!(Period::at(hm(6, 45)), Period::Breakfast);
        assert_eq!(Period::at(hm(13, 0)), Period::Yard);
        assert_eq!(Period::at(hm(20, 40)), Period::EveningCount);
        assert_eq!(Period::at(hm(21, 0)), Period::Night);
        assert_eq!(Period::ends(hm(13, 0)), hm(14, 30));
        assert_eq!(Period::ends(hm(21, 30)), hm(30, 0));
    }

    #[test]
    fn doors() {
        assert!(Zone::Yard.open(hm(13, 0)));
        assert!(!Zone::Yard.open(hm(9, 0)));
        assert!(!Zone::Main.open(hm(20, 45)));
        assert!(Zone::Laundry.open(hm(8, 0)));
        assert!(Facility::Visitation.open(hm(17, 30)));
        assert!(!Facility::Visitation.open(hm(16, 45)));
    }
}
