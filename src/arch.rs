//! Building kit shared by Block 09 and the other areas: the tiling PBR sets
//! made by `tools/building/materials.py`, painted wall signs, room shells
//! and the fixtures that dress them (lamps, pipes, rails, bars).
//!
//! Every set falls back to a flat color when its maps are missing, so the
//! game still runs without the generated textures.

use atlas::math::{DVec3, Mat4, Vec2, Vec3};
use atlas::render::{DrawParams, Light, MaterialDesc, MaterialId, MeshId, Renderer, StaticBatch, TextureId};
use atlas::warn;

use crate::assets::Assets;
use crate::geo::{Geo, Shade, flat, uv_axes};
use crate::level::Aabb;

const DIR: &str = "custom/building";
/// Meters per `wall_paint` repeat. Signs are composited on this grid
/// (`WALL_TILE` in tools/building/materials.py).
pub const WALL_TILE: f32 = 2.0;

/// A material and the meters per texture repeat it was made for.
#[derive(Clone, Copy)]
pub struct Set {
    pub mat: MaterialId,
    pub tile: f32,
    maps: Option<[TextureId; 3]>,
}

pub struct Kit {
    pub wall: Set,
    pub band: Set,
    pub floor: Set,
    pub cell_floor: Set,
    pub ceiling: Set,
    pub steel: Set,
    pub stainless: Set,
    pub rust: Set,
    pub grate: Set,
    pub tile: Set,
    pub brick: Set,
    pub concrete: Set,
    pub asphalt: Set,
    pub grass: Set,
    /// Neutral textile, hardwood and moulded plastic, tinted per use
    /// (tools/building/materials.py).
    pub fabric: Set,
    pub wood: Set,
    pub plastic: Set,
    /// Safety-yellow and dark-green enamel (steel_paint maps).
    pub yellow: Set,
    pub green: Set,
    pub rubber: MaterialId,
    pub glass: MaterialId,
    pub linen: MaterialId,
    pub orange: MaterialId,
    pub paint_white: MaterialId,
    pub paint_yellow: MaterialId,
    pub lamp: MaterialId,
    pub lamp_warm: MaterialId,
    pub led: MaterialId,
    signs: Vec<(&'static str, MaterialId)>,
}

fn flat_mat(r: &mut Renderer, color: [f32; 4], unlit: bool) -> MaterialId {
    r.create_material(&MaterialDesc { color, texture: None, unlit }).expect("material")
}

pub(crate) fn maps(r: &mut Renderer, a: &Assets, name: &str, max: u32) -> Result<[TextureId; 3], String> {
    let mut up = |kind: &str| -> Result<TextureId, String> {
        let file = format!("{DIR}/{name}_{kind}.png");
        let (px, w, h) = a.image(&file, max)?;
        if kind == "color" { r.create_texture(w, h, &px, &file) } else { r.create_data_texture(w, h, &px, &file) }.map_err(|e| e.to_string())
    };
    Ok([up("color")?, up("normal")?, up("orm")?])
}

pub(crate) fn pbr(r: &mut Renderer, maps: [TextureId; 3], color: [f32; 4]) -> MaterialId {
    r.create_pbr_material(&MaterialDesc { color, texture: Some(maps[0]), unlit: false }, maps[1], maps[2]).expect("material")
}

impl Set {
    /// The same maps under another tint (`fallback` without maps).
    pub fn tint(&self, r: &mut Renderer, color: [f32; 4], fallback: [f32; 4]) -> MaterialId {
        match self.maps {
            Some(m) => pbr(r, m, color),
            None => flat_mat(r, fallback, false),
        }
    }
}

impl Kit {
    pub fn load(r: &mut Renderer, a: &Assets) -> Kit {
        let mut set = |name: &str, tile: f32, max: u32, fallback: [f32; 4]| match maps(r, a, name, max) {
            Ok(m) => Set { mat: pbr(r, m, [1.0; 4]), tile, maps: Some(m) },
            Err(e) => {
                warn!("building set {name}: {e}");
                Set { mat: flat_mat(r, fallback, false), tile, maps: None }
            }
        };
        let wall = set("wall_paint", WALL_TILE, 2048, [0.72, 0.69, 0.62, 1.0]);
        let band = set("wall_band", WALL_TILE, 1024, [0.2, 0.27, 0.26, 1.0]);
        let floor = set("floor_polished", 4.0, 2048, [0.4, 0.4, 0.38, 1.0]);
        let cell_floor = set("floor_cell", 3.0, 2048, [0.45, 0.43, 0.4, 1.0]);
        let ceiling = set("ceiling", 3.0, 1024, [0.65, 0.64, 0.6, 1.0]);
        let steel = set("steel_paint", 1.5, 1024, [0.3, 0.35, 0.37, 1.0]);
        let stainless = set("stainless", 1.0, 1024, [0.66, 0.66, 0.66, 1.0]);
        let rust = set("rust", 2.0, 1024, [0.4, 0.22, 0.12, 1.0]);
        let grate = set("grate", 1.0, 1024, [0.35, 0.3, 0.27, 1.0]);
        let tile = set("tile", 1.2, 2048, [0.85, 0.86, 0.83, 1.0]);
        let brick = set("brick", 1.5, 2048, [0.45, 0.25, 0.18, 1.0]);
        let concrete = set("concrete_ext", 4.0, 2048, [0.6, 0.58, 0.54, 1.0]);
        let asphalt = set("asphalt", 5.0, 2048, [0.25, 0.24, 0.23, 1.0]);
        let grass = set("grass", 6.0, 2048, [0.27, 0.3, 0.15, 1.0]);
        let fabric = set("fabric", 0.5, 2048, [0.7, 0.7, 0.68, 1.0]);
        let wood = set("wood", 1.0, 1024, [0.42, 0.29, 0.17, 1.0]);
        let plastic = set("plastic", 0.5, 1024, [0.7, 0.7, 0.7, 1.0]);
        let mut tinted = |s: Set, color: [f32; 4], fallback: [f32; 4]| match s.maps {
            Some(m) => Set { mat: pbr(r, m, color), tile: s.tile, maps: s.maps },
            None => Set { mat: flat_mat(r, fallback, false), tile: s.tile, maps: None },
        };
        // steel_paint is a gray-blue enamel (0.30, 0.35, 0.37): rescale.
        let yellow = tinted(steel, [2.6, 1.75, 0.22, 1.0], [0.78, 0.6, 0.08, 1.0]);
        let green = tinted(steel, [0.55, 0.75, 0.6, 1.0], [0.16, 0.26, 0.22, 1.0]);
        // The scan is pale and sun-bleached; yard asphalt reads darker.
        let asphalt = tinted(asphalt, [0.72, 0.72, 0.72, 1.0], [0.25, 0.24, 0.23, 1.0]);
        // Under the orange morning sun the lawn reads too yellow at 1.0.
        let grass = tinted(grass, [0.62, 0.78, 0.6, 1.0], [0.27, 0.3, 0.15, 1.0]);
        let mut signs = Vec::new();
        for key in ["sign_block09", "sign_discipline", "sign_mess", "sign_laundry", "sign_kitchen", "sign_yard"] {
            match maps(r, a, key, 2048) {
                Ok(m) => signs.push((key, pbr(r, m, [1.0; 4]))),
                Err(e) => warn!("sign {key}: {e}"),
            }
        }
        Kit {
            wall,
            band,
            floor,
            cell_floor,
            ceiling,
            steel,
            stainless,
            rust,
            grate,
            tile,
            brick,
            concrete,
            asphalt,
            grass,
            fabric,
            wood,
            plastic,
            yellow,
            green,
            rubber: flat_mat(r, [0.035, 0.035, 0.035, 1.0], false),
            glass: flat_mat(r, [0.02, 0.025, 0.03, 1.0], false),
            linen: fabric.tint(r, [1.12, 1.1, 1.02, 1.0], [0.72, 0.71, 0.66, 1.0]),
            orange: fabric.tint(r, [1.0, 0.3, 0.07, 1.0], [0.62, 0.2, 0.05, 1.0]),
            paint_white: flat_mat(r, [0.7, 0.7, 0.66, 1.0], false),
            paint_yellow: flat_mat(r, [0.7, 0.52, 0.06, 1.0], false),
            lamp: flat_mat(r, [5.0, 5.3, 5.5, 1.0], true),
            lamp_warm: flat_mat(r, [6.0, 4.6, 3.0, 1.0], true),
            led: flat_mat(r, [0.3, 2.5, 0.6, 1.0], true),
            signs,
        }
    }

