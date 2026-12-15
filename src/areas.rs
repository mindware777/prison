//! The places scenes 2–7 happen in besides Block 09: the mess hall, the
//! laundry and the yard south of the block. Blockout geometry (plain
//! colored boxes) — gameplay first; the sim's places use the same
//! coordinates (`sim::places::Layout::prison`).

use atlas::math::{DVec3, Mat4, Vec2, Vec3};
use atlas::render::{DrawParams, Light, MaterialDesc, MaterialId, Renderer, StaticBatch};
use atlas::warn;

use crate::geo::{Geo, flat};
use crate::level::Aabb;

/// A place to sit: hips position and facing; `stand` is where to walk to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub hips: Vec3,
    pub yaw: f32,
    pub stand: Vec3,
}

pub struct Mess {
    pub seats: Vec<Seat>,
    /// Serving counter (stand point, facing +x).
    pub counter: Vec3,
    /// Kitchen service door in the north wall (stand point).
    pub service_door: Vec3,
    pub exit: Vec3,
    pub patrol: Vec<Vec3>,
    /// The seat the player takes, and Baek's across from it.
    pub player_seat: usize,
    pub baek_seat: usize,
}

pub struct Laundry {
    /// Stand points in front of the six dryers, west to east.
    pub dryers: [Vec3; 6],
    pub cart: Vec3,
    pub baek: Vec3,
    pub exit: Vec3,
    pub patrol: Vec<Vec3>,
}

pub struct Yard {
    pub ground: f32,
    pub bench: Seat,
    /// (stand point, what to look at): watchtower, razor wire, utility
    /// building.
    pub views: [(Vec3, Vec3); 3],
    pub start: Vec3,
    pub exit: Vec3,
    pub patrol: Vec<Vec3>,
}

pub struct Areas {
    pub batch: StaticBatch,
    pub colliders: Vec<Aabb>,
    pub lights: Vec<Light>,
    pub mess: Mess,
    pub laundry: Laundry,
    pub yard: Yard,
}

struct Mats {
    floor: MaterialId,
    wall: MaterialId,
    steel: MaterialId,
    wood: MaterialId,
    white: MaterialId,
    dark: MaterialId,
    lamp: MaterialId,
    concrete: MaterialId,
    sign: MaterialId,
}

struct Builder {
    geos: Vec<(MaterialId, Geo)>,
    colliders: Vec<Aabb>,
}

impl Builder {
    fn geo(&mut self, m: MaterialId) -> &mut Geo {
        if let Some(i) = self.geos.iter().position(|(mm, _)| *mm == m) {
            return &mut self.geos[i].1;
        }
        self.geos.push((m, Geo::default()));
        &mut self.geos.last_mut().expect("geo").1
    }

    fn solid(&mut self, m: MaterialId, min: Vec3, max: Vec3) {
        self.geo(m).solid(min, max, 2.0, &flat);
    }

    fn block(&mut self, min: Vec3, max: Vec3, low: bool) {
        self.colliders.push(Aabb { min: Vec2::new(min.x, min.z), max: Vec2::new(max.x, max.z), low });
    }

    /// Room shell: floor, ceiling, four walls with door gaps
    /// `(side, from, to)` (side 0 west, 1 east, 2 south, 3 north).
    fn room(&mut self, m: &Mats, min: Vec3, max: Vec3, gaps: &[(u8, f32, f32)]) {
        let t = 0.25;
        self.geo(m.floor).cuboid(Vec3::new(min.x, min.y - 0.1, min.z), Vec3::new(max.x, min.y, max.z), 3.0, 8, &flat);
        self.geo(m.concrete).cuboid(Vec3::new(min.x, max.y, min.z), Vec3::new(max.x, max.y + 0.1, max.z), 3.0, 4, &flat);
        for side in 0..4u8 {
            let (a0, a1) = if side < 2 { (min.z, max.z) } else { (min.x, max.x) };
            let mut cuts: Vec<(f32, f32)> = gaps.iter().filter(|g| g.0 == side).map(|g| (g.1, g.2)).collect();
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut segs = Vec::new();
            let mut at = a0;
            for (c0, c1) in cuts {
                segs.push((at, c0));
                at = c1;
            }
            segs.push((at, a1));
            for (s0, s1) in segs {
                if s1 - s0 < 0.01 {
                    continue;
                }
                let (lo, hi) = match side {
                    0 => (Vec3::new(min.x - t, min.y, s0), Vec3::new(min.x, max.y, s1)),
                    1 => (Vec3::new(max.x, min.y, s0), Vec3::new(max.x + t, max.y, s1)),
                    2 => (Vec3::new(s0, min.y, min.z - t), Vec3::new(s1, max.y, min.z)),
                    _ => (Vec3::new(s0, min.y, max.z), Vec3::new(s1, max.y, max.z + t)),
                };
                self.solid(m.wall, lo, hi);
                self.block(lo, hi, false);
            }
            // Lintels over the gaps.
            for g in gaps.iter().filter(|g| g.0 == side) {
                let (lo, hi) = match side {
                    0 => (Vec3::new(min.x - t, min.y + 2.4, g.1), Vec3::new(min.x, max.y, g.2)),
                    1 => (Vec3::new(max.x, min.y + 2.4, g.1), Vec3::new(max.x + t, max.y, g.2)),
                    2 => (Vec3::new(g.1, min.y + 2.4, min.z - t), Vec3::new(g.2, max.y, min.z)),
                    _ => (Vec3::new(g.1, min.y + 2.4, max.z), Vec3::new(g.2, max.y, max.z + t)),
                };
                self.solid(m.wall, lo, hi);
            }
        }
    }
}

