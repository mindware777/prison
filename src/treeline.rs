//! The forest beyond the perimeter: a band of pines and aspens outside the
//! outer fence, seen over the wall from the yard. Each tree is two crossed
//! alpha-cut cards from the foliage atlas of Sierra Water by Rehan
//! (CC BY 4.0, see THIRD_PARTY_ASSETS.md), lit with radial normals so a
//! card shades like a round crown.

use crate::assets::Assets;
use crate::geo::Geo;
use atlas::asset::Vertex;
use atlas::math::{DVec3, Mat4, Vec3};
use atlas::render::{DrawParams, Renderer, StaticBatch};
use atlas::warn;

const ATLAS: &str = "sierra/forest.png";
const ATLAS_SIZE: (f32, f32) = (2048.0, 2560.0);
/// Tree sprites in the atlas (px): left, top, right, bottom (the trunk
/// base) and the trunk's x. Five conifers, then an aspen.
const TREES: [[f32; 5]; 6] = [
    [35.0, 9.0, 280.0, 1017.0, 160.0],
    [328.0, 8.0, 617.0, 1017.0, 480.0],
    [674.0, 8.0, 931.0, 1017.0, 800.0],
    [997.0, 6.0, 1259.0, 1020.0, 1145.0],
    [1304.0, 7.0, 1576.0, 1017.0, 1440.0],
    [1607.0, 56.0, 1905.0, 1020.0, 1760.0],
];

/// Perimeter wall center line (tools/building/plan.py `PERIMETER`).
const WALL: (f32, f32, f32, f32) = (-74.0, 114.0, -36.3, 224.0);
/// Ground outside the buildings (plan.py `GROUND`).
const GROUND: f32 = -0.2;
/// The band: from this far outside the wall (past the outer fence and the
/// light poles) to `FAR`.
const NEAR: f32 = 38.0;
const FAR: f32 = 200.0;
/// Jittered grid spacing (m): one candidate tree per cell.
const SPACING: f32 = 6.0;
/// Chunk size (m) for frustum culling.
const CHUNK: f32 = 80.0;

/// Deterministic hash of a grid cell and a channel, in [0, 1).
fn hash(x: i32, z: i32, k: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xd816_3841) ^ k.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise with features about `scale` meters across.
fn noise(x: f32, z: f32, scale: f32) -> f32 {
    let (fx, fz) = (x / scale, z / scale);
    let (ix, iz) = (fx.floor() as i32, fz.floor() as i32);
    let (tx, tz) = (fx - ix as f32, fz - iz as f32);
    let (sx, sz) = (tx * tx * (3.0 - 2.0 * tx), tz * tz * (3.0 - 2.0 * tz));
    let v = |dx, dz| hash(ix + dx, iz + dz, 7);
    let a = v(0, 0) + (v(1, 0) - v(0, 0)) * sx;
    let b = v(0, 1) + (v(1, 1) - v(0, 1)) * sx;
    a + (b - a) * sz
}

/// Distance (m) from the wall rectangle, 0 inside it.
fn outside(x: f32, z: f32) -> f32 {
    let dx = (WALL.0 - x).max(x - WALL.1).max(0.0);
    let dz = (WALL.2 - z).max(z - WALL.3).max(0.0);
    (dx * dx + dz * dz).sqrt()
}

/// Kept clear: the administration building, staff parking and front
/// approach north of the gate, and the service road east of the vehicle
/// sally port (plan.py, compound.py).
fn cleared(x: f32, z: f32) -> bool {
    let front = z > WALL.3 && z < 300.0 && x > -135.0 && x < 175.0;
    let service = x > WALL.1 && x < 162.0 && z > 172.0 && z < 300.0;
    front || service
}

/// Tree positions: (x, z, height, sprite, yaw, shade).
fn stand() -> Vec<(f32, f32, f32, usize, f32, f32)> {
    let mut trees = Vec::new();
    let r = NEAR.max(FAR);
    let (x0, x1) = ((WALL.0 - r) / SPACING, (WALL.1 + r) / SPACING);
    let (z0, z1) = ((WALL.2 - r) / SPACING, (WALL.3 + r) / SPACING);
    for gz in z0.floor() as i32..z1.ceil() as i32 {
        for gx in x0.floor() as i32..x1.ceil() as i32 {
            let x = (gx as f32 + hash(gx, gz, 1)) * SPACING;
            let z = (gz as f32 + hash(gx, gz, 2)) * SPACING;
            let d = outside(x, z);
            if !(NEAR..FAR).contains(&d) || cleared(x, z) {
                continue;
            }
            // Patches and clearings, thinning toward the fence.
            let edge = ((d - NEAR) / 25.0).min(1.0);
            let keep = noise(x, z, 55.0) * 0.8 + 0.35 * edge;
            if hash(gx, gz, 3) > keep {
                continue;
            }
            let sprite = if hash(gx, gz, 4) < 0.14 { 5 } else { (hash(gx, gz, 5) * 5.0) as usize % 5 };
            let height = if sprite == 5 { 11.0 + 6.0 * hash(gx, gz, 6) } else { 15.0 + 12.0 * hash(gx, gz, 6) };
            let yaw = hash(gx, gz, 8) * std::f32::consts::PI;
            let shade = 0.82 + 0.22 * hash(gx, gz, 9);
            trees.push((x, z, height, sprite, yaw, shade));
        }
    }
    trees
}

