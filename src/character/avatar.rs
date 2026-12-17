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

/// The hero (step 5, character_art/head_04_cards.blend): body with the
/// baked face, eyes, hair cards, shorts (glTF materials). Exported by
/// `tools/blender/export_character.py`, maps by `bake_character.py`.
const HERO_MESH: &str = "custom/hero04/v04/hero.glb";
/// The same export at the base sculpt level (multires 0) for the crowd:
/// dozens of skinned copies, hair cards on each.
const CAST_MESH: &str = "custom/hero04/v04/cast.glb";
const SKIN: Surface = SkinMapped([1.0; 4]);
const HERO04: Avatar = Avatar {
    mesh: HERO_MESH,
    height: 1.79,
    surfaces: &[("body", SKIN), ("eye.L", Eye), ("eye.R", Eye), ("hair", Fiber)],
};

/// Everyone else wears the hero too: inmates in orange shorts, guards in
/// navy (one look for the whole cast, tinted per body).
const INMATE: Avatar = Avatar {
    mesh: CAST_MESH,
    height: 1.76,
    surfaces: &[("body", SKIN), ("eye.L", Eye), ("eye.R", Eye), ("hair", Fiber), ("shorts", Solid([0.62, 0.17, 0.035, 1.0]))],
};
const GUARD: Avatar = Avatar {
    mesh: CAST_MESH,
    height: 1.83,
    surfaces: &[("body", SKIN), ("eye.L", Eye), ("eye.R", Eye), ("hair", Fiber), ("shorts", Solid([0.035, 0.055, 0.12, 1.0]))],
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
    HERO04.load(r, assets, lib).or_else(|error| {
        warn!("using legacy inmate for player: {error}");
        let model = load_inmate(r, assets, [0.95, 0.38, 0.08], "inmate_player")?;
        Ok(Rig::new(model, lib, Skeleton::Biped, 1.76))
    })
}

/// An inmate (`guard` false) or a guard: the hero's body.
/// Crowds get the simplified copies too, dressed like the full model.
pub fn cast_rig(r: &mut Renderer, assets: &Assets, lib: &Library, guard: bool) -> Result<Rig, String> {
    let a = if guard { &GUARD } else { &INMATE };
    let mut rig = a.load(r, assets, lib)?;
    let data = assets.model_data(a.mesh, 2048)?;
    let mut lod = super::lod_models(r, &data, if guard { "guard" } else { "inmate" });
    for m in &mut lod {
        if m.parts.len() == rig.model.parts.len() {
            for (p, q) in m.parts.iter_mut().zip(&rig.model.parts) {
                p.1 = q.1;
            }
        }
    }
    rig.lod = lod;
    Ok(rig)
}
