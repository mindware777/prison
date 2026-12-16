//! Character screen (title menu → Character): the player stands in the
//! hall, the camera on his face, and the hair color and skin tone are
//! picked from swatches. Browsing previews at once; Enter keeps the choice,
//! Esc leaves without it.

use atlas::i18n::tr;
use atlas::math::{DVec3, Vec3};
use atlas::render::{Camera, Color};
use atlas::{Engine, Key};

use crate::character::{Character, Clip, Motion};
use crate::hud::{ACCENT, DIM, PANEL, Ui};
use crate::look::{HAIR, Look, SKIN, Swatch, hair_swatch, skin_swatch};
use crate::scenes::wakeup::{RIG_PLAYER, World, morning};

/// Where he stands: mid-hall, facing down its length (+X).
const SPOT: Vec3 = Vec3::new(-3.0, 0.0, crate::level::HALL_D * 0.5);
const FACING: f32 = std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Category {
    Hair,
    Skin,
}

const CATEGORIES: [Category; 2] = [Category::Hair, Category::Skin];

impl Category {
    fn swatches(self) -> &'static [Swatch] {
        match self {
            Self::Hair => HAIR,
            Self::Skin => SKIN,
        }
    }
    fn title(self) -> &'static str {
        tr(match self {
            Self::Hair => "look.hair",
            Self::Skin => "look.skin",
        })
    }
    fn name(self, i: usize) -> &'static str {
        let key = match self {
            Self::Hair => format!("look.hair.{}", HAIR[i].id),
            Self::Skin => format!("look.skin.{}", SKIN[i].id),
        };
        tr(&key)
    }
}

/// What the game must do after an update.
pub enum Event {
    None,
    /// Show this look (put it on the model and call [`Creator::refit`]).
    Preview(Look),
    /// Keep this look.
    Save(Look),
    /// Leave; the saved look stands.
    Back,
}

pub struct Creator {
    player: Character,
    category: usize,
    /// The look on screen.
    look: Look,
    /// The look saved last.
    saved: Look,
    /// Turn of the body (Q/E) and camera distance, 0 = face .. 1 = full body.
    turn: f32,
    zoom: f32,
    zoom_to: f32,
    t: f32,
    /// Time left on the "applied" flash.
    flash: f32,
    opening: bool,
}

impl Creator {
    pub fn new(w: &World, r: &mut atlas::render::Renderer, saved: Look) -> Result<Self, String> {
        let player = Self::spawn(w, r)?;
        Ok(Self { player, category: 0, look: saved, saved, turn: 0.0, zoom: 0.0, zoom_to: 0.0, t: 0.0, flash: 0.0, opening: true })
    }

    fn spawn(w: &World, r: &mut atlas::render::Renderer) -> Result<Character, String> {
        Character::new(r, &w.rigs, &w.lib, RIG_PLAYER, SPOT, FACING, Clip::Lib(Motion::IdleRelaxed))
    }

    /// Rebuilds the body after its materials changed (keeping the pose's
    /// timing, so the idle does not restart visibly).
    pub fn refit(&mut self, w: &World, r: &mut atlas::render::Renderer) -> Result<(), String> {
        let fresh = Self::spawn(w, r)?;
        let old = std::mem::replace(&mut self.player, fresh);
        self.player.restart(Clip::Lib(Motion::IdleRelaxed), 0.0);
        self.player.update(&w.rigs, &w.lib, old.clip_time());
        old.dispose(r);
        Ok(())
    }

    pub fn dispose(self, r: &mut atlas::render::Renderer) {
        self.player.dispose(r);
    }

    fn selected(&mut self) -> &mut usize {
        match CATEGORIES[self.category] {
            Category::Hair => &mut self.look.hair,
            Category::Skin => &mut self.look.skin,
        }
    }

    /// Keys; `frozen` while a menu is over the screen.
    pub fn update(&mut self, e: &mut Engine, w: &World, dt: f32, frozen: bool) -> Event {
        self.t += dt;
        self.flash = (self.flash - dt).max(0.0);
        let r = e.renderer();
        self.player.update(&w.rigs, &w.lib, dt);
        self.player.update_cloth(r, &w.rigs, dt);
        // The key that opened the screen is still down this frame.
        if frozen || std::mem::take(&mut self.opening) {
            return Event::None;
        }
        let input = e.input();
        // Turn and zoom.
        self.turn += input.axis(Key::Q, Key::E) * dt * 2.2;
        if input.was_pressed(Key::Z) {
            self.zoom_to = if self.zoom_to < 0.5 { 1.0 } else { 0.0 };
        }
        self.zoom_to = (self.zoom_to - input.wheel() * 0.2).clamp(0.0, 1.0);
        self.zoom += (self.zoom_to - self.zoom) * (1.0 - (-dt * 6.0).exp());
        self.player.yaw = FACING + self.turn;

        if input.was_pressed(Key::Escape) {
            return Event::Back;
        }
        if input.was_pressed(Key::Enter) || input.was_pressed(Key::Space) {
            self.saved = self.look;
            self.flash = 1.6;
            return Event::Save(self.look);
        }
        let n = CATEGORIES.len();
        if input.was_pressed(Key::Up) {
            self.category = (self.category + n - 1) % n;
        }
        if input.was_pressed(Key::Down) || input.was_pressed(Key::Tab) {
            self.category = (self.category + 1) % n;
        }
        let count = CATEGORIES[self.category].swatches().len();
        let before = self.look;
        let left = input.was_pressed(Key::Left) || input.was_pressed(Key::A);
        let right = input.was_pressed(Key::Right) || input.was_pressed(Key::D);
        let sel = self.selected();
        if left {
            *sel = (*sel + count - 1) % count;
        }
        if right {
            *sel = (*sel + 1) % count;
        }
        if self.look != before { Event::Preview(self.look) } else { Event::None }
    }