    /// The exterior concrete set under another tint (facades, roofs).
    pub fn tinted_concrete(&self, r: &mut Renderer, color: [f32; 4]) -> MaterialId {
        match self.concrete.maps {
            Some(m) => pbr(r, m, color),
            None => flat_mat(r, [0.6 * color[0], 0.58 * color[1], 0.54 * color[2], 1.0], false),
        }
    }

    pub fn sign(&self, key: &str) -> Option<MaterialId> {
        self.signs.iter().find(|s| s.0 == key).map(|s| s.1)
    }
}

/// Darkening near floors, ceilings and the inside corners of a room.
pub fn room_shade(floor: f32, ceil: f32, x0: f32, x1: f32, z0: f32, z1: f32) -> impl Fn(Vec3, Vec3) -> f32 {
    move |p: Vec3, _n: Vec3| {
        let h = (p.y - floor).max(0.0);
        let c = (ceil - p.y).max(0.0);
        let ex = (p.x - x0).abs().min((x1 - p.x).abs());
        let ez = (p.z - z0).abs().min((z1 - p.z).abs());
        let corner = ex.min(ez);
        let mut s = 1.0;
        s *= 0.6 + 0.4 * (h / 0.7).min(1.0).powf(0.7);
        s *= 0.72 + 0.28 * (c / 0.8).min(1.0);
        s *= 0.72 + 0.28 * (corner / 0.6).min(1.0);
        s
    }
}

/// Darkening toward the ground only (outdoor walls and props).
pub fn ground_shade(ground: f32) -> impl Fn(Vec3, Vec3) -> f32 {
    move |p: Vec3, _n: Vec3| 0.62 + 0.38 * ((p.y - ground) / 0.8).clamp(0.0, 1.0).powf(0.6)
}

/// One wall of a room. `side`: 0 west (−x), 1 east (+x), 2 south (−z),
/// 3 north (+z). Openings are `(from, to, bottom, top)` along the wall.
pub struct Wall<'a> {
    pub side: u8,
    pub openings: &'a [(f32, f32, f32, f32)],
    /// Lower band (material, height) on the inside face.
    pub band: Option<(Set, f32)>,
}

