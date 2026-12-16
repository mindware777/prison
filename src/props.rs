//! Hero props for the demo's places, modelled in Blender
//! (tools/blender/props.py): bevelled steel, lathed and swept parts, food,
//! folded cloth, with ambient occlusion baked into the vertex color. Each
//! GLB has one node per material, named after it; the names map onto the
//! building kit's tiling PBR sets here (UVs are in meters / repeat).
//!
//! Each part is uploaded once and drawn per placement (the vertex pool is
//! shared with the crowd's skinned characters, so props aren't copied).
//! A prop can hold others: an empty node `slot__<name>` places prop
//! `<name>` there (the mess tables' trays, the tray stack), drawn only up
//! close. Food uses its own map sets (materials.py food_*, and Poly Haven
//! scans with their own UVs). Callers keep their procedural stand-ins for
//! when a GLB is missing.

use atlas::asset::Vertex;
use atlas::math::{Mat4, Quat, Vec3};
use atlas::render::{MaterialDesc, MaterialId, MeshId, Renderer};
use atlas::{info, warn};

use crate::arch::Kit;
use crate::assets::Assets;

const DIR: &str = "custom/props";

/// The props the game loads (placed directly or through slots).
const NAMES: &[&str] = &[
    "meal_tray_a", "meal_tray_b", "eaten_tray_a", "eaten_tray_b", "empty_tray", "table_set_a", "table_set_b", "table_set_c", "table_set_player", "tray_stack", "steam_table_a", "steam_table_b", "kettle",
    "pot_small", "pot_large", "dryer", "washer", "laundry_cart", "folding_table_a", "folding_table_b", "chem_drum", "mop_bucket",
    "dayroom_table", "guard_desk", "office_chair", "yard_bench", "pullup_bars", "dip_bars", "hoop", "flood_pole", "watchtower",
];

/// Anything that collects placed meshes (the level's and the areas'
/// builders, which add them to their static batch).
pub trait PropSink {
    fn instance(&mut self, mesh: MeshId, material: MaterialId, matrix: Mat4, range: Range);
}

/// Distance range of one placed mesh (m from the camera; 0 = no limit),
/// for the sinks' draw parameters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Range {
    pub min: f32,
    pub max: f32,
    /// Casts shadows only within this.
    pub shadow: f32,
}

/// How far props placed through slots (trays and their food) are drawn.
const SLOT_DISTANCE: f32 = 30.0;
/// Each simplified tier takes over at `cell * LOD_PIXELS` meters, where its
/// error is about a pixel at 540 lines, and never closer than `LOD_ULTRA`
/// (the ultra-close range always gets the full mesh).
const LOD_PIXELS: f32 = 400.0;
const LOD_ULTRA: f32 = 1.5;
/// Up to this many simplified tiers per part, each clustered `LOD_STEP`
/// times coarser than the last.
const LOD_TIERS: usize = 3;
const LOD_STEP: f32 = 3.0;
/// Shadow distance per meter of size: a prop casts within its size × this
/// (8..60 m), and each part within its own size × this (from 2 m up to the
/// prop's distance), so crumbs and peas stop casting long before the tray.
const SHADOW_PER_METER: f32 = 12.0;

struct Part {
    mesh: MeshId,
    material: MaterialId,
    /// Simplified copies, coarsest last, with the distance each takes over.
    lod: Vec<(MeshId, f32)>,
    /// Its size, for its shadow distance.
    size: f32,
}

struct Item {
    name: &'static str,
    parts: Vec<Part>,
    /// Shadows within this (by size: small things stop casting sooner).
    shadow: f32,
    /// Props drawn inside this one: (name, local matrix).
    slots: Vec<(String, Mat4)>,
}

#[derive(Default)]
pub struct Props {
    items: Vec<Item>,
}

