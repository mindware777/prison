//! Asset access for the game: one virtual file system over `assets/`,
//! glTF models cooked on first use into `cooked/`, and tiling textures
//! (JPEG/PNG) decoded once and cached downscaled.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use atlas::asset::cook::{self, ImportSettings};
use atlas::asset::{ModelData, image, jpeg, png};
use atlas::core::vfs::{Vfs, fnv1a64};
use atlas::render::{MaterialDesc, Model, Renderer, TextureId};
use atlas::{info, warn};

pub struct Assets {
    pub vfs: Vfs,
    cache: PathBuf,
    textures: HashMap<String, TextureId>,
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
    Color,
    Pbr([f32; 4]),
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
        let mut model = r.load_model(&data, path).map_err(|e| e.to_string())?;
        for (name, surface, meshes) in slots {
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
                Surface::Color => {
                    let texture = Some(upload("color")?);
                    r.create_material(&MaterialDesc { color: [1.0; 4], texture, unlit: false })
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

    pub fn open(root: &Path, cache: &Path) -> Result<Self, String> {
        let mut vfs = Vfs::new();
        let n = vfs.mount_dir("assets", root).map_err(|e| format!("{}: {e} (run tools/fetch_assets.py and tools/fetch_fab.py)", root.display()))?;
        info!("assets: {n} files under {}", root.display());
        Ok(Self { vfs, cache: cache.to_path_buf(), textures: HashMap::new() })
    }

    /// Imports (or loads the cooked copy of) a glTF model.
    pub fn model_data(&self, path: &str, max_texture: u32) -> Result<ModelData, String> {
        let settings = ImportSettings { max_texture_size: max_texture, ..Default::default() };
        let t = Instant::now();
        let (data, cooked) = cook::load_vfs(&self.vfs, path, &self.cache, &settings)?;
        if cooked {
            info!("cooked {path} ({:.0} ms)", t.elapsed().as_secs_f64() * 1000.0);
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
        let key = format!("{path}@{max}");
        let stamp = self.vfs.stamp(path).unwrap_or(0);
        let file = self.cache.join(format!("tex_{:016x}.raw", fnv1a64(key.as_bytes())));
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
        let _ = std::fs::create_dir_all(&self.cache);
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
