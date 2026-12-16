//! The player's look: character (V8 or Mira), hair style, beard, hair
//! color and skin tone, chosen in the character screen and kept in the
//! user data folder (`look.cfg`).
//!
//! Hair and beards are grown by the game (`character::groom`) in the
//! chosen color. Skin tones are material variants made once at startup
//! that scale the skin material's color; the first is the authored look.

use std::path::Path;

use atlas::core::config::Config;
use atlas::render::{MaterialId, Model, Renderer, TextureId};
use atlas::{info, warn};

use crate::assets::Assets;

/// Where the hero's textures are (see `character/avatar.rs`).
const ROOT: &str = "custom/block09";
/// Skin color multiplier the hero is authored with.
const SKIN_BASE: [f32; 3] = [0.71, 0.62, 0.55];
/// Mean linear albedo of the hero's authored (natural) hair.
const NATURAL_HAIR: [f32; 3] = [0.0115, 0.0074, 0.0051];

/// Player characters; ids are saved and are the text keys of their names.
/// The first is the default (V8, the hero); Mira comes from the character
/// lab with her own authored hair and clothes.
pub const CHARACTERS: &[&str] = &["v8", "mira"];
/// Index of the hero in [`CHARACTERS`].
pub const HERO: usize = 0;
/// Index of the character-lab woman in [`CHARACTERS`].
pub const MIRA: usize = 1;
/// Hair styles grown in game (`character::groom`); ids are saved and are
/// the text keys of their names. The first is the default.
pub const HAIR_STYLES: &[&str] = &["crop", "buzz", "slick", "long", "bald"];
/// Beards grown in game; the first is the default.
pub const BEARDS: &[&str] = &["none", "stubble", "short", "full", "goatee"];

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

/// Indices into [`HAIR`], [`SKIN`], [`HAIR_STYLES`] and [`BEARDS`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub character: usize,
    pub hair: usize,
    pub skin: usize,
    pub style: usize,
    pub beard: usize,
}

impl Look {
    pub fn character_id(&self) -> &'static str {
        CHARACTERS[self.character.min(CHARACTERS.len() - 1)]
    }

    pub fn style_id(&self) -> &'static str {
        HAIR_STYLES[self.style.min(HAIR_STYLES.len() - 1)]
    }

    pub fn beard_id(&self) -> &'static str {
        BEARDS[self.beard.min(BEARDS.len() - 1)]
    }

    /// Mean linear albedo of the hair color.
    pub fn hair_color(&self) -> [f32; 3] {
        HAIR[self.hair.min(HAIR.len() - 1)].color.unwrap_or(NATURAL_HAIR)
    }
}

impl Look {
    pub fn load(path: &Path) -> Self {
        let find = |list: &[Swatch], id: Option<&str>| id.and_then(|id| list.iter().position(|s| s.id == id)).unwrap_or(0);
        let find_id = |list: &[&str], id: Option<&str>| id.and_then(|id| list.iter().position(|s| *s == id)).unwrap_or(0);
        match Config::load(path) {
            Ok(Some(c)) => Self {
                character: find_id(CHARACTERS, c.get_str("character")),
                hair: find(HAIR, c.get_str("hair_color")),
                skin: find(SKIN, c.get_str("skin_tone")),
                style: find_id(HAIR_STYLES, c.get_str("hair_style")),
                beard: find_id(BEARDS, c.get_str("beard")),
            },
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
        let text = format!(
            "character = {}\nhair_color = {}\nskin_tone = {}\nhair_style = {}\nbeard = {}\n",
            self.character_id(),
            HAIR[self.hair].id,
            SKIN[self.skin].id,
            self.style_id(),
            self.beard_id()
        );
        std::fs::write(path, text)
    }
}

/// The player's skin material variants and the model parts they go on.
pub struct Wardrobe {
    skin_parts: Vec<(usize, usize)>,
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
        let surfaces = ["face", "body"];
        let skin_parts: Vec<(usize, usize)> = surfaces.iter().enumerate().map(|(i, s)| parts(s).map(|p| p.into_iter().map(move |p| (i, p)))).collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect();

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
        info!("character look: {} hair styles, {} beards, {} hair colors, {} skin tones", HAIR_STYLES.len(), BEARDS.len(), HAIR.len(), SKIN.len());
        Ok(Self { skin_parts, skin })
    }

    /// Puts the look's skin on the model (hair is grown separately).
    /// Characters made from the model afterwards wear it.
    pub fn apply(&self, model: &mut Model, look: Look) {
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

fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_round_trips_by_id() {
        let dir = std::env::temp_dir().join(format!("prison-look-{}", std::process::id()));
        let path = dir.join("look.cfg");
        let look = Look { character: 1, hair: HAIR.iter().position(|s| s.id == "ginger").unwrap(), skin: 3, style: 3, beard: 2 };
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
        for id in CHARACTERS {
            assert!(en.get(&format!("look.character.{id}")).is_some(), "look.character.{id}");
        }
        for id in HAIR_STYLES {
            assert!(en.get(&format!("look.style.{id}")).is_some(), "look.style.{id}");
        }
        for id in BEARDS {
            assert!(en.get(&format!("look.beard.{id}")).is_some(), "look.beard.{id}");
        }
    }
}
