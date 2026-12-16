//! The place graph: every room of the prison as a node, walkable
//! connections as weighted edges. Abstract (far) agents live and travel on
//! this graph; only embodied agents need the navmesh. Places also give
//! perception its coarse structure: sound and sight carry within a place
//! and into the places next to it.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use atlas::i18n::{tr, trf};
use atlas::math::{Vec2, Vec3};

use crate::level::{CELL_D, HALL_D, HALL_X, PITCH, TIER};
use crate::plan;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlaceId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cell,
    Hall,
    Corridor,
    Mess,
    Yard,
    Workshop,
    Laundry,
    Showers,
    Infirmary,
    /// Security office: where escorted inmates are taken.
    Security,
    /// Staff area outside the wall (off-shift guards).
    Staff,
}

pub struct Place {
    pub name: String,
    pub kind: Kind,
    pub block: Option<u8>,
    /// Floor center and half extents on XZ.
    pub center: Vec3,
    pub half: Vec2,
    pub links: Vec<(PlaceId, f32)>,
}

impl Place {
    pub fn contains(&self, p: Vec3) -> bool {
        (p.x - self.center.x).abs() <= self.half.x && (p.z - self.center.z).abs() <= self.half.y && (p.y - self.center.y).abs() < TIER * 0.5
    }

    /// A stable spot inside the place for an agent (from its seed).
    pub fn spot(&self, seed: u32) -> Vec3 {
        let h = seed.wrapping_mul(0x9E37_79B9) ^ (seed >> 15);
        let u = (h & 0xFFFF) as f32 / 65535.0 * 2.0 - 1.0;
        let v = (h >> 16) as f32 / 65535.0 * 2.0 - 1.0;
        Vec3::new(self.center.x + u * self.half.x * 0.8, self.center.y, self.center.z + v * self.half.y * 0.8)
    }
}

/// Size of a cell block: cells per side of the middle cell, tiers. Two rows
/// face each other across the hall, like Block 09 in `level`. `site`
/// places it on the master plan (`plan::HOUSES`); without one it goes in a
/// row to the west (benchmarks with more blocks).
#[derive(Clone, Copy, Debug)]
pub struct BlockShape {
    pub cells_each_side: i32,
    pub tiers: u8,
    pub site: Option<plan::HouseSite>,
}

impl BlockShape {
    pub fn cells(&self) -> usize {
        (self.cells_each_side as usize * 2 + 1) * 2 * self.tiers as usize
    }
}

#[derive(Clone, Debug)]
pub struct Layout {
    /// Block numbers start at 1; the last one is the player's (Block 09
    /// sits at the origin so its places match `level`).
    pub blocks: Vec<BlockShape>,
}

impl Layout {
    /// The cell houses of the master plan: eight large ones plus Block 09
    /// (the one the level builds).
    pub fn prison() -> Self {
        debug_assert!(plan::HOUSES.iter().enumerate().all(|(i, h)| h.number as usize == i + 1));
        let blocks = plan::HOUSES.iter().map(|h| BlockShape { cells_each_side: h.cells_each_side, tiers: h.tiers, site: Some(*h) }).collect();
        Self { blocks }
    }

    pub fn player_block(&self) -> u8 {
        self.blocks.len() as u8
    }
}

pub struct Places {
    list: Vec<Place>,
    /// Per block (index = block - 1): hall, cells (player's cell first in
    /// the player's block).
    pub halls: Vec<PlaceId>,
    pub cells: Vec<Vec<PlaceId>>,
    /// The south section of the main corridor (by Block 09 and the mess
    /// hall); `spine` has all its sections, south to north.
    pub corridor: PlaceId,
    pub spine: Vec<PlaceId>,
    pub mess: PlaceId,
    pub yard: PlaceId,
    pub workshop: PlaceId,
    pub laundry: PlaceId,
    pub showers: PlaceId,
    pub infirmary: PlaceId,
    pub security: PlaceId,
    pub staff: PlaceId,
}

