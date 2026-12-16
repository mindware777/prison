//! In-game grooming: hair and beards are grown by the game on the head of
//! the character model, not authored into its GLB. Roots are scattered
//! over the scalp or the lower face (regions measured from the head
//! itself: chin, nose tip, top, width), each grows a short polyline by
//! its style (length, how it lies, comb direction, gravity), and each
//! polyline becomes a thin alpha-tested card with a procedural strand
//! texture, shaded by the engine's fiber lighting and dyed by the hair
//! color. The cards are skinned to the head bone in a model that shares
//! the character's skeleton, so it draws with the same pose.

use atlas::asset::{MaterialData, MeshData, ModelData, SkinVertex, TextureData, Vertex};
use atlas::math::Vec3;
use atlas::render::{Model, Renderer};

/// Where a style grows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Region {
    Scalp,
    /// Cheeks, jaw, chin, upper lip and under the chin.
    Beard,
    /// Chin and upper lip only.
    Goatee,
}

/// Which way strands are combed along the skin.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Comb {
    /// Toward the back of the head.
    Back,
    /// Up and back, a little forward on the fringe (short, messy).
    Up,
    /// Away from a center part, then down.
    Part,
    /// Down the face.
    Down,
}

#[derive(Clone, Copy, Debug)]
struct Style {
    region: Region,
    /// Cards to grow.
    count: u32,
    /// Strand length (m) on top / at the edges of the region (fades).
    length: f32,
    edge_length: f32,
    /// 0 = lies flat along the skin, 1 = stands straight out.
    lift: f32,
    comb: Comb,
    /// Bend toward the ground per strand length.
    gravity: f32,
    /// Random spread of direction and length.
    jitter: f32,
    /// Card width (m) at the root.
    width: f32,
    segments: u32,
    /// Seen from both sides (long hair hangs free).
    two_sided: bool,
}

/// Hair styles, by the ids in `look::HAIR_STYLES`.
fn hair_style(id: &str) -> Option<Style> {
    let base = Style { region: Region::Scalp, count: 0, length: 0.0, edge_length: 0.0, lift: 0.3, comb: Comb::Back, gravity: 0.0, jitter: 0.3, width: 0.003, segments: 3, two_sided: false };
    Some(match id {
        "crop" => Style { count: 4000, length: 0.04, edge_length: 0.007, lift: 0.18, comb: Comb::Up, gravity: 0.35, jitter: 0.25, width: 0.006, segments: 3, ..base },
        "buzz" => Style { count: 5000, length: 0.007, edge_length: 0.004, lift: 0.25, width: 0.003, segments: 1, ..base },
        "slick" => Style { count: 3000, length: 0.10, edge_length: 0.02, lift: 0.06, comb: Comb::Back, gravity: 0.15, jitter: 0.12, width: 0.007, segments: 5, ..base },
        "long" => Style {
            count: 2400,
            length: 0.24,
            edge_length: 0.17,
            lift: 0.08,
            comb: Comb::Part,
            gravity: 1.6,
            jitter: 0.22,
            width: 0.010,
            segments: 7,
            two_sided: true,
            ..base
        },
        _ => return None, // "bald"
    })
}

/// Beards, by the ids in `look::BEARDS`.
fn beard_style(id: &str) -> Option<Style> {
    let base = Style { region: Region::Beard, count: 0, length: 0.0, edge_length: 0.0, lift: 0.35, comb: Comb::Down, gravity: 0.0, jitter: 0.35, width: 0.0018, segments: 1, two_sided: false };
    Some(match id {
        "stubble" => Style { count: 6000, length: 0.0025, edge_length: 0.0015, lift: 0.55, width: 0.0012, ..base },
        "short" => Style { count: 5000, length: 0.011, edge_length: 0.004, lift: 0.12, width: 0.003, segments: 2, ..base },
        "full" => Style { count: 4000, length: 0.032, edge_length: 0.008, lift: 0.12, gravity: 0.6, width: 0.005, segments: 4, ..base },
        "goatee" => Style { region: Region::Goatee, count: 2200, length: 0.014, edge_length: 0.005, lift: 0.12, width: 0.003, segments: 2, ..base },
        _ => return None, // "none"
    })
}

