//! Block 09: the player's cell, the two-tier cell hall and the yard seen
//! through the cell window. Built from procedural shells (walls, bars,
//! slabs) plus scanned/authored props.

use atlas::math::{DVec3, Mat4, Quat, Vec2, Vec3};
use atlas::render::{DrawParams, Light, MaterialDesc, MaterialId, MeshId, Model, Renderer, StaticBatch, TextureId};
use atlas::warn;

use crate::arch::{Kit, WALL_TILE};
use crate::assets::{Assets, PROP_TEXTURES};
use crate::props::Props;
use crate::geo::{Geo, flat};

/// Cell interior (player's cell, k = 0).
pub const CELL_W: f32 = 2.6;
pub const CELL_D: f32 = 4.0;
pub const CELL_H: f32 = 2.9;
pub const WALL: f32 = 0.2;
pub const PITCH: f32 = CELL_W + WALL;
pub const TIER: f32 = 3.2;
pub const HALL_D: f32 = 10.0;
pub const HALL_X: f32 = 15.0;
pub const ROOF_Y: f32 = 8.6;
/// Neighbour cells on each side of the player's.
const CELLS_EACH_SIDE: i32 = 5;

/// Sliding barred door of the player's cell.
pub const DOOR_X0: f32 = 0.15;
pub const DOOR_W: f32 = 0.95;
pub const DOOR_Z: f32 = 0.11;

/// Bunk mount height (center of the steel plate) and the mattress top.
pub const BUNK_Y: f32 = 0.24;
pub const SEAT_Y: f32 = BUNK_Y + 0.19 + 0.13;

/// Where the cell window is (back wall), for the window interaction.
const WINDOW_HALF_WIDTH: f32 = 0.35;
const WINDOW_HALF_HEIGHT: f32 = 0.30;
pub const WINDOW: Vec3 = Vec3::new(0.0, 2.25, -CELL_D - WALL * 0.5);

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec2,
    pub max: Vec2,
    /// Furniture: blocks walking but not the camera (which passes above).
    pub low: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Bed,
    Sink,
    Door,
    Window,
}

#[derive(Clone, Copy, Debug)]
pub struct Interactable {
    pub spot: Spot,
    /// Where the player stands to use it.
    pub stand: Vec3,
    /// What the player faces.
    pub focus: Vec3,
    pub radius: f32,
}

pub struct Level {
    pub batch: StaticBatch,
    pub yard: StaticBatch,
    /// The rest of the prison (`compound`), empty without its GLB.
    pub compound: StaticBatch,
    /// Door bars (moved each frame while it slides).
    pub door: Vec<(atlas::render::MeshId, MaterialId)>,
    pub colliders: Vec<Aabb>,
    pub door_collider: usize,
    pub lights: Vec<Light>,
    pub spots: Vec<Interactable>,
    /// Emissive fixture meshes (drawn always).
    pub sun_dir: Vec3,
}

struct Mats {
    /// The player's cell keeps its own look-developed walls.
    cell_block: MaterialId,
    block: MaterialId,
    plaster: MaterialId,
    floor: MaterialId,
    hall_floor: MaterialId,
    ceiling: MaterialId,
    metal: MaterialId,
    bars: MaterialId,
    railing: MaterialId,
    grate: MaterialId,
    yard: MaterialId,
    outer_wall: MaterialId,
    /// Cell house exterior (as the compound's houses).
    facade: MaterialId,
    roof: MaterialId,
    glass: MaterialId,
    lamp: MaterialId,
    lamp_warm: MaterialId,
    dark: MaterialId,
    stripe: MaterialId,
}

fn mat(r: &mut Renderer, color: [f32; 4], texture: Option<TextureId>) -> MaterialId {
    r.create_material(&MaterialDesc { color, texture, unlit: false }).expect("material")
}

fn load_mats(r: &mut Renderer, a: &mut Assets, kit: &Kit) -> Mats {
    let mut tex = |name: &str, kind: &str| a.texture(r, &format!("polyhaven/textures/{name}/{name}_{kind}_4k.jpg"), PROP_TEXTURES);
    let block = tex("concrete_block_wall", "diff");
    let plaster = tex("peeling_painted_wall", "diff");
    let floor = tex("dirty_concrete", "diff");
    let ceiling = tex("concrete", "diff");
    let metal = tex("painted_metal_shutter", "diff");
    let rust = tex("rusty_metal", "diff");
    let yard = tex("gravel_concrete", "diff");
    Mats {
        // Institutional off-white paint over block.
        cell_block: mat(r, [0.92, 0.9, 0.84, 1.0], block),
        block: kit.wall.mat,
        // The other cells: the same painted block in an older, greener coat.
        // (The peeling-paint texture is red-orange under any tint: it read
        // as rust behind the bars.)
        plaster: mat(r, [0.84, 0.9, 0.86, 1.0], block),
        floor: mat(r, [0.8, 0.78, 0.74, 1.0], floor),
        hall_floor: kit.floor.mat,
        ceiling: mat(r, [0.75, 0.75, 0.73, 1.0], ceiling),
        metal: kit.steel.mat,
        bars: mat(r, [0.36, 0.4, 0.42, 1.0], metal),
        railing: mat(r, [0.6, 0.48, 0.2, 1.0], rust),
        grate: kit.grate.mat,
        yard: mat(r, [0.85, 0.85, 0.82, 1.0], yard),
        outer_wall: kit.concrete.mat,
        facade: kit.tinted_concrete(r, [0.86, 0.76, 0.62, 1.0]),
        roof: kit.tinted_concrete(r, [0.42, 0.42, 0.42, 1.0]),
        glass: kit.glass,
        lamp: r.create_material(&MaterialDesc { color: [5.0, 5.4, 5.6, 1.0], texture: None, unlit: true }).expect("material"),
        lamp_warm: r.create_material(&MaterialDesc { color: [6.0, 4.8, 3.2, 1.0], texture: None, unlit: true }).expect("material"),
        dark: mat(r, [0.05, 0.05, 0.05, 1.0], None),
        stripe: mat(r, [0.55, 0.12, 0.08, 1.0], plaster),
    }
}

/// Darkening near floors, ceilings and inside corners of a room.
fn room_shade(floor: f32, ceil: f32, x0: f32, x1: f32, z0: f32, z1: f32) -> impl Fn(Vec3, Vec3) -> f32 {
    move |p: Vec3, _n: Vec3| {
        let h = (p.y - floor).max(0.0);
        let c = (ceil - p.y).max(0.0);
        let ex = (p.x - x0).abs().min((x1 - p.x).abs());
        let ez = (p.z - z0).abs().min((z1 - p.z).abs());
        let corner = ex.min(ez);
        let mut s = 1.0;
        s *= 0.55 + 0.45 * (h / 0.6).min(1.0).powf(0.7);
        s *= 0.75 + 0.25 * (c / 0.5).min(1.0);
        s *= 0.7 + 0.3 * (corner / 0.5).min(1.0);
        s
    }
}

struct Builder {
    authored_window: bool,
    geos: Vec<(MaterialId, bool, Geo)>,
    /// Thin detail by material, yard and thickness (see `arch::Builder::thin`).
    thin: Vec<(MaterialId, bool, f32, Geo)>,
    /// Modelled props: shared mesh, material, transform, yard.
    instances: Vec<(MeshId, MaterialId, Mat4, bool, crate::props::Range)>,
    colliders: Vec<Aabb>,
    /// Emitting scenery outside (always sunlit, beyond the shadow region).
    yard: bool,
}

