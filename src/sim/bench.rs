//! Headless run of the simulation (`prison --sim-bench [hours] [blocks]`):
//! a day at the prison without the renderer, printing what everyone does
//! each hour and what the frames cost.

use std::time::Instant;

use super::clock::{Clock, hm};
use super::lod::Focus;
use super::places::{BlockShape, Layout};
use super::{Act, Sim};

pub fn run(args: &[String]) {
    let hours: f64 = args.first().and_then(|a| a.parse().ok()).unwrap_or(24.0);
    let blocks: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(8);
    let mut layout = Layout::prison();
    if blocks != 8 {
        layout.blocks = vec![BlockShape { cells_each_side: 12, tiers: 3, site: None }; blocks];
        layout.blocks.push(BlockShape { cells_each_side: 5, tiers: 2, site: None });
    }
    let t = Instant::now();
    let mut sim = Sim::prison(&layout, 1, Clock::at(1, hm(5, 0)));
    println!("built {} agents, {} places in {:.1} ms ({} think threads)", sim.agents.len(), sim.places.len(), t.elapsed().as_secs_f64() * 1e3, sim.threads);
    // 30 frames per second of game time, compressed: each frame advances
    // the clock by `step` world seconds.
    let step = 1.0;
    let focus = {
        let p = sim.agent(sim.player()).expect("player");
        Focus { pos: p.pos, place: Some(p.loc.place()) }
    };
    let frames = (hours * 3600.0 / step) as usize;
    let mut worst = (0f32, String::new());
    let mut sum = 0f64;
    let mut next_report = sim.clock.now;
    for _ in 0..frames {
        sim.tick(step, focus);
        if sim.stats.total_us > worst.0 {
            worst = (sim.stats.total_us, format!("{} {:?} retier {:.0} µs think {:.0} µs apply {:.0} µs", sim.clock.label(), sim.stats.thinks, sim.stats.retier_us, sim.stats.think_us, sim.stats.apply_us));
        }
        sum += sim.stats.total_us as f64;
        if sim.clock.now >= next_report {
            next_report += 3600.0;
            report(&sim);
        }
    }
    println!(
        "{frames} frames: avg {:.0} µs, worst {:.0} µs ({}); fights {}, broken up {}, rejected intents {}",
        sum / frames as f64,
        worst.0,
        worst.1,
        sim.stats.fights,
        sim.stats.separated,
        sim.stats.rejected
    );
}

fn report(sim: &Sim) {
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    let mut travelling = 0;
    for (_, a) in sim.agents.iter() {
        if a.is_inmate() {
            let mut k = format!("{:?}", a.activity.act);
            if a.activity.act == Act::Idle {
                k += if sim.places.get(a.activity.place).kind == super::places::Kind::Cell { "@cell" } else { "@hall" };
            }
            *counts.entry(k).or_default() += 1;
            travelling += matches!(a.loc, super::Loc::Travel { .. }) as usize;
        }
    }
    let on_duty = sim.agents.iter().filter(|(_, a)| a.is_guard() && a.activity.act != Act::OffDuty).count();
    let t = sim.tiers();
    println!(
        "{}  inmates {:?} (walking {travelling})  guards on duty {on_duty}  tiers F{} N{} Fa{} D{}  {:.0} µs",
        sim.clock.label(),
        counts,
        t[0],
        t[1],
        t[2],
        t[3],
        sim.stats.total_us
    );
}