/// The head, measured from the model: a frame (side, up, forward) at the
/// head joint, landmarks in that frame, and the triangles roots grow on.
pub struct Head {
    origin: Vec3,
    side: Vec3,
    up: Vec3,
    fwd: Vec3,
    /// Heights (along `up`) of the chin and the top, and the forward
    /// position of the nose tip.
    chin: f32,
    top: f32,
    nose_z: f32,
    /// Forward position of the skull's center, its half width, and an
    /// ellipsoid around it (center height, radii) strands stay outside.
    center_z: f32,
    skull_w: f32,
    face_w: f32,
    ball: (f32, Vec3),
    /// Bind-space triangles (corners, normal) and their area CDF.
    tris: Vec<([Vec3; 3], Vec3)>,
    cdf: Vec<f32>,
    /// Model the cards are added to: its nodes and skins, the node they
    /// hang on and the head joint's index in that node's skin.
    nodes: Vec<atlas::asset::NodeData>,
    skins: Vec<atlas::asset::SkinData>,
    node: usize,
    joint: u16,
}

impl Head {
    /// Measures the head of `data`: `surface` names the skinned node(s)
    /// with the head's skin (e.g. "face"), `head` its head joint.
    pub fn measure(data: &ModelData, surface: &[&str], head: &str) -> Result<Self, String> {
        let head_node = data.node(head).ok_or_else(|| format!("no `{head}` joint"))?;
        let mut node = None;
        let mut joint = 0u16;
        let mut tris = Vec::new();
        for name in surface {
            let Some(ni) = data.node(name) else { continue };
            let n = &data.nodes[ni];
            let Some(si) = n.skin else { continue };
            let Some(j) = data.skins[si as usize].joints.iter().position(|&j| j as usize == head_node) else { continue };
            if node.is_none() {
                node = Some(ni);
                joint = j as u16;
            }
            for &mi in &n.meshes {
                let m = &data.meshes[mi as usize];
                // Triangles the head joint mostly carries.
                let on_head = |i: u32| {
                    m.skin.get(i as usize).is_some_and(|s| s.joints.iter().zip(&s.weights).any(|(&jj, &w)| jj as usize == j && w >= 0.3))
                };
                for t in m.indices.chunks_exact(3) {
                    if !t.iter().all(|&i| on_head(i)) {
                        continue;
                    }
                    let p = [0, 1, 2].map(|k| Vec3::from_slice(&m.vertices[t[k] as usize].position));
                    let nrm = (p[1] - p[0]).cross(p[2] - p[0]);
                    if nrm.length() > 1e-12 {
                        tris.push((p, nrm));
                    }
                }
            }
        }
        let node = node.ok_or("no head surface skinned to the head joint")?;
        if tris.len() < 100 {
            return Err(format!("head surface too small ({} triangles)", tris.len()));
        }
        // Frame: the joint, model up, forward toward the eyes (or +Z).
        let joint_world = {
            let mut m = data.nodes[head_node].local_matrix();
            let mut p = data.nodes[head_node].parent;
            while let Some(i) = p {
                m = data.nodes[i as usize].local_matrix() * m;
                p = data.nodes[i as usize].parent;
            }
            m
        };
        let origin = joint_world.transform_point3(Vec3::ZERO);
        let up = Vec3::Y;
        let fwd = data
            .node("eye")
            .and_then(|e| data.nodes[e].meshes.first())
            .map(|&mi| {
                let v = &data.meshes[mi as usize].vertices;
                let c = v.iter().fold(Vec3::ZERO, |a, v| a + Vec3::from_slice(&v.position)) / v.len().max(1) as f32;
                Vec3::new(c.x - origin.x, 0.0, c.z - origin.z).normalize_or_zero()
            })
            .filter(|f| *f != Vec3::ZERO)
            .unwrap_or(Vec3::Z);
        let side = up.cross(fwd);
        let local = |p: Vec3| {
            let q = p - origin;
            Vec3::new(q.dot(side), q.dot(up), q.dot(fwd))
        };
        let pts: Vec<Vec3> = tris.iter().flat_map(|(p, _)| p.iter().map(|&v| local(v))).collect();
        let fold = |f: &dyn Fn(&Vec3) -> bool, g: &dyn Fn(&Vec3) -> f32, max: bool| {
            pts.iter().filter(|p| f(p)).map(g).fold(if max { f32::MIN } else { f32::MAX }, |a, b| if max { a.max(b) } else { a.min(b) })
        };
        let top = fold(&|p| p.x.abs() < 0.03, &|p| p.y, true);
        let nose = pts.iter().filter(|p| p.y > 0.0 && p.x.abs() < 0.015).fold(Vec3::new(0.0, 0.0, f32::MIN), |a, p| if p.z > a.z { *p } else { a });
        let chin = fold(&|p| p.x.abs() < 0.015 && p.z > nose.z - 0.045 && p.y < nose.y, &|p| p.y, false);
        let h = top - chin;
        if !(0.12..0.5).contains(&h) || nose.z == f32::MIN {
            return Err(format!("head landmarks don't fit a head (height {h:.3} m)"));
        }
        let band = |lo: f32, hi: f32| move |p: &Vec3| (p.y - chin) / h >= lo && (p.y - chin) / h < hi;
        let eye = band(0.45, 0.55);
        let (front, back) = (fold(&eye, &|p| p.z, true), fold(&eye, &|p| p.z, false));
        let center_z = (front + back) * 0.5;
        let skull_w = fold(&band(0.7, 0.78), &|p| p.x.abs(), true);
        let face_w = fold(&band(0.33, 0.42), &|p| p.x.abs(), true);
        let ball_y = chin + 0.55 * h;
        let ball = (ball_y, Vec3::new(skull_w, top - ball_y, (front - back) * 0.5));
        let mut cdf = Vec::with_capacity(tris.len());
        let mut acc = 0.0;
        for (_, n) in &tris {
            acc += n.length() * 0.5;
            cdf.push(acc);
        }
        let tris = tris.into_iter().map(|(p, n)| (p, n.normalize_or_zero())).collect();
        Ok(Self {
            origin,
            side,
            up,
            fwd,
            chin,
            top,
            nose_z: nose.z,
            center_z,
            skull_w,
            face_w,
            ball,
            tris,
            cdf,
            nodes: data.nodes.clone(),
            skins: data.skins.clone(),
            node,
            joint,
        })
    }

