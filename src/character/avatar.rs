//! Each outfit shares the same motion library. A skinned part is addressed
//! by its authored node name, so mesh order and material order can change.
use super::{Library, Rig, Skeleton, groom, load_inmate};
use crate::assets::{Assets, Shade, Surface, Surface::*};
use atlas::render::Renderer;
use atlas::warn;

struct Avatar {
    mesh: &'static str,
    skeleton: Skeleton,
    height: f32,
    surfaces: &'static [(&'static str, Surface)],
    /// Grow hair and beards in game ([`groom`]): authored meshes on these
    /// nodes are dropped, and the head is measured on the skin surfaces.
    groom: Option<Groom>,
}

struct Groom {
    authored: &'static [&'static str],
    skin: &'static [&'static str],
    head: &'static str,
}

const PLAYER: Avatar = Avatar {
    mesh: "custom/block09/v8/hero.glb",
    skeleton: Skeleton::Mixamo,
    height: 1.79,
    surfaces: &[
        ("face", Skin([0.71, 0.62, 0.55, 1.0])),
        ("body", Skin([0.71, 0.62, 0.55, 1.0])),
        ("eye", Eye),
        ("shirt", Pbr([0.66, 0.62, 0.58, 1.0])),
        ("pants", Pbr([0.66, 0.62, 0.58, 1.0])),
        ("trim", Pbr([0.62, 0.59, 0.54, 1.0])),
        ("snaps", Solid([0.105, 0.066, 0.04, 1.0])),
        ("shoes", Solid([0.024, 0.022, 0.019, 1.0])),
    ],
    groom: Some(Groom { authored: &["hair"], skin: &["face", "body"], head: "mixamorig:Head" }),
};

/// Block 09's female inmate, from the character lab pipeline
/// (`arts/character_lab`: `export.py` names the parts). Her GLB carries its
/// own materials, textures and vertex colors; only the shading model is
/// chosen here. Parts not listed keep their embedded material. The hair
/// is a solid shell there, not cards, so it shades as a surface.
/// Chosen in the character screen (or `PRISON_AVATAR=female`).
const FEMALE: Avatar = Avatar {
    mesh: "custom/block09/female/hero.glb",
    skeleton: Skeleton::Mixamo,
    height: 1.68,
    surfaces: &[
        ("body", Own(Shade::Skin)),
        ("eye", Own(Shade::Eye)),
        ("iris", Own(Shade::Eye)),
        ("hair", Own(Shade::Pbr)),
    ],
    groom: None,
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
        let mut data = assets.model_data(self.mesh, 2048)?;
        let mut head = None;
        if let Some(g) = &self.groom {
            for node in data.nodes.iter_mut().filter(|n| g.authored.contains(&n.name.as_str())) {
                node.meshes.clear();
            }
            head = groom::Head::measure(&data, g.skin, g.head)
                .map_err(|e| warn!("no in-game hair: {e}"))
                .ok();
        }
        let model = assets.dress(r, self.mesh, &data, self.surfaces, bones)?;
        let mut rig = Rig::new(model, lib, self.skeleton, self.height);
        rig.head = head;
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

/// Loads one of the player characters (ids from [`crate::look::CHARACTERS`]).
/// The hero falls back to the legacy inmate if its files are missing.
pub fn player_rig(r: &mut Renderer, assets: &Assets, lib: &Library, character: &str) -> Result<Rig, String> {
    if character == "mira" {
        return FEMALE.load(r, assets, lib);
    }
    PLAYER.load(r, assets, lib).or_else(|error| {
        warn!("using legacy inmate for player: {error}");
        let model = load_inmate(r, assets, [0.95, 0.38, 0.08], "inmate_player")?;
        Ok(Rig::new(model, lib, Skeleton::Biped, 1.76))
    })
}
