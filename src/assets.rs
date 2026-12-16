//! Asset access for the game, in one of three modes:
//!
//! - **development**: a virtual file system over `assets/` (the fetched
//!   sources); glTF models are cooked on first use into `cooked/` and
//!   textures decoded once and cached downscaled there too.
//! - **bake** (`prison --bake out.apak`): as development, and everything the
//!   game asks for is also written, already cooked, into a staging folder
//!   that becomes the shipped pack.
//! - **production**: only the shipped pack is mounted; models and textures
//!   load pre-cooked from it (no sources, no cache, nothing written).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use atlas::asset::cook::{self, ImportSettings};
use atlas::asset::{ModelData, image, jpeg, png};
use atlas::core::vfs::{self, Vfs, fnv1a64};
use atlas::render::{MaterialDesc, Model, Renderer, TextureId};
use atlas::{info, warn};

/// Records what the game uses, in shippable form.
struct Bake {
    stage: PathBuf,
    /// Source files behind everything baked (for the credits).
    sources: Mutex<BTreeSet<String>>,
}

pub struct Assets {
    vfs: Vfs,
    /// Development cache (`None` in production).
    cache: Option<PathBuf>,
    bake: Option<Bake>,
    textures: HashMap<String, TextureId>,
}

/// Name of a baked model in the pack.
fn baked_model(path: &str, settings: &ImportSettings) -> String {
    let key = vfs::normalize(path).unwrap_or_default();
    format!("baked/m_{:016x}.amdl", fnv1a64(format!("{key}@{:x}", settings.fingerprint()).as_bytes()))
}

/// Name of a baked texture in the pack: u32 width, u32 height, RGBA8.
fn baked_image(path: &str, max: u32) -> String {
    let key = vfs::normalize(path).unwrap_or_default();
    format!("baked/t_{:016x}.rgba", fnv1a64(format!("{key}@{max}").as_bytes()))
}

/// Props: 1K textures are plenty at cell scale and keep memory sane.
pub const PROP_TEXTURES: u32 = 1024;
/// Characters are seen up close.
pub const CHARACTER_TEXTURES: u32 = 2048;

/// Material assignments use stable Blender object names, independent of
/// primitive order and shared by rigid models and skinned outfits.
#[derive(Clone, Copy)]
pub enum Surface {
    Solid([f32; 4]),
    Pbr([f32; 4]),
    Skin([f32; 4]),
    /// Eyeball: `{name}_color.png` under a glassy cornea (catchlights).
    Eye,
    /// The material embedded in the model (its color, textures, normal and
    /// ORM maps or roughness/metallic factors, vertex colors), shaded as
    /// `Shade`. For models that carry their own look, no side files.
    Own(Shade),
}

/// Shading model for [`Surface::Own`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Skin,
    Eye,
    Pbr,
}

impl Assets {
    pub fn dressed_model(
        &self,
        r: &mut Renderer,
        path: &str,
        surfaces: &[(&str, Surface)],
        required_bones: &[&str],
    ) -> Result<Model, String> {
        let data = self.model_data(path, 2048)?;
        self.dress(r, path, &data, surfaces, required_bones)
    }

    /// [`Assets::dressed_model`] for data already read (and perhaps edited).
    pub fn dress(
        &self,
        r: &mut Renderer,
        path: &str,
        data: &ModelData,
        surfaces: &[(&str, Surface)],
        required_bones: &[&str],
    ) -> Result<Model, String> {
        let root = path.rsplit_once('/').ok_or_else(|| format!("{path} needs a material directory"))?.0;
        for &bone in required_bones {
            if !data.nodes.iter().any(|n| n.name == bone) {
                return Err(format!("{path} missing {bone}"));
            }
        }
        let mut slots = Vec::new();
        for &(name, surface) in surfaces {
            let node = data.nodes.iter().find(|n| n.name == name && !n.meshes.is_empty())
                .ok_or_else(|| format!("{path} missing {name}"))?;
            if !required_bones.is_empty() && node.skin.is_none() {
                return Err(format!("{path} unskinned {name}"));
            }
            slots.push((name, surface, &node.meshes));
        }
        let mut model = r.load_model(data, path).map_err(|e| e.to_string())?;
        for (name, surface, meshes) in slots {
            if let Surface::Own(shade) = surface {
                for &index in meshes {
                    let src = &data.materials[data.meshes[index as usize].material as usize];
                    model.parts[index as usize].1 = own_material(r, &model.textures, src, shade).map_err(|e| format!("{path} {name}: {e}"))?;
                }
                continue;
            }
            let mut upload = |suffix: &str| -> Result<TextureId, String> {
                let file = format!("{root}/{name}_{suffix}.png");
                // Keep linear maps at authored resolution. No sRGB filtering.
                let (pixels, w, h) = self.image(&file, 2048)?;
                if suffix == "color" {
                    r.create_texture(w, h, &pixels, &file)
                } else {
                    r.create_data_texture(w, h, &pixels, &file)
                }.map_err(|e| e.to_string())
            };
            let mat = match surface {
                Surface::Solid(color) => r.create_material(&MaterialDesc { color, texture: None, unlit: false }),
                Surface::Eye => {
                    let texture = upload("color")?;
                    r.create_eye_material([1.0; 4], Some(texture))
                }
                Surface::Own(_) => unreachable!("handled above"),
                Surface::Skin(color) => {
                    let texture = upload("color")?;
                    let normal = upload("normal")?;
                    let orm = upload("orm")?;
                    r.create_skin_material(color, texture, normal, orm)
                }
                Surface::Pbr(color) => {
                    let texture = Some(upload("color")?);
                    let normal = upload("normal")?;
                    let orm = upload("orm")?;
                    r.create_pbr_material(&MaterialDesc { color, texture, unlit: false }, normal, orm)
                }
            }.map_err(|e| e.to_string())?;
            for &index in meshes {
                model.parts[index as usize].1 = mat;
            }
        }
        Ok(model)
    }