impl crate::props::PropSink for Builder {
    fn instance(&mut self, mesh: MeshId, material: MaterialId, matrix: Mat4, range: crate::props::Range) {
        self.instances.push((mesh, material, matrix, self.yard, range));
    }
}

impl Builder {
    fn geo(&mut self, m: MaterialId) -> &mut Geo {
        let yard = self.yard;
        if let Some(i) = self.geos.iter().position(|(mm, y, _)| *mm == m && *y == yard) {
            return &mut self.geos[i].2;
        }
        self.geos.push((m, yard, Geo::default()));
        &mut self.geos.last_mut().unwrap().2
    }

    /// Bars and the like of this `thickness` (m): dropped beyond the
    /// distance where they shrink below a pixel.
    fn thin(&mut self, m: MaterialId, thickness: f32) -> &mut Geo {
        let yard = self.yard;
        if let Some(i) = self.thin.iter().position(|(mm, y, t, _)| *mm == m && *y == yard && *t == thickness) {
            return &mut self.thin[i].3;
        }
        self.thin.push((m, yard, thickness, Geo::default()));
        &mut self.thin.last_mut().unwrap().3
    }

    fn collide(&mut self, min: Vec3, max: Vec3) {
        self.colliders.push(Aabb { min: Vec2::new(min.x, min.z), max: Vec2::new(max.x, max.z), low: false });
    }

    fn collide_low(&mut self, min: Vec3, max: Vec3) {
        self.colliders.push(Aabb { min: Vec2::new(min.x, min.z), max: Vec2::new(max.x, max.z), low: true });
    }
}

/// Cell-front bars: 32 mm rods (the flat cross bars are wider but go with
/// them).
const BAR_THICKNESS: f32 = 0.032;

/// Vertical bars from x0 to x1 at depth z with horizontal flat bars.
fn bar_row(g: &mut Geo, x0: f32, x1: f32, z: f32, y0: f32, y1: f32, spacing: f32) {
    let n = ((x1 - x0) / spacing).round().max(1.0) as i32;
    for i in 0..=n {
        let x = x0 + (x1 - x0) * i as f32 / n as f32;
        g.cylinder(Vec3::new(x, y0, z), Vec3::new(x, y1, z), 0.016, 8, &flat);
    }
    for y in [y0 + 0.06, y0 + 1.05, y0 + 2.0, y1 - 0.05] {
        g.solid(Vec3::new(x0 - 0.02, y - 0.03, z - 0.012), Vec3::new(x1 + 0.02, y + 0.03, z + 0.012), 1.0, &flat);
    }
}

/// One cell's shell at (cx, y0). Front faces +z (south row) or -z.
fn cell_shell(b: &mut Builder, m: &Mats, cx: f32, y0: f32, facing_north: bool, player: bool) {
    let hw = CELL_W * 0.5;
    // Local z: 0 = front plane, -CELL_D = back. Mirror for the north row.
    let zf = |z: f32| if facing_north { HALL_D - z } else { z };
    let (zb0, zb1) = (zf(-CELL_D - WALL), zf(-CELL_D));
    let (zlo, zhi) = (zf(-CELL_D).min(zf(0.0)), zf(-CELL_D).max(zf(0.0)));
    let shade = room_shade(y0, y0 + CELL_H, cx - hw, cx + hw, zlo, zhi);
    let s: &dyn Fn(Vec3, Vec3) -> f32 = &shade;

    // Floor and ceiling.
    b.geo(m.floor).cuboid(Vec3::new(cx - hw, y0 - 0.2, zlo), Vec3::new(cx + hw, y0, zhi), 2.0, 8, s);
    b.geo(m.ceiling).cuboid(Vec3::new(cx - hw, y0 + CELL_H, zlo), Vec3::new(cx + hw, y0 + CELL_H + 0.3, zhi), 2.0, 4, s);
    // Side walls (shared between neighbours; each cell emits its own inner faces).
    let wall_mat = if player { m.cell_block } else { m.plaster };
    b.geo(wall_mat).cuboid(Vec3::new(cx - hw - WALL, y0, zlo), Vec3::new(cx - hw, y0 + CELL_H, zhi), 1.6, 2, s);
    b.geo(wall_mat).cuboid(Vec3::new(cx + hw, y0, zlo), Vec3::new(cx + hw + WALL, y0 + CELL_H, zhi), 1.6, 1, s);
    // Back wall, with a high window in the player's cell.
    let (bz0, bz1) = (zb0.min(zb1), zb0.max(zb1));
    let face = if facing_north { 16 } else { 32 };
    if player && !b.authored_window {
        let (wx0, wx1) = (-WINDOW_HALF_WIDTH, WINDOW_HALF_WIDTH);
        let (wy0, wy1) = (WINDOW.y - WINDOW_HALF_HEIGHT, WINDOW.y + WINDOW_HALF_HEIGHT);
        let g = b.geo(wall_mat);
        g.cuboid(Vec3::new(cx - hw, y0, bz0), Vec3::new(cx + wx0, y0 + CELL_H, bz1), 1.6, face, s);
        g.cuboid(Vec3::new(cx + wx1, y0, bz0), Vec3::new(cx + hw, y0 + CELL_H, bz1), 1.6, face, s);
        g.cuboid(Vec3::new(cx + wx0, y0, bz0), Vec3::new(cx + wx1, y0 + wy0, bz1), 1.6, face, s);
        g.cuboid(Vec3::new(cx + wx0, y0 + wy1, bz0), Vec3::new(cx + wx1, y0 + CELL_H, bz1), 1.6, face, s);
        // Reveal (the wall's thickness around the opening).
        let gm = b.geo(m.ceiling);
        gm.cuboid(Vec3::new(cx + wx0, y0 + wy0 - 0.01, bz0), Vec3::new(cx + wx1, y0 + wy0, bz1), 1.0, 8, &flat);
        gm.cuboid(Vec3::new(cx + wx0, y0 + wy1, bz0), Vec3::new(cx + wx1, y0 + wy1 + 0.01, bz1), 1.0, 4, &flat);
        gm.cuboid(Vec3::new(cx + wx0 - 0.01, y0 + wy0, bz0), Vec3::new(cx + wx0, y0 + wy1, bz1), 1.0, 2, &flat);
        gm.cuboid(Vec3::new(cx + wx1, y0 + wy0, bz0), Vec3::new(cx + wx1 + 0.01, y0 + wy1, bz1), 1.0, 1, &flat);
        // Window bars.
        let gb = b.thin(m.bars, 0.028);
        for i in 0..5 {
            let x = cx + wx0 + 0.07 + i as f32 * 0.14;
            gb.cylinder(Vec3::new(x, y0 + wy0, bz0 + 0.1), Vec3::new(x, y0 + wy1, bz0 + 0.1), 0.014, 8, &flat);
        }
        gb.solid(Vec3::new(cx + wx0, y0 + 2.24, bz0 + 0.085), Vec3::new(cx + wx1, y0 + 2.27, bz0 + 0.115), 1.0, &flat);
    } else if !player {
        b.geo(wall_mat).cuboid(Vec3::new(cx - hw, y0, bz0), Vec3::new(cx + hw, y0 + CELL_H, bz1), 1.6, face, s);
    }
    // Lower paint stripe band inside the player's cell.
    if player {
        let gs = b.geo(m.stripe);
        gs.cuboid(Vec3::new(cx - hw, y0 + 0.0, zlo), Vec3::new(cx - hw + 0.004, y0 + 0.12, zhi), 1.0, 2, s);
        gs.cuboid(Vec3::new(cx + hw - 0.004, y0 + 0.0, zlo), Vec3::new(cx + hw, y0 + 0.12, zhi), 1.0, 1, s);
    }
    // Front: bars across, the door section left open for the sliding door.
    let fz = zf(0.03);
    let gb = b.thin(m.bars, BAR_THICKNESS);
    if player {
        bar_row(gb, cx - hw, cx + DOOR_X0, fz, y0, y0 + CELL_H, 0.13);
        bar_row(gb, cx + DOOR_X0 + DOOR_W, cx + hw, fz, y0, y0 + CELL_H, 0.13);
        // Door track above the opening (solid enough to keep).
        b.geo(m.bars).solid(Vec3::new(cx - hw, y0 + 2.42, fz + 0.04), Vec3::new(cx + hw, y0 + 2.52, fz + 0.14), 1.0, &flat);
    } else {
        bar_row(gb, cx - hw, cx + hw, fz, y0, y0 + CELL_H, 0.13);
    }
    // Lintel and pillars facing the hall.
    let (pz0, pz1) = (zf(0.0).min(zf(0.12)), zf(0.0).max(zf(0.12)));
    let g = b.geo(m.block);
    g.solid(Vec3::new(cx - hw - WALL, y0, pz0), Vec3::new(cx - hw, y0 + CELL_H + 0.3, pz1), 1.6, &flat);
    g.solid(Vec3::new(cx + hw, y0, pz0), Vec3::new(cx + hw + WALL, y0 + CELL_H + 0.3, pz1), 1.6, &flat);

    if y0 == 0.0 {
        b.collide(Vec3::new(cx - hw - WALL, 0.0, zlo - WALL), Vec3::new(cx - hw, 0.0, zhi + 0.12));
        b.collide(Vec3::new(cx + hw, 0.0, zlo - WALL), Vec3::new(cx + hw + WALL, 0.0, zhi + 0.12));
        b.collide(Vec3::new(cx - hw, 0.0, bz0), Vec3::new(cx + hw, 0.0, bz1));
        if player {
            b.collide(Vec3::new(cx - hw, 0.0, fz - 0.03), Vec3::new(cx + DOOR_X0, 0.0, fz + 0.03));
            b.collide(Vec3::new(cx + DOOR_X0 + DOOR_W, 0.0, fz - 0.03), Vec3::new(cx + hw, 0.0, fz + 0.03));
        } else {
            b.collide(Vec3::new(cx - hw, 0.0, fz - 0.03), Vec3::new(cx + hw, 0.0, fz + 0.03));
        }
    }
}