pub struct Room<'a> {
    pub min: Vec3,
    pub max: Vec3,
    pub thickness: f32,
    pub floor: Set,
    pub ceiling: Set,
    pub inside: Set,
    pub outside: Set,
    /// Outer walls reach down to this height (to meet the ground outside).
    pub foot: f32,
    pub walls: [Wall<'a>; 4],
    /// Thin rail capping the band (material).
    pub trim: Option<MaterialId>,
}

/// Thin geometry is split into cells this big (m) so near bars stay while
/// far ones drop.
pub const THIN_CELL: f32 = 4.0;

#[derive(Default)]
pub struct Builder {
    pub geos: Vec<(MaterialId, Geo)>,
    /// Thin detail (bars, wires, railings) by material and thickness (m).
    /// The renderer drops it where that thickness shrinks below a pixel at
    /// the current resolution (`DrawParams::thickness`): past that it only
    /// aliases into stripes and costs triangles.
    pub thin: Vec<(MaterialId, f32, Geo)>,
    /// Shared meshes drawn at a transform (modelled props).
    pub instances: Vec<(MeshId, MaterialId, Mat4, crate::props::Range)>,
    pub colliders: Vec<Aabb>,
    pub lights: Vec<Light>,
}

impl crate::props::PropSink for Builder {
    fn instance(&mut self, mesh: MeshId, material: MaterialId, matrix: Mat4, range: crate::props::Range) {
        self.instances.push((mesh, material, matrix, range));
    }
}

