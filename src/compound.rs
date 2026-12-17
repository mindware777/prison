//! The rest of the prison around the playable areas: the other cell
//! houses, the main corridor north of the crash gate, the facilities, the
//! perimeter wall and towers and the ground inside and outside it. Built in
//! Blender from the master plan (tools/building/plan.py, compound.py,
//! tools/blender/prison.py) and loaded here as one GLB whose node names are
//! `<material>__<class>__<group>`: the material maps onto the building
//! kit, the class onto a draw distance.
//!
//! Without the GLB the game falls back to the old backdrop (the yard wall
//! and far massing in `level`).

use atlas::math::DVec3;
use atlas::render::{DrawParams, MaterialDesc, MaterialId, Renderer, StaticBatch, TextureId};
use atlas::{info, warn};

use crate::arch::Kit;
use crate::assets::{Assets, PROP_TEXTURES};

const PATH: &str = "custom/prison/prison.glb";

fn flat(r: &mut Renderer, color: [f32; 4], unlit: bool) -> MaterialId {
    r.create_material(&MaterialDesc { color, texture: None, unlit }).expect("material")
}

fn textured(r: &mut Renderer, color: [f32; 4], texture: Option<TextureId>) -> MaterialId {
    r.create_material(&MaterialDesc { color, texture, unlit: false }).expect("material")
}

