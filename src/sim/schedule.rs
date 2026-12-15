//! The prison timetable. A schedule is a pure function of (group, time of
//! day), so an agent that was not simulated for hours (dormant) can be
//! caught up instantly: it is wherever the timetable says.

use super::clock::hm;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duty {
    Sleep,
    RollCall,
    Meal,
    Work,
    Yard,
    /// Hall time: socialize, shower, rest (utility decides).
    Free,
    /// In the cell, awake.
    LockIn,
}

/// What an inmate of `block` should be doing at `tod`. Meals are staggered
/// (odd blocks first) because the mess hall seats half the prison.
pub fn inmate(block: u8, tod: f64) -> Duty {
    let late = if block.is_multiple_of(2) { hm(0, 30) } else { 0.0 };
    let meals = [hm(6, 30), hm(11, 30), hm(17, 30)];
    for m in meals {
        if tod >= m + late && tod < m + late + hm(0, 30) {
            return Duty::Meal;
        }
    }
    match tod {
        t if t < hm(6, 0) => Duty::Sleep,
        t if t < hm(6, 30) => Duty::RollCall,
        t if t < hm(7, 30) => Duty::LockIn, // waiting for the other meal group
        t if t < hm(11, 30) => Duty::Work,
        t if t < hm(12, 30) => Duty::LockIn,
        t if t < hm(14, 30) => Duty::Yard,
        t if t < hm(16, 30) => Duty::Work,
        t if t < hm(17, 30) => Duty::Free,
        t if t < hm(18, 30) => Duty::Free,
        t if t < hm(20, 30) => Duty::Free,
        t if t < hm(21, 0) => Duty::RollCall,
        t if t < hm(22, 0) => Duty::LockIn,
        _ => Duty::Sleep,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Day,
    Night,
}

pub fn on_shift(shift: Shift, tod: f64) -> bool {
    let day = (hm(6, 0)..hm(18, 0)).contains(&tod);
    day == (shift == Shift::Day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timetable() {
        assert_eq!(inmate(9, hm(3, 0)), Duty::Sleep);
        assert_eq!(inmate(9, hm(6, 10)), Duty::RollCall);
        assert_eq!(inmate(1, hm(6, 40)), Duty::Meal);
        assert_eq!(inmate(2, hm(6, 40)), Duty::LockIn);
        assert_eq!(inmate(2, hm(7, 10)), Duty::Meal);
        assert_eq!(inmate(9, hm(13, 0)), Duty::Yard);
        assert!(on_shift(Shift::Day, hm(12, 0)) && on_shift(Shift::Night, hm(23, 0)));
    }
}