impl Builder {
    pub fn geo(&mut self, m: MaterialId) -> &mut Geo {
        if let Some(i) = self.geos.iter().position(|(mm, _)| *mm == m) {
            return &mut self.geos[i].1;
        }
        self.geos.push((m, Geo::default()));
        &mut self.geos.last_mut().expect("geo").1
    }

    /// Geometry for thin detail of this `thickness` (m), dropped once it is
    /// thinner than a pixel on screen.
    pub fn thin(&mut self, m: MaterialId, thickness: f32) -> &mut Geo {
        if let Some(i) = self.thin.iter().position(|(mm, t, _)| *mm == m && *t == thickness) {
            return &mut self.thin[i].2;
        }
        self.thin.push((m, thickness, Geo::default()));
        &mut self.thin.last_mut().expect("thin").2
    }

    /// A pipe in the thin-detail set (see [`Builder::thin`]).
    pub fn thin_pipe(&mut self, m: MaterialId, a: Vec3, b: Vec3, radius: f32) {
        let sides = if radius > 0.03 { 12 } else { 8 };
        self.thin(m, radius * 2.0).cylinder(a, b, radius, sides, &flat);
    }

    pub fn solid(&mut self, s: Set, min: Vec3, max: Vec3) {
        self.geo(s.mat).solid(min, max, s.tile, &flat);
    }

    pub fn solid_shaded(&mut self, s: Set, min: Vec3, max: Vec3, shade: Shade<'_>) {
        self.geo(s.mat).solid(min, max, s.tile, shade);
    }

    pub fn faces(&mut self, s: Set, min: Vec3, max: Vec3, faces: u32, shade: Shade<'_>) {
        self.geo(s.mat).cuboid(min, max, s.tile, faces, shade);
    }

    /// Untextured box (flat or emissive materials).
    pub fn boxm(&mut self, m: MaterialId, min: Vec3, max: Vec3) {
        self.geo(m).solid(min, max, 1.0, &flat);
    }

    pub fn pipe(&mut self, m: MaterialId, a: Vec3, b: Vec3, radius: f32) {
        let sides = if radius > 0.1 { 20 } else if radius > 0.03 { 12 } else { 8 };
        self.geo(m).cylinder(a, b, radius, sides, &flat);
    }

    pub fn block(&mut self, min: Vec3, max: Vec3, low: bool) {
        self.colliders.push(Aabb { min: Vec2::new(min.x.min(max.x), min.z.min(max.z)), max: Vec2::new(min.x.max(max.x), min.z.max(max.z)), low });
    }

    pub fn light(&mut self, p: Vec3, color: Vec3, radius: f32) {
        self.lights.push(Light { position: DVec3::from_vec3(p), color, radius, spot: None });
    }

    /// A room shell with door/window openings, a painted band, trim and
    /// separate inside/outside materials. Adds wall colliders (openings
    /// that reach the floor stay walkable).
    pub fn room(&mut self, room: &Room<'_>) {
        let (min, max, t) = (room.min, room.max, room.thickness);
        let shade = room_shade(min.y, max.y, min.x, max.x, min.z, max.z);
        let s: Shade<'_> = &shade;
        self.geo(room.floor.mat).cuboid(Vec3::new(min.x, min.y - 0.1, min.z), Vec3::new(max.x, min.y, max.z), room.floor.tile, 8, s);
        self.geo(room.ceiling.mat).cuboid(Vec3::new(min.x, max.y, min.z), Vec3::new(max.x, max.y + 0.05, max.z), room.ceiling.tile, 4, s);
        // Roof slab outside, with a cap course along the parapet.
        self.faces(room.outside, Vec3::new(min.x - t, max.y + 0.05, min.z - t), Vec3::new(max.x + t, max.y + 0.3, max.z + t), 8, &flat);
        for wall in &room.walls {
            self.wall(room, wall, s);
        }
    }