/// Material names used by tools/building/compound.py.
struct Table(Vec<(&'static str, MaterialId)>);

impl Table {
    fn new(r: &mut Renderer, a: &mut Assets, k: &Kit) -> Self {
        let mut tex = |name: &str| a.texture(r, &format!("polyhaven/textures/{name}/{name}_diff_4k.jpg"), PROP_TEXTURES);
        let gravel = tex("gravel_concrete");
        let plaster = tex("peeling_painted_wall");
        let shutter = tex("painted_metal_shutter");
        let rusty = tex("rusty_metal");
        let mut t = vec![
            ("wall", k.wall.mat),
            ("band", k.band.mat),
            ("floor", k.floor.mat),
            ("cellfloor", k.cell_floor.mat),
            ("ceiling", k.ceiling.mat),
            ("steel", k.steel.mat),
            ("stainless", k.stainless.mat),
            ("rust", k.rust.mat),
            ("grate", k.grate.mat),
            ("tile", k.tile.mat),
            ("brick", k.brick.mat),
            ("concrete", k.concrete.mat),
            ("asphalt", k.asphalt.mat),
            ("yellow", k.yellow.mat),
            ("green", k.green.mat),
            ("rubber", k.rubber),
            ("glass", k.glass),
            ("linen", k.linen),
            ("orange", k.orange),
            ("paint_white", k.paint_white),
            ("paint_yellow", k.paint_yellow),
            ("lamp", k.lamp),
            ("lamp_warm", k.lamp_warm),
        ];
        t.extend([
            ("facade", k.tinted_concrete(r, [0.86, 0.76, 0.62, 1.0])),
            ("roof", k.tinted_concrete(r, [0.42, 0.42, 0.42, 1.0])),
            ("sidewalk", k.tinted_concrete(r, [1.1, 1.1, 1.1, 1.0])),
            ("gravel", textured(r, [0.85, 0.85, 0.82, 1.0], gravel)),
            ("plaster", textured(r, [0.78, 0.82, 0.8, 1.0], plaster)),
            ("bars", textured(r, [0.36, 0.4, 0.42, 1.0], shutter)),
            ("railing", textured(r, [0.6, 0.48, 0.2, 1.0], rusty)),
            ("grass", k.grass.mat),
            ("dirt", textured(r, [0.5, 0.4, 0.29, 1.0], gravel)),
            ("dark", flat(r, [0.05, 0.05, 0.05, 1.0], false)),
            ("wood", flat(r, [0.36, 0.24, 0.13, 1.0], false)),
            ("curtain", flat(r, [0.35, 0.5, 0.48, 1.0], false)),
            ("window_lit", flat(r, [3.0, 2.4, 1.5, 1.0], true)),
        ]);
        Table(t)
    }

    fn get(&self, name: &str) -> Option<MaterialId> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
    }
}

/// Draw distance (m) and shadows per detail class. Exteriors are outdoor
/// scenery, mostly beyond the sun's shadow region, which scenes centre on
/// the player with "shadowed" outside it (interiors): like the level's yard
/// scenery they stay sunlit instead of sampling it.
fn params(class: &str) -> DrawParams {
    // (draw distance, shadows, receives the shadow map, shadow distance)
    let (max_distance, cast_shadow, receive_shadow, shadow_distance) = match class {
        "ext" => (0.0, true, false, 0.0),
        "mid" => (160.0, true, false, 70.0),
        "int" => (80.0, true, true, 40.0),
        _ => (45.0, false, true, 0.0),
    };
    DrawParams { max_distance, cast_shadow, receive_shadow, shadow_distance, ..Default::default() }
}

/// The compound as a static batch, or `None` if the GLB is missing.
pub fn load(r: &mut Renderer, a: &mut Assets, k: &Kit) -> Option<StaticBatch> {
    let data = match a.model_data(PATH, 1024) {
        Ok(d) => d,
        Err(e) => {
            warn!("prison compound: {e} (run tools/blender/prison.py)");
            return None;
        }
    };
    let model = match r.load_model(&data, PATH) {
        Ok(m) => m,
        Err(e) => {
            warn!("prison compound: {e}");
            return None;
        }
    };
    let table = Table::new(r, a, k);
    let mut batch = StaticBatch::new();
    let mut unknown = Vec::new();
    let mut count = 0;
    for (i, node) in model.nodes.iter().enumerate() {
        if node.meshes.is_empty() {
            continue;
        }
        let mut parts = node.name.split("__");
        let (mat, class) = (parts.next().unwrap_or(""), parts.next().unwrap_or("ext"));
        let Some(material) = table.get(mat) else {
            unknown.push(node.name.clone());
            continue;
        };
        for &mi in &node.meshes {
            let (mesh, _) = model.parts[mi as usize];
            batch.add_mesh(mesh, material, DVec3::ZERO, model.bind_world(i), params(class));
            count += 1;
        }
    }
    if !unknown.is_empty() {
        warn!("prison compound: no material for {unknown:?}");
    }
    crate::treeline::plant(r, a, &mut batch);
    r.seal_batch(&mut batch);
    info!("prison compound: {count} meshes");
    Some(batch)
}

/// Where the player can walk in the Blender-built part (the main corridor
/// north of the crash gate and the facilities off it): wall and furniture
/// boxes, and doorways the game can lock (`tools/building/compound.py`
/// writes them next to the GLB).
#[derive(Default)]
pub struct Walk {
    pub boxes: Vec<crate::level::Aabb>,
    /// (facility key, doorway).
    pub doors: Vec<(String, crate::level::Aabb)>,
}

impl Walk {
    pub fn load(a: &Assets) -> Self {
        let text = match a.read("custom/prison/colliders.txt") {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) => {
                warn!("prison compound colliders: {e} (run tools/blender/prison.py)");
                return Self::default();
            }
        };
        let mut w = Self::default();
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let num = |i: usize| f.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
            let rect = |o: usize| crate::level::Aabb { min: atlas::math::Vec2::new(num(o), num(o + 1)), max: atlas::math::Vec2::new(num(o + 2), num(o + 3)), low: false };
            match f.first() {
                Some(&"box") if f.len() >= 6 => w.boxes.push(crate::level::Aabb { low: f[5] == "1", ..rect(1) }),
                Some(&"door") if f.len() >= 6 => w.doors.push((f[1].to_owned(), rect(2))),
                _ => {}
            }
        }
        info!("prison compound: {} colliders, {} doors", w.boxes.len(), w.doors.len());
        w
    }
}