fn v3(a: [f32; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn flat(r: &mut Renderer, color: [f32; 4], unlit: bool) -> MaterialId {
    r.create_material(&MaterialDesc { color, texture: None, unlit }).expect("material")
}

/// Food map sets (tools/building/materials.py): set, tint, flat fallback.
const FOOD: &[(&str, &str, [f32; 3], [f32; 3])] = &[
    ("food_mash", "food_mash", [1.0, 1.0, 1.0], [0.78, 0.7, 0.5]),
    ("food_meat", "food_meat", [1.0, 1.0, 1.0], [0.3, 0.17, 0.1]),
    ("food_gravy", "food_wet", [0.3, 0.13, 0.045], [0.17, 0.08, 0.03]),
    ("food_sauce", "food_wet", [0.68, 0.17, 0.04], [0.4, 0.1, 0.03]),
    ("food_jello", "food_wet", [0.58, 0.02, 0.025], [0.35, 0.01, 0.015]),
    ("food_soup", "food_wet", [0.58, 0.28, 0.08], [0.35, 0.17, 0.05]),
    ("food_broth", "food_wet", [0.32, 0.3, 0.12], [0.2, 0.18, 0.07]),
    ("food_bean", "food_skin", [0.95, 0.42, 0.13], [0.55, 0.25, 0.08]),
    ("food_pea", "food_skin", [0.15, 0.33, 0.05], [0.09, 0.2, 0.03]),
    ("food_carrot", "food_skin", [1.0, 0.28, 0.035], [0.6, 0.17, 0.02]),
    ("food_corn", "food_skin", [1.45, 0.95, 0.12], [0.85, 0.55, 0.07]),
    ("food_greens", "food_skin", [0.2, 0.33, 0.07], [0.12, 0.2, 0.04]),
    ("scan_apple", "scan_apple", [1.0, 1.0, 1.0], [0.45, 0.06, 0.04]),
    ("scan_bun", "scan_bun", [1.0, 1.0, 1.0], [0.6, 0.4, 0.2]),
];

/// Material names used by tools/blender/props.py (`MATS`).
fn materials(r: &mut Renderer, a: &Assets, k: &Kit) -> Vec<(&'static str, MaterialId)> {
    let mut sets: Vec<(&str, Option<[atlas::render::TextureId; 3]>)> = Vec::new();
    let mut food = Vec::new();
    for &(name, set, tint, fallback) in FOOD {
        if !sets.iter().any(|(n, _)| *n == set) {
            let maps = crate::arch::maps(r, a, set, 1024).map_err(|e| warn!("food set {set}: {e}")).ok();
            sets.push((set, maps));
        }
        let maps = sets.iter().find(|(n, _)| *n == set).and_then(|(_, m)| *m);
        food.push((name, match maps {
            Some(m) => crate::arch::pbr(r, m, [tint[0], tint[1], tint[2], 1.0]),
            None => flat(r, [fallback[0], fallback[1], fallback[2], 1.0], false),
        }));
    }
    let mut out = vec![
        ("steel", k.steel.mat),
        ("stainless", k.stainless.mat),
        ("chrome", k.stainless.tint(r, [1.3, 1.3, 1.3, 1.0], [0.8, 0.8, 0.8, 1.0])),
        ("rust", k.rust.mat),
        ("grate", k.grate.mat),
        ("concrete", k.concrete.mat),
        ("yellow", k.yellow.mat),
        ("green", k.green.mat),
        ("enamel", k.steel.tint(r, [2.5, 2.4, 2.2, 1.0], [0.75, 0.75, 0.72, 1.0])),
        ("linen", k.linen),
        ("orange", k.orange),
        ("canvas", k.fabric.tint(r, [0.62, 0.57, 0.45, 1.0], [0.45, 0.41, 0.33, 1.0])),
        ("fabric_dark", k.fabric.tint(r, [0.16, 0.17, 0.19, 1.0], [0.11, 0.12, 0.13, 1.0])),
        ("wood", k.wood.mat),
        ("tray", k.plastic.tint(r, [0.34, 0.42, 0.5, 1.0], [0.24, 0.3, 0.36, 1.0])),
        ("cup", k.plastic.tint(r, [1.1, 1.1, 1.06, 1.0], [0.8, 0.8, 0.77, 1.0])),
        ("drum", k.plastic.tint(r, [0.16, 0.3, 0.8, 1.0], [0.12, 0.22, 0.58, 1.0])),
        ("bucket", k.plastic.tint(r, [1.15, 0.85, 0.08, 1.0], [0.82, 0.6, 0.06, 1.0])),
        ("spork", k.plastic.tint(r, [1.1, 0.55, 0.15, 1.0], [0.8, 0.4, 0.1, 1.0])),
        ("rubber", k.rubber),
        ("glass", k.glass),
        ("dark", flat(r, [0.05, 0.05, 0.05, 1.0], false)),
        ("paint_white", k.paint_white),
        ("paper", flat(r, [0.78, 0.77, 0.72, 1.0], false)),
        ("carton", flat(r, [0.12, 0.3, 0.62, 1.0], false)),
        ("lamp", k.lamp),
        ("lamp_warm", k.lamp_warm),
        ("led", k.led),
        ("screen", flat(r, [0.25, 0.4, 0.5, 1.0], true)),
    ];
    out.extend(food);
    out
}

impl Props {
    pub fn load(r: &mut Renderer, a: &Assets, k: &Kit) -> Props {
        let table = materials(r, a, k);
        let mut items = Vec::new();
        let mut missing = Vec::new();
        let mut uploaded = 0usize;
        for &name in NAMES {
            let data = match a.model_data(&format!("{DIR}/{name}.glb"), 16) {
                Ok(d) => d,
                Err(_) => {
                    missing.push(name);
                    continue;
                }
            };
            // World matrices (parents come first).
            let mut world: Vec<Mat4> = Vec::with_capacity(data.nodes.len());
            for n in &data.nodes {
                let local = n.local_matrix();
                world.push(match n.parent {
                    Some(p) => world[p as usize] * local,
                    None => local,
                });
            }
            let mut parts = Vec::new();
            let mut slots = Vec::new();
            let mut extent = 0.0f32;
            for (i, node) in data.nodes.iter().enumerate() {
                let key = node.name.split('.').next().unwrap_or("");
                if let Some(child) = key.strip_prefix("slot__") {
                    slots.push((child.to_owned(), world[i]));
                    continue;
                }
                let Some(&(_, material)) = table.iter().find(|(n, _)| *n == key) else {
                    if !node.meshes.is_empty() {
                        warn!("prop {name}: no material for node {}", node.name);
                    }
                    continue;
                };
                for &mi in &node.meshes {
                    let mesh = &data.meshes[mi as usize];
                    let m = world[i];
                    let vertices: Vec<Vertex> = mesh.vertices.iter().map(|v| Vertex {
                        position: m.transform_point3(v3(v.position)).to_array(),
                        normal: m.transform_vector3(v3(v.normal)).normalize_or_zero().to_array(),
                        ..*v
                    }).collect();
                    uploaded += vertices.len();
                    let full = match r.create_mesh(&vertices, &mesh.indices) {
                        Ok(mesh) => mesh,
                        Err(e) => {
                            warn!("prop {name}: {e}");
                            continue;
                        }
                    };
                    // Simplified tiers: the first clustered at 2% of the
                    // part's size, each next one LOD_STEP coarser; a tier is
                    // kept only if it saves 30% over the one before it.
                    let (lo, hi) = vertices.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| (lo.min(v3(v.position)), hi.max(v3(v.position))));
                    let e = hi - lo;
                    let size = e.x.max(e.y).max(e.z);
                    let mut cell = (size * 0.02).max(0.004);
                    let mut lod = Vec::new();
                    let mut last = mesh.indices.len();
                    for _ in 0..LOD_TIERS {
                        let (lv, li, _) = atlas::asset::simplify::cluster(&vertices, &mesh.indices, &[], cell);
                        if li.is_empty() || li.len() * 10 >= last * 7 {
                            break;
                        }
                        let Ok(m) = r.create_mesh(&lv, &li) else { break };
                        uploaded += lv.len();
                        last = li.len();
                        lod.push((m, (cell * LOD_PIXELS).max(LOD_ULTRA)));
                        cell *= LOD_STEP;
                    }
                    parts.push(Part { mesh: full, material, lod, size });
                    extent = extent.max(size);
                }
            }
            items.push(Item { name, parts, slots, shadow: (extent * SHADOW_PER_METER).clamp(8.0, 60.0) });
        }
        if missing.len() == NAMES.len() {
            warn!("props: none found in {DIR} (run tools/blender/props.py); using stand-ins");
        } else {
            info!("props: {} loaded, {uploaded} vertices{}", items.len(), if missing.is_empty() { String::new() } else { format!(", missing {missing:?}") });
        }
        Props { items }
    }

    /// Draws prop `name` from `sink` at `pos`, turned `yaw` about +Y.
    /// False (and nothing added) if the prop wasn't loaded.
    pub fn place(&self, sink: &mut impl PropSink, name: &str, pos: Vec3, yaw: f32) -> bool {
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(1.0), Quat::from_rotation_y(yaw), pos);
        self.place_at(sink, name, m, 0.0, 0)
    }

    fn place_at(&self, sink: &mut impl PropSink, name: &str, m: Mat4, max_distance: f32, depth: u32) -> bool {
        let Some(item) = self.items.iter().find(|i| i.name == name) else {
            return false;
        };
        for part in &item.parts {
            let shadow = (part.size * SHADOW_PER_METER).clamp(2.0, item.shadow);
            // Full mesh up close, then each simplified tier out to where
            // the next takes over (tiers starting past `max_distance` are
            // never seen).
            let mut mesh = part.mesh;
            let mut from = 0.0;
            for &(lod, at) in &part.lod {
                if max_distance > 0.0 && at >= max_distance {
                    break;
                }
                sink.instance(mesh, part.material, m, Range { min: from, max: at, shadow });
                (mesh, from) = (lod, at);
            }
            sink.instance(mesh, part.material, m, Range { min: from, max: max_distance, shadow });
        }
        if depth < 4 {
            for (child, local) in &item.slots {
                if !self.place_at(sink, child, m * *local, SLOT_DISTANCE, depth + 1) {
                    warn!("prop {name}: slot {child} not loaded");
                }
            }
        }
        true
    }
}