fn mat(r: &mut Renderer, color: [f32; 4], unlit: bool) -> MaterialId {
    r.create_material(&MaterialDesc { color, texture: None, unlit }).expect("material")
}

pub fn build(r: &mut Renderer) -> Areas {
    let m = Mats {
        floor: mat(r, [0.42, 0.42, 0.4, 1.0], false),
        wall: mat(r, [0.72, 0.76, 0.7, 1.0], false),
        steel: mat(r, [0.55, 0.58, 0.6, 1.0], false),
        wood: mat(r, [0.45, 0.33, 0.22, 1.0], false),
        white: mat(r, [0.86, 0.86, 0.84, 1.0], false),
        dark: mat(r, [0.04, 0.04, 0.05, 1.0], false),
        lamp: mat(r, [5.0, 5.2, 5.4, 1.0], true),
        concrete: mat(r, [0.6, 0.6, 0.58, 1.0], false),
        sign: mat(r, [0.8, 0.62, 0.1, 1.0], false),
    };
    let mut b = Builder { geos: Vec::new(), colliders: Vec::new() };
    let mut lights = Vec::new();
    let lamp = |b: &mut Builder, lights: &mut Vec<Light>, p: Vec3, power: f32, radius: f32| {
        b.solid(m.lamp, p + Vec3::new(-0.5, -0.06, -0.15), p + Vec3::new(0.5, 0.0, 0.15));
        lights.push(Light { position: DVec3::from_vec3(p - Vec3::new(0.0, 0.3, 0.0)), color: Vec3::new(1.0, 0.96, 0.9) * power, radius, spot: None });
    };

    // --- Mess hall: x 22..50, z -2..16, 4 m high. Door west, service door north.
    let (x0, x1, z0, z1) = (22.0, 50.0, -2.0, 16.0);
    b.room(&m, Vec3::new(x0, 0.0, z0), Vec3::new(x1, 4.0, z1), &[(0, 4.0, 8.0), (3, 43.0, 44.4)]);
    b.solid(m.dark, Vec3::new(43.0, 0.0, z1 + 0.05), Vec3::new(44.4, 2.4, z1 + 0.25));
    let mut seats = Vec::new();
    for tx in [27.0, 33.0, 39.0] {
        for tz in [1.5f32, 7.0, 12.5] {
            b.solid(m.steel, Vec3::new(tx - 1.5, 0.72, tz - 0.4), Vec3::new(tx + 1.5, 0.78, tz + 0.4));
            b.solid(m.steel, Vec3::new(tx - 0.06, 0.0, tz - 0.06), Vec3::new(tx + 0.06, 0.72, tz + 0.06));
            b.block(Vec3::new(tx - 1.5, 0.0, tz - 0.4), Vec3::new(tx + 1.5, 0.0, tz + 0.4), true);
            for side in [-1.0f32, 1.0] {
                let bz = tz + side * 0.72;
                b.solid(m.wood, Vec3::new(tx - 1.5, 0.42, bz - 0.15), Vec3::new(tx + 1.5, 0.47, bz + 0.15));
                for off in [-1.0f32, 0.0, 1.0] {
                    // Facing the table: south side looks +z (yaw 0), north side −z.
                    let yaw = if side < 0.0 { 0.0 } else { std::f32::consts::PI };
                    let hips = Vec3::new(tx + off, 0.52, tz + side * 0.66);
                    seats.push(Seat { hips, yaw, stand: Vec3::new(tx + off, 0.0, tz + side * 1.35) });
                }
            }
        }
    }
    // Counter with trays.
    b.solid(m.steel, Vec3::new(45.6, 0.0, 1.0), Vec3::new(46.6, 0.95, 13.0));
    b.block(Vec3::new(45.6, 0.0, 1.0), Vec3::new(46.6, 0.0, 13.0), true);
    for i in 0..6 {
        let z = 2.0 + i as f32 * 1.8;
        b.solid(m.white, Vec3::new(45.75, 0.95, z), Vec3::new(46.45, 1.0, z + 0.9));
    }
    for (x, z) in [(27.0, 4.2), (39.0, 4.2), (27.0, 9.8), (39.0, 9.8), (45.0, 7.0), (33.0, 7.0)] {
        lamp(&mut b, &mut lights, Vec3::new(x, 3.95, z), 16.0, 12.0);
    }
    // Player at the middle table's south side, Baek across.
    let player_seat = seats.iter().position(|s| (s.hips.x - 39.0).abs() < 0.1 && (s.hips.z - (7.0 - 0.66)).abs() < 0.1).expect("seat");
    let baek_seat = seats.iter().position(|s| (s.hips.x - 39.0).abs() < 0.1 && (s.hips.z - (7.0 + 0.66)).abs() < 0.1).expect("seat");
    let mess = Mess {
        seats,
        counter: Vec3::new(44.9, 0.0, 7.0),
        service_door: Vec3::new(43.7, 0.0, 15.2),
        exit: Vec3::new(22.6, 0.0, 6.0),
        patrol: vec![Vec3::new(24.5, 0.0, 4.25), Vec3::new(43.5, 0.0, 4.25), Vec3::new(43.5, 0.0, 9.75), Vec3::new(24.5, 0.0, 9.75)],
        player_seat,
        baek_seat,
    };

    // --- Laundry: x 22..38, z 20..34. Door in the south wall.
    let (lx0, lx1, lz0, lz1) = (22.0, 38.0, 20.0, 34.0);
    b.room(&m, Vec3::new(lx0, 0.0, lz0), Vec3::new(lx1, 3.6, lz1), &[(2, 28.0, 31.0)]);
    let mut dryers = [Vec3::ZERO; 6];
    for (i, d) in dryers.iter_mut().enumerate() {
        let x = 24.0 + i as f32 * 2.2;
        b.solid(m.white, Vec3::new(x - 0.45, 0.0, lz1 - 0.9), Vec3::new(x + 0.45, 1.1, lz1));
        b.solid(m.dark, Vec3::new(x - 0.25, 0.35, lz1 - 0.92), Vec3::new(x + 0.25, 0.85, lz1 - 0.9));
        // Number plate.
        b.solid(m.sign, Vec3::new(x - 0.12, 0.95, lz1 - 0.92), Vec3::new(x + 0.12, 1.05, lz1 - 0.9));
        b.block(Vec3::new(x - 0.45, 0.0, lz1 - 0.9), Vec3::new(x + 0.45, 0.0, lz1), true);
        *d = Vec3::new(x, 0.0, lz1 - 1.55);
    }
    for i in 0..5 {
        let z = 22.0 + i as f32 * 2.2;
        b.solid(m.white, Vec3::new(lx1 - 0.9, 0.0, z - 0.45), Vec3::new(lx1, 1.0, z + 0.45));
        b.block(Vec3::new(lx1 - 0.9, 0.0, z - 0.45), Vec3::new(lx1, 0.0, z + 0.45), true);
    }
    for tx in [27.0, 33.0] {
        b.solid(m.steel, Vec3::new(tx - 1.5, 0.85, 25.6), Vec3::new(tx + 1.5, 0.9, 26.4));
        b.solid(m.steel, Vec3::new(tx - 1.4, 0.0, 25.7), Vec3::new(tx + 1.4, 0.85, 26.3));
        b.block(Vec3::new(tx - 1.5, 0.0, 25.6), Vec3::new(tx + 1.5, 0.0, 26.4), true);
        // Folded laundry.
        b.solid(m.white, Vec3::new(tx - 0.8, 0.9, 25.8), Vec3::new(tx - 0.2, 1.05, 26.2));
    }
    for (x, z) in [(24.0, 22.6), (35.0, 22.6)] {
        b.solid(m.steel, Vec3::new(x - 0.6, 0.15, z - 0.4), Vec3::new(x + 0.6, 0.9, z + 0.4));
        b.solid(m.white, Vec3::new(x - 0.55, 0.9, z - 0.35), Vec3::new(x + 0.55, 1.0, z + 0.35));
        b.block(Vec3::new(x - 0.6, 0.0, z - 0.4), Vec3::new(x + 0.6, 0.0, z + 0.4), true);
    }
    for (x, z) in [(26.0, 27.0), (33.0, 27.0), (30.0, 31.5)] {
        lamp(&mut b, &mut lights, Vec3::new(x, 3.55, z), 12.0, 10.0);
    }
    let laundry = Laundry {
        dryers,
        cart: Vec3::new(24.0, 0.0, 23.6),
        baek: Vec3::new(33.0, 0.0, 25.0),
        exit: Vec3::new(29.5, 0.0, 20.3),
        patrol: vec![Vec3::new(24.0, 0.0, 30.0), Vec3::new(36.0, 0.0, 30.0), Vec3::new(36.0, 0.0, 28.0), Vec3::new(30.0, 0.0, 23.4), Vec3::new(24.0, 0.0, 28.0)],
    };

    // --- Yard props (ground and fence are part of the level's yard).
    let gy = -0.2;
    // Bench for Baek, pull-up bars.
    b.solid(m.wood, Vec3::new(3.5, gy + 0.42, -9.4), Vec3::new(6.5, gy + 0.47, -8.9));
    b.block(Vec3::new(3.5, 0.0, -9.4), Vec3::new(6.5, 0.0, -8.9), true);
    for x in [-9.0f32, -7.0] {
        b.solid(m.steel, Vec3::new(x - 0.05, gy, -12.05), Vec3::new(x + 0.05, gy + 2.3, -11.95));
    }
    b.solid(m.steel, Vec3::new(-9.0, gy + 2.25, -12.03), Vec3::new(-7.0, gy + 2.3, -11.97));
    // Utility building beyond the fence, with a generator and a yellow door.
    b.solid(m.concrete, Vec3::new(34.0, gy, -38.0), Vec3::new(42.0, gy + 4.0, -32.0));
    b.solid(m.sign, Vec3::new(36.5, gy, -32.05), Vec3::new(37.7, gy + 2.2, -31.95));
    b.solid(m.steel, Vec3::new(42.2, gy, -35.0), Vec3::new(44.0, gy + 1.5, -33.4));
    // Keep everyone inside the yard: fence line, sides.
    b.block(Vec3::new(-40.0, 0.0, -22.2), Vec3::new(40.0, 0.0, -21.8), false);
    b.block(Vec3::new(-32.2, 0.0, -22.0), Vec3::new(-31.8, 0.0, -4.0), false);
    b.block(Vec3::new(31.8, 0.0, -22.0), Vec3::new(32.2, 0.0, -4.0), false);
    b.block(Vec3::new(-32.0, 0.0, -4.45), Vec3::new(32.0, 0.0, -4.2), false);
    let yard = Yard {
        ground: gy,
        bench: Seat { hips: Vec3::new(5.0, gy + 0.52, -9.15), yaw: std::f32::consts::PI, stand: Vec3::new(5.0, gy, -10.0) },
        views: [
            (Vec3::new(-11.0, gy, -19.5), Vec3::new(-14.0, 7.0, -33.0)),
            (Vec3::new(8.0, gy, -20.8), Vec3::new(8.0, 3.2, -22.0)),
            (Vec3::new(26.0, gy, -20.6), Vec3::new(38.0, 2.0, -32.0)),
        ],
        start: Vec3::new(-4.0, gy, -6.5),
        exit: Vec3::new(-20.0, gy, -5.0),
        patrol: vec![Vec3::new(-20.0, gy, -8.0), Vec3::new(20.0, gy, -8.0), Vec3::new(20.0, gy, -18.0), Vec3::new(-20.0, gy, -18.0)],
    };

    let mut batch = StaticBatch::new();
    for (mat_id, geo) in &b.geos {
        if geo.is_empty() {
            continue;
        }
        match r.create_mesh(&geo.vertices, &geo.indices) {
            Ok(mesh) => batch.add_mesh(mesh, *mat_id, DVec3::ZERO, Mat4::IDENTITY, DrawParams::default()),
            Err(e) => warn!("area mesh: {e}"),
        }
    }
    r.seal_batch(&mut batch);
    Areas { batch, colliders: b.colliders, lights, mess, laundry, yard }
}
