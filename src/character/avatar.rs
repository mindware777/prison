//! Each outfit shares the same motion library. A skinned part is addressed
//! by its authored node name, so mesh order and material order can change.
use super::{Library, Rig, Skeleton, load_inmate};
use crate::assets::{Assets, Surface, Surface::*};
use atlas::render::Renderer;
use atlas::warn;

/// A player character from `character_art/`: Blender Rigify, exported by
/// `tools/blender/export_character.py` (DEF bones only).
struct Avatar {
    mesh: &'static str,
    height: f32,
    surfaces: &'static [(&'static str, Surface)],
}

/// The hero (step 3: body, Rigify rig and shorts). Untextured so far:
/// plain skin, and the shorts keep their glTF materials.
const HERO03: Avatar = Avatar {
    mesh: "custom/hero03/v03/hero.glb",
    height: 1.79,
    // Linear albedo of a light skin tone (the tint multiplies white).
    surfaces: &[("body", SkinPlain([0.50, 0.35, 0.27, 1.0], 0.55))],
};

/// Deform bones every player rig must have.
const RIGIFY_BONES: [&str; 4] = ["DEF-spine", "DEF-thigh.L", "DEF-thigh.R", "DEF-spine.006"];

impl Avatar {
    fn load(&self, r: &mut Renderer, assets: &Assets, lib: &Library) -> Result<Rig, String> {
        let model = assets.dressed_model(r, self.mesh, self.surfaces, &RIGIFY_BONES)?;
        let mut rig = Rig::new(model, lib, Skeleton::Rigify, self.height);
        // The binding always loads when the model has hem joints, so the
        // developer panel can switch it on; PRISON_NO_CLOTH starts it off.
        if std::env::var_os("PRISON_NO_CLOTH").is_some() {
            super::hem::set_enabled(false);
        }
        if rig.model.node("Hem.00").is_some() {
            rig.hem = super::hem::Binding::load(r, &rig.model)
                .map_err(|e| warn!("using skeletal cloth: {e}"))
                .ok();
        }
        Ok(rig)
    }
}

/// The player: the character_art hero, or the legacy inmate if its files
/// are missing.
pub fn player_rig(r: &mut Renderer, assets: &Assets, lib: &Library) -> Result<Rig, String> {
    HERO03.load(r, assets, lib).or_else(|error| {
        warn!("using legacy inmate for player: {error}");
        let model = load_inmate(r, assets, [0.95, 0.38, 0.08], "inmate_player")?;
        Ok(Rig::new(model, lib, Skeleton::Biped, 1.76))
    })
}