    /// Development: sources under `root`, cache in `cache`. With `bake`,
    /// also stages everything used, cooked, in that folder.
    pub fn open(root: &Path, cache: &Path, bake: Option<&Path>) -> Result<Self, String> {
        let mut vfs = Vfs::new();
        let n = vfs.mount_dir("assets", root).map_err(|e| format!("{}: {e} (run tools/fetch_assets.py and tools/fetch_fab.py)", root.display()))?;
        info!("assets: {n} files under {}", root.display());
        let bake = bake.map(|stage| Bake { stage: stage.to_path_buf(), sources: Mutex::new(BTreeSet::new()) });
        Ok(Self { vfs, cache: Some(cache.to_path_buf()), bake, textures: HashMap::new() })
    }

    /// Production: the shipped pack only.
    pub fn open_pack(pack: &Path) -> Result<Self, String> {
        let mut vfs = Vfs::new();
        let n = vfs.mount_pack("data", pack).map_err(|e| format!("{}: {e}", pack.display()))?;
        info!("game data: {n} files in {}", pack.display());
        Ok(Self { vfs, cache: None, bake: None, textures: HashMap::new() })
    }

    /// Writes a file into the bake stage under its virtual name.
    fn stage(&self, name: &str, bytes: &[u8], sources: impl IntoIterator<Item = String>) {
        let Some(b) = &self.bake else { return };
        let file = b.stage.join(name);
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&file, bytes) {
            warn!("bake {name}: {e}");
        }
        b.sources.lock().unwrap_or_else(|e| e.into_inner()).extend(sources);
    }

    /// Source files used by everything baked so far.
    pub fn baked_sources(&self) -> Vec<String> {
        self.bake.as_ref().map(|b| b.sources.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()).unwrap_or_default()
    }

    /// A plain data file (sound, font), as is.
    pub fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let bytes = self.vfs.read(path).map_err(|e| format!("{path}: {e}"))?;
        let name = vfs::normalize(path).unwrap_or_default();
        self.stage(&name, &bytes, [name.clone()]);
        Ok(bytes)
    }

    /// Imports (or loads the cooked copy of) a glTF model.
    pub fn model_data(&self, path: &str, max_texture: u32) -> Result<ModelData, String> {
        let settings = ImportSettings { max_texture_size: max_texture, ..Default::default() };
        let baked = baked_model(path, &settings);
        let Some(cache) = &self.cache else {
            let bytes = self.vfs.read(&baked).map_err(|_| format!("{path}: not in the game data"))?;
            return ModelData::from_bytes(&bytes).map_err(|e| format!("{path}: {e}"));
        };
        let t = Instant::now();
        let (data, cooked) = cook::load_vfs(&self.vfs, path, cache, &settings)?;
        if cooked {
            info!("cooked {path} ({:.0} ms)", t.elapsed().as_secs_f64() * 1000.0);
        }
        if self.bake.is_some() {
            let sources = data.dependencies.iter().filter_map(|d| d.path.strip_prefix("vfs:").map(str::to_owned)).collect::<Vec<_>>();
            self.stage(&baked, &data.to_bytes(), sources);
        }
        Ok(data)
    }

    pub fn model(&self, renderer: &mut Renderer, path: &str, max_texture: u32) -> Result<Model, String> {
        let data = self.model_data(path, max_texture)?;
        let name = path.rsplit('/').next().unwrap_or(path);
        renderer.load_model(&data, name).map_err(|e| format!("{path}: {e}"))
    }

    /// Like [`Assets::model`] but a missing or broken file only warns.
    pub fn optional_model(&self, renderer: &mut Renderer, path: &str, max_texture: u32) -> Option<Model> {
        match self.model(renderer, path, max_texture) {
            Ok(m) => Some(m),
            Err(e) => {
                warn!("skipping {path}: {e}");
                None
            }
        }
    }

    /// Decoded sRGB RGBA8 image, downscaled to `max` and cached on disk.
    pub fn image(&self, path: &str, max: u32) -> Result<(Vec<u8>, u32, u32), String> {
        let baked = baked_image(path, max);
        let Some(cache) = &self.cache else {
            let bytes = self.vfs.read(&baked).map_err(|_| format!("{path}: not in the game data"))?;
            if bytes.len() < 8 {
                return Err(format!("{path}: corrupt baked texture"));
            }
            let w = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
            let h = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
            if bytes.len() != 8 + (w as usize * h as usize * 4) {
                return Err(format!("{path}: corrupt baked texture"));
            }
            return Ok((bytes[8..].to_vec(), w, h));
        };
        let (rgba, w, h) = self.decode_cached(path, max, cache)?;
        if self.bake.is_some() {
            let mut out = Vec::with_capacity(8 + rgba.len());
            out.extend_from_slice(&w.to_le_bytes());
            out.extend_from_slice(&h.to_le_bytes());
            out.extend_from_slice(&rgba);
            self.stage(&baked, &out, vfs::normalize(path));
        }
        Ok((rgba, w, h))
    }

    fn decode_cached(&self, path: &str, max: u32, cache: &Path) -> Result<(Vec<u8>, u32, u32), String> {
        let key = format!("{path}@{max}");
        let stamp = self.vfs.stamp(path).unwrap_or(0);
        let file = cache.join(format!("tex_{:016x}.raw", fnv1a64(key.as_bytes())));
        if let Ok(bytes) = std::fs::read(&file)
            && bytes.len() > 16
            && u64::from_le_bytes(bytes[0..8].try_into().unwrap()) == stamp
        {
            let w = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
            let h = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
            if bytes.len() == 16 + (w * h * 4) as usize {
                return Ok((bytes[16..].to_vec(), w, h));
            }
        }
        let t = Instant::now();
        let data = self.vfs.read(path).map_err(|e| format!("{path}: {e}"))?;
        let img = if data.starts_with(&[0xFF, 0xD8]) { jpeg::decode(&data) } else { png::decode(&data) }.map_err(|e| format!("{path}: {e}"))?;
        let (rgba, w, h) = image::fit(img.rgba, img.width, img.height, max, true);
        let mut out = Vec::with_capacity(16 + rgba.len());
        out.extend_from_slice(&stamp.to_le_bytes());
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        out.extend_from_slice(&rgba);
        let _ = std::fs::create_dir_all(cache);
        if let Err(e) = std::fs::write(&file, &out) {
            warn!("texture cache {}: {e}", file.display());
        }
        info!("decoded {path} → {w}x{h} ({:.0} ms)", t.elapsed().as_secs_f64() * 1000.0);
        Ok((rgba, w, h))
    }

    /// GPU texture for an image file (repeat-wrapped, mipmapped).
    pub fn texture(&mut self, renderer: &mut Renderer, path: &str, max: u32) -> Option<TextureId> {
        if let Some(&t) = self.textures.get(path) {
            return Some(t);
        }
        let t = match self.image(path, max) {
            Ok((rgba, w, h)) => renderer.create_texture(w, h, &rgba, path).map_err(|e| e.to_string()),
            Err(e) => Err(e),
        };
        match t {
            Ok(t) => {
                self.textures.insert(path.to_owned(), t);
                Some(t)
            }
            Err(e) => {
                warn!("texture {path}: {e}");
                None
            }
        }
    }
}