struct Prop<'a> {
    model: &'a Model,
    pos: Vec3,
    yaw: f32,
    scale: f32,
}

fn place(batch: &mut StaticBatch, p: &Prop<'_>, tint: [f32; 4]) {
    let m = Mat4::from_scale_rotation_translation(Vec3::splat(p.scale), Quat::from_rotation_y(p.yaw), p.pos);
    // Anything beyond the back wall is yard scenery: always sunlit.
    let receive_shadow = p.pos.z > -CELL_D - WALL - 0.5;
    batch.add_model(p.model, DVec3::ZERO, m, DrawParams { tint, receive_shadow, ..Default::default() });
}

/// The four GLB nodes share the same sill origin. Their names select the
/// sidecar texture sets, leaving ATLAS's generic glTF cache unchanged.
fn cell_window(r: &mut Renderer, a: &Assets) -> Result<Model, String> {
    use crate::assets::Surface::*;
    // Account for the recessed frame and unshadowed interior fills.
    a.dressed_model(r, "custom/cell_window/cell_window.glb", &[
        ("steel", Pbr([0.34, 0.31, 0.29, 1.0])),
        ("plaster", Pbr([0.19, 0.18, 0.17, 1.0])),
        ("stone", Pbr([0.50, 0.47, 0.43, 1.0])),
        ("oxide", Solid([0.086, 0.057, 0.039, 1.0])),
    ], &[])
}

/// Block 09 from outside, matching the compound's cell houses: the north
/// and west faces, a barred slit window per cell (dark glass in a steel
/// frame; only the player's is a real opening), string courses, plinth and
/// a roof membrane with a parapet.
fn facade(b: &mut Builder, m: &Mats) {
    let (zs, zn) = (-CELL_D - WALL, HALL_D + CELL_D + WALL);
    let xe = HALL_X + 0.3;
    b.geo(m.facade).cuboid(Vec3::new(-xe, -0.25, zn), Vec3::new(xe, ROOF_Y, zn + 0.01), 4.0, 32, &flat);
    b.geo(m.facade).cuboid(Vec3::new(-xe - 0.01, -0.25, zs), Vec3::new(-xe, ROOF_Y, zn), 4.0, 1, &flat);
    for (z, out) in [(zs, -1.0f32), (zn, 1.0)] {
        for k in -CELLS_EACH_SIDE..=CELLS_EACH_SIDE {
            for t in 0..2 {
                if k == 0 && t == 0 && out < 0.0 {
                    continue;
                }
                let x = k as f32 * PITCH;
                let (y0, y1) = (t as f32 * TIER + 1.95, t as f32 * TIER + 2.55);
                let (za, zb) = (z, z + out * 0.02);
                let (za, zb) = (za.min(zb), za.max(zb));
                b.geo(m.glass).solid(Vec3::new(x - 0.35, y0, za), Vec3::new(x + 0.35, y1, zb), 1.0, &flat);
                let g = b.geo(m.metal);
                let (fa, fb) = (z.min(z + out * 0.05), z.max(z + out * 0.05));
                for (lo, hi) in [
                    (Vec3::new(x - 0.4, y0 - 0.05, fa), Vec3::new(x + 0.4, y0, fb)),
                    (Vec3::new(x - 0.4, y1, fa), Vec3::new(x + 0.4, y1 + 0.05, fb)),
                    (Vec3::new(x - 0.4, y0, fa), Vec3::new(x - 0.35, y1, fb)),
                    (Vec3::new(x + 0.35, y0, fa), Vec3::new(x + 0.4, y1, fb)),
                ] {
                    g.solid(lo, hi, 1.0, &flat);
                }
                for i in 1..5 {
                    let bx = x - 0.35 + 0.14 * i as f32;
                    g.solid(Vec3::new(bx - 0.012, y0, fa), Vec3::new(bx + 0.012, y1, fb), 1.0, &flat);
                }
                let (sa, sb) = (z.min(z + out * 0.1), z.max(z + out * 0.1));
                b.geo(m.facade).solid(Vec3::new(x - 0.45, y0 - 0.12, sa), Vec3::new(x + 0.45, y0 - 0.05, sb), 1.0, &flat);
            }
        }
        // String course between the tiers and a plinth.
        let (ca, cb) = (z.min(z + out * 0.08), z.max(z + out * 0.08));
        b.geo(m.facade).solid(Vec3::new(-xe, TIER - 0.15, ca), Vec3::new(xe, TIER + 0.03, cb), 4.0, &flat);
        let (pa, pb) = (z.min(z + out * 0.12), z.max(z + out * 0.12));
        b.geo(m.facade).solid(Vec3::new(-xe - 0.05, -0.3, pa), Vec3::new(xe + 0.05, 0.6, pb), 4.0, &flat);
    }
    // Roof membrane over the slab and the skylight frame, parapet around.
    let ry = ROOF_Y + 0.31;
    b.geo(m.roof).cuboid(Vec3::new(-xe, ry - 0.01, zs), Vec3::new(xe, ry, 0.6), 4.0, 8, &flat);
    b.geo(m.roof).cuboid(Vec3::new(-xe, ry - 0.01, 3.6), Vec3::new(xe, ry, zn), 4.0, 8, &flat);
    for (lo, hi) in [
        (Vec3::new(-xe, ry, zs), Vec3::new(xe, ry + 0.5, zs + 0.25)),
        (Vec3::new(-xe, ry, zn - 0.25), Vec3::new(xe, ry + 0.5, zn)),
        (Vec3::new(-xe, ry, zs), Vec3::new(-xe + 0.25, ry + 0.5, zn)),
        (Vec3::new(xe - 0.25, ry, zs), Vec3::new(xe, ry + 0.5, zn)),
    ] {
        b.geo(m.facade).solid(lo, hi, 4.0, &flat);
    }
}