    fn wall(&mut self, room: &Room<'_>, wall: &Wall<'_>, s: Shade<'_>) {
        let (min, max, t) = (room.min, room.max, room.thickness);
        // Along-axis extent (x for south/north, z for west/east; the latter
        // also cover the corners).
        let (a0, a1) = if wall.side < 2 { (min.z - t, max.z + t) } else { (min.x, max.x) };
        // Pieces: (along0, along1, y0, y1).
        let mut ops: Vec<(f32, f32, f32, f32)> = wall.openings.to_vec();
        ops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut pieces = Vec::new();
        let mut at = a0;
        for &(o0, o1, y0, y1) in &ops {
            pieces.push((at, o0, room.foot, max.y));
            if y0 > min.y + 0.01 {
                pieces.push((o0, o1, room.foot, y0));
            }
            if y1 < max.y - 0.01 {
                pieces.push((o0, o1, y1, max.y));
            }
            at = o1;
        }
        pieces.push((at, a1, room.foot, max.y));
        // Doorways: carry the floor through the wall.
        for &(o0, o1, y0, _) in &ops {
            if y0 <= min.y + 0.01 {
                let (lo, hi) = match wall.side {
                    0 => (Vec3::new(min.x - t, min.y - 0.1, o0), Vec3::new(min.x, min.y, o1)),
                    1 => (Vec3::new(max.x, min.y - 0.1, o0), Vec3::new(max.x + t, min.y, o1)),
                    2 => (Vec3::new(o0, min.y - 0.1, min.z - t), Vec3::new(o1, min.y, min.z)),
                    _ => (Vec3::new(o0, min.y - 0.1, max.z), Vec3::new(o1, min.y, max.z + t)),
                };
                self.faces(room.floor, lo, hi, 8, &flat);
            }
        }
        // Inside face (axis-aligned box helpers per side).
        let bx = |p0: f32, p1: f32, y0: f32, y1: f32, d0: f32, d1: f32| -> (Vec3, Vec3) {
            match wall.side {
                0 => (Vec3::new(min.x - d1, y0, p0), Vec3::new(min.x - d0, y1, p1)),
                1 => (Vec3::new(max.x + d0, y0, p0), Vec3::new(max.x + d1, y1, p1)),
                2 => (Vec3::new(p0, y0, min.z - d1), Vec3::new(p1, y1, min.z - d0)),
                _ => (Vec3::new(p0, y0, max.z + d0), Vec3::new(p1, y1, max.z + d1)),
            }
        };
        // Face bits: inside, outside, and the ends at `p0` / `p1`.
        let (inner, outer, (end0, end1)) = match wall.side {
            0 => (2, 1, (16, 32)),
            1 => (1, 2, (16, 32)),
            2 => (32, 16, (1, 2)),
            _ => (16, 32, (1, 2)),
        };
        for &(p0, p1, y0, y1) in &pieces {
            if p1 - p0 < 0.005 || y1 - y0 < 0.005 {
                continue;
            }
            // Inside face: band below, paint above; never below the floor.
            let yi = y0.max(min.y);
            let split = wall.band.map_or(yi, |(_, h)| (min.y + h).clamp(yi, y1));
            if let Some((band, _)) = wall.band
                && split > yi
            {
                let (lo, hi) = bx(p0, p1, yi, split, 0.0, t);
                self.faces(band, lo, hi, inner, s);
            }
            if y1 > split {
                let (lo, hi) = bx(p0, p1, split, y1, 0.0, t);
                self.faces(room.inside, lo, hi, inner, s);
            }
            if let (Some((_, h)), Some(trim)) = (wall.band, room.trim) {
                let yb = min.y + h;
                if yb > yi && yb < y1 {
                    let (lo, hi) = bx(p0, p1, yb - 0.03, yb + 0.03, -0.025, 0.0);
                    self.geo(trim).solid(lo, hi, 1.0, &flat);
                }
            }
            let (lo, hi) = bx(p0, p1, y0, y1, 0.0, t);
            self.faces(room.outside, lo, hi, outer, &flat);
            // Reveals around openings (jambs, sill, head) in the inside
            // paint; the wall's far ends are the building's corners.
            for (end, corner) in [(end0, p0 <= a0 + 0.01), (end1, p1 >= a1 - 0.01)] {
                self.faces(if corner { room.outside } else { room.inside }, lo, hi, end, &flat);
            }
            self.faces(room.inside, lo, hi, 4 | 8, &flat);
            if y0 <= min.y + 0.01 {
                let (lo, hi) = bx(p0, p1, y0, y1, 0.0, t);
                self.block(lo, hi, false);
            }
        }
    }

