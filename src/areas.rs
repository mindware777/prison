//! The places scenes 2–7 happen in besides Block 09: the mess hall, the
//! laundry and the yard south of the block. Gameplay coordinates (seats,
//! stand points, patrols) match the sim's places
//! (`sim::places::Layout::prison`); the buildings around them come from
//! the shared kit in [`crate::arch`].

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use atlas::math::{DVec3, Vec2, Vec3};
use atlas::render::{DrawParams, Light, MaterialDesc, MaterialId, Renderer, StaticBatch};

use crate::arch::{Builder, Kit, Room, Wall, ground_shade, room_shade};
use crate::geo::flat;
use crate::level::Aabb;
use crate::plan;
use crate::props::Props;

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
    /// The seat the player takes, and Walter's across from it.
    pub player_seat: usize,
    pub walter_seat: usize,
}

pub struct Laundry {
    /// Stand points in front of the six dryers, west to east.
    pub dryers: [Vec3; 6],
    pub cart: Vec3,
    pub walter: Vec3,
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

/// Interiors (x0, x1, z0, z1, ceiling): the mess hall and the laundry.
const ROOMS: [(f32, f32, f32, f32, f32); 4] = [
    (22.0, 50.0, -2.0, 16.0, 6.0),
    (22.0, 38.0, 20.0, 34.0, 4.2),
    (15.3, 22.0, 3.7, 8.3, 3.2),
    (22.0, 38.0, 16.3, 19.7, 3.2),
];

impl Areas {
    /// Out in the yard, south of the buildings.
    pub fn outdoors(&self, p: Vec3) -> bool {
        p.z < -4.2
    }