    fn local(&self, p: Vec3) -> Vec3 {
        let q = p - self.origin;
        Vec3::new(q.dot(self.side), q.dot(self.up), q.dot(self.fwd))
    }

    fn world_dir(&self, d: Vec3) -> Vec3 {
        self.side * d.x + self.up * d.y + self.fwd * d.z
    }

    /// Height through the head (0 chin .. 1 top) and the angle around the
    /// up axis from straight ahead (0 .. pi, either side).
    fn coords(&self, l: Vec3) -> (f32, f32) {
        let u = (l.y - self.chin) / (self.top - self.chin);
        (u, l.x.atan2(l.z - self.center_z).abs())
    }

    /// How deep into its region a local point is (0 = outside, rising to
    /// 1 a little inside the edge), for lengths that fade at the edges.
    fn region(&self, region: Region, l: Vec3) -> f32 {
        let (u, a) = self.coords(l);
        match region {
            Region::Scalp => {
                // Hairline height by angle: forehead, temple, above the
                // ear, behind it, nape.
                let line = table(a, &[(0.0, 0.80), (0.9, 0.72), (1.57, 0.60), (2.2, 0.42), (3.15, 0.14)]);
                // Ears stick out past the skull below the hairline.
                if u < 0.62 && l.x.abs() > self.skull_w * 1.08 {
                    return 0.0;
                }
                smooth((u - line) / 0.18)
            }
            Region::Beard | Region::Goatee => {
                let (hi, lo) = if region == Region::Beard {
                    (table(a, &[(0.0, 0.34), (0.5, 0.31), (1.0, 0.40), (1.4, 0.56), (1.75, 0.60)]), table(a, &[(0.0, -0.25), (1.0, -0.2), (1.4, 0.1), (1.75, 0.38)]))
                } else {
                    if l.x.abs() > self.face_w * 0.45 {
                        return 0.0;
                    }
                    (0.34, -0.08)
                };
                if a > 1.75 || u > hi || u < lo {
                    return 0.0;
                }
                // Not on the lips.
                if (0.14..0.27).contains(&u) && l.x.abs() < self.face_w * 0.30 && l.z > self.nose_z - 0.035 {
                    return 0.0;
                }
                smooth((hi - u).min(u - lo) / 0.08).max(0.15)
            }
        }
    }