/// Ground, perimeter wall and far massing south of the block, when the
/// compound isn't there.
fn backdrop(b: &mut Builder, m: &Mats) {
    b.geo(m.yard).cuboid(Vec3::new(-80.0, -0.25, -90.0), Vec3::new(80.0, -0.2, -CELL_D - WALL), 4.0, 8, &flat);
    let gw = b.geo(m.outer_wall);
    gw.solid(Vec3::new(-80.0, -0.2, -36.6), Vec3::new(80.0, 6.5, -36.0), 3.0, &flat);
    let gb = b.thin(m.bars, 0.06);
    for i in 0..160 {
        let x = -80.0 + i as f32;
        gb.cylinder(Vec3::new(x, 6.5, -36.3), Vec3::new(x, 7.3, -36.3), 0.03, 6, &flat);
    }
    let gr = b.geo(m.bars);
    for (y, z) in [(7.0, -36.3), (7.25, -36.25)] {
        gr.cylinder(Vec3::new(-80.0, y, z), Vec3::new(80.0, y, z), 0.12, 10, &flat);
    }
    // Far buildings beyond the wall (massing) for depth.
    let gf = b.geo(m.outer_wall);
    gf.solid(Vec3::new(-40.0, -0.2, -70.0), Vec3::new(-12.0, 14.0, -58.0), 6.0, &flat);
    gf.solid(Vec3::new(18.0, -0.2, -80.0), Vec3::new(44.0, 22.0, -64.0), 6.0, &flat);
}