    pub fn draw(&mut self, e: &mut Engine, w: &World) {
        let r = e.renderer();
        // Camera: in front of him, from the face to the whole body.
        let z = self.zoom * self.zoom * (3.0 - 2.0 * self.zoom);
        let dir = Vec3::new(FACING.sin(), 0.0, FACING.cos());
        let side = Vec3::new(dir.z, 0.0, -dir.x);
        let target = SPOT + Vec3::new(0.0, 1.62 - 0.60 * z, 0.0) - side * (0.17 * (1.0 - z) + 0.35 * z);
        let eye = target + dir * (0.78 + 2.6 * z) + side * (0.22 + 0.35 * z) + Vec3::Y * (0.03 + 0.25 * z);
        let forward = (target - eye).normalize_or_zero();
        let fov = (34.0 + 8.0 * z).to_radians();
        r.set_camera(Camera { position: DVec3::new(eye.x as f64, eye.y as f64, eye.z as f64), forward, fov_y: fov, near: 0.05 });
        let mut env = morning(w.level.sun_dir);
        env.shadow_center = Some(DVec3::new(SPOT.x as f64, 1.0, SPOT.z as f64));
        env.shadow_extent = 4.0;
        r.set_environment(env);
        r.draw_batch(&w.level.batch);
        r.draw_batch(&w.level.yard);
        r.draw_batch(&w.level.compound);
        for l in &w.level.lights {
            r.add_light(*l);
        }
        // A soft key light from the camera side, as in a barber's mirror.
        let key = eye + side * 0.6 + Vec3::Y * 0.5;
        r.add_light(atlas::render::Light { position: DVec3::new(key.x as f64, key.y as f64, key.z as f64), color: Vec3::new(1.0, 0.92, 0.82) * 2.2, radius: 4.0, spot: None });
        self.player.draw(r, &w.rigs);
    }

    pub fn draw_ui(&self, u: &mut Ui<'_>) {
        let f = u.fonts;
        let a = ((self.t / 0.6).clamp(0.0, 1.0) * 255.0) as u8;
        let cat = CATEGORIES[self.category];
        let list = cat.swatches();
        let sel = match cat {
            Category::Hair => self.look.hair,
            Category::Skin => self.look.skin,
        };
        let applied = match cat {
            Category::Hair => self.saved.hair,
            Category::Skin => self.saved.skin,
        };
        let (x, size, gap) = (64.0, 62.0, 10.0);
        let row_w = list.len() as f32 * (size + gap) - gap;
        u.rect(0.0, 650.0, x + row_w + 80.0, 430.0, PANEL.with_alpha(a / 2));

        // Category tabs, then the current one in large type.
        let mut tx = x;
        for (i, c) in CATEGORIES.iter().enumerate() {
            let color = if i == self.category { ACCENT } else { DIM };
            tx += u.text(f.medium, tx, 690.0, 20.0, color.with_alpha(a), c.title()) + 28.0;
        }
        u.text(f.medium, x, 730.0, 22.0, DIM.with_alpha(a), &format!("{}  /", tr("look.title")));
        u.text(f.bold, x, 758.0, 44.0, Color::WHITE.with_alpha(a), &cat.title().to_uppercase());
        u.text(f.medium, x, 832.0, 26.0, Color::WHITE.with_alpha(a), cat.name(sel));
        let count = format!("{} / {}", sel + 1, list.len());
        let cw = u.width(f.regular, 20.0, &count);
        u.text(f.regular, x + row_w - cw, 836.0, 20.0, DIM.with_alpha(a), &count);

        // Swatches: frame on the one shown, a bar under the saved one.
        let y = 878.0;
        for i in 0..list.len() {
            let sx = x + i as f32 * (size + gap);
            if i == sel {
                u.rect(sx - 4.0, y - 4.0, size + 8.0, size + 8.0, Color::WHITE.with_alpha(a));
            }
            u.rect(sx, y, size, size, Color::rgba(20, 22, 26, a));
            let [cr, cg, cb] = match cat {
                Category::Hair => hair_swatch(i),
                Category::Skin => skin_swatch(i),
            };
            u.rect(sx + 4.0, y + 4.0, size - 8.0, size - 8.0, Color::rgba(cr, cg, cb, a));
            if i == applied {
                u.rect(sx + 8.0, y + size + 8.0, size - 16.0, 4.0, ACCENT.with_alpha(a));
            }
        }
        let status = if self.flash > 0.0 {
            (tr("look.saved"), ACCENT)
        } else if sel == applied {
            (tr("look.applied"), DIM)
        } else {
            (tr("look.not_applied"), DIM)
        };
        u.text(f.regular, x, 972.0, 22.0, status.1.with_alpha(a), status.0);

        u.key_hints(
            &[
                (tr("look.key.choose"), "← →"),
                (tr("look.key.category"), "↑ ↓"),
                (tr("look.key.turn"), "Q E"),
                (tr("look.key.zoom"), "Z"),
                (tr("look.key.apply"), "Enter"),
                (tr("look.key.back"), "Esc"),
            ],
            a as f32 / 255.0,
        );
    }
}