    /// The direction `comb` sends hair growing at a local point (not yet
    /// along the skin).
    fn comb(&self, comb: Comb, l: Vec3) -> Vec3 {
        match comb {
            Comb::Back => Vec3::new(0.0, 0.25, -1.0),
            Comb::Up => {
                let (u, _) = self.coords(l);
                // The fringe falls forward, the crown goes up and back.
                if l.z > self.center_z + 0.04 && u > 0.78 { Vec3::new(0.0, 0.3, 1.0) } else { Vec3::new(0.0, 1.0, -0.6) }
            }
            Comb::Part => Vec3::new(l.x.signum(), 0.2, -0.3),
            Comb::Down => Vec3::new(l.x.signum() * 0.15, -1.0, 0.25),
        }
    }

    /// A hair cap: the region's skin, lifted a little and covered in
    /// strands running the comb's way. It carries the color and sheen of
    /// the mass (cards alone leave skin between them and break up into
    /// pixels); a broken alpha edge makes the hairline.
    fn cap(&self, r: &mut Renderer, style: &Style, seed: u64, color: [f32; 3]) -> Result<Option<Model>, String> {
        let mut rng = Rng(seed | 1);
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let lift = if style.region == Region::Scalp { 0.0015 } else { 0.0006 };
        // Texture repeats per this many meters across / along strands.
        let (across_m, along_m) = (0.018, 0.05);
        let center = Vec3::new(0.0, self.ball.0, self.center_z);
        for (p, n) in &self.tris {
            let l = p.map(|q| self.local(q));
            let ln = Vec3::new(n.dot(self.side), n.dot(self.up), n.dot(self.fwd));
            let mid = (l[0] + l[1] + l[2]) / 3.0;
            if ln.dot(mid - center) <= 0.0 {
                continue;
            }
            let depth = l.map(|q| self.region(style.region, q));
            if depth.iter().all(|&d| d <= 0.0) {
                continue;
            }
            let raw = self.comb(style.comb, mid);
            let along = (raw - ln * raw.dot(ln)).normalize_or_zero();
            let across = along.cross(ln);
            let wn = self.world_dir(ln);
            let first = vertices.len() as u32;
            for (q, d) in l.iter().zip(depth) {
                // Thin at the hairline, full a little way in.
                let a = smooth((d / 0.25).clamp(0.0, 1.0));
                let c = ((0.8 + rng.s() * 0.05) * 255.0) as u8;
                let pos = self.origin + self.world_dir(*q + ln * lift);
                vertices.push(Vertex {
                    position: pos.to_array(),
                    normal: wn.to_array(),
                    uv: [q.dot(across) / across_m, q.dot(along) / along_m],
                    color: [c, c, c, (a * 255.0) as u8],
                });
            }
            indices.extend_from_slice(&[first, first + 1, first + 2]);
        }
        if vertices.is_empty() {
            return Ok(None);
        }
        self.model(r, vertices, indices, cap_texture(seed), color).map(Some)
    }

