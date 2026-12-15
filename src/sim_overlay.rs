//! F3: the population simulation at a glance — a map of every agent
//! coloured by simulation tier, frame costs and the latest happenings.

use atlas::i18n::trf;
use atlas::render::Color;

use crate::hud::{ACCENT, DIM, Ui};
use crate::sim::Sim;
use crate::sim::lod::{TIERS, Tier};

const TIER_COLORS: [Color; 4] = [Color::rgba(255, 120, 60, 255), Color::rgba(250, 210, 90, 255), Color::rgba(110, 170, 255, 200), Color::rgba(110, 120, 140, 140)];
const TIER_NAMES: [&str; 4] = ["Full", "Near", "Far", "Dormant"];

pub fn draw(u: &mut Ui<'_>, sim: &Sim) {
    let f = u.fonts;
    let (w, x) = (600.0, u.dw() - 630.0);
    let mut y = 120.0;
    u.rect(x - 14.0, y - 12.0, w + 28.0, 560.0, Color::rgba(8, 10, 14, 200));
    let st = sim.stats;
    u.text(f.bold, x, y, 24.0, ACCENT, &trf("overlay.title", &[("time", &sim.clock.label()), ("day", &sim.clock.day())]));
    y += 38.0;

    // Map: every agent as a dot, coloured by tier (west = left).
    let (min_x, max_x, min_z, max_z) = (-660.0f32, 60.0f32, -8.0f32, 140.0f32);
    let (mw, mh) = (w, 140.0);
    u.rect(x, y, mw, mh, Color::rgba(255, 255, 255, 14));
    for (_, a) in sim.agents.iter() {
        let px = x + (a.pos.x - min_x) / (max_x - min_x) * mw;
        let py = y + (a.pos.z - min_z) / (max_z - min_z) * mh;
        let c = if a.pinned { Color::WHITE } else { TIER_COLORS[a.tier as usize] };
        let s = if a.tier == Tier::Full || a.pinned { 5.0 } else { 3.0 };
        u.rect(px - s * 0.5, py - s * 0.5, s, s, c);
    }
    y += mh + 14.0;

    let counts = sim.tiers();
    let mut cx = x;
    for (i, t) in TIERS.iter().enumerate() {
        u.rect(cx, y + 7.0, 12.0, 12.0, TIER_COLORS[*t as usize]);
        cx += 18.0;
        cx += u.text(f.medium, cx, y, 20.0, Color::WHITE, &format!("{} {}", TIER_NAMES[i], counts[i])) + 22.0;
    }
    y += 32.0;
    let line = |u: &mut Ui<'_>, y: &mut f32, s: &str| {
        u.text(f.regular, x, *y, 19.0, DIM, s);
        *y += 27.0;
    };
    line(u, &mut y, &trf("overlay.counts", &[("agents", &sim.agents.len()), ("places", &sim.places.len()), ("events", &sim.events.len())]));
    line(u, &mut y, &trf("overlay.thinks", &[("f", &st.thinks[0]), ("n", &st.thinks[1]), ("far", &st.thinks[2]), ("d", &st.thinks[3])]));
    line(u, &mut y, &trf("overlay.cost", &[("total", &(st.total_us as u32)), ("retier", &(st.retier_us as u32)), ("think", &(st.think_us as u32)), ("apply", &(st.apply_us as u32))]));
    line(u, &mut y, &trf("overlay.fights", &[("fights", &st.fights), ("separated", &st.separated), ("rejected", &st.rejected)]));

    // Story-pinned guards: what they're doing and what they think of you.
    let player = sim.player();
    for (_, a) in sim.agents.iter().filter(|(_, a)| a.pinned && a.is_guard()) {
        let sus = a.memory.suspicion(player, sim.clock.now);
        let txt = trf("overlay.guard", &[("name", &a.name), ("act", &format!("{:?}", a.activity.act)), ("suspicion", &((sus * 100.0) as u32))]);
        u.text(f.medium, x, y, 20.0, Color::WHITE, &txt);
        y += 30.0;
    }
    y += 6.0;
    for l in sim.log.iter().rev().take(6) {
        u.text(f.regular, x, y, 18.0, Color::rgba(200, 205, 215, 230), l);
        y += 25.0;
    }
}
