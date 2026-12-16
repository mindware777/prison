//! Each outfit shares the same motion library. A skinned part is addressed
//! by its authored node name, so mesh order and material order can change.
use super::{Library, Rig, Skeleton, load_inmate};
use crate::assets::{Assets, Surface, Surface::*};
use atlas::render::Renderer;
use atlas::warn;

struct Avatar {
    mesh: &'static str,
    skeleton: Skeleton,
    height: f32,
    surfaces: &'static [(&'static str, Surface)],
}

const PLAYER: Avatar = Avatar {
    mesh: "custom/block09/v8/hero.glb",
    skeleton: Skeleton::Mixamo,
    height: 1.79,
    surfaces: &[
        ("face", Skin([0.71, 0.62, 0.55, 1.0])),
        ("body", Skin([0.71, 0.62, 0.55, 1.0])),
        ("eye", Color),
        ("hair", Fiber),
        ("shirt", Pbr([0.66, 0.62, 0.58, 1.0])),
        ("pants", Pbr([0.66, 0.62, 0.58, 1.0])),
        ("trim", Pbr([0.62, 0.59, 0.54, 1.0])),
        ("snaps", Solid([0.105, 0.066, 0.04, 1.0])),
        ("shoes", Solid([0.024, 0.022, 0.019, 1.0])),
    ],
};

impl Avatar {
    fn load(&self, r: &mut Renderer, assets: &Assets, lib: &Library) -> Result<Rig, String> {
        let bones: &[&str] = match self.skeleton {
            Skeleton::Mixamo => &[
                "mixamorig:Hips",
                "mixamorig:LeftUpLeg",
                "mixamorig:RightUpLeg",
                "mixamorig:Head",
            ],
            Skeleton::Biped => &[
                "Scavenger_ Pelvis",
                "Scavenger_ L Thigh",
                "Scavenger_ R Thigh",
                "Scavenger_ Head",
            ],
        };
        let model = assets.dressed_model(r, self.mesh, self.surfaces, bones)?;
        let mut rig = Rig::new(model, lib, self.skeleton, self.height);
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

pub fn player_rig(r: &mut Renderer, assets: &Assets, lib: &Library) -> Result<Rig, String> {
    PLAYER.load(r, assets, lib).or_else(|error| {
        warn!("using legacy inmate for player: {error}");
        let model = load_inmate(r, assets, [0.95, 0.38, 0.08], "inmate_player")?;
        Ok(Rig::new(model, lib, Skeleton::Biped, 1.76))
    })
}