    /// The skull ellipsoid's outward normal nearest a local point.
    fn skull_normal(&self, l: Vec3) -> Vec3 {
        let (cy, r) = self.ball;
        let q = l - Vec3::new(0.0, cy, self.center_z);
        Vec3::new(q.x / (r.x * r.x), q.y / (r.y * r.y), q.z / (r.z * r.z)).normalize_or_zero()
    }

    /// Pushes a local point out of the skull ellipsoid (plus `offset`).
    fn outside_skull(&self, l: Vec3, offset: f32) -> Vec3 {
        let (cy, r) = self.ball;
        let c = Vec3::new(0.0, cy, self.center_z);
        let q = l - c;
        let r = r + Vec3::splat(offset);
        let k = (q.x / r.x).powi(2) + (q.y / r.y).powi(2) + (q.z / r.z).powi(2);
        if k >= 1.0 { l } else { c + q / k.sqrt() }
    }

    /// Grows `style` (dyed `color`, linear mean albedo) into a model with
    /// the character's skeleton. `None` for an empty style.
    fn grow(&self, r: &mut Renderer, style: &Style, seed: u64, color: [f32; 3]) -> Result<Option<Model>, String> {
        let mut rng = Rng(seed | 1);
        let mut vertices = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let total = *self.cdf.last().unwrap_or(&0.0);
        let s = style.segments.max(1) as usize;
        let mut grown = 0;
        for _ in 0..style.count * 40 {
            if grown >= style.count {
                break;
            }
            // Area-weighted point on the head.
            let pick = rng.f() * total;
            let ti = self.cdf.partition_point(|&c| c < pick).min(self.tris.len() - 1);
            let (p, n) = self.tris[ti];
            let (mut a, mut b) = (rng.f(), rng.f());
            if a + b > 1.0 {
                (a, b) = (1.0 - a, 1.0 - b);
            }
            let root = p[0] + (p[1] - p[0]) * a + (p[2] - p[0]) * b;
            let lroot = self.local(root);
            let ln = Vec3::new(n.dot(self.side), n.dot(self.up), n.dot(self.fwd));
            // Outward faces only (not the inside of the mouth or ears).
            let center = Vec3::new(0.0, self.ball.0, self.center_z);
            if ln.dot(lroot - center) <= 0.0 {
                continue;
            }
            let depth = self.region(style.region, lroot);
            if depth <= 0.0 || rng.f() > depth.max(0.35) {
                continue;
            }
            grown += 1;

            // Direction along the skin, then lifted off it.
            let tangent = |v: Vec3| (v - ln * v.dot(ln)).normalize_or_zero();
            let raw = self.comb(style.comb, lroot) + Vec3::new(rng.s() * 0.2, 0.0, 0.0) * f32::from(style.comb == Comb::Part);
            let comb = tangent(raw);
            let spread = Vec3::new(rng.s(), rng.s(), rng.s()) * style.jitter * 0.6;
            let mut dir = (ln * style.lift + comb * (1.0 - style.lift) + spread).normalize_or_zero();
            if dir.dot(ln) < 0.05 {
                dir = (dir + ln * (0.05 - dir.dot(ln))).normalize_or_zero();
            }
            let fade = self.region(style.region, lroot).min(1.0);
            let length = (style.edge_length + (style.length - style.edge_length) * fade) * (1.0 + rng.s() * style.jitter * 0.5);
            let step = length / s as f32;
            let mut pts = vec![lroot + ln * 0.0005];
            let mut dirs = vec![dir];
            // Flat styles hug the skull: past the root, each segment turns
            // along the skull surface toward the comb direction. Below the
            // skull's widest part, hair hangs free.
            let hug = (1.0 - style.lift).powi(2);
            for k in 0..s {
                let mut q = pts[k] + dir * step;
                let mut next = (q - pts[k]).normalize_or_zero();
                if style.region == Region::Scalp {
                    q = self.outside_skull(q, 0.002 + 0.0015 * (k + 1) as f32 / s as f32 * (style.length / 0.05).min(3.0));
                    next = (q - pts[k]).normalize_or_zero();
                    let nrm = self.skull_normal(q);
                    if nrm.y > -0.2 {
                        let along = |v: Vec3| (v - nrm * v.dot(nrm)).normalize_or_zero();
                        next = (next * (1.0 - hug) + (along(next) * 0.6 + along(raw) * 0.4) * hug).normalize_or_zero();
                    }
                }
                dir = (next + Vec3::new(0.0, -style.gravity, 0.0) * (step / length.max(1e-4)) * 2.0).normalize_or_zero();
                pts.push(q);
                dirs.push(dir);
            }
            // Shell normal: the skin's, turned outward from the head for
            // hanging hair.
            let out = Vec3::new(lroot.x, 0.0, lroot.z - self.center_z).normalize_or_zero();
            let shell = if style.two_sided { (ln + out).normalize_or_zero() } else { ln };
            let wshell = self.world_dir(shell);
            let tone = 1.0 + rng.s() * 0.22;
            let flip = rng.f() < 0.5;
            let first = vertices.len() as u32;
            for (k, (&q, &d)) in pts.iter().zip(&dirs).enumerate() {
                let t = k as f32 / s as f32;
                let across = d.cross(shell).normalize_or_zero();
                let half = style.width * 0.5 * (1.0 - 0.6 * t);
                // Darker toward the roots: light doesn't reach into the mass.
                let c = ((0.62 + 0.38 * t.powf(0.6)) * tone).clamp(0.0, 1.0);
                let c = (c * 255.0) as u8;
                for (side, u) in [(-1.0, 0.0), (1.0, 1.0)] {
                    let pos = self.origin + self.world_dir(q + across * (half * side));
                    let u = if flip { 1.0 - u } else { u };
                    vertices.push(Vertex { position: pos.to_array(), normal: wshell.to_array(), uv: [u, t], color: [c, c, c, 255] });
                }
            }
            for k in 0..s as u32 {
                let (a0, a1, b0, b1) = (first + 2 * k, first + 2 * k + 1, first + 2 * k + 2, first + 2 * k + 3);
                // Counter-clockwise seen from the shell normal's side:
                // (a1 - a0) × (b0 - a0) = across × dir = shell.
                indices.extend_from_slice(&[a0, a1, b0, a1, b1, b0]);
                if style.two_sided {
                    indices.extend_from_slice(&[a0, b0, a1, a1, b0, b1]);
                }
            }
        }
        if vertices.is_empty() {
            return Ok(None);
        }
        self.model(r, vertices, indices, strand_texture(seed), color).map(Some)
    }