    /// Painted sign on a wall plane (see tools/building/materials.py). The
    /// texture covers the wall-UV rectangle `along0..along0 + width` ×
    /// `top - height..top` (multiples of [`WALL_TILE`]); the quad covers
    /// `lo..hi` (along, y) of it at plane coordinate `at`, facing `normal`.
    #[allow(clippy::too_many_arguments)]
    pub fn sign(&mut self, m: Option<MaterialId>, normal: Vec3, at: f32, rect: (f32, f32, f32, f32), lo: Vec2, hi: Vec2, shade: Shade<'_>) {
        let Some(m) = m else { return };
        let (along0, width, top, height) = rect;
        let (ax, _) = uv_axes(normal);
        // Lift off the wall to stay in front of it in the depth buffer.
        let off = normal * 0.004;
        let (o, u) = if normal.z > 0.5 {
            (Vec3::new(lo.x, lo.y, at), Vec3::X * (hi.x - lo.x))
        } else if normal.z < -0.5 {
            (Vec3::new(hi.x, lo.y, at), -Vec3::X * (hi.x - lo.x))
        } else if normal.x > 0.5 {
            (Vec3::new(at, lo.y, hi.x), -Vec3::Z * (hi.x - lo.x))
        } else {
            (Vec3::new(at, lo.y, lo.x), Vec3::Z * (hi.x - lo.x))
        };
        let v = Vec3::Y * (hi.y - lo.y);
        let map = move |p: Vec3| Vec2::new((p.dot(ax) - along0) / width, (top - p.y) / height);
        self.geo(m).quad_mapped(o + off, u, v, &map, shade);
    }

    /// Pendant lamp: cord, enamel shade, glowing lens and a point light
    /// just below. `p` is the lens center.
    pub fn pendant(&mut self, k: &Kit, p: Vec3, ceiling: f32, power: f32, radius: f32) {
        self.pipe(k.rubber, p + Vec3::Y * 0.22, Vec3::new(p.x, ceiling, p.z), 0.006);
        let g = self.geo(k.green.mat);
        g.frustum(p + Vec3::Y * 0.02, p + Vec3::Y * 0.2, 0.3, 0.07, 20, &flat);
        let inner = g.mark();
        g.frustum(p + Vec3::Y * 0.02, p + Vec3::Y * 0.2, 0.295, 0.065, 20, &flat);
        g.flip_since(inner);
        self.geo(k.green.mat).disk(p + Vec3::Y * 0.2, Vec3::Y, 0.07, 12, &flat);
        self.geo(k.lamp_warm).disk(p + Vec3::Y * 0.05, -Vec3::Y, 0.14, 16, &flat);
        self.light(p - Vec3::Y * 0.25, Vec3::new(1.0, 0.88, 0.72) * power, radius);
    }