impl Places {
    pub fn build(layout: &Layout) -> Self {
        let mut list: Vec<Place> = Vec::new();
        let add = |list: &mut Vec<Place>, name: String, kind: Kind, block: Option<u8>, center: Vec3, half: Vec2| {
            list.push(Place { name, kind, block, center, half, links: Vec::new() });
            PlaceId(list.len() as u16 - 1)
        };
        // The main corridor runs north from the yard, in sections between
        // crash gates; houses and facilities open onto it (tools/building/plan.py).
        let (sx0, sx1) = plan::SPINE_X;
        let spine: Vec<PlaceId> = plan::SPINE_SECTIONS
            .iter()
            .map(|&(z0, z1)| add(&mut list, tr("place.corridor").into(), Kind::Corridor, None, Vec3::new((sx0 + sx1) * 0.5, 0.0, (z0 + z1) * 0.5), Vec2::new((sx1 - sx0) * 0.5, (z1 - z0) * 0.5)))
            .collect();
        let corridor = spine[0];
        let site = |key: &str| {
            let &(_, x, z, hx, hz) = plan::SITES.iter().find(|s| s.0 == key).expect("plan site");
            (Vec3::new(x, 0.0, z), Vec2::new(hx, hz))
        };
        let fac = [
            ("place.mess", Kind::Mess, site("mess")),
            // The main yard is the game's (src/areas.rs).
            ("place.yard", Kind::Yard, (Vec3::new(0.0, -0.2, -13.0), Vec2::new(32.0, 8.8))),
            ("place.workshop", Kind::Workshop, site("workshop")),
            ("place.laundry", Kind::Laundry, site("laundry")),
            ("place.showers", Kind::Showers, site("showers")),
            ("place.infirmary", Kind::Infirmary, site("infirmary")),
            ("place.security", Kind::Security, site("security")),
            ("place.staff", Kind::Staff, site("staff")),
        ];
        let mut ids = Vec::new();
        for (name, kind, (center, half)) in fac {
            ids.push(add(&mut list, tr(name).into(), kind, None, center, half));
        }
        let mut halls = Vec::new();
        let mut cells = Vec::new();
        let n = layout.blocks.len();
        for (b, shape) in layout.blocks.iter().enumerate() {
            let block = b as u8 + 1;
            // On the plan, or (no site) in a row west of the player's block.
            let (ox, oz, hall_x) = match shape.site {
                Some(h) => (h.cx, h.z0, h.hall_half_x),
                None => ((b as f32 - (n - 1) as f32) * 75.0, 0.0, HALL_X.max((shape.cells_each_side as f32 + 0.5) * PITCH)),
            };
            let hall = add(&mut list, trf("place.hall", &[("block", &block)]), Kind::Hall, Some(block), Vec3::new(ox, 0.0, oz + HALL_D * 0.5), Vec2::new(hall_x, HALL_D * 0.5));
            halls.push(hall);
            let mut block_cells = Vec::new();
            // Player's cell (k = 0, ground tier, south row) first.
            let mut order = vec![(0, 0, false)];
            for t in 0..shape.tiers {
                for north in [false, true] {
                    for k in -shape.cells_each_side..=shape.cells_each_side {
                        if (k, t, north) != (0, 0, false) {
                            order.push((k, t, north));
                        }
                    }
                }
            }
            for (k, t, north) in order {
                let z = oz + if north { HALL_D + CELL_D * 0.5 } else { -CELL_D * 0.5 };
                let number = format!("{:02}", (k + shape.cells_each_side) * 2 + 1 + north as i32);
                let name = trf("place.cell", &[("block", &block), ("tier", &(t + 1)), ("number", &number)]);
                let c = add(&mut list, name, Kind::Cell, Some(block), Vec3::new(ox + k as f32 * PITCH, t as f32 * TIER, z), Vec2::new(PITCH * 0.45, CELL_D * 0.45));
                block_cells.push(c);
            }
            cells.push(block_cells);
        }
        let mut places = Self {
            list,
            halls,
            cells,
            corridor,
            spine: spine.clone(),
            mess: ids[0],
            yard: ids[1],
            workshop: ids[2],
            laundry: ids[3],
            showers: ids[4],
            infirmary: ids[5],
            security: ids[6],
            staff: ids[7],
        };
        // Edges: corridor sections in a chain, cell — hall (door), hall and
        // facility — the corridor section they open onto.
        for w in spine.windows(2) {
            let d = places.dist(w[0], w[1]);
            places.link(w[0], w[1], d);
        }
        let section = |places: &Places, p: PlaceId| {
            let z = places.get(p).center.z;
            *spine.iter().min_by(|a, b| (places.get(**a).center.z - z).abs().total_cmp(&(places.get(**b).center.z - z).abs())).expect("spine")
        };
        for b in 0..places.halls.len() {
            let hall = places.halls[b];
            for i in 0..places.cells[b].len() {
                let c = places.cells[b][i];
                let d = places.dist(c, hall).max(3.0);
                places.link(c, hall, d);
            }
            let s = if layout.blocks[b].site.is_some() { section(&places, hall) } else { corridor };
            let d = places.dist(hall, s);
            places.link(hall, s, d);
        }
        for id in ids {
            // The yard and the facilities by Block 09 open onto the south
            // section; the rest onto the nearest.
            let s = section(&places, id);
            let d = places.dist(id, s);
            places.link(id, s, d);
        }
        places
    }