    /// Hair geometry (local to nothing: world bind positions) skinned
    /// rigidly to the head, with a fiber material over `texture`.
    fn model(&self, r: &mut Renderer, vertices: Vec<Vertex>, indices: Vec<u32>, (texture, mean): (TextureData, f32), color: [f32; 3]) -> Result<Model, String> {
        let n = vertices.len();
        let (bmin, bmax) = vertices.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| {
            let p = Vec3::from_slice(&v.position);
            (lo.min(p), hi.max(p))
        });
        let mesh = MeshData {
            vertices,
            indices,
            material: 0,
            bounds_min: bmin,
            bounds_max: bmax,
            skin: vec![SkinVertex { joints: [self.joint, 0, 0, 0], weights: [1.0, 0.0, 0.0, 0.0] }; n],
            morphs: Vec::new(),
        };
        let mut nodes = self.nodes.clone();
        for nd in &mut nodes {
            nd.meshes.clear();
        }
        nodes[self.node].meshes.push(0);
        let data = ModelData {
            textures: vec![texture],
            materials: vec![MaterialData::plain([1.0; 4], Some(0), 0)],
            meshes: vec![mesh],
            nodes,
            skins: self.skins.clone(),
            bounds_min: bmin,
            bounds_max: bmax,
            ..Default::default()
        };
        let mut model = r.load_model(&data, "groom").map_err(|e| e.to_string())?;
        let tint = [color[0] / mean, color[1] / mean, color[2] / mean, 1.0];
        model.parts[0].1 = r.create_tinted_fiber_material(model.textures[0], tint).map_err(|e| e.to_string())?;
        Ok(model)
    }

    /// The hair style and beard (ids from `look`) in `color` (linear mean
    /// albedo), as drawable models (none for bald and clean-shaven).
    pub fn build(&self, r: &mut Renderer, style: &str, beard: &str, color: [f32; 3]) -> Result<Vec<Model>, String> {
        let mut out = Vec::new();
        // Longer styles grow over a short dense base (as a buzz cut or
        // stubble alone), so skin doesn't show between the cards.
        for (id, style, base) in [(style, hair_style(style), "buzz"), (beard, beard_style(beard), "stubble")] {
            let Some(s) = style else { continue };
            out.extend(self.cap(r, &s, seed(id) ^ 0xCA9, color)?);
            if id != base {
                let under = if s.region == Region::Scalp { hair_style(base) } else { beard_style(base) };
                if let Some(u) = under {
                    out.extend(self.grow(r, &Style { region: s.region, ..u }, seed(base), color)?);
                }
            }
            out.extend(self.grow(r, &s, seed(id), color)?);
        }
        Ok(out)
    }
}