    /// Hanging twin-tube fluorescent fixture along x, `p` its center.
    pub fn strip_light(&mut self, k: &Kit, p: Vec3, len: f32, ceiling: f32, power: f32, radius: f32) {
        let h = len * 0.5;
        self.solid(k.steel, p + Vec3::new(-h, 0.04, -0.14), p + Vec3::new(h, 0.1, 0.14));
        self.boxm(k.lamp, p + Vec3::new(-h + 0.05, 0.0, -0.1), p + Vec3::new(h - 0.05, 0.04, 0.1));
        for x in [-h + 0.15, h - 0.15] {
            self.pipe(k.rubber, p + Vec3::new(x, 0.1, 0.0), Vec3::new(p.x + x, ceiling, p.z), 0.005);
        }
        self.light(p - Vec3::Y * 0.3, Vec3::new(0.92, 0.97, 1.0) * power, radius);
    }

    /// A pipe run with hangers up to the ceiling every `every` meters.
    pub fn pipe_run(&mut self, m: MaterialId, hanger: MaterialId, pts: &[Vec3], radius: f32, ceiling: f32, every: f32) {
        for w in pts.windows(2) {
            self.pipe(m, w[0], w[1], radius);
            let len = w[0].distance(w[1]);
            let n = (len / every).floor() as i32;
            for i in 1..=n {
                let p = w[0].lerp(w[1], i as f32 / (n + 1) as f32);
                let d = (w[1] - w[0]).normalize_or_zero();
                if d.y.abs() < 0.01 && ceiling > p.y {
                    self.pipe(hanger, p + Vec3::Y * radius, Vec3::new(p.x, ceiling, p.z), 0.008);
                    self.pipe(hanger, p - d * 0.025, p + d * 0.025, radius + 0.012);
                }
            }
        }
        // Flanges at the bends.
        for (i, p) in pts.iter().enumerate() {
            let d = if i + 1 < pts.len() { pts[i + 1] - *p } else { *p - pts[i - 1] };
            let d = d.normalize_or_zero();
            self.pipe(m, *p - d * 0.03, *p + d * 0.03, radius * 1.25);
        }
    }

    /// Railing between two points on a walkway at height `y`.
    pub fn railing(&mut self, m: MaterialId, a: Vec3, b: Vec3, post_every: f32) {
        let up = Vec3::Y;
        self.thin_pipe(m, a + up * 1.05, b + up * 1.05, 0.028);
        self.thin_pipe(m, a + up * 0.55, b + up * 0.55, 0.018);
        let n = (a.distance(b) / post_every).ceil().max(1.0) as i32;
        for i in 0..=n {
            let p = a.lerp(b, i as f32 / n as f32);
            self.thin_pipe(m, p, p + up * 1.05, 0.022);
        }
    }

    /// Bars between two corners of a vertical plane (cages, window guards).
    #[allow(clippy::too_many_arguments)]
    pub fn bars(&mut self, m: MaterialId, a: Vec3, b: Vec3, y0: f32, y1: f32, spacing: f32, radius: f32) {
        let n = (a.distance(b) / spacing).round().max(1.0) as i32;
        for i in 0..=n {
            let p = a.lerp(b, i as f32 / n as f32);
            self.thin_pipe(m, Vec3::new(p.x, y0, p.z), Vec3::new(p.x, y1, p.z), radius);
        }
    }

    /// Welded mesh panel: bars both ways (cages, fences).
    #[allow(clippy::too_many_arguments)]
    pub fn mesh_panel(&mut self, m: MaterialId, frame: MaterialId, a: Vec3, b: Vec3, y0: f32, y1: f32, cell: f32) {
        self.bars(m, a, b, y0, y1, cell, 0.004);
        let n = ((y1 - y0) / cell).round().max(1.0) as i32;
        for i in 0..=n {
            let y = y0 + (y1 - y0) * i as f32 / n as f32;
            self.thin_pipe(m, Vec3::new(a.x, y, a.z), Vec3::new(b.x, y, b.z), 0.004);
        }
        let d = (b - a).normalize_or_zero();
        let side = d.cross(Vec3::Y) * 0.02;
        for (p, q) in [(a, a), (b, b)] {
            self.geo(frame).solid(Vec3::new(p.x, y0, p.z) - Vec3::new(0.025, 0.0, 0.025), Vec3::new(q.x, y1 + 0.04, q.z) + Vec3::new(0.025, 0.0, 0.025), 1.0, &flat);
        }
        for y in [y0 + 0.02, y1] {
            let lo = Vec3::new(a.x, y - 0.02, a.z) - side.abs();
            let hi = Vec3::new(b.x, y + 0.02, b.z) + side.abs();
            self.geo(frame).solid(lo.min(hi), lo.max(hi), 1.0, &flat);
        }
    }

