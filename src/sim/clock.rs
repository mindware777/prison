//! World time. `now` counts seconds from day 0, 00:00; the prison runs on
//! the time of day (schedules), the simulation on absolute seconds.

pub const DAY: f64 = 86_400.0;

/// Seconds after midnight.
pub const fn hm(h: u32, m: u32) -> f64 {
    (h * 3600 + m * 60) as f64
}

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub now: f64,
    /// World seconds per real second (1 = real time).
    pub rate: f64,
}

impl Clock {
    pub fn at(day: u32, time_of_day: f64) -> Self {
        Self { now: day as f64 * DAY + time_of_day, rate: 1.0 }
    }

    /// Advances by `dt` real seconds; returns the world seconds elapsed.
    pub fn advance(&mut self, dt: f64) -> f64 {
        let d = dt * self.rate;
        self.now += d;
        d
    }

    pub fn time_of_day(&self) -> f64 {
        self.now.rem_euclid(DAY)
    }

    pub fn day(&self) -> u32 {
        (self.now / DAY) as u32
    }

    /// `HH:MM`.
    pub fn label(&self) -> String {
        let t = self.time_of_day() as u32;
        format!("{:02}:{:02}", t / 3600, t / 60 % 60)
    }
}