/// A tiling strip of side-by-side strands for [`Head::cap`] (V along
/// them), with gaps that open up first at a thin edge. Returns the texture
/// and the mean gray of its covered texels.
fn cap_texture(seed: u64) -> (TextureData, f32) {
    const S: usize = 128;
    let mut rng = Rng(seed ^ 0x5851_F42D_4C95_7F2D);
    // Per column: shade, coverage and a slow wobble, so strands differ.
    let cols: Vec<(f32, f32, f32)> = (0..S).map(|_| (0.55 + rng.f() * 0.45, 0.5 + rng.f() * 0.5, rng.f() * 6.28)).collect();
    let mut rgba = vec![0u8; S * S * 4];
    let (mut sum, mut count) = (0.0, 0);
    for y in 0..S {
        let v = y as f32 / S as f32;
        for x in 0..S {
            // Strands drift sideways by up to two texels (tiles: integer
            // periods only).
            let shift = ((v * 6.283 + cols[x].2).sin() * 1.5).round() as i32;
            let (shade, cover, _) = cols[(x as i32 + shift).rem_euclid(S as i32) as usize];
            let streak = 0.85 + 0.15 * (v * 6.283 * 3.0 + x as f32).sin();
            let gray = shade * streak;
            let o = (y * S + x) * 4;
            let g = (linear_to_srgb(gray) * 255.0).round() as u8;
            rgba[o..o + 4].copy_from_slice(&[g, g, g, (cover * 255.0) as u8]);
            sum += gray;
            count += 1;
        }
    }
    (TextureData { name: "hair cap".into(), width: S as u32, height: S as u32, rgba, linear: false }, sum / count as f32)
}

/// Frees grown models' meshes (their textures and materials are shared).
pub fn dispose(r: &mut Renderer, models: Vec<Model>) {
    for m in models {
        for (mesh, _) in m.parts {
            r.destroy_mesh(mesh);
        }
    }
}

