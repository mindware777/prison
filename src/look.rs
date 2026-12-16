//! The player's look: hair color and skin tone, chosen in the character
//! screen and kept in the user data folder (`look.cfg`).
//!
//! Colors are material variants made once at startup. The hair texture is
//! turned into a neutral gray (its strand detail kept) and dyed through the
//! material color; skin tones scale the skin material's color. The first
//! entry of each palette is the authored look.

use std::path::Path;

use atlas::core::config::Config;
use atlas::render::{MaterialId, Model, Renderer, TextureId};
use atlas::{info, warn};

use crate::assets::Assets;

/// Where the hero's textures are (see `character/avatar.rs`).
const ROOT: &str = "custom/block09";
/// Skin color multiplier the hero is authored with.
const SKIN_BASE: [f32; 3] = [0.71, 0.62, 0.55];
/// Alpha below which a hair texel is cut out (matches the renderer).
const FIBER_CLIP: f32 = 0.32;

pub struct Swatch {
    /// Stable id (saved), and the text key of its name.
    pub id: &'static str,
    /// Average linear albedo (hair) or the skin multiplier. `None`: as
    /// authored.
    pub color: Option<[f32; 3]>,
}

const fn sw(id: &'static str, c: [f32; 3]) -> Swatch {
    Swatch { id, color: Some(c) }
}

/// Mean linear albedo of each dye (measured hair is darker than it looks).
pub const HAIR: &[Swatch] = &[
    Swatch { id: "natural", color: None },
    sw("black", [0.010, 0.008, 0.007]),
    sw("dark_brown", [0.035, 0.022, 0.014]),
    sw("brown", [0.090, 0.055, 0.032]),
    sw("light_brown", [0.20, 0.13, 0.075]),
    sw("auburn", [0.11, 0.035, 0.018]),
    sw("ginger", [0.42, 0.16, 0.06]),
    sw("blonde", [0.55, 0.40, 0.22]),
    sw("platinum", [0.75, 0.70, 0.60]),
    sw("gray", [0.30, 0.29, 0.28]),
    sw("white", [0.80, 0.80, 0.78]),
];

pub const SKIN: &[Swatch] = &[
    Swatch { id: "natural", color: None },
    sw("light", [0.86, 0.76, 0.68]),
    sw("tan", [0.62, 0.50, 0.40]),
    sw("brown", [0.46, 0.34, 0.25]),
    sw("deep", [0.30, 0.21, 0.15]),
];

/// Indices into [`HAIR`] and [`SKIN`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub hair: usize,
    pub skin: usize,
}