/// One tree: two crossed cards, each with both windings.
fn card(g: &mut Geo, base: Vec3, height: f32, sprite: usize, yaw: f32, shade: f32) {
    let [l, t, r, b, trunk] = TREES[sprite];
    let width = height * (r - l) / (b - t);
    let (left, right) = (width * (trunk - l) / (r - l), width * (r - trunk) / (r - l));
    let (u0, u1) = (l / ATLAS_SIZE.0, r / ATLAS_SIZE.0);
    let (v0, v1) = (t / ATLAS_SIZE.1, b / ATLAS_SIZE.1);
    for k in 0..2 {
        let a = yaw + k as f32 * std::f32::consts::FRAC_PI_2;
        let axis = Vec3::new(a.cos(), 0.0, a.sin());
        // Radial normals: the left edge faces left, the right edge right,
        // all tilted up, so the card shades like a rounded crown.
        let normal = |side: f32| (axis * (0.75 * side) + Vec3::Y * 0.6).normalize_or_zero();
        let color = |up: f32| {
            let c = ((0.55 + 0.45 * up) * shade * 255.0).clamp(0.0, 255.0) as u8;
            [c, c, c, 255]
        };
        let first = g.vertices.len() as u32;
        let corners = [(-left, 0.0, u0, v1), (right, 0.0, u1, v1), (right, height, u1, v0), (-left, height, u0, v0)];
        for (s, y, u, v) in corners {
            let p = base + axis * s + Vec3::Y * y;
            g.vertices.push(Vertex { position: p.to_array(), normal: normal(s.signum()).to_array(), uv: [u, v], color: color(y / height) });
        }
        g.indices.extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|i| first + i));
    }
}

/// Plants the forest into `batch`; nothing if the atlas is missing.
pub fn plant(r: &mut Renderer, a: &mut Assets, batch: &mut StaticBatch) {
    let Some(texture) = a.texture(r, ATLAS, 2048) else {
        warn!("treeline: {ATLAS} missing, no forest");
        return;
    };
    let material = match r.create_cutout_material(texture, [0.5, 0.6, 0.52, 1.0]) {
        Ok(m) => m,
        Err(e) => {
            warn!("treeline: {e}");
            return;
        }
    };
    let mut g = Geo::default();
    let trees = stand();
    for &(x, z, height, sprite, yaw, shade) in &trees {
        card(&mut g, Vec3::new(x, GROUND - 0.3, z), height, sprite, yaw, shade);
    }
    // Far outdoor scenery: outside the sun's shadow region, always sunlit.
    let params = DrawParams { cast_shadow: false, receive_shadow: false, ..Default::default() };
    for (cell, part) in crate::arch::split_cells(&g, CHUNK) {
        match r.create_mesh(&part.vertices, &part.indices) {
            Ok(mesh) => batch.add_mesh(mesh, material, DVec3::ZERO, Mat4::IDENTITY, params),
            Err(e) => warn!("treeline chunk {cell:?}: {e}"),
        }
    }
    atlas::info!("treeline: {} trees", trees.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_stays_outside_the_fence_and_off_the_roads() {
        let trees = stand();
        assert!(trees.len() > 1000 && trees.len() < 8000, "{}", trees.len());
        for &(x, z, h, sprite, ..) in &trees {
            assert!(outside(x, z) >= NEAR && !cleared(x, z));
            assert!(sprite < TREES.len() && (10.0..28.0).contains(&h));
        }
    }

    #[test]
    fn a_card_has_both_windings() {
        let mut g = Geo::default();
        card(&mut g, Vec3::ZERO, 20.0, 0, 0.3, 1.0);
        assert_eq!((g.vertices.len(), g.indices.len()), (8, 24));
        let top = g.vertices.iter().map(|v| v.position[1]).fold(0.0, f32::max);
        assert!((top - 20.0).abs() < 1e-4);
    }
}
