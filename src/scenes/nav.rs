//! Walking paths around walls and furniture: an occupancy grid rasterized
//! once from the colliders (grown by the walker's radius), A* over it, and
//! string pulling so bodies walk straight wherever nothing is in the way.
//!
//! An extra `blocked` test lets a caller close more ground for one query,
//! for example the strip behind a conversation (see `Play::hush`).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use atlas::math::Vec2;

use crate::level::Aabb;

/// Grid cell (m); coarser only if the level would need more than
/// `MAX_SIDE` cells on a side.
const CELL: f32 = 0.2;
const MAX_SIDE: usize = 4096;
/// Extra clearance (m) on top of the walker's radius, so paths don't scrape
/// along furniture.
const CLEARANCE: f32 = 0.05;
/// A* searches the box around both ends grown by this much (m) ...
const SEARCH_MARGIN: f32 = 8.0;
/// ... and gives up after expanding this many cells.
const MAX_EXPANDED: usize = 60_000;
/// How far (m) to look for free ground when an end lies inside an obstacle.
const SNAP_RADIUS: f32 = 2.0;

pub struct Nav {
    origin: Vec2,
    cell: f32,
    w: usize,
    h: usize,
    blocked: Vec<bool>,
}

impl Nav {
    pub fn new(boxes: &[Aabb], radius: f32) -> Self {
        let grow = radius + CLEARANCE;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for b in boxes {
            lo = lo.min(b.min);
            hi = hi.max(b.max);
        }
        if boxes.is_empty() || ![lo.x, lo.y, hi.x, hi.y].iter().all(|v| v.is_finite()) {
            return Self { origin: Vec2::ZERO, cell: CELL, w: 0, h: 0, blocked: Vec::new() };
        }
        lo -= Vec2::splat(grow + 1.0);
        hi += Vec2::splat(grow + 1.0);
        let size = hi - lo;
        let cell = CELL.max(size.x.max(size.y) / MAX_SIDE as f32);
        let (w, h) = ((size.x / cell).ceil() as usize + 1, (size.y / cell).ceil() as usize + 1);
        let mut nav = Self { origin: lo, cell, w, h, blocked: vec![false; w * h] };
        for b in boxes {
            let (x0, y0) = nav.cell_of(b.min - Vec2::splat(grow));
            let (x1, y1) = nav.cell_of(b.max + Vec2::splat(grow));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let c = nav.center(x, y);
                    let q = Vec2::new(c.x.clamp(b.min.x, b.max.x), c.y.clamp(b.min.y, b.max.y));
                    if c.distance(q) < grow {
                        nav.blocked[y * w + x] = true;
                    }
                }
            }
        }
        nav
    }

    fn cell_of(&self, p: Vec2) -> (usize, usize) {
        let q = (p - self.origin) / self.cell;
        ((q.x.max(0.0) as usize).min(self.w.saturating_sub(1)), (q.y.max(0.0) as usize).min(self.h.saturating_sub(1)))
    }

    fn center(&self, x: usize, y: usize) -> Vec2 {
        self.origin + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * self.cell
    }

    fn inside(&self, p: Vec2) -> bool {
        let q = (p - self.origin) / self.cell;
        q.x >= 0.0 && q.y >= 0.0 && (q.x as usize) < self.w && (q.y as usize) < self.h
    }

    /// Off the grid counts as free (open ground beyond every collider).
    fn free_at(&self, p: Vec2, extra: &dyn Fn(Vec2) -> bool) -> bool {
        if extra(p) {
            return false;
        }
        if !self.inside(p) {
            return true;
        }
        let (x, y) = self.cell_of(p);
        !self.blocked[y * self.w + x]
    }

    /// Nothing blocks the straight segment `a`–`b`.
    pub fn clear(&self, a: Vec2, b: Vec2, extra: &dyn Fn(Vec2) -> bool) -> bool {
        let steps = ((b - a).length() / (self.cell * 0.5)).ceil().max(1.0) as usize;
        (0..=steps).all(|i| self.free_at(a.lerp(b, i as f32 / steps as f32), extra))
    }

    /// The nearest free point to `p` (itself if free), within `SNAP_RADIUS`.
    fn snap(&self, p: Vec2, extra: &dyn Fn(Vec2) -> bool) -> Option<Vec2> {
        if self.free_at(p, extra) {
            return Some(p);
        }
        let rings = (SNAP_RADIUS / self.cell).ceil() as i32;
        for r in 1..=rings {
            let mut best: Option<(f32, Vec2)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let q = p + Vec2::new(dx as f32, dy as f32) * self.cell;
                    if self.free_at(q, extra) {
                        let d = q.distance(p);
                        if best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, q));
                        }
                    }
                }
            }
            if let Some((_, q)) = best {
                return Some(q);
            }
        }
        None
    }

    /// Waypoints from `from` to `to` (excluding `from`). The last one is
    /// `to` itself, or the nearest free point to it when `to` is blocked.
    /// Falls back to the straight line when there is no grid, the ends
    /// can't be placed, or the search runs out.
    pub fn path(&self, from: Vec2, to: Vec2, extra: &dyn Fn(Vec2) -> bool) -> Vec<Vec2> {
        if self.w == 0 || self.clear(from, to, extra) {
            return vec![to];
        }
        let (Some(start), Some(goal)) = (self.snap(from, extra), self.snap(to, extra)) else { return vec![to] };
        if self.clear(start, goal, extra) {
            return if start == from { vec![goal] } else { vec![start, goal] };
        }
        let Some(cells) = self.search(start, goal, extra) else { return vec![to] };
        // String pulling: from each anchor, jump to the farthest visible point.
        let mut points: Vec<Vec2> = cells.into_iter().map(|(x, y)| self.center(x, y)).collect();
        points.push(goal);
        let mut out = Vec::new();
        let mut anchor = from;
        let mut i = 0;
        while i < points.len() {
            let mut j = points.len() - 1;
            while j > i && !self.clear(anchor, points[j], extra) {
                j -= 1;
            }
            anchor = points[j];
            out.push(anchor);
            i = j + 1;
        }
        out
    }

    /// A* over the cells in the box around both ends (8-connected, no
    /// corner cutting). The cells from just after `start` to `goal`.
    fn search(&self, start: Vec2, goal: Vec2, extra: &dyn Fn(Vec2) -> bool) -> Option<Vec<(usize, usize)>> {
        let (lo, hi) = (start.min(goal) - Vec2::splat(SEARCH_MARGIN), start.max(goal) + Vec2::splat(SEARCH_MARGIN));
        let ((x0, y0), (x1, y1)) = (self.cell_of(lo), self.cell_of(hi));
        let (rw, rh) = (x1 - x0 + 1, y1 - y0 + 1);
        let (s, g) = (self.cell_of(start), self.cell_of(goal));
        let local = |(x, y): (usize, usize)| (y - y0) * rw + (x - x0);
        let open = |x: usize, y: usize| !self.blocked[y * self.w + x] && !extra(self.center(x, y));
        let h = |(x, y): (usize, usize)| {
            let (dx, dy) = (x.abs_diff(g.0) as u32, y.abs_diff(g.1) as u32);
            10 * dx.max(dy) + 4 * dx.min(dy)
        };
        let mut cost = vec![u32::MAX; rw * rh];
        let mut from = vec![u32::MAX; rw * rh];
        let mut heap = BinaryHeap::new();
        cost[local(s)] = 0;
        heap.push(Reverse((h(s), 0u32, s.0, s.1)));
        let mut expanded = 0;
        while let Some(Reverse((_, c, x, y))) = heap.pop() {
            if (x, y) == g {
                let mut cells = Vec::new();
                let mut at = local(g);
                while at != local(s) {
                    cells.push((x0 + at % rw, y0 + at / rw));
                    at = from[at] as usize;
                }
                cells.reverse();
                return Some(cells);
            }
            if c > cost[local((x, y))] {
                continue;
            }
            expanded += 1;
            if expanded > MAX_EXPANDED {
                return None;
            }
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < x0 as i32 || ny < y0 as i32 || nx > x1 as i32 || ny > y1 as i32 {
                    continue;
                }
                let (nx, ny) = (nx as usize, ny as usize);
                if !open(nx, ny) {
                    continue;
                }
                let diagonal = dx != 0 && dy != 0;
                if diagonal && (!open(nx, y) || !open(x, ny)) {
                    continue;
                }
                let nc = c + if diagonal { 14 } else { 10 };
                let li = local((nx, ny));
                if nc < cost[li] {
                    cost[li] = nc;
                    from[li] = local((x, y)) as u32;
                    heap.push(Reverse((nc + h((nx, ny)), nc, nx, ny)));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(x0: f32, y0: f32, x1: f32, y1: f32) -> Aabb {
        Aabb { min: Vec2::new(x0, y0), max: Vec2::new(x1, y1), low: false }
    }

    #[test]
    fn straight_when_nothing_is_in_the_way() {
        let nav = Nav::new(&[wall(10.0, 10.0, 11.0, 11.0)], 0.28);
        assert_eq!(nav.path(Vec2::ZERO, Vec2::new(5.0, 0.0), &|_| false), vec![Vec2::new(5.0, 0.0)]);
    }

    #[test]
    fn goes_around_a_wall_without_entering_it() {
        let w = wall(-0.1, -3.0, 0.1, 3.0);
        let nav = Nav::new(&[w], 0.28);
        let (a, b) = (Vec2::new(-2.0, 0.0), Vec2::new(2.0, 0.0));
        let path = nav.path(a, b, &|_| false);
        assert!(path.len() >= 2, "{path:?}");
        assert_eq!(*path.last().unwrap(), b);
        let mut prev = a;
        for &p in &path {
            assert!(nav.clear(prev, p, &|_| false), "{prev:?} -> {p:?}");
            prev = p;
        }
    }

    #[test]
    fn extra_blocking_reroutes() {
        // Two posts put the area on the grid (off it there is no routing).
        let nav = Nav::new(&[wall(-5.0, -5.0, -4.9, -4.9), wall(15.0, 5.0, 15.1, 5.1)], 0.28);
        let (a, b) = (Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0));
        let zone = |p: Vec2| p.x > 4.0 && p.x < 6.0 && p.y.abs() < 2.0;
        let path = nav.path(a, b, &zone);
        assert!(path.len() >= 2);
        let mut prev = a;
        for &p in &path {
            assert!(nav.clear(prev, p, &zone));
            prev = p;
        }
    }

    #[test]
    fn a_blocked_goal_snaps_to_free_ground() {
        let nav = Nav::new(&[wall(4.0, -1.0, 6.0, 1.0)], 0.28);
        let path = nav.path(Vec2::ZERO, Vec2::new(5.0, 0.0), &|_| false);
        let end = *path.last().unwrap();
        assert!(nav.free_at(end, &|_| false));
        assert!(end.distance(Vec2::new(5.0, 0.0)) < 1.6);
    }
}