/// A gray strand texture (sRGB RGBA, 64 × 256): fibers across U, roots
/// at V = 0, ending and thinning toward V = 1. Returns it and the mean
/// linear gray of its visible texels.
fn strand_texture(seed: u64) -> (TextureData, f32) {
    const W: usize = 64;
    const H: usize = 256;
    const FIBERS: usize = 12;
    let mut rng = Rng(seed ^ 0x9E37_79B9_7F4A_7C15);
    // A clump: many fine fibers, denser in the middle, of mixed lengths,
    // each with its own slight wave and shade.
    let fibers: Vec<(f32, f32, f32, f32, f32, f32)> = (0..FIBERS)
        .map(|i| {
            let t = (i as f32 + 0.5 + rng.s() * 0.45) / FIBERS as f32;
            let u = 0.5 + (t - 0.5) * (0.75 + 0.25 * (2.0 * t - 1.0).abs());
            (u * W as f32, 1.1 + rng.f() * 1.1, 0.55 + rng.f() * 0.45, 0.6 + rng.f() * 0.4, rng.f() * 6.28, 1.0 + rng.f() * 2.5)
        })
        .collect();
    let mut rgba = vec![0u8; W * H * 4];
    let (mut sum, mut count) = (0.0, 0);
    for y in 0..H {
        let v = (y as f32 + 0.5) / H as f32;
        for x in 0..W {
            let (mut cover, mut gray) = (0.0f32, 0.0f32);
            for &(cu, w, end, bright, phase, wave) in &fibers {
                if v > end {
                    continue;
                }
                let w = w * (1.0 - 0.6 * (v / end).powi(2));
                let cu = cu + (v * wave * 6.28 + phase).sin() * 1.5 * v;
                let d = ((x as f32 + 0.5) - cu).abs() / w;
                let a = (1.0 - d * d).max(0.0);
                if a > cover {
                    cover = a;
                    gray = bright * (0.85 + 0.15 * (v * 40.0 + cu).sin());
                }
            }
            let o = (y * W + x) * 4;
            let g = (linear_to_srgb(gray) * 255.0).round() as u8;
            rgba[o..o + 4].copy_from_slice(&[g, g, g, (cover * 255.0) as u8]);
            if cover >= 0.32 {
                sum += gray;
                count += 1;
            }
        }
    }
    let mean = if count > 0 { sum / count as f32 } else { 1.0 };
    (TextureData { name: "strands".into(), width: W as u32, height: H as u32, rgba, linear: false }, mean)
}

fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Piecewise-linear lookup in `(x, y)` points sorted by x.
fn table(x: f32, pts: &[(f32, f32)]) -> f32 {
    if x <= pts[0].0 {
        return pts[0].1;
    }
    for w in pts.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    pts[pts.len() - 1].1
}

fn seed(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Small deterministic generator (xorshift64*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// 0..1
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    /// -1..1
    fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_id_has_a_style_or_is_empty() {
        for id in crate::look::HAIR_STYLES {
            assert!(hair_style(id).is_some() || *id == "bald", "{id}");
        }
        for id in crate::look::BEARDS {
            assert!(beard_style(id).is_some() || *id == "none", "{id}");
        }
    }

    #[test]
    fn strand_texture_has_roots_and_tapers() {
        let (t, mean) = strand_texture(7);
        let w = t.width as usize;
        let alpha_row = |y: usize| (0..w).map(|x| t.rgba[(y * w + x) * 4 + 3] as u32).sum::<u32>();
        assert!(alpha_row(10) > alpha_row(t.height as usize - 4), "fibers end before the tip");
        assert!(mean > 0.3 && mean < 1.0, "{mean}");
    }

    #[test]
    fn table_interpolates() {
        let pts = [(0.0, 1.0), (1.0, 3.0)];
        assert_eq!(table(-1.0, &pts), 1.0);
        assert_eq!(table(0.5, &pts), 2.0);
        assert_eq!(table(9.0, &pts), 3.0);
    }
}