    fn dist(&self, a: PlaceId, b: PlaceId) -> f32 {
        let (a, b) = (self.get(a).center, self.get(b).center);
        (a - b).length()
    }

    fn link(&mut self, a: PlaceId, b: PlaceId, d: f32) {
        self.list[a.0 as usize].links.push((b, d));
        self.list[b.0 as usize].links.push((a, d));
    }

    pub fn get(&self, id: PlaceId) -> &Place {
        &self.list[id.0 as usize]
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn adjacent(&self, a: PlaceId, b: PlaceId) -> bool {
        a == b || self.get(a).links.iter().any(|&(l, _)| l == b)
    }

    /// The place containing `p` (embodied agents, the player).
    pub fn locate(&self, p: Vec3) -> Option<PlaceId> {
        // Cells before halls: a cell is inside its hall's footprint on
        // upper tiers' walkways.
        let found = self.list.iter().position(|pl| pl.kind == Kind::Cell && pl.contains(p));
        found.or_else(|| self.list.iter().position(|pl| pl.kind != Kind::Cell && pl.contains(p))).map(|i| PlaceId(i as u16))
    }

    /// Shortest path `from` → `to`, both included.
    pub fn route(&self, from: PlaceId, to: PlaceId) -> Vec<PlaceId> {
        if from == to {
            return vec![to];
        }
        // Cells are leaves off their hall: search only the small graph of
        // halls and facilities.
        let leaf = |p: PlaceId| (self.get(p).kind == Kind::Cell).then(|| self.get(p).links[0].0);
        if let Some(hall) = leaf(from) {
            let mut r = vec![from];
            r.extend(self.route(hall, to));
            return r;
        }
        if let Some(hall) = leaf(to) {
            let mut r = self.route(from, hall);
            if r.last() != Some(&to) {
                r.push(to);
            }
            return r;
        }
        let n = self.list.len();
        let mut best = vec![f32::INFINITY; n];
        let mut prev = vec![u16::MAX; n];
        let mut heap = BinaryHeap::new();
        best[from.0 as usize] = 0.0;
        heap.push(Reverse((0u32, from.0)));
        while let Some(Reverse((d, at))) = heap.pop() {
            if at == to.0 {
                break;
            }
            let d = d as f32 / 16.0;
            if d > best[at as usize] {
                continue;
            }
            for &(next, w) in &self.list[at as usize].links {
                if self.get(next).kind == Kind::Cell {
                    continue;
                }
                let nd = d + w;
                if nd < best[next.0 as usize] {
                    best[next.0 as usize] = nd;
                    prev[next.0 as usize] = at;
                    heap.push(Reverse(((nd * 16.0) as u32, next.0)));
                }
            }
        }
        let mut path = vec![to];
        let mut at = to.0;
        while at != from.0 {
            at = prev[at as usize];
            if at == u16::MAX {
                return vec![from]; // unreachable: stay
            }
            path.push(PlaceId(at));
        }
        path.reverse();
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_through_hall_and_corridor() {
        let layout = Layout::prison();
        let p = Places::build(&layout);
        // Block 1 is at the north end: down the whole corridor.
        let north = p.cells[0][7];
        let cell = north;
        let r = p.route(cell, p.mess);
        let mut want = vec![cell, p.halls[0]];
        want.extend(p.spine[..5].iter().rev());
        want.push(p.mess);
        assert_eq!(r, want);
        // Block 8 opens onto the second section.
        let near = p.cells[7][3];
        assert_eq!(p.route(near, p.mess), vec![near, p.halls[7], p.spine[1], p.corridor, p.mess]);
        assert_eq!(p.route(p.cells[8][0], p.yard), vec![p.cells[8][0], p.halls[8], p.corridor, p.yard]);
        assert_eq!(p.route(p.mess, p.mess), vec![p.mess]);
        assert!(p.adjacent(cell, p.halls[0]) && !p.adjacent(cell, p.mess));
    }

    #[test]
    fn block_09_matches_the_level() {
        let layout = Layout::prison();
        let p = Places::build(&layout);
        let b = layout.player_block() as usize - 1;
        let mine = p.cells[b][0];
        assert_eq!(p.locate(Vec3::new(0.0, 0.0, -2.0)), Some(mine));
        assert_eq!(p.locate(Vec3::new(3.0, 0.0, 3.0)), Some(p.halls[b]));
        assert_eq!(p.cells[b].len(), layout.blocks[b].cells());
    }
}