    /// Uploads everything as one static batch.
    pub fn finish(self, r: &mut Renderer, params: DrawParams) -> (StaticBatch, Vec<Aabb>, Vec<Light>) {
        let mut batch = StaticBatch::new();
        for (mat_id, geo) in &self.geos {
            if geo.is_empty() {
                continue;
            }
            match r.create_mesh(&geo.vertices, &geo.indices) {
                Ok(mesh) => batch.add_mesh(mesh, *mat_id, DVec3::ZERO, Mat4::IDENTITY, params),
                Err(e) => warn!("building mesh: {e}"),
            }
        }
        // Thin detail: one mesh per material, thickness and cell, each
        // drawn only while it covers a pixel (crossfading out).
        for (mat_id, thickness, geo) in &self.thin {
            for (cell, part) in split_cells(geo, THIN_CELL) {
                match r.create_mesh(&part.vertices, &part.indices) {
                    Ok(mesh) => batch.add_mesh(mesh, *mat_id, DVec3::ZERO, Mat4::IDENTITY, DrawParams { thickness: *thickness, ..params }),
                    Err(e) => warn!("building thin mesh {cell:?}: {e}"),
                }
            }
        }
        for &(mesh, material, matrix, range) in &self.instances {
            let params = DrawParams { max_distance: range.max, min_distance: range.min, shadow_distance: range.shadow, ..params };
            batch.add_mesh(mesh, material, DVec3::ZERO, matrix, params);
        }
        r.seal_batch(&mut batch);
        (batch, self.colliders, self.lights)
    }
}

/// Splits `geo` into horizontal cells of `size` (m) by triangle centroid.
/// Vertices are copied per cell (shared ones duplicated as needed).
pub(crate) fn split_cells(geo: &Geo, size: f32) -> Vec<((i32, i32), Geo)> {
    use std::collections::HashMap;
    let mut cells: HashMap<(i32, i32), (Geo, HashMap<u32, u32>)> = HashMap::new();
    for tri in geo.indices.as_chunks::<3>().0 {
        let c = tri.iter().fold([0.0f32; 3], |acc, &i| {
            let p = geo.vertices[i as usize].position;
            [acc[0] + p[0] / 3.0, acc[1] + p[1] / 3.0, acc[2] + p[2] / 3.0]
        });
        let key = ((c[0] / size).floor() as i32, (c[2] / size).floor() as i32);
        let (g, remap) = cells.entry(key).or_default();
        for &i in tri {
            let j = *remap.entry(i).or_insert_with(|| {
                g.vertices.push(geo.vertices[i as usize]);
                (g.vertices.len() - 1) as u32
            });
            g.indices.push(j);
        }
    }
    let mut out: Vec<_> = cells.into_iter().map(|(k, (g, _))| (k, g)).collect();
    out.sort_by_key(|e| e.0);
    out
}

#[cfg(test)]
mod thin_tests {
    use super::*;

    #[test]
    fn split_cells_keeps_every_triangle_once() {
        let mut g = Geo::default();
        for x in [0.5f32, 1.5, 5.0, 9.0] {
            g.cylinder(Vec3::new(x, 0.0, 1.0), Vec3::new(x, 2.0, 1.0), 0.02, 6, &flat);
        }
        let parts = split_cells(&g, 4.0);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts.iter().map(|(_, p)| p.indices.len()).sum::<usize>(), g.indices.len());
        for (_, p) in &parts {
            assert!(p.indices.iter().all(|&i| (i as usize) < p.vertices.len()));
        }
    }
}