/// `compound`: the Blender-built prison around Block 09 (it brings its
/// own ground, perimeter wall and backdrop, so the stand-ins here are left
/// out).
pub fn build(r: &mut Renderer, a: &mut Assets, kit: &Kit, compound: Option<StaticBatch>, props: &Props) -> Level {
    let m = load_mats(r, a, kit);
    let window = cell_window(r, a).map_err(|e| warn!("using procedural window: {e}")).ok();
    let mut b = Builder { authored_window: window.is_some(), geos: Vec::new(), thin: Vec::new(), instances: Vec::new(), colliders: Vec::new(), yard: false };

    // --- Cells: south row (player's row) on two tiers, north row on two tiers.
    for k in -CELLS_EACH_SIDE..=CELLS_EACH_SIDE {
        let cx = k as f32 * PITCH;
        cell_shell(&mut b, &m, cx, 0.0, false, k == 0);
        cell_shell(&mut b, &m, cx, TIER, false, false);
        cell_shell(&mut b, &m, cx, 0.0, true, false);
        cell_shell(&mut b, &m, cx, TIER, true, false);
    }
    let row_x = (CELLS_EACH_SIDE as f32 + 0.5) * PITCH;

    // --- Hall shell.
    let hall_shade = room_shade(0.0, ROOF_Y, -HALL_X, HALL_X, -0.2, HALL_D + 0.2);
    let hs: &dyn Fn(Vec3, Vec3) -> f32 = &hall_shade;
    b.geo(m.hall_floor).cuboid(Vec3::new(-HALL_X, -0.2, 0.0), Vec3::new(HALL_X, 0.0, HALL_D), 3.0, 8, hs);
    // Floor between the row ends and the end walls.
    for sx in [-1.0f32, 1.0] {
        let (x0, x1) = if sx < 0.0 { (-HALL_X, -row_x) } else { (row_x, HALL_X) };
        b.geo(m.hall_floor).cuboid(Vec3::new(x0, -0.2, -CELL_D - WALL), Vec3::new(x1, 0.0, 0.0), 3.0, 8, hs);
        b.geo(m.hall_floor).cuboid(Vec3::new(x0, -0.2, HALL_D), Vec3::new(x1, 0.0, HALL_D + CELL_D + WALL), 3.0, 8, hs);
        // End wall with a tall barred window.
        let wx = sx * HALL_X;
        let (fx0, fx1, face) = if sx < 0.0 { (wx - 0.3, wx, 2) } else { (wx, wx + 0.3, 1) };
        let zw = (HALL_D * 0.5 - 1.5, HALL_D * 0.5 + 1.5);
        let g = b.geo(m.block);
        g.cuboid(Vec3::new(fx0, 0.0, -CELL_D - WALL), Vec3::new(fx1, ROOF_Y, zw.0), 2.0, face, hs);
        g.cuboid(Vec3::new(fx0, 0.0, zw.1), Vec3::new(fx1, ROOF_Y, HALL_D + CELL_D + WALL), 2.0, face, hs);
        // The east end opens onto the main corridor through a barred sally
        // gate (closed; the end wall's collider stays).
        let gate_top = if sx > 0.0 { 2.8 } else { 0.0 };
        g.cuboid(Vec3::new(fx0, gate_top, zw.0), Vec3::new(fx1, 4.0, zw.1), 2.0, face, hs);
        g.cuboid(Vec3::new(fx0, 7.2, zw.0), Vec3::new(fx1, ROOF_Y, zw.1), 2.0, face, hs);
        if sx > 0.0 {
            g.cuboid(Vec3::new(fx0, 0.0, zw.0 - 0.01), Vec3::new(fx1, gate_top, zw.0), 2.0, 32, hs);
            g.cuboid(Vec3::new(fx0, 0.0, zw.1), Vec3::new(fx1, gate_top, zw.1 + 0.01), 2.0, 16, hs);
            g.cuboid(Vec3::new(fx0, gate_top - 0.01, zw.0), Vec3::new(fx1, gate_top, zw.1), 2.0, 4, hs);
            let gm = b.geo(m.metal);
            let gx = wx + 0.15;
            gm.solid(Vec3::new(gx - 0.05, 0.0, zw.0), Vec3::new(gx + 0.05, gate_top, zw.0 + 0.1), 1.0, &flat);
            gm.solid(Vec3::new(gx - 0.05, 0.0, zw.1 - 0.1), Vec3::new(gx + 0.05, gate_top, zw.1), 1.0, &flat);
            gm.solid(Vec3::new(gx - 0.05, gate_top - 0.12, zw.0), Vec3::new(gx + 0.05, gate_top, zw.1), 1.0, &flat);
            for y in [0.12f32, 1.1, 2.0] {
                gm.solid(Vec3::new(gx - 0.03, y, zw.0), Vec3::new(gx + 0.03, y + 0.06, zw.1), 1.0, &flat);
            }
            let gb = b.thin(m.bars, BAR_THICKNESS);
            for i in 1..22 {
                let z = zw.0 + 3.0 * i as f32 / 22.0;
                gb.cylinder(Vec3::new(gx, 0.0, z), Vec3::new(gx, gate_top, z), 0.016, 6, &flat);
            }
        }
        let gb = b.thin(m.bars, 0.04);
        for i in 0..=12 {
            let z = zw.0 + 3.0 * i as f32 / 12.0;
            gb.cylinder(Vec3::new(wx, 4.0, z), Vec3::new(wx, 7.2, z), 0.02, 8, &flat);
        }
        for y in [4.8, 5.6, 6.4] {
            gb.solid(Vec3::new(wx - 0.03, y, zw.0), Vec3::new(wx + 0.03, y + 0.05, zw.1), 1.0, &flat);
        }
        b.collide(Vec3::new(fx0.min(fx1) - 0.1, 0.0, -CELL_D - WALL), Vec3::new(fx0.max(fx1) + 0.1, 0.0, HALL_D + CELL_D + WALL));
        // Row-end walls closing the cell rows.
        let ex = sx * row_x;
        let (ex0, ex1) = if sx < 0.0 { (ex - 0.25, ex) } else { (ex, ex + 0.25) };
        let g = b.geo(m.block);
        g.solid(Vec3::new(ex0, 0.0, -CELL_D - WALL), Vec3::new(ex1, TIER * 2.0, 0.0), 2.0, hs);
        g.solid(Vec3::new(ex0, 0.0, HALL_D), Vec3::new(ex1, TIER * 2.0, HALL_D + CELL_D + WALL), 2.0, hs);
    }
    // Outer back walls of both rows (outside faces) and the space above tier 2.
    // The outward face is invisible from inside but casts shadows. Leave
    // the same opening as the inner wall, including in the fallback shell.
    let w = WINDOW_HALF_WIDTH;
    for (x0, y0, x1, y1) in [
        (-HALL_X, 0.0, -w, ROOF_Y),
        (w, 0.0, HALL_X, ROOF_Y),
        (-w, 0.0, w, WINDOW.y - WINDOW_HALF_HEIGHT),
        (-w, WINDOW.y + WINDOW_HALF_HEIGHT, w, ROOF_Y),
    ] {
        let z = -CELL_D - WALL;
        let y0 = if y0 == 0.0 { -0.25 } else { y0 };
        b.geo(m.facade).cuboid(Vec3::new(x0, y0, z - 0.01), Vec3::new(x1, y1, z), 4.0, 16, &flat);
    }
    facade(&mut b, &m);
    let g = b.geo(m.block);
    g.cuboid(Vec3::new(-HALL_X, TIER * 2.0, -CELL_D - WALL), Vec3::new(HALL_X, ROOF_Y, 0.0), 2.0, 32, hs);
    g.cuboid(Vec3::new(-HALL_X, TIER * 2.0, HALL_D), Vec3::new(HALL_X, ROOF_Y, HALL_D + CELL_D + WALL), WALL_TILE, 16, hs);
    g.cuboid(Vec3::new(-HALL_X, TIER * 2.0 - 0.05, -CELL_D - WALL), Vec3::new(HALL_X, TIER * 2.0, 0.12), 2.0, 4, hs);
    g.cuboid(Vec3::new(-HALL_X, TIER * 2.0 - 0.05, HALL_D - 0.12), Vec3::new(HALL_X, TIER * 2.0, HALL_D + CELL_D + WALL), 2.0, 4, hs);
    // Painted over the north tier (tools/building/materials.py).
    if let Some(sign) = kit.sign("sign_block09") {
        let map = |p: Vec3| Vec2::new((p.x + 4.0) / 8.0, (8.0 - p.y) / 2.0);
        b.geo(sign).quad_mapped(Vec3::new(3.4, TIER * 2.0 + 0.05, HALL_D - 0.004), Vec3::new(-6.8, 0.0, 0.0), Vec3::new(0.0, 1.5, 0.0), &map, hs);
    }
    // Slab over the cell rows (blocks the sun except through skylights).
    b.geo(m.ceiling).cuboid(Vec3::new(-HALL_X, TIER * 2.0, -CELL_D - WALL), Vec3::new(HALL_X, TIER * 2.0 + 0.3, 0.12), 2.0, 8 | 4, &flat);
    b.geo(m.ceiling).cuboid(Vec3::new(-HALL_X, TIER * 2.0, HALL_D - 0.12), Vec3::new(HALL_X, TIER * 2.0 + 0.3, HALL_D + CELL_D + WALL), 2.0, 8 | 4, &flat);

    // Roof with skylight strips; beams cross the openings.
    let (sk0, sk1) = (0.6, 3.6);
    let g = b.geo(m.ceiling);
    g.cuboid(Vec3::new(-HALL_X, ROOF_Y, -CELL_D - WALL), Vec3::new(HALL_X, ROOF_Y + 0.3, sk0), 3.0, 4 | 8, &flat);
    g.cuboid(Vec3::new(-HALL_X, ROOF_Y, sk1), Vec3::new(HALL_X, ROOF_Y + 0.3, HALL_D + CELL_D + WALL), 3.0, 4 | 8, &flat);
    let gm = b.geo(m.metal);
    let mut x = -HALL_X;
    while x <= HALL_X + 0.01 {
        gm.solid(Vec3::new(x - 0.12, ROOF_Y - 0.35, sk0), Vec3::new(x + 0.12, ROOF_Y + 0.3, sk1), 1.0, &flat);
        x += 2.5;
    }
    for z in [sk0 + 1.0, sk0 + 2.0] {
        gm.solid(Vec3::new(-HALL_X, ROOF_Y - 0.1, z - 0.04), Vec3::new(HALL_X, ROOF_Y + 0.05, z + 0.04), 1.0, &flat);
    }
    // Big trusses across the hall.
    let mut x = -HALL_X + 2.5;
    while x < HALL_X {
        gm.solid(Vec3::new(x - 0.15, ROOF_Y - 0.6, -0.1), Vec3::new(x + 0.15, ROOF_Y - 0.3, HALL_D + 0.1), 1.0, &flat);
        x += 5.0;
    }

    // --- Tier-2 walkways with railings, and a stair at the east end.
    for north in [false, true] {
        let (z0, z1, rz) = if north { (HALL_D - 1.3, HALL_D, HALL_D - 1.3) } else { (0.0, 1.3, 1.3) };
        b.geo(m.grate).solid(Vec3::new(-row_x, TIER - 0.12, z0), Vec3::new(row_x, TIER, z1), 1.0, &flat);
        b.geo(m.metal).solid(Vec3::new(-row_x, TIER - 0.32, rz - 0.06), Vec3::new(row_x, TIER - 0.12, rz + 0.06), 1.0, &flat);
        let gr = b.geo(m.railing);
        gr.cylinder(Vec3::new(-row_x, TIER + 1.05, rz), Vec3::new(row_x, TIER + 1.05, rz), 0.03, 10, &flat);
        gr.cylinder(Vec3::new(-row_x, TIER + 0.55, rz), Vec3::new(row_x, TIER + 0.55, rz), 0.018, 8, &flat);
        let mut x = -row_x;
        while x <= row_x + 0.01 {
            gr.cylinder(Vec3::new(x, TIER, rz), Vec3::new(x, TIER + 1.05, rz), 0.022, 8, &flat);
            x += 1.4;
        }
        // Support columns down to the hall floor.
        let mut x = -row_x + PITCH * 0.5;
        while x < row_x {
            b.geo(m.metal).solid(Vec3::new(x - 0.09, 0.0, rz - 0.09), Vec3::new(x + 0.09, TIER - 0.12, rz + 0.09), 1.0, &flat);
            b.collide(Vec3::new(x - 0.12, 0.0, rz - 0.12), Vec3::new(x + 0.12, 0.0, rz + 0.12));
            x += PITCH * 2.0;
        }
    }
    // Stair (east end) up to the north walkway.
    let steps = 18;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let x = row_x - 0.4 - t * 5.4;
        let y = TIER * (i + 1) as f32 / steps as f32;
        b.geo(m.grate).solid(Vec3::new(x - 0.3, y - 0.05, HALL_D - 2.5), Vec3::new(x + 0.02, y, HALL_D - 1.3), 1.0, &flat);
    }
    b.geo(m.metal).solid(Vec3::new(row_x - 5.9, 0.0, HALL_D - 2.56), Vec3::new(row_x - 0.3, 0.12, HALL_D - 2.5), 1.0, &flat);
    b.collide(Vec3::new(row_x - 6.0, 0.0, HALL_D - 2.6), Vec3::new(row_x, 0.0, HALL_D));

    // --- Hall details: painted floor lines, guard station.
    let gy = b.geo(m.railing);
    gy.solid(Vec3::new(-row_x, 0.001, 2.0), Vec3::new(row_x, 0.004, 2.08), 1.0, &flat);
    gy.solid(Vec3::new(-row_x, 0.001, HALL_D - 2.08), Vec3::new(row_x, 0.004, HALL_D - 2.0), 1.0, &flat);

    // --- Yard outside the cell window: ground, perimeter wall, razor wire.
    b.yard = true;
    if compound.is_none() {
        backdrop(&mut b, &m);
    }
    b.yard = false;
    // --- Fixtures: cell lamp, hall lamps (emissive) + lights.
    let mut lights = Vec::new();
    let gl = b.geo(m.lamp);
    gl.solid(Vec3::new(-0.08, CELL_H - 0.05, -2.6), Vec3::new(0.08, CELL_H - 0.01, -1.4), 1.0, &flat);
    b.geo(m.metal).solid(Vec3::new(-0.12, CELL_H - 0.01, -2.65), Vec3::new(0.12, CELL_H, -1.35), 1.0, &flat);
    lights.push(Light { position: DVec3::new(0.0, (CELL_H - 0.25) as f64, -2.0), color: Vec3::new(0.71, 0.83, 1.0) * 0.95, radius: 5.0, spot: None });
    // Broad morning bounce from the window reveal and the opposite wall.
    lights.push(Light { position: DVec3::new(-0.42, 2.20, -3.84), color: Vec3::new(1.0, 0.73, 0.50) * 9.7, radius: 4.1, spot: None });
    lights.push(Light { position: DVec3::new(1.21, 1.78, -2.88), color: Vec3::new(1.0, 0.76, 0.59) * 1.3, radius: 3.15, spot: None });
    let mut x = -12.5f32;
    while x <= 12.6 {
        for z in [3.0f32, 7.0] {
            let g = b.geo(m.lamp);
            g.solid(Vec3::new(x - 0.6, 6.95, z - 0.07), Vec3::new(x + 0.6, 7.0, z + 0.07), 1.0, &flat);
            b.geo(m.dark).solid(Vec3::new(x - 0.65, 7.0, z - 0.12), Vec3::new(x + 0.65, 7.08, z + 0.12), 1.0, &flat);
            b.geo(m.dark).cylinder(Vec3::new(x, 7.08, z), Vec3::new(x, ROOF_Y - 0.6, z), 0.008, 4, &flat);
            lights.push(Light { position: DVec3::new(x as f64, 6.6, z as f64), color: Vec3::new(1.0, 0.95, 0.85) * 30.0, radius: 16.0, spot: None });
        }
        x += 5.0;
    }
    // Tier-2 walkway lamps over the cell fronts.
    for k in (-CELLS_EACH_SIDE..=CELLS_EACH_SIDE).step_by(2) {
        let x = k as f32 * PITCH;
        b.geo(m.lamp_warm).solid(Vec3::new(x - 0.25, TIER - 0.17, 0.5), Vec3::new(x + 0.25, TIER - 0.13, 0.62), 1.0, &flat);
        lights.push(Light { position: DVec3::new(x as f64, (TIER - 0.4) as f64, 0.9), color: Vec3::new(1.0, 0.8, 0.55) * 4.0, radius: 5.5, spot: None });
    }

    // --- Modelled props (tools/blender/props.py), merged into the shells.
    let quarter_turn = std::f32::consts::FRAC_PI_2;
    let station = props.place(&mut b, "guard_desk", Vec3::new(-7.0, 0.0, 5.0), -quarter_turn)
        && props.place(&mut b, "office_chair", Vec3::new(-7.65, 0.0, 5.1), -quarter_turn + 0.25);
    let dayroom = [3.5f32, 7.5].into_iter().all(|x| props.place(&mut b, "dayroom_table", Vec3::new(x, 0.0, 5.0), 0.3 * x));
    b.yard = true;
    let towers = [(-14.0f32, -33.0f32, 0.6f32), (26.0, -33.0, -0.4)].into_iter().all(|(x, z, yaw)| props.place(&mut b, "watchtower", Vec3::new(x, -0.2, z), yaw));
    b.yard = false;

    // --- Upload shells.
    let mut batch = StaticBatch::new();
    let mut yard_batch = StaticBatch::new();
    for (mat_id, yard, geo) in &b.geos {
        if geo.is_empty() {
            continue;
        }
        let (target, params) = if *yard { (&mut yard_batch, DrawParams { receive_shadow: false, ..Default::default() }) } else { (&mut batch, DrawParams::default()) };
        match r.create_mesh(&geo.vertices, &geo.indices) {
            Ok(mesh) => target.add_mesh(mesh, *mat_id, DVec3::ZERO, Mat4::IDENTITY, params),
            Err(e) => warn!("level mesh: {e}"),
        }
    }
    for (mat_id, yard, thickness, geo) in &b.thin {
        let base = DrawParams { thickness: *thickness, ..Default::default() };
        let (target, params) = if *yard { (&mut yard_batch, DrawParams { receive_shadow: false, ..base }) } else { (&mut batch, base) };
        for (_, part) in crate::arch::split_cells(geo, crate::arch::THIN_CELL) {
            match r.create_mesh(&part.vertices, &part.indices) {
                Ok(mesh) => target.add_mesh(mesh, *mat_id, DVec3::ZERO, Mat4::IDENTITY, params),
                Err(e) => warn!("level thin mesh: {e}"),
            }
        }
    }
    for &(mesh, material, matrix, yard, range) in &b.instances {
        let lod = DrawParams { max_distance: range.max, min_distance: range.min, shadow_distance: range.shadow, ..Default::default() };
        let (target, params) = if yard { (&mut yard_batch, DrawParams { receive_shadow: false, ..lod }) } else { (&mut batch, lod) };
        target.add_mesh(mesh, material, DVec3::ZERO, matrix, params);
    }

    // --- Sliding door (its own mesh, moved at runtime).
    let mut door_geo = Geo::default();
    bar_row(&mut door_geo, 0.0, DOOR_W, 0.0, 0.0, CELL_H - 0.45, 0.13);
    door_geo.solid(Vec3::new(-0.03, 0.0, -0.025), Vec3::new(0.03, CELL_H - 0.4, 0.025), 1.0, &flat);
    door_geo.solid(Vec3::new(DOOR_W - 0.03, 0.0, -0.025), Vec3::new(DOOR_W + 0.03, CELL_H - 0.4, 0.025), 1.0, &flat);
    // Lock box.
    door_geo.solid(Vec3::new(DOOR_W - 0.16, 1.0, -0.05), Vec3::new(DOOR_W + 0.02, 1.25, 0.05), 1.0, &flat);
    let door = match r.create_mesh(&door_geo.vertices, &door_geo.indices) {
        Ok(mesh) => vec![(mesh, m.bars)],
        Err(e) => {
            warn!("door mesh: {e}");
            Vec::new()
        }
    };
    b.collide(Vec3::new(DOOR_X0, 0.0, DOOR_Z - 0.04), Vec3::new(DOOR_X0 + DOOR_W, 0.0, DOOR_Z + 0.04));
    let door_collider = b.colliders.len() - 1;

    // --- Props.
    let fab = "fab/free_prison_cell_sampler/FreePrisonCellSampler-glb/glb";
    let load = |r: &mut Renderer, a: &Assets, p: &str| a.optional_model(r, p, PROP_TEXTURES);
    let bunk = load(r, a, &format!("{fab}/SM_PJ_Cells_WallSteelBunk_clean.glb"));
    let bunk_old = load(r, a, &format!("{fab}/SM_PJ_Cells_WallSteelBunk_abandoned.glb"));
    let mattress = load(r, a, &format!("{fab}/SM_PJ_Cells_Mattress_clean.glb"));
    let mattress_old = load(r, a, &format!("{fab}/SM_PJ_Cells_Mattress_abandoned.glb"));
    let bedroll = load(r, a, &format!("{fab}/SM_PJ_Cells_Bedroll_clean.glb"));
    let toilet = load(r, a, &format!("{fab}/SM_PJ_Cells_ToiletSinkCombo_clean.glb"));
    let toilet_dirty = load(r, a, &format!("{fab}/SM_PJ_Cells_ToiletSinkCombo_dirty.glb"));
    let mirror = load(r, a, &format!("{fab}/SM_PJ_Cells_WallSteelMirror_dirty.glb"));
    let shelf = load(r, a, &format!("{fab}/SM_PJ_Cells_WallCellShelf_clean.glb"));
    let stool = load(r, a, &format!("{fab}/SM_PJ_Cells_CellStool_clean.glb"));
    let casefile = load(r, a, &format!("{fab}/SM_PJ_Interrogation_CaseFile_clean.glb"));
    let jumpsuit = load(r, a, "fab/psx_prison_cell_block/glb/jumpsuit_folded.glb");
    let props = "fab/abandoned_prison_props/GLB";
    let table = load(r, a, &format!("{props}/18_mess_table.glb"));
    let desk = load(r, a, &format!("{props}/18_guard_desk.glb"));
    let chair = load(r, a, &format!("{props}/18_guard_chair.glb"));
    let tower = load(r, a, &format!("{props}/18_watchtower.glb"));
    let fence = load(r, a, &format!("{props}/18_perimeter_fence.glb"));
    let searchlight = load(r, a, &format!("{props}/18_searchlight.glb"));
    let bench = load(r, a, &format!("{props}/18_prison_bench.glb"));
    let camera = load(r, a, "polyhaven/models/security_camera_01/security_camera_01_4k.gltf");
    let clock = load(r, a, "polyhaven/models/wall_clock/wall_clock_2k.gltf");
    let trash = load(r, a, "polyhaven/models/metal_trash_can/metal_trash_can_2k.gltf");
    let broom = load(r, a, "polyhaven/models/plastic_broom/plastic_broom_2k.gltf");
    let crate_ = load(r, a, "polyhaven/models/plastic_crate_01/plastic_crate_01_2k.gltf");

    let hw = CELL_W * 0.5;
    let white = [1.0; 4];
    let put = |batch: &mut StaticBatch, model: &Option<Model>, pos: Vec3, yaw: f32, tint: [f32; 4]| {
        if let Some(model) = model {
            place(batch, &Prop { model, pos, yaw, scale: 1.0 }, tint);
        }
    };
    put(&mut batch, &window, WINDOW - Vec3::Y * WINDOW_HALF_HEIGHT, 0.0, white);
    let quarter = std::f32::consts::FRAC_PI_2;
    for k in -CELLS_EACH_SIDE..=CELLS_EACH_SIDE {
        for (tier, north) in [(0.0, false), (TIER, false), (0.0, true), (TIER, true)] {
            let cx = k as f32 * PITCH;
            let player = k == 0 && tier == 0.0 && !north;
            // Per-cell variation.
            let h = ((k + 7) * 31 + tier as i32 * 7 + north as i32 * 13) as u32;
            let (bx, yaw_in, zc) = if north { (cx + hw, -quarter, HALL_D + 2.4) } else { (cx - hw, quarter, -2.4) };
            let bunk_m = if player || !h.is_multiple_of(3) { &bunk } else { &bunk_old };
            put(&mut batch, bunk_m, Vec3::new(bx, tier + BUNK_Y, zc), yaw_in, white);
            let mx = if north { bx - 0.38 } else { bx + 0.38 };
            let mat_m = if player || h % 4 != 1 { &mattress } else { &mattress_old };
            let canvas = if player { [0.23, 0.26, 0.29, 1.0] } else { white };
            put(&mut batch, mat_m, Vec3::new(mx, tier + BUNK_Y + 0.19, zc), 0.0, canvas);
            let pz = if north { zc + 0.68 } else { zc - 0.68 };
            put(&mut batch, &bedroll, Vec3::new(mx, tier + SEAT_Y, pz), 0.12, canvas);
            // Toilet/sink against the back wall, opposite corner.
            let (tx, tz, tyaw) = if north { (cx - hw + 0.42, HALL_D + CELL_D - 0.4, std::f32::consts::PI) } else { (cx + hw - 0.42, -CELL_D + 0.4, 0.0) };
            let t_m = if !player && h.is_multiple_of(2) { &toilet } else { &toilet_dirty };
            let steel = if player { [0.067, 0.061, 0.054, 1.0] } else { white };
            put(&mut batch, t_m, Vec3::new(tx, tier, tz), tyaw, steel);
            if player {
                put(&mut batch, &mirror, Vec3::new(tx, 1.45, -CELL_D), 0.0, steel);
                put(&mut batch, &shelf, Vec3::new(cx + hw, 1.55, -1.7), -quarter, white);
                put(&mut batch, &jumpsuit, Vec3::new(cx + hw - 0.14, 1.68, -1.7), -quarter, white);
                put(&mut batch, &casefile, Vec3::new(cx + hw - 0.14, 1.75, -1.72), -quarter + 0.2, white);
                put(&mut batch, &stool, Vec3::new(cx + 0.75, 0.0, -1.0), 0.4, white);
            }
        }
    }
    // Colliders for the player's cell furniture.
    b.collide_low(Vec3::new(-hw, 0.0, -2.4 - 1.0), Vec3::new(-hw + 0.76, 0.0, -2.4 + 1.0));
    b.collide_low(Vec3::new(hw - 0.75, 0.0, -CELL_D), Vec3::new(hw, 0.0, -CELL_D + 0.8));
    b.collide_low(Vec3::new(0.6, 0.0, -1.15), Vec3::new(0.9, 0.0, -0.85));

    // Guard station and mess tables in the hall.
    if !station {
        put(&mut batch, &desk, Vec3::new(-7.0, 0.0, 5.0), quarter, white);
        put(&mut batch, &chair, Vec3::new(-7.6, 0.0, 5.0), quarter, white);
    }
    b.collide_low(Vec3::new(-7.5, 0.0, 4.15), Vec3::new(-6.5, 0.0, 5.85));
    for x in [3.5f32, 7.5] {
        if dayroom {
            b.collide_low(Vec3::new(x - 0.95, 0.0, 4.05), Vec3::new(x + 0.95, 0.0, 5.95));
            continue;
        }
        put(&mut batch, &table, Vec3::new(x, 0.0, 5.0), 0.0, white);
        put(&mut batch, &bench, Vec3::new(x, 0.0, 3.95), 0.0, white);
        put(&mut batch, &bench, Vec3::new(x, 0.0, 6.05), std::f32::consts::PI, white);
        b.collide_low(Vec3::new(x - 1.25, 0.0, 3.75), Vec3::new(x + 1.25, 0.0, 6.25));
    }
    put(&mut batch, &trash, Vec3::new(-row_x + 0.6, 0.0, 1.9), 0.0, white);
    put(&mut batch, &broom, Vec3::new(-row_x + 0.4, 0.0, 2.6), 0.3, white);
    put(&mut batch, &crate_, Vec3::new(row_x - 0.8, 0.0, 1.8), 0.2, white);
    put(&mut batch, &camera, Vec3::new(0.0, 6.3, HALL_D - 0.05), std::f32::consts::PI, white);
    put(&mut batch, &camera, Vec3::new(-HALL_X + 0.35, 6.0, 1.5), quarter, white);
    put(&mut batch, &clock, Vec3::new(HALL_X - 0.32, 3.4, 8.0), -quarter, white);
    // Yard: towers, fence line, searchlight.
    let batch_main = std::mem::replace(&mut batch, yard_batch);
    if !towers {
        put(&mut batch, &tower, Vec3::new(-14.0, -0.2, -33.0), 0.6, white);
        put(&mut batch, &tower, Vec3::new(26.0, -0.2, -33.0), -0.4, white);
        put(&mut batch, &searchlight, Vec3::new(-14.0, 5.7, -33.0), 2.6, white);
    }
    let mut x = -30.0f32;
    while x < 30.0 {
        put(&mut batch, &fence, Vec3::new(x, -0.2, -22.0), 0.0, white);
        x += 3.2;
    }
    let mut yard = std::mem::replace(&mut batch, batch_main);
    r.seal_batch(&mut batch);
    r.seal_batch(&mut yard);

    let spots = vec![
        Interactable { spot: Spot::Bed, stand: Vec3::new(-0.35, 0.0, -2.4), focus: Vec3::new(-0.9, 0.6, -2.4), radius: 1.0 },
        Interactable { spot: Spot::Sink, stand: Vec3::new(hw - 0.45, 0.0, -CELL_D + 1.15), focus: Vec3::new(hw - 0.42, 1.0, -CELL_D + 0.3), radius: 0.9 },
        Interactable { spot: Spot::Door, stand: Vec3::new(DOOR_X0 + DOOR_W * 0.5, 0.0, -0.55), focus: Vec3::new(DOOR_X0 + DOOR_W * 0.5, 1.2, 0.1), radius: 0.9 },
        Interactable { spot: Spot::Window, stand: Vec3::new(0.0, 0.0, -CELL_D + 0.7), focus: WINDOW, radius: 0.9 },
    ];

    Level {
        batch,
        yard,
        compound: compound.unwrap_or_default(),
        door,
        colliders: b.colliders,
        door_collider,
        lights,
        spots,
        sun_dir: Vec3::new(1.08, 0.91, -1.0).normalize_or_zero(),
    }
}