/// A material from an embedded glTF material (`src`, whose texture
/// indices point into `textures`), shaded as `shade`. Missing maps are
/// flat (normal), from the factors (ORM) or white (color).
fn own_material(r: &mut Renderer, textures: &[TextureId], src: &atlas::asset::MaterialData, shade: Shade) -> Result<atlas::render::MaterialId, String> {
    fn e(err: impl ToString) -> String {
        err.to_string()
    }
    let tex = |t: Option<u32>| t.map(|t| textures[t as usize]);
    let color = src.base_color;
    let normal = match tex(src.normal) {
        Some(t) => t,
        None => r.flat_normal().map_err(e)?,
    };
    let orm = match tex(src.orm) {
        Some(t) => t,
        None => r.uniform_orm(1.0, src.roughness, src.metallic).map_err(e)?,
    };
    // Skin shading needs a texture: white stands in.
    let texture = tex(src.texture);
    let textured = |r: &mut Renderer| match texture {
        Some(t) => Ok(t),
        None => r.create_texture(1, 1, &[255; 4], "white").map_err(e),
    };
    match shade {
        Shade::Skin => {
            let t = textured(r)?;
            r.create_skin_material(color, t, normal, orm).map_err(e)
        }
        Shade::Eye => r.create_eye_material(color, texture).map_err(e),
        Shade::Pbr => r.create_pbr_material(&MaterialDesc { color, texture, unlit: false }, normal, orm).map_err(e),
    }
}
