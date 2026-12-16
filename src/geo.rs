//! Procedural geometry with world-scaled UVs and baked corner darkening
//! (a stand-in for ambient occlusion until the engine has SSAO).

use atlas::asset::Vertex;
use atlas::math::{Vec2, Vec3};

/// Darkening term evaluated per vertex (0 = black, 1 = unoccluded).
pub type Shade<'a> = &'a dyn Fn(Vec3, Vec3) -> f32;

#[derive(Default)]
pub struct Geo {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Geo {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn vertex(&mut self, p: Vec3, n: Vec3, uv: Vec2, shade: f32) -> u32 {
        let c = (shade.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        self.vertices.push(Vertex { position: p.to_array(), normal: n.to_array(), uv: [uv.x, uv.y], color: [c, c, c, 255] });
        self.vertices.len() as u32 - 1
    }

    /// A quad from `o` spanning `u` and `v` (normal = u × v), subdivided
    /// so baked shading varies smoothly. `tile` is meters per texture
    /// repeat; UVs are world-anchored so neighbouring quads line up.
    pub fn quad(&mut self, o: Vec3, u: Vec3, v: Vec3, tile: f32, shade: Shade<'_>) {
        let n = u.cross(v).normalize_or_zero();
        let (ax, ay) = uv_axes(n);
        self.quad_mapped(o, u, v, &|p| Vec2::new(p.dot(ax) / tile, -p.dot(ay) / tile), shade);
    }

    /// As [`Geo::quad`], with UVs from `map(world position)`.
    pub fn quad_mapped(&mut self, o: Vec3, u: Vec3, v: Vec3, map: &dyn Fn(Vec3) -> Vec2, shade: Shade<'_>) {
        let n = u.cross(v).normalize_or_zero();
        let (lu, lv) = (u.length(), v.length());
        let (su, sv) = ((lu / 0.6).ceil().clamp(1.0, 24.0) as u32, (lv / 0.6).ceil().clamp(1.0, 24.0) as u32);
        let base = self.vertices.len() as u32;
        for j in 0..=sv {
            for i in 0..=su {
                let p = o + u * (i as f32 / su as f32) + v * (j as f32 / sv as f32);
                self.vertex(p, n, map(p), shade(p, n));
            }
        }
        let row = su + 1;
        for j in 0..sv {
            for i in 0..su {
                let a = base + j * row + i;
                self.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }
    }

    /// Axis-aligned box. `faces` bits: 1 -x, 2 +x, 4 -y, 8 +y, 16 -z, 32 +z.
    pub fn cuboid(&mut self, min: Vec3, max: Vec3, tile: f32, faces: u32, shade: Shade<'_>) {
        let d = max - min;
        let (x, y, z) = (Vec3::new(d.x, 0.0, 0.0), Vec3::new(0.0, d.y, 0.0), Vec3::new(0.0, 0.0, d.z));
        if faces & 1 != 0 {
            self.quad(min, z, y, tile, shade);
        }
        if faces & 2 != 0 {
            self.quad(Vec3::new(max.x, min.y, min.z), y, z, tile, shade);
        }
        if faces & 4 != 0 {
            self.quad(min, x, z, tile, shade);
        }
        if faces & 8 != 0 {
            self.quad(Vec3::new(min.x, max.y, min.z), z, x, tile, shade);
        }
        if faces & 16 != 0 {
            self.quad(min, y, x, tile, shade);
        }
        if faces & 32 != 0 {
            self.quad(Vec3::new(min.x, min.y, max.z), x, y, tile, shade);
        }
    }

    pub fn solid(&mut self, min: Vec3, max: Vec3, tile: f32, shade: Shade<'_>) {
        self.cuboid(min, max, tile, 63, shade);
    }

    /// Cylinder between two points (bars, pipes, rails).
    pub fn cylinder(&mut self, a: Vec3, b: Vec3, radius: f32, sides: u32, shade: Shade<'_>) {
        self.frustum(a, b, radius, radius, sides, shade);
    }

    /// Open cone section from `a` (radius `ra`) to `b` (radius `rb`).
    pub fn frustum(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: u32, shade: Shade<'_>) {
        let axis = (b - a).normalize_or_zero();
        let side = if axis.y.abs() < 0.9 { axis.cross(Vec3::Y).normalize_or_zero() } else { axis.cross(Vec3::X).normalize_or_zero() };
        let up = side.cross(axis);
        let len = (b - a).length();
        let slope = (ra - rb) / len.max(1e-6);
        let base = self.vertices.len() as u32;
        for i in 0..=sides {
            let t = i as f32 / sides as f32 * std::f32::consts::TAU;
            let radial = side * t.cos() + up * t.sin();
            let n = (radial + axis * slope).normalize_or_zero();
            for (k, (p, r)) in [(a, ra), (b, rb)].into_iter().enumerate() {
                let q = p + radial * r;
                self.vertex(q, n, Vec2::new(i as f32 / sides as f32, k as f32 * len), shade(q, n));
            }
        }
        for i in 0..sides {
            let v = base + i * 2;
            self.indices.extend_from_slice(&[v, v + 3, v + 2, v, v + 1, v + 3]);
        }
    }
}

impl Geo {
    /// Current (vertex, index) counts, for [`Geo::flip_since`].
    pub fn mark(&self) -> (usize, usize) {
        (self.vertices.len(), self.indices.len())
    }

    /// Turns everything emitted since `mark` inside out (the inner side
    /// of a lamp shade or a ring).
    pub fn flip_since(&mut self, mark: (usize, usize)) {
        for v in &mut self.vertices[mark.0..] {
            v.normal = v.normal.map(|c| -c);
        }
        for t in self.indices[mark.1..].as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
    }

    /// Flat disk facing `normal` (lamp lenses, porthole glass, caps).
    pub fn disk(&mut self, center: Vec3, normal: Vec3, radius: f32, sides: u32, shade: Shade<'_>) {
        let n = normal.normalize_or_zero();
        let side = if n.y.abs() < 0.9 { n.cross(Vec3::Y).normalize_or_zero() } else { n.cross(Vec3::X).normalize_or_zero() };
        let up = n.cross(side);
        let c = self.vertex(center, n, Vec2::splat(0.5), shade(center, n));
        for i in 0..=sides {
            let t = i as f32 / sides as f32 * std::f32::consts::TAU;
            let d = side * t.cos() + up * t.sin();
            let p = center + d * radius;
            self.vertex(p, n, Vec2::new(0.5 + 0.5 * t.cos(), 0.5 + 0.5 * t.sin()), shade(p, n));
        }
        for i in 0..sides {
            // side × up = n: rising angle is counter-clockwise from the front.
            self.indices.extend_from_slice(&[c, c + 1 + i, c + 2 + i]);
        }
    }
}

/// World-anchored UV axes of a face: the two world axes it spans (U, V).
pub fn uv_axes(n: Vec3) -> (Vec3, Vec3) {
    let a = n.abs();
    if a.y > a.x && a.y > a.z { (Vec3::X, Vec3::Z) } else if a.x > a.z { (Vec3::Z, Vec3::Y) } else { (Vec3::X, Vec3::Y) }
}

/// No darkening.
pub fn flat(_: Vec3, _: Vec3) -> f32 {
    1.0
}