    /// Inside one of these rooms (where the outdoor haze doesn't belong).
    pub fn indoors(&self, p: Vec3) -> bool {
        ROOMS.iter().any(|&(x0, x1, z0, z1, h)| p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1 && p.y < h)
    }
}

/// Flat colors only these rooms use (food, trays, cardboard).
struct Extra {
    food: [MaterialId; 4],
    tray: MaterialId,
    cardboard: MaterialId,
}

fn mat(r: &mut Renderer, color: [f32; 4]) -> MaterialId {
    r.create_material(&MaterialDesc { color, texture: None, unlit: false }).expect("material")
}

pub fn build(r: &mut Renderer, k: &Kit, p: &Props) -> Areas {
    let x = Extra {
        food: [mat(r, [0.72, 0.64, 0.45, 1.0]), mat(r, [0.33, 0.14, 0.06, 1.0]), mat(r, [0.2, 0.27, 0.09, 1.0]), mat(r, [0.6, 0.38, 0.12, 1.0])],
        tray: mat(r, [0.16, 0.2, 0.24, 1.0]),
        cardboard: mat(r, [0.42, 0.3, 0.17, 1.0]),
    };
    let mut b = Builder::default();
    let mess = mess_hall(&mut b, k, &x, p);
    let laundry = laundry(&mut b, k, &x, p);
    corridors(&mut b, k);
    let yard = yard(&mut b, k, p);
    let (batch, colliders, lights) = b.finish(r, DrawParams::default());
    Areas { batch, colliders, lights, mess, laundry, yard }
}

/// Steel frame around a doorway in a wall of thickness 0.3 (`side` as in
/// [`Wall`], `at` the wall's inner plane).
fn door_frame(b: &mut Builder, k: &Kit, side: u8, at: f32, a0: f32, a1: f32, top: f32) {
    let (d0, d1) = match side {
        0 | 2 => (at - 0.34, at + 0.04),
        _ => (at - 0.04, at + 0.34),
    };
    let piece = |p0: f32, p1: f32, y0: f32, y1: f32| -> (Vec3, Vec3) {
        if side < 2 { (Vec3::new(d0, y0, p0), Vec3::new(d1, y1, p1)) } else { (Vec3::new(p0, y0, d0), Vec3::new(p1, y1, d1)) }
    };
    for (lo, hi) in [piece(a0 - 0.1, a0, 0.0, top + 0.1), piece(a1, a1 + 0.1, 0.0, top + 0.1), piece(a0 - 0.1, a1 + 0.1, top, top + 0.1)] {
        b.solid(k.steel, lo, hi);
    }
}

fn mess_hall(b: &mut Builder, k: &Kit, x: &Extra, p: &Props) -> Mess {
    let (x0, x1, z0, z1, h) = (22.0, 50.0, -2.0, 16.0, 6.0);
    // Clerestory windows in the south wall, one per 4 m bay.
    let windows: Vec<(f32, f32, f32, f32)> = (0..6).map(|i| (26.0 + 4.0 * i as f32 - 1.3, 26.0 + 4.0 * i as f32 + 1.3, 3.9, 5.4)).collect();
    let band = Some((k.band, 1.4));
    b.room(&Room {
        min: Vec3::new(x0, 0.0, z0),
        max: Vec3::new(x1, h, z1),
        thickness: 0.3,
        floor: k.floor,
        ceiling: k.ceiling,
        inside: k.wall,
        outside: k.concrete,
        foot: -0.3,
        walls: [
            Wall { side: 0, openings: &[(4.0, 8.0, 0.0, 2.7)], band },
            Wall { side: 1, openings: &[], band: Some((k.tile, 2.1)) },
            Wall { side: 2, openings: &windows, band },
            Wall { side: 3, openings: &[(43.0, 44.4, 0.0, 2.4)], band },
        ],
        trim: Some(k.steel.mat),
    });
    let shade = room_shade(0.0, h, x0, x1, z0, z1);
    door_frame(b, k, 0, x0, 4.0, 8.0, 2.7);
    door_frame(b, k, 3, z1, 43.0, 44.4, 2.4);
    // Kitchen service door: steel leaf with a wired window and a push bar.
    b.solid(k.green, Vec3::new(43.0, 0.0, z1 + 0.1), Vec3::new(44.4, 2.4, z1 + 0.16));
    b.boxm(k.glass, Vec3::new(43.5, 1.45, z1 + 0.095), Vec3::new(43.9, 1.95, z1 + 0.1));
    b.pipe(k.stainless.mat, Vec3::new(43.1, 1.05, z1 + 0.04), Vec3::new(44.3, 1.05, z1 + 0.04), 0.02);
    b.solid(k.stainless, Vec3::new(43.0, 0.0, z1 + 0.09), Vec3::new(44.4, 0.3, z1 + 0.1));

    // Window frames with bars (no glass: the sun comes in).
    for &(a0, a1, y0, y1) in &windows {
        let z = z0 - 0.15;
        let m = k.steel;
        b.solid(m, Vec3::new(a0, y0, z - 0.05), Vec3::new(a1, y0 + 0.06, z + 0.05));
        b.solid(m, Vec3::new(a0, y1 - 0.06, z - 0.05), Vec3::new(a1, y1, z + 0.05));
        b.solid(m, Vec3::new(a0, (y0 + y1) * 0.5 - 0.03, z - 0.04), Vec3::new(a1, (y0 + y1) * 0.5 + 0.03, z + 0.04));
        for t in [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0] {
            let xm = a0 + (a1 - a0) * t;
            b.solid(m, Vec3::new(xm - 0.03, y0, z - 0.05), Vec3::new(xm + 0.03, y1, z + 0.05));
        }
        b.bars(m.mat, Vec3::new(a0, 0.0, z + 0.08), Vec3::new(a1, 0.0, z + 0.08), y0, y1, 0.16, 0.014);
        // Sill outside.
        b.solid(k.concrete, Vec3::new(a0 - 0.05, y0 - 0.05, z0 - 0.38), Vec3::new(a1 + 0.05, y0, z0 - 0.26));
    }
    // Pilasters between the windows, and I-beams from them to the north wall.
    for i in 0..7 {
        let px = 24.0 + 4.0 * i as f32;
        for (set, y0, y1) in [(k.band, 0.0, 1.4), (k.wall, 1.4, h)] {
            b.faces(set, Vec3::new(px - 0.25, y0, z0), Vec3::new(px + 0.25, y1, z0 + 0.3), 1 | 2 | 32, &shade);
        }
        b.block(Vec3::new(px - 0.25, 0.0, z0), Vec3::new(px + 0.25, 0.0, z0 + 0.3), false);
        let (bz0, bz1) = (z0 + 0.3, z1);
        b.solid(k.steel, Vec3::new(px - 0.04, h - 0.45, bz0), Vec3::new(px + 0.04, h - 0.03, bz1));
        b.solid(k.steel, Vec3::new(px - 0.13, h - 0.48, bz0), Vec3::new(px + 0.13, h - 0.45, bz1));
        b.solid(k.steel, Vec3::new(px - 0.13, h - 0.03, bz0), Vec3::new(px + 0.13, h, bz1));
    }
    // Supply duct along the south side, with square diffusers.
    let (dy, dz) = (5.1, 0.4);
    b.pipe_run(k.stainless.mat, k.steel.mat, &[Vec3::new(x0, dy, dz), Vec3::new(46.0, dy, dz)], 0.32, h - 0.48, 3.0);
    for dx in [26.0, 32.0, 38.0, 44.0] {
        b.solid(k.stainless, Vec3::new(dx - 0.3, 4.62, dz - 0.3), Vec3::new(dx + 0.3, 4.84, dz + 0.3));
        b.boxm(k.rubber, Vec3::new(dx - 0.24, 4.615, dz - 0.24), Vec3::new(dx + 0.24, 4.62, dz + 0.24));
    }

    // Guard catwalk along the north wall, with a door at its west end.
    let (cy, cz) = (3.2, z1 - 1.3);
    b.solid(k.grate, Vec3::new(x0, cy - 0.08, cz), Vec3::new(41.5, cy, z1));
    b.solid(k.steel, Vec3::new(x0, cy - 0.28, cz - 0.06), Vec3::new(41.5, cy, cz));
    let mut bx = x0 + 1.0;
    while bx < 41.5 {
        b.solid(k.steel, Vec3::new(bx - 0.05, cy - 0.9, z1 - 0.12), Vec3::new(bx + 0.05, cy - 0.08, z1));
        b.solid(k.steel, Vec3::new(bx - 0.04, cy - 0.22, cz), Vec3::new(bx + 0.04, cy - 0.08, z1));
        bx += 3.0;
    }
    b.railing(k.yellow.mat, Vec3::new(x0, cy, cz + 0.04), Vec3::new(41.5, cy, cz + 0.04), 1.5);
    b.railing(k.yellow.mat, Vec3::new(41.46, cy, cz + 0.04), Vec3::new(41.46, cy, z1), 1.5);
    b.solid(k.green, Vec3::new(x0 + 0.5, cy, z1 - 0.02), Vec3::new(x0 + 1.5, cy + 2.1, z1));

    // Painted signs (tools/building/materials.py).
    b.sign(k.sign("sign_discipline"), -Vec3::Z, z1, (32.0, 8.0, 6.0, 2.0), Vec2::new(32.4, 4.15), Vec2::new(39.6, 5.5), &shade);
    b.sign(k.sign("sign_mess"), Vec3::X, x0, (2.0, 8.0, 4.0, 2.0), Vec2::new(3.2, 2.82), Vec2::new(8.8, 3.62), &shade);
    b.sign(k.sign("sign_kitchen"), -Vec3::Z, z1, (44.0, 2.0, 4.0, 2.0), Vec2::new(44.45, 2.55), Vec2::new(45.6, 3.25), &shade);

    // Tables: stainless tops on a welded frame, stools on swing arms.
    let mut seats = Vec::new();
    for tx in [27.0, 33.0, 39.0] {
        for tz in [1.5f32, 7.0, 12.5] {
            // Dressed tables (trays, cups); the player's has their place bare.
            let set = if tx == 39.0 && tz == 7.0 { "table_set_player" } else { ["table_set_a", "table_set_b", "table_set_c"][(tx as usize / 6 + tz as usize) % 3] };
            let modelled = p.place(b, set, Vec3::new(tx, 0.0, tz), 0.0);
            if !modelled {
                b.solid(k.stainless, Vec3::new(tx - 1.5, 0.74, tz - 0.4), Vec3::new(tx + 1.5, 0.78, tz + 0.4));
                b.solid(k.steel, Vec3::new(tx - 1.4, 0.69, tz - 0.3), Vec3::new(tx + 1.4, 0.74, tz + 0.3));
                b.solid(k.steel, Vec3::new(tx - 1.4, 0.1, tz - 0.05), Vec3::new(tx + 1.4, 0.17, tz + 0.05));
                for lx in [-1.0f32, 1.0] {
                    b.solid(k.steel, Vec3::new(tx + lx - 0.04, 0.17, tz - 0.04), Vec3::new(tx + lx + 0.04, 0.69, tz + 0.04));
                }
                for lx in [-1.32f32, 1.32] {
                    b.solid(k.steel, Vec3::new(tx + lx - 0.08, 0.0, tz - 0.14), Vec3::new(tx + lx + 0.08, 0.1, tz + 0.14));
                }
            }
            b.block(Vec3::new(tx - 1.5, 0.0, tz - 0.4), Vec3::new(tx + 1.5, 0.0, tz + 0.4), true);
            for side in [-1.0f32, 1.0] {
                for off in [-1.0f32, 0.0, 1.0] {
                    let (sx, sz) = (tx + off, tz + side * 0.66);
                    // Stools block walking (furniture: the camera passes over).
                    b.block(Vec3::new(sx - 0.18, 0.0, sz - 0.18), Vec3::new(sx + 0.18, 0.0, sz + 0.18), true);
                    if !modelled {
                        b.solid(k.steel, Vec3::new(sx - 0.03, 0.1, tz.min(sz)), Vec3::new(sx + 0.03, 0.16, tz.max(sz)));
                        b.pipe(k.steel.mat, Vec3::new(sx, 0.13, sz), Vec3::new(sx, 0.44, sz), 0.035);
                        let g = b.geo(k.stainless.mat);
                        g.cylinder(Vec3::new(sx, 0.44, sz), Vec3::new(sx, 0.48, sz), 0.18, 20, &flat);
                        g.disk(Vec3::new(sx, 0.48, sz), Vec3::Y, 0.18, 20, &flat);
                    }
                    // Facing the table: south side looks +z (yaw 0), north side −z.
                    let yaw = if side < 0.0 { 0.0 } else { PI };
                    let hips = Vec3::new(tx + off, 0.52, tz + side * 0.66);
                    seats.push(Seat { hips, yaw, stand: Vec3::new(tx + off, 0.0, tz + side * 1.35) });
                }
            }
        }
    }

    // Serving line: five modelled steam-table modules, or the stand-in.
    let counter = (0..5).all(|i| p.place(b, if i % 2 == 0 { "steam_table_a" } else { "steam_table_b" }, Vec3::new(46.1, 0.0, 2.2 + 2.4 * i as f32), 0.0));
    if counter {
        p.place(b, "tray_stack", Vec3::new(45.78, 0.94, 1.2), FRAC_PI_2);
    }
    b.block(Vec3::new(45.6, 0.0, 1.0), Vec3::new(46.6, 0.0, 13.0), true);
    if !counter {
        serving_line(b, k, x);
    }
    kitchen(b, k, p, h, x1);

    // Light: pendants over the aisles and the counter, a strip in the kitchen.
    for (lx, lz) in [(27.0, 4.25), (33.0, 4.25), (39.0, 4.25), (27.0, 9.75), (33.0, 9.75), (39.0, 9.75), (44.4, 3.5), (44.4, 10.5)] {
        b.pendant(k, Vec3::new(lx, 3.55, lz), h - 0.45, 15.0, 11.0);
    }
    b.strip_light(k, Vec3::new(48.2, 3.4, 7.0), 2.4, h, 8.0, 7.0);

    // Outside: an apron to the yard, and yard walls to the neighbouring
    // buildings so nothing looks into the void.
    b.faces(k.concrete, Vec3::new(x0 - 0.3, -0.26, -4.5), Vec3::new(x1 + 0.3, -0.19, z0 - 0.3), 8, &flat);
    let outside = ground_shade(-0.2);
    for (a, c) in [(-34.0, -15.0), (15.0, x0 - 0.3), (x1 + 0.3, 64.0)] {
        b.solid_shaded(k.concrete, Vec3::new(a, -0.3, -4.5), Vec3::new(c, 5.0, -4.2), &outside);
        b.solid(k.concrete, Vec3::new(a, 5.0, -4.6), Vec3::new(c, 5.2, -4.1));
    }

    // Player at the middle table's south side, Walter across.
    let player_seat = seats.iter().position(|s| (s.hips.x - 39.0).abs() < 0.1 && (s.hips.z - (7.0 - 0.66)).abs() < 0.1).expect("seat");
    let walter_seat = seats.iter().position(|s| (s.hips.x - 39.0).abs() < 0.1 && (s.hips.z - (7.0 + 0.66)).abs() < 0.1).expect("seat");
    Mess {
        seats,
        counter: Vec3::new(44.9, 0.0, 7.0),
        service_door: Vec3::new(43.7, 0.0, 15.2),
        exit: Vec3::new(22.6, 0.0, 6.0),
        patrol: vec![Vec3::new(24.5, 0.0, 4.25), Vec3::new(43.5, 0.0, 4.25), Vec3::new(43.5, 0.0, 9.75), Vec3::new(24.5, 0.0, 9.75)],
        player_seat,
        walter_seat,
    }
}

/// The serving line without the modelled modules: stainless counter, tray
/// rail, sneeze-guard shelf with heat lamps, food wells, a stack of trays.
fn serving_line(b: &mut Builder, k: &Kit, x: &Extra) {
    b.solid(k.stainless, Vec3::new(45.6, 0.1, 1.0), Vec3::new(46.6, 0.9, 13.0));
    b.boxm(k.rubber, Vec3::new(45.66, 0.0, 1.05), Vec3::new(46.54, 0.1, 12.95));
    b.solid(k.stainless, Vec3::new(45.55, 0.9, 0.95), Vec3::new(46.65, 0.95, 13.05));
    for rx in [45.28, 45.38, 45.48] {
        b.pipe(k.stainless.mat, Vec3::new(rx, 0.86, 1.2), Vec3::new(rx, 0.86, 12.8), 0.012);
    }
    let mut z = 1.4;
    while z < 12.9 {
        b.solid(k.stainless, Vec3::new(45.26, 0.82, z - 0.02), Vec3::new(45.6, 0.85, z + 0.02));
        b.pipe(k.stainless.mat, Vec3::new(45.9, 0.95, z), Vec3::new(45.9, 1.45, z), 0.014);
        z += 2.85;
    }
    b.solid(k.stainless, Vec3::new(45.7, 1.45, 1.0), Vec3::new(46.2, 1.48, 13.0));
    b.boxm(k.lamp_warm, Vec3::new(45.8, 1.44, 1.2), Vec3::new(46.1, 1.45, 12.8));
    for i in 0..14 {
        let z = 1.6 + i as f32 * 0.8;
        b.boxm(k.rubber, Vec3::new(45.75, 0.95, z - 0.3), Vec3::new(46.45, 0.951, z + 0.3));
        b.boxm(x.food[i % 4], Vec3::new(45.8, 0.93, z - 0.26), Vec3::new(46.4, 0.948, z + 0.26));
    }
    for i in 0..6 {
        let y = 0.95 + i as f32 * 0.025;
        b.boxm(x.tray, Vec3::new(45.62, y, 0.98 + i as f32 * 0.004), Vec3::new(46.0, y + 0.02, 1.42));
    }
}

/// Kitchen behind the serving line: back counter, kettles, shelf with
/// pots, hood; a mop bucket by the service door.
fn kitchen(b: &mut Builder, k: &Kit, p: &Props, h: f32, x1: f32) {
    b.solid(k.stainless, Vec3::new(49.2, 0.1, 0.0), Vec3::new(x1, 0.9, 14.0));
    b.solid(k.stainless, Vec3::new(49.15, 0.9, 0.0), Vec3::new(x1, 0.94, 14.0));
    b.solid(k.stainless, Vec3::new(49.6, 1.6, 0.0), Vec3::new(x1, 1.63, 14.0));
    for i in 0..10 {
        let pz = 0.6 + i as f32 * 1.4;
        if p.place(b, if i % 3 == 2 { "pot_large" } else { "pot_small" }, Vec3::new(49.8, 1.63, pz), i as f32 * 0.7) {
            continue;
        }
        let r = 0.12 + 0.05 * (i % 3) as f32;
        let g = b.geo(k.stainless.mat);
        g.cylinder(Vec3::new(49.8, 1.63, pz), Vec3::new(49.8, 1.63 + r * 1.4, pz), r, 16, &flat);
        g.disk(Vec3::new(49.8, 1.63 + r * 1.4, pz), Vec3::Y, r, 16, &flat);
    }
    b.solid(k.stainless, Vec3::new(48.8, 2.35, 0.5), Vec3::new(x1, 2.85, 13.5));
    for pz in [4.0, 10.0] {
        b.pipe(k.stainless.mat, Vec3::new(49.4, 2.85, pz), Vec3::new(49.4, h, pz), 0.22);
    }
    for pz in [3.0f32, 5.2, 9.0] {
        b.block(Vec3::new(47.95, 0.0, pz - 0.45), Vec3::new(48.85, 0.0, pz + 0.45), true);
        if p.place(b, "kettle", Vec3::new(48.4, 0.0, pz), PI) {
            continue;
        }
        let g = b.geo(k.stainless.mat);
        g.cylinder(Vec3::new(48.4, 0.3, pz), Vec3::new(48.4, 1.0, pz), 0.42, 24, &flat);
        g.disk(Vec3::new(48.4, 1.0, pz), Vec3::Y, 0.42, 24, &flat);
        for a in 0..3 {
            let t = a as f32 / 3.0 * TAU;
            let (lx, lz) = (48.4 + 0.3 * t.cos(), pz + 0.3 * t.sin());
            b.pipe(k.steel.mat, Vec3::new(lx, 0.0, lz), Vec3::new(lx, 0.32, lz), 0.03);
        }
    }
    if p.place(b, "mop_bucket", Vec3::new(42.3, 0.0, 15.2), 0.4) {
        b.block(Vec3::new(42.0, 0.0, 14.95), Vec3::new(42.6, 0.0, 15.45), true);
    }

}

/// Industrial porthole: bezel, glass, hinge and handle on a face whose
/// outward normal is `n` (−x or −z).
fn porthole(b: &mut Builder, k: &Kit, c: Vec3, n: Vec3, r: f32) {
    let g = b.geo(k.stainless.mat);
    g.cylinder(c, c + n * 0.05, r, 28, &flat);
    g.disk(c + n * 0.05, n, r, 28, &flat);
    b.geo(k.glass).disk(c + n * 0.055, n, r * 0.8, 28, &flat);
    let side = n.cross(Vec3::Y);
    b.pipe(k.stainless.mat, c + side * (r + 0.04) + n * 0.03 - Vec3::Y * 0.12, c + side * (r + 0.04) + n * 0.03 + Vec3::Y * 0.12, 0.018);
    let hinge = c - side * (r + 0.02);
    b.boxm(k.rubber, hinge + n * 0.01 - Vec3::new(0.03, 0.1, 0.03), hinge + n * 0.06 + Vec3::new(0.03, 0.1, 0.03));
}

/// The south end of the main corridor (the rest, north of the crash gate,
/// is the Blender-built compound; see tools/building/plan.py) and the
/// service corridor between the mess hall and the laundry. Their walls
/// stand 2 cm off the neighbouring rooms' outer faces.
fn corridors(b: &mut Builder, k: &Kit) {
    let band = Some((k.band, 1.2));
    let closed = |side| Wall { side, openings: &[], band };
    let (w0, w1) = plan::SPINE_X;
    let (z0, z1) = (plan::SPINE_SECTIONS[0].0, plan::SPINE_RUST_END);
    let h = 4.0;
    // Doorways: Block 09's gate (west), the bathhouse (west), the mess hall
    // (east), the yard (south); the north end runs on past the crash gate.
    let west = [(3.5, 6.5, 0.0, 2.8), (24.0, 27.0, 0.0, 2.8)];
    let east = [(4.0, 8.0, 0.0, 2.7)];
    let south = [(17.0, 20.2, 0.0, 2.8)];
    let north = [(w0, w1, 0.0, h)];
    b.room(&Room {
        min: Vec3::new(w0, 0.0, z0),
        max: Vec3::new(w1, h, z1),
        thickness: 0.02,
        floor: k.floor,
        ceiling: k.ceiling,
        inside: k.wall,
        outside: k.concrete,
        foot: 0.0,
        walls: [Wall { side: 0, openings: &west, band }, Wall { side: 1, openings: &east, band }, Wall { side: 2, openings: &south, band }, Wall { side: 3, openings: &north, band: None }],
        trim: Some(k.steel.mat),
    });
    // Closed: steel doors to the yard and the bathhouse, and a door to the
    // service corridor on the east wall.
    b.solid(k.steel, Vec3::new(17.0, 0.0, z0 - 0.06), Vec3::new(20.2, 2.8, z0 - 0.02));
    b.block(Vec3::new(17.0, 0.0, z0 - 0.1), Vec3::new(20.2, 0.0, z0), false);
    b.block(Vec3::new(w0 - 0.4, 0.0, 24.0), Vec3::new(w0, 0.0, 27.0), false);
    b.solid(k.steel, Vec3::new(w1 - 0.04, 0.0, 16.6), Vec3::new(w1, 2.4, 19.4));
    b.solid(k.steel, Vec3::new(w1 - 0.06, 2.4, 16.5), Vec3::new(w1, 2.52, 19.5));
    b.boxm(k.glass, Vec3::new(w1 - 0.045, 1.5, 17.0), Vec3::new(w1 - 0.04, 1.9, 17.4));
    // Block 09's sally gate: bars in the doorway (its end wall is behind).
    b.block(Vec3::new(w0 - 0.5, 0.0, 3.5), Vec3::new(w0, 0.0, 6.5), false);
    // Crash gate across the corridor at the end of this section: bars on a
    // frame, painted stop lines, closed.
    b.solid(k.steel, Vec3::new(w0, 0.0, z1 - 0.08), Vec3::new(w0 + 0.15, 3.0, z1 + 0.08));
    b.solid(k.steel, Vec3::new(w1 - 0.15, 0.0, z1 - 0.08), Vec3::new(w1, 3.0, z1 + 0.08));
    b.solid(k.steel, Vec3::new(w0, 2.85, z1 - 0.08), Vec3::new(w1, 3.0, z1 + 0.08));
    b.solid(k.steel, Vec3::new(w0, 3.0, z1 - 0.05), Vec3::new(w1, h, z1 + 0.05));
    b.bars(k.steel.mat, Vec3::new(w0 + 0.15, 0.0, z1), Vec3::new(w1 - 0.15, 0.0, z1), 0.0, 2.85, 0.14, 0.016);
    for y in [0.15f32, 1.1, 2.0] {
        b.solid(k.steel, Vec3::new(w0, y, z1 - 0.035), Vec3::new(w1, y + 0.06, z1 + 0.035));
    }
    b.block(Vec3::new(w0, 0.0, z1 - 0.1), Vec3::new(w1, 0.0, z1 + 0.1), false);
    for z in [z1 - 0.9, z1 - 0.8] {
        b.boxm(k.paint_yellow, Vec3::new(w0, 0.002, z), Vec3::new(w1, 0.006, z + 0.05));
    }
    let mid = (w0 + w1) * 0.5;
    b.boxm(k.paint_yellow, Vec3::new(mid - 0.05, 0.002, z0), Vec3::new(mid + 0.05, 0.006, z1));
    let mut z = z0 + 3.0;
    while z < z1 {
        b.strip_light(k, Vec3::new(mid, h - 0.45, z), 1.8, h, 4.0, 7.0);
        z += 6.0;
    }

    let (s0, s1) = (16.32, 19.68);
    b.room(&Room {
        min: Vec3::new(22.0, 0.0, s0),
        max: Vec3::new(38.0, 3.2, s1),
        thickness: 0.02,
        floor: k.floor,
        ceiling: k.ceiling,
        inside: k.wall,
        outside: k.concrete,
        foot: 0.0,
        walls: [closed(0), closed(1), closed(2), Wall { side: 3, openings: &[(28.0, 31.0, 0.0, 2.6)], band }],
        trim: Some(k.steel.mat),
    });
    b.pipe_run(k.green.mat, k.steel.mat, &[Vec3::new(22.0, 2.85, s0 + 0.3), Vec3::new(38.0, 2.85, s0 + 0.3)], 0.08, 3.2, 2.0);
    b.pipe_run(k.steel.mat, k.steel.mat, &[Vec3::new(22.0, 2.65, s0 + 0.55), Vec3::new(38.0, 2.65, s0 + 0.55)], 0.05, 3.2, 2.0);
    for lx in [25.0, 33.5] {
        b.strip_light(k, Vec3::new(lx, 2.95, 18.0), 1.8, 3.2, 3.0, 5.0);
    }
}

fn laundry(b: &mut Builder, k: &Kit, x: &Extra, p: &Props) -> Laundry {
    let (lx0, lx1, lz0, lz1, h) = (22.0, 38.0, 20.0, 34.0, 4.2);
    let band = Some((k.tile, 2.0));
    b.room(&Room {
        min: Vec3::new(lx0, 0.0, lz0),
        max: Vec3::new(lx1, h, lz1),
        thickness: 0.3,
        floor: k.cell_floor,
        ceiling: k.ceiling,
        inside: k.wall,
        outside: k.concrete,
        foot: -0.1,
        walls: [
            Wall { side: 0, openings: &[], band },
            Wall { side: 1, openings: &[], band },
            Wall { side: 2, openings: &[(28.0, 31.0, 0.0, 2.6)], band },
            Wall { side: 3, openings: &[], band },
        ],
        trim: Some(k.green.mat),
    });
    let shade = room_shade(0.0, h, lx0, lx1, lz0, lz1);
    door_frame(b, k, 2, lz0, 28.0, 31.0, 2.6);
    b.sign(k.sign("sign_laundry"), Vec3::X, lx0, (26.0, 8.0, 4.0, 2.0), Vec2::new(28.3, 2.75), Vec2::new(31.7, 3.65), &shade);

    // Industrial dryers along the north wall, exhausting into a header.
    let mut dryers = [Vec3::ZERO; 6];
    for (i, d) in dryers.iter_mut().enumerate() {
        let dx = 24.0 + i as f32 * 2.2;
        let modelled = p.place(b, "dryer", Vec3::new(dx, 0.0, lz1 - 0.5), 0.0);
        if !modelled {
            b.faces(k.stainless, Vec3::new(dx - 0.6, 0.1, lz1 - 1.0), Vec3::new(dx + 0.6, 1.95, lz1), 1 | 2 | 8 | 16, &flat);
            b.boxm(k.rubber, Vec3::new(dx - 0.57, 0.0, lz1 - 0.97), Vec3::new(dx + 0.57, 0.1, lz1));
            porthole(b, k, Vec3::new(dx, 0.85, lz1 - 1.0), -Vec3::Z, 0.38);
            b.boxm(k.rubber, Vec3::new(dx - 0.55, 1.5, lz1 - 1.03), Vec3::new(dx + 0.55, 1.88, lz1 - 1.0));
            b.boxm(k.led, Vec3::new(dx + 0.36, 1.74, lz1 - 1.04), Vec3::new(dx + 0.42, 1.78, lz1 - 1.03));
            for bx in [0.18f32, 0.26] {
                b.boxm(k.paint_white, Vec3::new(dx + bx, 1.6, lz1 - 1.045), Vec3::new(dx + bx + 0.05, 1.65, lz1 - 1.03));
            }
            // Number plate.
            b.boxm(k.yellow.mat, Vec3::new(dx - 0.42, 1.62, lz1 - 1.04), Vec3::new(dx - 0.18, 1.76, lz1 - 1.03));
            b.boxm(k.rubber, Vec3::new(dx - 0.5, 0.22, lz1 - 1.01), Vec3::new(dx + 0.5, 0.26, lz1 - 1.0));
        }
        let collar = if modelled { 2.08 } else { 1.95 };
        b.pipe(k.stainless.mat, Vec3::new(dx, collar, lz1 - 0.45), Vec3::new(dx, 3.55, lz1 - 0.45), 0.15);
        b.block(Vec3::new(dx - 0.6, 0.0, lz1 - 1.0), Vec3::new(dx + 0.6, 0.0, lz1), true);
        *d = Vec3::new(dx, 0.0, lz1 - 1.55);
    }
    b.pipe_run(k.stainless.mat, k.steel.mat, &[Vec3::new(lx0, 3.7, lz1 - 0.45), Vec3::new(lx1, 3.7, lz1 - 0.45)], 0.28, h, 2.2);

    // Washer-extractors on the east wall, fed from pipes above.
    for i in 0..5 {
        let z = 22.0 + i as f32 * 2.2;
        let modelled = p.place(b, "washer", Vec3::new(lx1 - 0.5, 0.0, z), FRAC_PI_2);
        if !modelled {
            b.solid(k.concrete, Vec3::new(lx1 - 1.1, 0.0, z - 0.62), Vec3::new(lx1, 0.12, z + 0.62));
            b.faces(k.stainless, Vec3::new(lx1 - 1.0, 0.12, z - 0.55), Vec3::new(lx1, 1.55, z + 0.55), 1 | 8 | 16 | 32, &flat);
            porthole(b, k, Vec3::new(lx1 - 1.0, 0.78, z), -Vec3::X, 0.34);
            b.boxm(k.rubber, Vec3::new(lx1 - 1.03, 1.28, z - 0.5), Vec3::new(lx1 - 1.0, 1.5, z + 0.5));
            b.boxm(k.led, Vec3::new(lx1 - 1.04, 1.42, z + 0.3), Vec3::new(lx1 - 1.03, 1.46, z + 0.36));
        }
        let top = if modelled { 1.43 } else { 1.55 };
        for (m, dz) in [(k.green.mat, -0.25), (k.steel.mat, 0.0)] {
            b.pipe(m, Vec3::new(lx1 - 0.2, 2.3, z + dz), Vec3::new(lx1 - 0.2, top, z + dz), 0.03);
        }
        b.block(Vec3::new(lx1 - 1.1, 0.0, z - 0.62), Vec3::new(lx1, 0.0, z + 0.62), true);
    }
    b.pipe_run(k.green.mat, k.steel.mat, &[Vec3::new(lx1 - 0.2, 2.3, lz0), Vec3::new(lx1 - 0.2, 2.3, lz1)], 0.05, h, 2.0);
    b.pipe_run(k.steel.mat, k.steel.mat, &[Vec3::new(lx1 - 0.2, 2.45, lz0), Vec3::new(lx1 - 0.2, 2.45, lz1)], 0.05, h, 2.0);
    // Steam and water mains along the south and west walls.
    b.pipe_run(k.green.mat, k.steel.mat, &[Vec3::new(lx1, 3.8, lz0 + 0.35), Vec3::new(lx0 + 0.35, 3.8, lz0 + 0.35), Vec3::new(lx0 + 0.35, 3.8, lz1)], 0.09, h, 2.0);
    b.pipe_run(k.steel.mat, k.steel.mat, &[Vec3::new(lx1, 3.55, lz0 + 0.6), Vec3::new(lx0 + 0.6, 3.55, lz0 + 0.6), Vec3::new(lx0 + 0.6, 3.55, lz1)], 0.06, h, 2.0);

    // Folding tables with stacks of linen and orange jumpsuits.
    for (n, tx) in [27.0f32, 33.0].into_iter().enumerate() {
        b.block(Vec3::new(tx - 1.5, 0.0, 25.6), Vec3::new(tx + 1.5, 0.0, 26.4), true);
        if p.place(b, if n == 0 { "folding_table_a" } else { "folding_table_b" }, Vec3::new(tx, 0.0, 26.0), 0.0) {
            continue;
        }
        b.solid(k.stainless, Vec3::new(tx - 1.5, 0.85, 25.6), Vec3::new(tx + 1.5, 0.9, 26.4));
        for (lx, lz) in [(-1.4, 25.68), (1.4, 25.68), (-1.4, 26.32), (1.4, 26.32)] {
            b.solid(k.steel, Vec3::new(tx + lx - 0.025, 0.0, lz - 0.025), Vec3::new(tx + lx + 0.025, 0.85, lz + 0.025));
        }
        b.solid(k.steel, Vec3::new(tx - 1.42, 0.25, 25.66), Vec3::new(tx + 1.42, 0.28, 26.34));
        for (i, sx) in [-1.0f32, -0.45, 0.35, 0.9].into_iter().enumerate() {
            let n = 2 + (i + tx as usize) % 3;
            let m = if i % 2 == 0 { k.linen } else { k.orange };
            for j in 0..n {
                let y = 0.9 + j as f32 * 0.05;
                let jitter = ((i * 7 + j * 3) % 5) as f32 * 0.006;
                b.boxm(m, Vec3::new(tx + sx - 0.22 + jitter, y, 25.78), Vec3::new(tx + sx + 0.22 + jitter, y + 0.048, 26.2));
            }
        }
        b.boxm(k.linen, Vec3::new(tx - 1.2, 0.28, 25.75), Vec3::new(tx - 0.2, 0.42, 26.25));
    }
    // Carts heaped with laundry.
    for (cx, cz) in [(24.0, 22.6), (35.0, 22.6)] {
        b.block(Vec3::new(cx - 0.6, 0.0, cz - 0.4), Vec3::new(cx + 0.6, 0.0, cz + 0.4), true);
        if p.place(b, "laundry_cart", Vec3::new(cx, 0.0, cz), if cx < 30.0 { 0.0 } else { PI }) {
            continue;
        }
        b.faces(k.steel, Vec3::new(cx - 0.6, 0.15, cz - 0.4), Vec3::new(cx + 0.6, 0.9, cz + 0.4), 1 | 2 | 4 | 16 | 32, &flat);
        b.boxm(k.linen, Vec3::new(cx - 0.56, 0.5, cz - 0.36), Vec3::new(cx + 0.56, 0.95, cz + 0.36));
        b.boxm(k.orange, Vec3::new(cx - 0.3, 0.95, cz - 0.2), Vec3::new(cx + 0.1, 1.0, cz + 0.15));
        for (wx, wz) in [(-0.5, -0.32), (0.5, -0.32), (-0.5, 0.32), (0.5, 0.32)] {
            b.pipe(k.rubber, Vec3::new(cx + wx - 0.025, 0.07, cz + wz), Vec3::new(cx + wx + 0.025, 0.07, cz + wz), 0.07);
        }
        b.pipe(k.steel.mat, Vec3::new(cx - 0.6, 0.95, cz - 0.3), Vec3::new(cx - 0.6, 0.95, cz + 0.3), 0.016);
    }
    // Wire cage for clean stock in the north-west corner.
    let (cx0, cx1, cz0, cz1) = (lx0, 23.4, 28.5, 32.95);
    b.mesh_panel(k.steel.mat, k.green.mat, Vec3::new(cx1, 0.0, cz0), Vec3::new(cx1, 0.0, cz1), 0.0, 2.4, 0.1);
    b.mesh_panel(k.steel.mat, k.green.mat, Vec3::new(cx0, 0.0, cz0), Vec3::new(cx1, 0.0, cz0), 0.0, 2.4, 0.1);
    b.mesh_panel(k.steel.mat, k.green.mat, Vec3::new(cx0, 0.0, cz1), Vec3::new(cx1, 0.0, cz1), 0.0, 2.4, 0.1);
    for (si, sy) in [0.3f32, 1.0, 1.7].into_iter().enumerate() {
        b.solid(k.steel, Vec3::new(cx0 + 0.05, sy, cz0 + 0.3), Vec3::new(cx0 + 0.65, sy + 0.03, cz1 - 0.3));
        for j in 0..5 {
            let sz = cz0 + 0.5 + j as f32 * 0.8;
            let tall = 0.12 + 0.06 * ((j + si) % 3) as f32;
            let m = if (j + si * 2) % 3 == 0 { x.cardboard } else { k.linen };
            b.boxm(m, Vec3::new(cx0 + 0.1, sy + 0.03, sz - 0.3), Vec3::new(cx0 + 0.6, sy + 0.03 + tall, sz + 0.3));
        }
    }
    b.block(Vec3::new(cx0, 0.0, cz0), Vec3::new(cx1 + 0.05, 0.0, cz1), false);
    // Chemical drums in the north-east corner, a mop bucket by the door.
    for (dx, dz, yaw) in [(37.35f32, 33.3f32, 0.3f32), (36.7, 33.45, 2.0), (37.4, 32.65, 4.1)] {
        if p.place(b, "chem_drum", Vec3::new(dx, 0.0, dz), yaw) {
            b.block(Vec3::new(dx - 0.3, 0.0, dz - 0.3), Vec3::new(dx + 0.3, 0.0, dz + 0.3), true);
        }
    }
    if p.place(b, "mop_bucket", Vec3::new(26.0, 0.0, 20.6), 2.8) {
        b.block(Vec3::new(25.7, 0.0, 20.35), Vec3::new(26.3, 0.0, 20.85), true);
    }
    // Floor drains.
    for (dx, dz) in [(30.0, 27.0), (30.0, 31.5), (35.5, 27.0)] {
        b.faces(k.grate, Vec3::new(dx - 0.25, 0.0, dz - 0.25), Vec3::new(dx + 0.25, 0.004, dz + 0.25), 8, &flat);
    }

    for (lx, lz) in [(26.0, 27.0), (33.0, 27.0), (30.0, 31.5), (30.0, 23.0)] {
        b.strip_light(k, Vec3::new(lx, 3.25, lz), 2.4, h, 10.0, 9.0);
    }
    Laundry {
        dryers,
        cart: Vec3::new(24.0, 0.0, 23.6),
        walter: Vec3::new(33.0, 0.0, 25.0),
        exit: Vec3::new(29.5, 0.0, 20.3),
        patrol: vec![Vec3::new(24.0, 0.0, 30.0), Vec3::new(36.0, 0.0, 30.0), Vec3::new(36.0, 0.0, 28.0), Vec3::new(30.0, 0.0, 23.4), Vec3::new(24.0, 0.0, 28.0)],
    }
}

/// Painted line on the ground from `a` to `b` (XZ), `w` wide.
fn line(bd: &mut Builder, m: MaterialId, y: f32, a: Vec2, b: Vec2, w: f32) {
    let d = b - a;
    let n = Vec2::new(-d.y, d.x).normalize_or_zero() * (w * 0.5);
    let o = Vec3::new(a.x - n.x, y, a.y - n.y);
    let u = Vec3::new(d.x, 0.0, d.y);
    let v = Vec3::new(n.x * 2.0, 0.0, n.y * 2.0);
    // The quad's normal (u × v) must point up.
    let (o, u, v) = if u.cross(v).y > 0.0 { (o, u, v) } else { (o, v, u) };
    bd.geo(m).quad(o, u, v, 1.0, &flat);
}

#[allow(clippy::too_many_arguments)]
fn arc(bd: &mut Builder, m: MaterialId, y: f32, c: Vec2, r: f32, a0: f32, a1: f32, w: f32) {
    let n = ((a1 - a0).abs() * r / 0.25).ceil().max(2.0) as i32;
    let p = |t: f32| c + Vec2::new(t.cos(), t.sin()) * r;
    for i in 0..n {
        let t0 = a0 + (a1 - a0) * i as f32 / n as f32;
        let t1 = a0 + (a1 - a0) * (i + 1) as f32 / n as f32;
        line(bd, m, y, p(t0), p(t1), w);
    }
}

fn yard(b: &mut Builder, k: &Kit, p: &Props) -> Yard {
    let gy = -0.2;
    let gs = ground_shade(gy);
    // Asphalt inside the fence, with a half court and the dead line.
    b.faces(k.asphalt, Vec3::new(-32.0, gy - 0.05, -21.9), Vec3::new(32.0, gy + 0.006, -4.2), 8, &flat);
    let py = gy + 0.008;
    let w = k.paint_white;
    let (bx, fx, sz0, sz1) = (-31.0, -16.0, -20.5, -6.5);
    line(b, w, py, Vec2::new(bx, sz0), Vec2::new(bx, sz1), 0.06);
    line(b, w, py, Vec2::new(bx, sz0), Vec2::new(fx, sz0), 0.06);
    line(b, w, py, Vec2::new(bx, sz1), Vec2::new(fx, sz1), 0.06);
    line(b, w, py, Vec2::new(fx, sz0), Vec2::new(fx, sz1), 0.06);
    let mid = (sz0 + sz1) * 0.5;
    let hoop = Vec2::new(bx + 1.6, mid);
    for z in [mid - 2.45, mid + 2.45] {
        line(b, w, py, Vec2::new(bx, z), Vec2::new(bx + 5.8, z), 0.06);
    }
    line(b, w, py, Vec2::new(bx + 5.8, mid - 2.45), Vec2::new(bx + 5.8, mid + 2.45), 0.06);
    arc(b, w, py, Vec2::new(bx + 5.8, mid), 1.8, -FRAC_PI_2, FRAC_PI_2, 0.06);
    arc(b, w, py, hoop, 6.75, -1.2, 1.2, 0.06);
    arc(b, w, py, Vec2::new(fx, mid), 1.8, FRAC_PI_2, PI + FRAC_PI_2, 0.06);
    line(b, k.paint_yellow, py, Vec2::new(-31.5, -21.3), Vec2::new(31.5, -21.3), 0.15);
    // Hoop: post, arm, backboard, rim.
    // (The modelled rim is 2.03 m out from its post: over `hoop`.)
    if !p.place(b, "hoop", Vec3::new(hoop.x - 2.03, gy, mid), 0.0) {
        b.solid(k.concrete, Vec3::new(bx - 1.45, gy - 0.02, mid - 0.2), Vec3::new(bx - 1.05, gy + 0.1, mid + 0.2));
        b.pipe(k.steel.mat, Vec3::new(bx - 1.25, gy, mid), Vec3::new(bx - 1.25, gy + 3.3, mid), 0.08);
        b.pipe(k.steel.mat, Vec3::new(bx - 1.25, gy + 3.3, mid), Vec3::new(bx + 0.35, gy + 3.3, mid), 0.05);
        b.solid(k.steel, Vec3::new(bx + 0.35, gy + 2.8, mid - 0.9), Vec3::new(bx + 0.4, gy + 3.85, mid + 0.9));
        b.boxm(k.paint_white, Vec3::new(bx + 0.4, gy + 3.0, mid - 0.3), Vec3::new(bx + 0.41, gy + 3.45, mid + 0.3));
        let rim = Vec3::new(hoop.x, gy + 3.05, hoop.y);
        for i in 0..16 {
            let (t0, t1) = (i as f32 / 16.0 * TAU, (i + 1) as f32 / 16.0 * TAU);
            b.pipe(k.orange, rim + Vec3::new(t0.cos(), 0.0, t0.sin()) * 0.23, rim + Vec3::new(t1.cos(), 0.0, t1.sin()) * 0.23, 0.01);
        }
    }

    // Bench for Walter: concrete pedestals, enamel slats.
    if !p.place(b, "yard_bench", Vec3::new(5.0, gy, -9.15), 0.0) {
        for px in [3.8f32, 6.2] {
            b.solid_shaded(k.concrete, Vec3::new(px - 0.12, gy, -9.35), Vec3::new(px + 0.12, gy + 0.4, -8.95), &gs);
        }
        for (s0, s1) in [(-9.4, -9.27), (-9.22, -9.08), (-9.03, -8.9)] {
            b.solid(k.green, Vec3::new(3.5, gy + 0.4, s0), Vec3::new(6.5, gy + 0.45, s1));
        }
    }
    b.block(Vec3::new(3.5, 0.0, -9.4), Vec3::new(6.5, 0.0, -8.9), true);
    // Pull-up and dip bars set in concrete.
    if !p.place(b, "pullup_bars", Vec3::new(-7.0, gy, -12.0), 0.0) {
        for px in [-9.0f32, -7.0, -5.0] {
            b.solid_shaded(k.concrete, Vec3::new(px - 0.15, gy - 0.02, -12.15), Vec3::new(px + 0.15, gy + 0.08, -11.85), &gs);
            b.pipe(k.steel.mat, Vec3::new(px, gy, -12.0), Vec3::new(px, gy + 2.35, -12.0), 0.045);
        }
        b.pipe(k.steel.mat, Vec3::new(-9.0, gy + 2.28, -12.0), Vec3::new(-7.0, gy + 2.28, -12.0), 0.016);
        b.pipe(k.steel.mat, Vec3::new(-7.0, gy + 1.95, -12.0), Vec3::new(-5.0, gy + 1.95, -12.0), 0.016);
    }
    if !p.place(b, "dip_bars", Vec3::new(-3.0, gy, -12.7), 0.0) {
        for dz in [-12.95f32, -12.45] {
            b.pipe(k.steel.mat, Vec3::new(-3.6, gy + 1.2, dz), Vec3::new(-2.4, gy + 1.2, dz), 0.022);
            for dx in [-3.5f32, -2.5] {
                b.pipe(k.steel.mat, Vec3::new(dx, gy, dz), Vec3::new(dx, gy + 1.2, dz), 0.03);
            }
        }
    }

    // Concertina wire on the fence (2.08 m high sections every 3.2 m).
    let top = gy + 2.08;
    let mut px = -30.0 - 1.6;
    while px <= 30.0 {
        for s in [-1.0f32, 1.0] {
            b.pipe(k.steel.mat, Vec3::new(px, top - 0.05, -22.0), Vec3::new(px, top + 0.45, -22.0 + s * 0.25), 0.012);
        }
        px += 3.2;
    }
    let coil = Vec3::new(0.0, top + 0.38, -22.0);
    let (loops, per) = (240, 10);
    let (wx0, wx1) = (-31.6f32, 30.4f32);
    let mut prev: Option<Vec3> = None;
    for i in 0..=loops * per {
        let t = i as f32 / per as f32;
        let a = t * TAU;
        let p = Vec3::new(wx0 + (wx1 - wx0) * t / loops as f32 + 0.06 * a.sin(), coil.y + 0.3 * a.cos(), coil.z + 0.3 * a.sin());
        if let Some(q) = prev {
            b.geo(k.stainless.mat).cylinder(q, p, 0.006, 4, &flat);
        }
        prev = Some(p);
    }
    // Warning plate on the fence.
    b.solid(k.yellow, Vec3::new(7.35, gy + 1.15, -21.93), Vec3::new(8.65, gy + 1.8, -21.9));
    b.sign(k.sign("sign_yard"), Vec3::Z, -21.9, (7.35, 1.3, gy + 1.8, 0.65), Vec2::new(7.35, gy + 1.15), Vec2::new(8.65, gy + 1.8), &flat);

    // Flood lights at the yard's corners, aimed in.
    for (lx, lz) in [(-31.4f32, -5.4f32), (31.4, -5.4), (-31.4, -20.8), (31.4, -20.8)] {
        let inward = Vec3::new(-lx.signum(), 0.0, if lz > -10.0 { -0.6 } else { 0.6 }).normalize_or_zero();
        let head = Vec3::new(lx, gy + 9.05, lz) + inward * 0.9;
        // The modelled pole's head points along its +x.
        let yaw = (-inward.z).atan2(inward.x);
        if !p.place(b, "flood_pole", Vec3::new(lx, gy, lz), yaw) {
            b.solid_shaded(k.concrete, Vec3::new(lx - 0.3, gy - 0.02, lz - 0.3), Vec3::new(lx + 0.3, gy + 0.25, lz + 0.3), &gs);
            b.geo(k.steel.mat).frustum(Vec3::new(lx, gy, lz), Vec3::new(lx, gy + 9.0, lz), 0.13, 0.07, 14, &flat);
            b.pipe(k.steel.mat, Vec3::new(lx, gy + 8.9, lz), head + Vec3::Y * 0.1, 0.04);
            b.solid(k.steel, head - Vec3::new(0.35, 0.0, 0.35), head + Vec3::new(0.35, 0.2, 0.35));
            b.boxm(k.lamp_warm, head - Vec3::new(0.3, 0.01, 0.3), head + Vec3::new(0.3, 0.0, 0.3));
        }
        let aim = (inward * 0.8 - Vec3::Y).normalize_or_zero();
        b.lights.push(Light { position: DVec3::from_vec3(head - Vec3::Y * 0.2), color: Vec3::new(1.0, 0.82, 0.58) * 150.0, radius: 26.0, spot: Some((aim, 0.55, 1.05)) });
    }

    // Utility building beyond the fence: brick on a concrete plinth, flat
    // roof, a yellow door, a roller shutter and a generator.
    let (ux0, ux1, uz0, uz1, uh) = (34.0, 42.0, -35.8, -32.0, 4.0);
    b.solid_shaded(k.brick, Vec3::new(ux0, gy + 0.4, uz0), Vec3::new(ux1, gy + uh, uz1), &gs);
    b.solid_shaded(k.concrete, Vec3::new(ux0 - 0.05, gy - 0.05, uz0 - 0.05), Vec3::new(ux1 + 0.05, gy + 0.4, uz1 + 0.05), &gs);
    b.solid(k.concrete, Vec3::new(ux0 - 0.3, gy + uh, uz0 - 0.3), Vec3::new(ux1 + 0.3, gy + uh + 0.3, uz1 + 0.3));
    b.solid(k.yellow, Vec3::new(36.5, gy + 0.05, uz1), Vec3::new(37.7, gy + 2.2, uz1 + 0.05));
    b.pipe(k.stainless.mat, Vec3::new(37.55, gy + 1.0, uz1 + 0.09), Vec3::new(37.55, gy + 1.2, uz1 + 0.09), 0.015);
    b.solid(k.concrete, Vec3::new(36.4, gy + 2.2, uz1), Vec3::new(37.8, gy + 2.32, uz1 + 0.12));
    b.solid(k.steel, Vec3::new(38.5, gy + 3.05, uz1), Vec3::new(41.3, gy + 3.4, uz1 + 0.35));
    let mut ry = gy + 0.05;
    while ry < gy + 3.05 {
        b.solid(k.steel, Vec3::new(38.6, ry, uz1), Vec3::new(41.2, ry + 0.07, uz1 + 0.04));
        b.solid(k.steel, Vec3::new(38.6, ry + 0.07, uz1), Vec3::new(41.2, ry + 0.1, uz1 + 0.02));
        ry += 0.1;
    }
    for gx in [38.45f32, 41.25] {
        b.solid(k.steel, Vec3::new(gx - 0.06, gy, uz1), Vec3::new(gx + 0.06, gy + 3.05, uz1 + 0.08));
    }
    // Security light over the door.
    b.solid(k.steel, Vec3::new(36.9, gy + 2.6, uz1), Vec3::new(37.3, gy + 2.8, uz1 + 0.25));
    b.boxm(k.lamp_warm, Vec3::new(36.93, gy + 2.59, uz1 + 0.05), Vec3::new(37.27, gy + 2.6, uz1 + 0.22));
    b.light(Vec3::new(37.1, gy + 2.3, uz1 + 0.5), Vec3::new(1.0, 0.8, 0.55) * 6.0, 7.0);
    b.pipe(k.steel.mat, Vec3::new(37.4, gy + 2.7, uz1 + 0.03), Vec3::new(39.0, gy + 3.7, uz1 + 0.03), 0.015);
    b.solid(k.green, Vec3::new(42.2, gy, -35.0), Vec3::new(44.0, gy + 1.5, -33.4));
    for i in 0..8 {
        let lz = -34.8 + i as f32 * 0.18;
        b.boxm(k.rubber, Vec3::new(43.99, gy + 0.4, lz), Vec3::new(44.01, gy + 1.2, lz + 0.1));
    }
    b.pipe(k.rust.mat, Vec3::new(42.6, gy + 1.5, -34.6), Vec3::new(42.6, gy + 2.6, -34.6), 0.06);

    // Keep everyone inside the yard: fence line, sides.
    b.block(Vec3::new(-40.0, 0.0, -22.2), Vec3::new(40.0, 0.0, -21.8), false);
    b.block(Vec3::new(-32.2, 0.0, -22.0), Vec3::new(-31.8, 0.0, -4.0), false);
    b.block(Vec3::new(31.8, 0.0, -22.0), Vec3::new(32.2, 0.0, -4.0), false);
    b.block(Vec3::new(-32.0, 0.0, -4.45), Vec3::new(32.0, 0.0, -4.2), false);
    Yard {
        ground: gy,
        bench: Seat { hips: Vec3::new(5.0, gy + 0.52, -9.15), yaw: PI, stand: Vec3::new(5.0, gy, -10.0) },
        views: [
            (Vec3::new(-11.0, gy, -19.5), Vec3::new(-14.0, 7.0, -33.0)),
            (Vec3::new(8.0, gy, -20.8), Vec3::new(8.0, 3.2, -22.0)),
            (Vec3::new(26.0, gy, -20.6), Vec3::new(38.0, 2.0, -32.0)),
        ],
        start: Vec3::new(-4.0, gy, -6.5),
        exit: Vec3::new(-20.0, gy, -5.0),
        patrol: vec![Vec3::new(-20.0, gy, -8.0), Vec3::new(20.0, gy, -8.0), Vec3::new(20.0, gy, -18.0), Vec3::new(-20.0, gy, -18.0)],
    }
}
