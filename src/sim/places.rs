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
/// face each other across the hall, like Block 09 in `level`.
#[derive(Clone, Copy, Debug)]
pub struct BlockShape {
    pub cells_each_side: i32,
    pub tiers: u8,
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
    /// Eight large blocks plus Block 09 (the one the level builds).
    pub fn prison() -> Self {
        let mut blocks = vec![BlockShape { cells_each_side: 12, tiers: 3 }; 8];
        blocks.push(BlockShape { cells_each_side: 5, tiers: 2 });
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
    pub corridor: PlaceId,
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
        // Facilities north of the blocks along a corridor (z = 40).
        // Coordinates match `areas` (mess hall and laundry east of Block 09,
        // the yard south of it); the rest is off-stage.
        let corridor = add(&mut list, tr("place.corridor").into(), Kind::Corridor, None, Vec3::new(18.5, 0.0, 21.0), Vec2::new(3.4, 21.0));
        let fac = [
            ("place.mess", Kind::Mess, Vec3::new(36.0, 0.0, 7.0), Vec2::new(14.0, 9.0)),
            ("place.yard", Kind::Yard, Vec3::new(0.0, -0.2, -13.0), Vec2::new(32.0, 8.8)),
            ("place.workshop", Kind::Workshop, Vec3::new(80.0, 0.0, 10.0), Vec2::new(15.0, 10.0)),
            ("place.laundry", Kind::Laundry, Vec3::new(30.0, 0.0, 27.0), Vec2::new(8.0, 7.0)),
            ("place.showers", Kind::Showers, Vec3::new(60.0, 0.0, 32.0), Vec2::new(6.0, 5.0)),
            ("place.infirmary", Kind::Infirmary, Vec3::new(60.0, 0.0, 45.0), Vec2::new(6.0, 5.0)),
            ("place.security", Kind::Security, Vec3::new(75.0, 0.0, 45.0), Vec2::new(6.0, 5.0)),
            ("place.staff", Kind::Staff, Vec3::new(95.0, 0.0, 40.0), Vec2::new(12.0, 12.0)),
        ];
        let mut ids = Vec::new();
        for (name, kind, center, half) in fac {
            ids.push(add(&mut list, tr(name).into(), kind, None, center, half));
        }
        let mut halls = Vec::new();
        let mut cells = Vec::new();
        let n = layout.blocks.len();
        for (b, shape) in layout.blocks.iter().enumerate() {
            let block = b as u8 + 1;
            // The player's block at the origin, the others to the west.
            let ox = (b as f32 - (n - 1) as f32) * 75.0;
            let hall_x = HALL_X.max((shape.cells_each_side as f32 + 0.5) * PITCH);
            let hall = add(&mut list, trf("place.hall", &[("block", &block)]), Kind::Hall, Some(block), Vec3::new(ox, 0.0, HALL_D * 0.5), Vec2::new(hall_x, HALL_D * 0.5));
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
                let z = if north { HALL_D + CELL_D * 0.5 } else { -CELL_D * 0.5 };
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
            mess: ids[0],
            yard: ids[1],
            workshop: ids[2],
            laundry: ids[3],
            showers: ids[4],
            infirmary: ids[5],
            security: ids[6],
            staff: ids[7],
        };
        // Edges: cell — hall (door), hall — corridor, corridor — facility.
        for b in 0..places.halls.len() {
            let hall = places.halls[b];
            for i in 0..places.cells[b].len() {
                let c = places.cells[b][i];
                let d = places.dist(c, hall).max(3.0);
                places.link(c, hall, d);
            }
            let d = places.dist(hall, corridor);
            places.link(hall, corridor, d);
        }
        for id in ids {
            let d = places.dist(id, corridor);
            places.link(id, corridor, d);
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
        let cell = p.cells[0][7];
        let r = p.route(cell, p.mess);
        assert_eq!(r, vec![cell, p.halls[0], p.corridor, p.mess]);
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