impl Level {
    /// Pushes a circle (XZ) out of every collider.
    pub fn collide(&self, pos: Vec2, radius: f32, door_open: bool) -> Vec2 {
        let mut p = pos;
        for (i, c) in self.colliders.iter().enumerate() {
            if door_open && i == self.door_collider {
                continue;
            }
            let q = Vec2::new(p.x.clamp(c.min.x, c.max.x), p.y.clamp(c.min.y, c.max.y));
            let d = p - q;
            let dist = d.length();
            if dist < radius {
                if dist > 1e-5 {
                    p = q + d / dist * radius;
                } else {
                    // Center inside the box: leave by the nearest side.
                    let opts = [(p.x - c.min.x, Vec2::new(c.min.x - radius, p.y)), (c.max.x - p.x, Vec2::new(c.max.x + radius, p.y)), (p.y - c.min.y, Vec2::new(p.x, c.min.y - radius)), (c.max.y - p.y, Vec2::new(p.x, c.max.y + radius))];
                    p = opts.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
                }
            }
        }
        p
    }

    /// Distance along a ray (XZ only, walls are full height inside) to the
    /// first collider, for keeping the camera inside the room.
    pub fn ray_xz(&self, from: Vec2, to: Vec2, door_open: bool) -> f32 {
        let d = to - from;
        let len = d.length();
        if len < 1e-5 {
            return 1.0;
        }
        let mut best = 1.0f32;
        for (i, c) in self.colliders.iter().enumerate() {
            if c.low || (door_open && i == self.door_collider) {
                continue;
            }
            // Slab test.
            let mut t0 = 0.0f32;
            let mut t1 = 1.0f32;
            let mut hit = true;
            for axis in 0..2 {
                let (o, dd, lo, hi) = if axis == 0 { (from.x, d.x, c.min.x, c.max.x) } else { (from.y, d.y, c.min.y, c.max.y) };
                if dd.abs() < 1e-8 {
                    if o < lo || o > hi {
                        hit = false;
                        break;
                    }
                } else {
                    let (a, b) = ((lo - o) / dd, (hi - o) / dd);
                    t0 = t0.max(a.min(b));
                    t1 = t1.min(a.max(b));
                    if t0 > t1 {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && t0 > 0.0 {
                best = best.min(t0);
            }
        }
        best
    }
}