impl Look {
    pub fn load(path: &Path) -> Self {
        let find = |list: &[Swatch], id: Option<&str>| id.and_then(|id| list.iter().position(|s| s.id == id)).unwrap_or(0);
        match Config::load(path) {
            Ok(Some(c)) => Self { hair: find(HAIR, c.get_str("hair_color")), skin: find(SKIN, c.get_str("skin_tone")) },
            Ok(None) => Self::default(),
            Err(e) => {
                warn!("{}: {e}", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = format!("hair_color = {}\nskin_tone = {}\n", HAIR[self.hair].id, SKIN[self.skin].id);
        std::fs::write(path, text)
    }
}

/// The player's material variants and the model parts they go on.
pub struct Wardrobe {
    hair_parts: Vec<usize>,
    skin_parts: Vec<(usize, usize)>,
    /// Per [`HAIR`] entry.
    hair: Vec<MaterialId>,
    /// Per [`SKIN`] entry, one material per skin surface (face, body).
    skin: Vec<Vec<MaterialId>>,
}

impl Wardrobe {
    /// `None` if the model is not the hero (e.g. the fallback inmate).
    pub fn new(r: &mut Renderer, assets: &Assets, model: &Model) -> Option<Self> {
        match Self::build(r, assets, model) {
            Ok(w) => Some(w),
            Err(e) => {
                info!("character look: fixed ({e})");
                None
            }
        }
    }

    fn build(r: &mut Renderer, assets: &Assets, model: &Model) -> Result<Self, String> {
        let parts = |name: &str| -> Result<Vec<usize>, String> {
            let node = model.node(name).ok_or_else(|| format!("no `{name}` part"))?;
            Ok(model.nodes[node].meshes.iter().map(|&m| m as usize).collect())
        };
        let hair_parts = parts("hair")?;
        let surfaces = ["face", "body"];
        let skin_parts: Vec<(usize, usize)> = surfaces.iter().enumerate().map(|(i, s)| parts(s).map(|p| p.into_iter().map(move |p| (i, p)))).collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect();

        // Hair: dye a neutral copy of the authored texture.
        let (mut pixels, w, h) = assets.image(&format!("{ROOT}/hair_color.png"), 2048)?;
        let mean = neutralize(&mut pixels);
        let gray = r.create_texture(w, h, &pixels, "hair_neutral").map_err(text)?;
        let natural_hair = model.parts[hair_parts[0]].1;
        let mut hair = Vec::new();
        for s in HAIR {
            hair.push(match s.color {
                None => natural_hair,
                Some(c) => r.create_tinted_fiber_material(gray, [c[0] / mean, c[1] / mean, c[2] / mean, 1.0]).map_err(text)?,
            });
        }

        // Skin: the same maps under another color.
        let mut maps: Vec<[TextureId; 3]> = Vec::new();
        for s in surfaces {
            let mut tex = |suffix: &str, color: bool| -> Result<TextureId, String> {
                let file = format!("{ROOT}/{s}_{suffix}.png");
                let (px, w, h) = assets.image(&file, 2048)?;
                if color { r.create_texture(w, h, &px, &file) } else { r.create_data_texture(w, h, &px, &file) }.map_err(text)
            };
            maps.push([tex("color", true)?, tex("normal", false)?, tex("orm", false)?]);
        }
        let mut skin = Vec::new();
        for s in SKIN {
            let mut per = Vec::new();
            for (i, m) in maps.iter().enumerate() {
                per.push(match s.color {
                    None => model.parts[skin_parts.iter().find(|p| p.0 == i).map_or(0, |p| p.1)].1,
                    Some(c) => r.create_skin_material([c[0], c[1], c[2], 1.0], m[0], m[1], m[2]).map_err(text)?,
                });
            }
            skin.push(per);
        }
        info!("character look: {} hair colors, {} skin tones", HAIR.len(), SKIN.len());
        Ok(Self { hair_parts, skin_parts, hair, skin })
    }

    /// Puts the look's materials on the model. Characters made from the
    /// model afterwards wear it.
    pub fn apply(&self, model: &mut Model, look: Look) {
        for &p in &self.hair_parts {
            model.parts[p].1 = self.hair[look.hair.min(self.hair.len() - 1)];
        }
        let skin = &self.skin[look.skin.min(self.skin.len() - 1)];
        for &(surface, p) in &self.skin_parts {
            model.parts[p].1 = skin[surface];
        }
    }
}

fn text(e: impl ToString) -> String {
    e.to_string()
}

/// Swatch color (sRGB) of hair dye `i`: its mean albedo, shown brighter
/// as lit hair reads.
pub fn hair_swatch(i: usize) -> [u8; 3] {
    // Mean of the authored texture.
    let c = HAIR[i].color.unwrap_or([0.0115, 0.0074, 0.0051]);
    to_srgb(c, 1.6)
}

/// Swatch color (sRGB) of skin tone `i`: the texture's typical tone under
/// the tone's multiplier, brightened as lit skin reads.
pub fn skin_swatch(i: usize) -> [u8; 3] {
    // Median of the face texture (linear).
    const TEXTURE: [f32; 3] = [0.168, 0.080, 0.054];
    let c = SKIN[i].color.unwrap_or(SKIN_BASE);
    to_srgb([TEXTURE[0] * c[0], TEXTURE[1] * c[1], TEXTURE[2] * c[2]], 2.4)
}

fn to_srgb(c: [f32; 3], gain: f32) -> [u8; 3] {
    c.map(|v| (linear_to_srgb(v * gain) * 255.0).round() as u8)
}

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// Rewrites sRGB `rgba` as gray with the same relative brightness, the
/// brightest 1% of the visible strands at white. Returns the mean linear
/// gray of the visible texels.
fn neutralize(rgba: &mut [u8]) -> f32 {
    let lum = |p: &[u8; 4]| {
        let [r, g, b] = [p[0], p[1], p[2]].map(|c| srgb_to_linear(c as f32 / 255.0));
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let visible = |p: &[u8; 4]| p[3] as f32 / 255.0 >= FIBER_CLIP;
    let mut l: Vec<f32> = rgba.as_chunks::<4>().0.iter().filter(|p| visible(p)).map(lum).collect();
    if l.is_empty() {
        return 1.0;
    }
    l.sort_by(f32::total_cmp);
    let top = l[((l.len() - 1) as f32 * 0.99).round() as usize].max(1e-4);
    let (mut sum, mut n) = (0.0, 0);
    for p in rgba.as_chunks_mut::<4>().0 {
        let g = (lum(p) / top).min(1.0);
        if visible(p) {
            sum += g;
            n += 1;
        }
        let v = (linear_to_srgb(g) * 255.0).round() as u8;
        p[..3].copy_from_slice(&[v, v, v]);
    }
    (sum / n as f32).max(1e-3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_hair_keeps_detail_and_reports_its_mean() {
        // Two visible texels (one twice as bright) and a cut-out one.
        let dark = (linear_to_srgb(0.01) * 255.0).round() as u8;
        let bright = (linear_to_srgb(0.02) * 255.0).round() as u8;
        let mut px = vec![dark, dark, dark, 255, bright, bright, bright, 255, 200, 0, 0, 0];
        let mean = neutralize(&mut px);
        assert_eq!(&px[4..7], &[255, 255, 255], "brightest strands become white");
        let half = srgb_to_linear(px[0] as f32 / 255.0);
        assert!((half - 0.5).abs() < 0.05, "relative brightness kept: {half}");
        assert!((mean - 0.75).abs() < 0.05, "mean of visible texels: {mean}");
        assert_eq!(px[8], px[9], "gray everywhere");
    }

    #[test]
    fn look_round_trips_by_id() {
        let dir = std::env::temp_dir().join(format!("prison-look-{}", std::process::id()));
        let path = dir.join("look.cfg");
        let look = Look { hair: HAIR.iter().position(|s| s.id == "ginger").unwrap(), skin: 3 };
        look.save(&path).unwrap();
        assert_eq!(Look::load(&path), look);
        std::fs::write(&path, "hair_color = purple\n").unwrap();
        assert_eq!(Look::load(&path), Look::default(), "unknown ids fall back to the authored look");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_swatch_has_a_name() {
        let en = atlas::i18n::Pack::parse(include_str!("../lang/en.lang")).unwrap();
        for s in HAIR {
            assert!(en.get(&format!("look.hair.{}", s.id)).is_some(), "look.hair.{}", s.id);
        }
        for s in SKIN {
            assert!(en.get(&format!("look.skin.{}", s.id)).is_some(), "look.skin.{}", s.id);
        }
    }
}
