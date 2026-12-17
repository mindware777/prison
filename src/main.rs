//! Prison — 10-minute vertical slice on the ATLAS engine.
//!
//! The demo is a sequence of seven scenes. Played in order, the player's
//! choices carry from scene to scene (`story`); each scene can also be
//! started on its own (`N`/`B`, `PRISON_SCENE`), which is how the demo is
//! recorded as a video.
//!
//! - `assets`     VFS over `assets/`, model cooking, texture cache
//! - `font`       TrueType rasterizer plugged into the engine's font slot
//! - `geo`/`level` the cell block (procedural shells + props)
//! - `areas`      blockouts of the mess hall, laundry and yard
//! - `character`  skinned rigs, retargeted motion library, animator
//! - `hud`        objective panel, prompts, subtitles, choices, meters
//! - `options`    menus and the options screen (language packs)
//! - `sim`        the prison population (every inmate and guard, LOD'd)
//! - `story`      choices and consequences across scenes
//! - `scenes`     scene table, scene 1, and scenes 2–7 on shared gameplay
//! - `campaign`   the full game: free roam on the prison clock, nights in
//!   the cell, the story, escape routes and endings
//!
//! Text comes from `lang/en.lang` (built in); other languages are packs
//! downloaded from the options screen.

mod arch;
mod areas;
mod assets;
mod campaign;
mod character;
mod compound;
mod font;
mod geo;
mod hud;
mod level;
mod options;
mod plan;
mod props;
mod scenes;
mod sfx;
mod sim;
mod sim_overlay;
mod story;
mod treeline;
#[cfg(feature = "video")]
mod video;
mod voice;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::process::ExitCode;

use atlas::i18n::{tr, trf};
use atlas::render::Color;
use atlas::dev::DevUi;
use atlas::{AppDesc, Engine, Game, Key, info};

use assets::Assets;
use campaign::Campaign;
use character::Library;
use hud::{ACCENT, DIM, Fonts, Ui};
use options::{Menu, Options};
use scenes::wakeup::{RIG_GUARD, RIG_INMATE, RIG_PLAYER, WakeUp, World};
use scenes::viewer::Viewer;
use scenes::{PlayScene, SCENES};
use sim::Sim;
use sim::clock::Clock;
use sim::lod::Focus;
use sim::places::Layout;
use story::Story;

enum Active {
    Title(f32),
    WakeUp(Box<WakeUp>),
    Play(Box<PlayScene>),
    End(f32),
    /// Character viewer (a test stage, see `scenes::viewer`).
    Viewer(Box<Viewer>),
    /// The full game after the prologue.
    Campaign(Box<Campaign>),
}

/// Menus drawn over the title or a scene (which is frozen meanwhile).
enum Overlay {
    Main(Menu),
    Pause(Menu),
    /// Options, and whether Back returns to the pause menu.
    Options(Box<Options>, bool),
}

struct Prison {
    world: World,
    fonts: Fonts,
    index: usize,
    active: Active,
    overlay: Option<Overlay>,
    hud: bool,
    /// The prison's population; lives above the scenes.
    sim: Sim,
    sim_overlay: bool,
    story: Story,
    /// Game-clock speed (developer panel; PRISON_TIMESCALE sets the start
    /// value — slow software GPUs hit the engine's 0.1 s step clamp and
    /// fall behind real time).
    timescale: f32,
    /// Bake mode: the pack is written, quit on the first frame.
    baked: bool,
    /// Playing the prologue (scenes 1–7) of a new game: the scenes run on
    /// into each other and then into the campaign.
    prologue: bool,
    #[cfg(feature = "video")]
    recorder: Option<video::Recorder>,
}

/// The whole prison at a scene's start time (day 1).
fn sim_at(index: usize) -> Sim {
    Sim::prison(&Layout::prison(), 9, Clock::at(1, SCENES[index.min(SCENES.len() - 1)].clock))
}

/// Where the game's data comes from (decided once, in `main`).
enum Data {
    /// Shipped: `data/prison.apak` next to the executable.
    Pack(PathBuf),
    /// A source checkout: `assets/` and the `cooked/` cache in the working
    /// directory.
    Dev,
    /// `--bake out.apak`: load everything once, write the shipped pack, quit.
    Bake(PathBuf),
}

static DATA: OnceLock<Data> = OnceLock::new();

/// Shipped data file, relative to the executable.
const PACK: &str = "data/prison.apak";
const APP_ID: &str = "prison";

fn data() -> &'static Data {
    DATA.get().expect("data source chosen in main")
}

fn open_assets() -> Result<Assets, String> {
    match data() {
        Data::Pack(p) => Assets::open_pack(p),
        Data::Dev => Assets::open(Path::new("assets"), Path::new("cooked"), None),
        Data::Bake(out) => {
            let stage = out.with_extension("stage");
            let _ = std::fs::remove_dir_all(&stage);
            Assets::open(Path::new("assets"), Path::new("cooked"), Some(&stage))
        }
    }
}

/// Writes the staged files into the pack, and next to it the list of
/// source files they came from (for the credits).
fn finish_bake(assets: &Assets, out: &Path) -> Result<(), String> {
    let stage = out.with_extension("stage");
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let stats = atlas::core::vfs::write_pack(&stage, out).map_err(|e| format!("{}: {e}", out.display()))?;
    let sources = out.with_extension("sources.txt");
    std::fs::write(&sources, assets.baked_sources().join("\n") + "\n").map_err(|e| format!("{}: {e}", sources.display()))?;
    let _ = std::fs::remove_dir_all(&stage);
    info!("baked {} files ({:.1} MiB) into {}", stats.files, stats.bytes as f64 / 1048576.0, out.display());
    Ok(())
}

fn load_font(e: &mut Engine, assets: &Assets, file: &str) -> Result<atlas::render::FontId, Box<dyn Error>> {
    let bytes = assets.read(&format!("fonts/{file}")).map_err(|err| format!("{err} (run tools/make_fonts.py)"))?;
    let f = font::TrueType::parse(bytes).map_err(|err| format!("fonts/{file}: {err}"))?;
    Ok(e.renderer().ui().add_font(Box::new(f)))
}

fn env_flag(name: &str) -> bool {
    std::env::var(name).is_ok()
}

/// Video mode is on (`video` feature and `PRISON_VIDEO`).
pub fn video_on() -> bool {
    #[cfg(feature = "video")]
    {
        video::config().is_some()
    }
    #[cfg(not(feature = "video"))]
    {
        false
    }
}

/// The scenes play themselves (`PRISON_AUTO`, or video mode).
pub fn autoplay() -> bool {
    env_flag("PRISON_AUTO") || video_on()
}

/// Title menu entries (text keys). Source checkouts also list the
/// character viewer.
fn main_menu() -> &'static [&'static str] {
    match data() {
        Data::Pack(_) => &["menu.continue", "menu.start", "menu.skip_prologue", "menu.demo", "menu.options", "menu.quit"],
        _ => &["menu.continue", "menu.start", "menu.skip_prologue", "menu.demo", "menu.viewer", "menu.options", "menu.quit"],
    }
}

fn main_item(key: &str) -> usize {
    main_menu().iter().position(|&k| k == key).unwrap_or(0)
}
const PAUSE_RESUME: usize = 0;
const PAUSE_OPTIONS: usize = 1;
const PAUSE_TITLE: usize = 2;
const PAUSE_QUIT: usize = 3;

impl Game for Prison {
    fn init(e: &mut Engine) -> Result<Self, Box<dyn Error>> {
        let mut assets = open_assets()?;
        let fonts = Fonts {
            regular: load_font(e, &assets, "NotoSansKR-Regular.ttf")?,
            medium: load_font(e, &assets, "NotoSansKR-Medium.ttf")?,
            bold: load_font(e, &assets, "NotoSansKR-Bold.ttf")?,
        };
        let r = e.renderer();
        let lib = Library::load(r, &assets)?;
        // The whole cast wears the hero (character_art hero04).
        let rigs = vec![character::player_rig(r, &assets, &lib)?, character::cast_rig(r, &assets, &lib, false)?, character::cast_rig(r, &assets, &lib, true)?];
        const _: () = assert!(RIG_PLAYER == 0 && RIG_INMATE == 1 && RIG_GUARD == 2);
        let kit = arch::Kit::load(r, &assets);
        let compound = compound::load(r, &mut assets, &kit);
        let props = props::Props::load(r, &assets, &kit);
        let level = level::build(r, &mut assets, &kit, compound, &props);
        let areas = areas::build(r, &kit, &props);
        let sfx = sfx::Sfx::load(&assets);
        voice::init(&assets);
        let mut world = World::new(level, areas, rigs, lib, sfx, r);
        world.walk = compound::Walk::load(&assets);
        let start = std::env::var("PRISON_SCENE").ok().and_then(|s| s.parse::<usize>().ok());
        let mut game = Self {
            world,
            fonts,
            index: 0,
            active: Active::Title(0.0),
            overlay: Some(Overlay::Main(Menu::new(main_menu().len()))),
            hud: true,
            sim: sim_at(0),
            sim_overlay: env_flag("PRISON_SIM"),
            timescale: std::env::var("PRISON_TIMESCALE").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0),
            story: Story::default(),
            baked: false,
            prologue: false,
            #[cfg(feature = "video")]
            recorder: None,
        };
        if let Data::Bake(out) = data() {
            finish_bake(&assets, out)?;
            game.baked = true;
            return Ok(game);
        }
        // Debug: PRISON_FXAA=0 turns anti-aliasing off (to compare edges);
        // PRISON_POST=0 turns bloom and the film grade off.
        let off = |name: &str| std::env::var(name).is_ok_and(|v| v == "0");
        // PRISON_SSAO=0 turns ambient occlusion off.
        if off("PRISON_FXAA") || off("PRISON_POST") || off("PRISON_SSAO") {
            let r = e.renderer();
            let mut q = *r.quality();
            q.fxaa &= !off("PRISON_FXAA");
            if off("PRISON_SSAO") {
                q.ssao = 0.0;
            }
            if off("PRISON_POST") {
                (q.bloom, q.grade) = (0.0, 0.0);
            }
            r.set_quality(q);
        }
        #[cfg(feature = "video")]
        if let Some(c) = video::config() {
            game.recorder = Some(video::Recorder::start(e, c));
            game.hud = c.hud;
            if env_flag("PRISON_VIEWER") {
                game.open_viewer(e);
            } else if env_flag("PRISON_CAMPAIGN") {
                game.open_campaign(e, campaign_start());
            } else {
                game.go(e, c.first.min(SCENES.len() - 1));
            }
            return Ok(game);
        }
        if env_flag("PRISON_VIEWER") {
            game.open_viewer(e);
        } else if env_flag("PRISON_CAMPAIGN") {
            game.open_campaign(e, campaign_start());
        } else if let Some(i) = start {
            game.go(e, i);
        }
        Ok(game)
    }

    fn update(&mut self, e: &mut Engine, dt: f32) {
        if self.baked {
            e.quit();
            return;
        }
        let dt = dt * self.timescale;
        if self.overlay.is_some() {
            self.update_overlay(e);
        } else {
            self.update_keys(e);
        }
        let frozen = self.overlay.is_some();

        match &mut self.active {
            Active::Title(t) => {
                *t += dt;
                title_backdrop(e, &self.world);
            }
            Active::WakeUp(s) => {
                if !frozen {
                    s.update(e, &self.world, &mut self.sim, dt);
                }
                s.draw(e, &self.world);
            }
            Active::Play(s) => {
                if !frozen {
                    s.update(e, &self.world, &mut self.sim, &mut self.story, dt);
                }
                s.draw(e, &self.world);
            }
            Active::End(t) => {
                *t += dt;
                title_backdrop(e, &self.world);
            }
            Active::Campaign(c) => {
                if !frozen {
                    c.update(e, &self.world, &mut self.sim, dt);
                }
                if c.quit {
                    self.back_to_title(e);
                } else if let Active::Campaign(c) = &mut self.active {
                    c.draw(e, &self.world);
                }
            }
            Active::Viewer(v) => {
                // Video mode: one pass through every motion.
                if video_on() && v.lap {
                    e.quit();
                }
                if !frozen && v.update(e, &self.world, dt) {
                    self.back_to_title(e);
                    self.overlay = Some(Overlay::Main(Menu { sel: main_item("menu.viewer"), ..Menu::new(main_menu().len()) }));
                } else if let Active::Viewer(v) = &mut self.active {
                    v.draw(e, &self.world);
                }
            }
        }
        // Debug: PRISON_CHAIN plays the scenes back to back (with
        // PRISON_AUTO, the whole demo by itself).
        let finished = match &self.active {
            Active::WakeUp(s) => s.finished(),
            Active::Play(s) => s.done().then(|| s.done_for()),
            _ => None,
        };
        if !frozen && self.prologue && finished.is_some_and(|t| t > 3.0) {
            if self.index + 1 >= SCENES.len() {
                let s = Campaign::from_story(&self.story);
                self.open_campaign(e, s);
            } else {
                self.go(e, self.index + 1);
            }
        } else if !frozen && (env_flag("PRISON_CHAIN") || video_on()) && finished.is_some_and(|t| t > 3.0) {
            #[cfg(feature = "video")]
            let next = match video::config() {
                Some(c) if self.index >= c.last => SCENES.len(),
                _ => self.index + 1,
            };
            #[cfg(not(feature = "video"))]
            let next = self.index + 1;
            self.go(e, next);
        }
        // The population follows the player (the scene syncs its body).
        if !frozen
            && matches!(self.active, Active::WakeUp(_) | Active::Play(_) | Active::Campaign(_))
            && let Some(p) = self.sim.agent(self.sim.player())
        {
            let focus = Focus { pos: p.pos, place: Some(p.loc.place()) };
            self.sim.tick(dt as f64, focus);
        }
        self.draw_ui(e);
        #[cfg(feature = "video")]
        if let Some(rec) = &mut self.recorder {
            let shot = match self.active {
                Active::WakeUp(_) | Active::Play(_) => video::Shot::Scene(self.index),
                Active::End(_) => video::Shot::End,
                Active::Viewer(_) => video::Shot::Viewer,
                Active::Campaign(_) => video::Shot::Campaign,
                _ => video::Shot::None,
            };
            rec.frame(e, shot);
            // The end card for a few seconds, then done.
            if rec.end_seconds() > 5.0 || rec.done() {
                e.quit();
            }
        }
    }

    /// Rows in the engine's developer panel (F12 twice). The panel's font
    /// is ASCII, so nothing here goes through the language packs.
    fn dev(&mut self, e: &mut Engine, ui: &mut DevUi<'_>) {
        ui.section("prison");
        let mut scene = self.index;
        let names: Vec<String> = (1..=SCENES.len()).map(|i| format!("{i} / {}", SCENES.len())).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        if ui.choice("scene", &mut scene, &names) {
            self.overlay = None;
            self.go(e, scene);
        }
        if ui.button("character viewer") {
            self.open_viewer(e);
        }
        if ui.button("campaign (skip prologue)") {
            self.open_campaign(e, campaign::state::State::new(1));
        }
        if let Active::Campaign(c) = &mut self.active {
            ui.text("campaign", c.dev_text());
            if ui.button("+1 hour") {
                c.dev_skip(&mut self.sim, 60);
            }
            if ui.button("+4 hours") {
                c.dev_skip(&mut self.sim, 240);
            }
            if ui.button("+20 cigarettes") {
                c.s.add("cig", 20);
            }
        }
        if ui.button("restart scene") {
            self.overlay = None;
            self.go(e, self.index);
        }
        ui.slider("time scale", &mut self.timescale, 0.25, 8.0, 0.25);
        ui.toggle("hud (F1)", &mut self.hud);
        ui.toggle("sim map (F3)", &mut self.sim_overlay);
        if self.world.rigs.iter().any(character::Rig::has_hem) {
            let mut cloth = character::cloth_enabled();
            if ui.toggle("nedo cloth", &mut cloth) {
                character::set_cloth_enabled(cloth);
            }
        } else {
            ui.text("nedo cloth", "n/a (no hem joints)");
        }
        // Hits (character/strike.rs): what the player swings with (F / left click).
        if let Active::Play(scene) = &mut self.active
            && let Some(b) = scene.play.bodies.first_mut()
        {
            use character::strike::Weapon;
            const WEAPONS: [Weapon; 4] = [Weapon::Fist, Weapon::Baton, Weapon::Tray, Weapon::Chair];
            let mut k = WEAPONS.iter().position(|&x| x == b.weapon).unwrap_or(0);
            if ui.choice("weapon", &mut k, &["fist", "baton", "tray", "chair"]) {
                b.weapon = WEAPONS[k];
            }
            ui.slider("swing strength", &mut b.strength, 0.5, 2.0, 0.1);
        }
        if let Some(p) = self.sim.agent(self.sim.player()) {
            ui.text("player", format!("{:.1} {:.1} {:.1}  {:?}", p.pos.x, p.pos.y, p.pos.z, p.loc.place()));
        }

        ui.section("story");
        let st = &mut self.story;
        let mut trust = st.trust as f32;
        if ui.slider("trust", &mut trust, -2.0, 3.0, 1.0) {
            st.trust = trust as i32;
        }
        ui.slider("suspicion", &mut st.suspicion, 0.0, 1.0, 0.05);
        ui.toggle("knows service door", &mut st.knows_service_door);
        ui.text("mess talk", format!("{:?}", st.mess_talk));
        ui.text("fight", format!("{:?}", st.fight));
        ui.text("package", format!("{:?}", st.package));
        ui.text("stop", format!("{:?}", st.stop));
        ui.text("studied / in", format!("{} / {:?}", st.studied, st.in_on_it));
    }
}

/// Slow drift across the hall behind title cards.
fn title_backdrop(e: &mut Engine, w: &World) {
    use atlas::math::{DVec3, Vec3};
    let t = e.elapsed() as f32;
    let r = e.renderer();
    let x = (t * 0.05).sin() * 6.0;
    let eye = Vec3::new(x, 4.6, 8.0);
    let target = Vec3::new(x * 0.6 - 2.0, 2.0, 0.0);
    r.set_camera(atlas::render::Camera { position: DVec3::new(eye.x as f64, eye.y as f64, eye.z as f64), forward: (target - eye).normalize_or_zero(), fov_y: 55f32.to_radians(), near: 0.1 });
    let mut env = scenes::wakeup::morning(w.level.sun_dir);
    env.shadow_center = Some(DVec3::new(0.0, 2.0, 3.0));
    env.shadow_extent = 16.0;
    r.set_environment(env);
    r.draw_batch(&w.level.batch);
    r.draw_batch(&w.level.yard);
    r.draw_batch(&w.level.compound);
    for l in &w.level.lights {
        r.add_light(*l);
    }
}

impl Prison {
    /// Keys while playing (no menu open).
    fn update_keys(&mut self, e: &mut Engine) {
        // The viewer has its own keys (Esc leaves it).
        if matches!(self.active, Active::Viewer(_)) {
            return;
        }
        // The campaign: no scene skipping.
        if matches!(self.active, Active::Campaign(_)) {
            let input = e.input();
            if input.was_pressed(Key::Escape) {
                self.overlay = Some(Overlay::Pause(Menu::new(4)));
            }
            if input.was_pressed(Key::F1) {
                self.hud = !self.hud;
            }
            if input.was_pressed(Key::F3) {
                self.sim_overlay = !self.sim_overlay;
            }
            return;
        }
        let input = e.input();
        if input.was_pressed(Key::Escape) {
            match self.active {
                Active::End(_) => e.quit(),
                _ => self.overlay = Some(Overlay::Pause(Menu::new(4))),
            }
            return;
        }
        let next = input.was_pressed(Key::N) || (matches!(self.active, Active::End(_)) && input.was_pressed(Key::Enter));
        let prev = input.was_pressed(Key::B);
        let restart = input.was_pressed(Key::R);
        if input.was_pressed(Key::F1) {
            self.hud = !self.hud;
        }
        if input.was_pressed(Key::F3) {
            self.sim_overlay = !self.sim_overlay;
        }
        if next {
            match self.active {
                Active::End(_) => self.back_to_title(e),
                _ => self.go(e, self.index + 1),
            }
        } else if prev {
            let i = match self.active {
                Active::End(_) => SCENES.len() - 1,
                _ => self.index.saturating_sub(1),
            };
            self.go(e, i);
        } else if restart && !matches!(self.active, Active::End(_)) {
            self.go(e, self.index);
        }
    }

    fn update_overlay(&mut self, e: &mut Engine) {
        let Some(overlay) = &mut self.overlay else { return };
        let esc = e.input().was_pressed(Key::Escape);
        match overlay {
            Overlay::Main(m) => {
                if esc {
                    e.quit();
                    return;
                }
                match m.update(e).map(|i| main_menu()[i]) {
                    Some("menu.start") => {
                        self.prologue = true;
                        self.go(e, 0);
                        self.prologue = true;
                    }
                    Some("menu.continue") => match Campaign::load(e) {
                        Some(s) => self.open_campaign(e, s),
                        None => {
                            self.prologue = true;
                            self.go(e, 0);
                            self.prologue = true;
                        }
                    },
                    Some("menu.skip_prologue") => self.open_campaign(e, campaign::state::State::new(std::process::id())),
                    Some("menu.demo") => self.go(e, 0),
                    Some("menu.viewer") => self.open_viewer(e),
                    Some("menu.options") => self.overlay = Some(Overlay::Options(Box::new(Options::new(e)), false)),
                    Some("menu.quit") => e.quit(),
                    _ => {}
                }
            }
            Overlay::Pause(m) => {
                if esc {
                    self.overlay = None;
                    return;
                }
                match m.update(e) {
                    Some(PAUSE_RESUME) => self.overlay = None,
                    Some(PAUSE_OPTIONS) => self.overlay = Some(Overlay::Options(Box::new(Options::new(e)), true)),
                    Some(PAUSE_TITLE) => self.back_to_title(e),
                    Some(PAUSE_QUIT) => e.quit(),
                    _ => {}
                }
            }
            Overlay::Options(o, from_pause) => {
                if o.update(e) {
                    let from_pause = *from_pause;
                    let mut m = Menu::new(if from_pause { 4 } else { main_menu().len() });
                    m.sel = if from_pause { PAUSE_OPTIONS } else { main_item("menu.options") };
                    self.overlay = Some(if from_pause { Overlay::Pause(m) } else { Overlay::Main(m) });
                }
            }
        }
    }

    fn drop_scene(&mut self, e: &mut Engine) {
        match std::mem::replace(&mut self.active, Active::End(0.0)) {
            Active::WakeUp(s) => s.dispose(e.renderer()),
            Active::Play(s) => s.dispose(e.renderer()),
            Active::Viewer(v) => v.dispose(e.renderer()),
            Active::Campaign(c) => c.dispose(e, &mut self.sim),
            other => self.active = other,
        }
    }

    fn open_viewer(&mut self, e: &mut Engine) {
        e.audio().stop_all(0.4);
        self.drop_scene(e);
        match Viewer::new(&self.world, e.renderer()) {
            Ok(v) => {
                self.overlay = None;
                self.active = Active::Viewer(Box::new(v));
            }
            Err(err) => {
                atlas::error!("character viewer: {err}");
                self.back_to_title(e);
            }
        }
    }

    fn open_campaign(&mut self, e: &mut Engine, s: campaign::state::State) {
        e.audio().stop_all(0.4);
        self.drop_scene(e);
        self.overlay = None;
        self.prologue = false;
        info!("campaign: day {} {}", s.day(), campaign::night::clock(s.now));
        self.active = Active::Campaign(Box::new(Campaign::new(e, &self.world, &mut self.sim, s)));
    }

    fn back_to_title(&mut self, e: &mut Engine) {
        self.prologue = false;
        e.audio().stop_all(0.4);
        self.drop_scene(e);
        self.active = Active::Title(0.0);
        self.overlay = Some(Overlay::Main(Menu::new(main_menu().len())));
    }

    fn go(&mut self, e: &mut Engine, index: usize) {
        // Every scene starts from silence, with the prison as it is at
        // that hour and the story so far (defaults for skipped scenes).
        e.audio().stop_all(0.4);
        let prologue = self.prologue;
        self.drop_scene(e);
        self.prologue = prologue;
        self.overlay = None;
        self.index = index.min(SCENES.len());
        if self.index == 0 {
            self.story = Story::default();
        }
        self.story.assume_before(self.index);
        self.active = if self.index >= SCENES.len() {
            Active::End(0.0)
        } else if self.index == 0 {
            self.sim = sim_at(0);
            match WakeUp::new(&self.world, e.renderer()) {
                Ok(mut s) => {
                    s.bind(&mut self.sim);
                    Active::WakeUp(Box::new(s))
                }
                Err(err) => {
                    atlas::error!("scene 1: {err}");
                    Active::End(0.0)
                }
            }
        } else {
            self.sim = sim_at(self.index);
            Active::Play(Box::new(PlayScene::new(self.index, e.renderer(), &self.world, &mut self.sim, &mut self.story)))
        };
        info!("scene → {}  {:?}", self.index, self.story);
    }

    fn draw_ui(&mut self, e: &mut Engine) {
        let hud = self.hud;
        let ui = e.renderer().ui();
        let mut u = Ui::new(ui, &self.fonts);
        let f = &self.fonts;
        let count = SCENES.len();
        match &mut self.active {
            Active::Title(_) if matches!(self.overlay, Some(Overlay::Options(..))) => {}
            Active::Viewer(v) => {
                if hud {
                    v.draw_ui(&mut u);
                }
            }
            Active::Campaign(c) => c.draw_ui(&mut u, hud, &self.sim),
            Active::Title(t) => {
                let a = |from: f32| ((*t - from) / 1.2).clamp(0.0, 1.0);
                u.fade(0.55);
                let w = (a(0.2) * 255.0) as u8;
                u.centered(f.medium, 200.0, 26.0, ACCENT.with_alpha(w), tr("title.header"));
                u.centered(f.bold, 250.0, 96.0, Color::WHITE.with_alpha((a(0.6) * 255.0) as u8), "PRISON");
                u.centered(f.bold, 380.0, 40.0, DIM.with_alpha((a(1.4) * 255.0) as u8), tr("title.block"));
                u.centered(f.medium, 440.0, 34.0, Color::WHITE.with_alpha((a(2.2) * 255.0) as u8), tr("title.tagline"));
                u.centered(f.regular, 1000.0, 20.0, DIM.with_alpha((a(3.0) * 200.0) as u8), tr("title.keys"));
            }
            Active::WakeUp(s) => {
                s.hud = hud;
                s.draw_ui(&mut u, &self.world);
                if hud {
                    u.scene_bar(SCENES[0].time, SCENES[0].title(), 0, count);
                }
            }
            Active::Play(s) => {
                s.play.show_hud = hud;
                s.draw_ui(&mut u);
                if hud {
                    let i = self.index;
                    u.scene_bar(SCENES[i].time, SCENES[i].title(), i, count);
                }
            }
            Active::End(t) => {
                let a = ((*t) / 1.5).clamp(0.0, 1.0);
                let al = (a * 255.0) as u8;
                u.fade(0.85);
                u.centered(f.bold, 260.0, 80.0, Color::WHITE.with_alpha(al), tr("end.title"));
                u.centered(f.medium, 370.0, 32.0, DIM.with_alpha(al), tr("end.subtitle"));
                let mut y = 470.0;
                for line in story_summary(&self.story) {
                    u.centered(f.regular, y, 26.0, Color::WHITE.with_alpha((a * 220.0) as u8), &line);
                    y += 44.0;
                }
                u.centered(f.regular, 1000.0, 22.0, DIM.with_alpha((a * 200.0) as u8), tr("end.keys"));
            }
        }
        match &self.overlay {
            Some(Overlay::Main(m)) => {
                let items: Vec<_> = main_menu().iter().map(|&k| (tr(k).to_owned(), String::new())).collect();
                u.menu("", &items, m.sel, 520.0, 1.0);
            }
            Some(Overlay::Pause(m)) => {
                u.fade(0.6);
                let items = [
                    (tr("menu.resume").to_owned(), String::new()),
                    (tr("menu.options").to_owned(), String::new()),
                    (tr("menu.title").to_owned(), String::new()),
                    (tr("menu.quit").to_owned(), String::new()),
                ];
                u.menu(tr("menu.paused"), &items, m.sel, 330.0, 1.0);
            }
            Some(Overlay::Options(o, _)) => o.draw(&mut u),
            None => {}
        }
        if self.sim_overlay {
            sim_overlay::draw(&mut u, &self.sim);
        }
    }
}

/// Where `PRISON_CAMPAIGN` starts: a save (`PRISON_CAMPAIGN=save`), or a
/// new campaign, optionally at `PRISON_CAMPAIGN_AT="day,hh:mm"` with
/// `PRISON_CAMPAIGN_SET="flag,key=3,…"` applied (debugging).
fn campaign_start() -> campaign::state::State {
    use campaign::state::State;
    let mut s = State::new(7);
    if let Some((d, t)) = std::env::var("PRISON_CAMPAIGN_AT").ok().and_then(|v| v.split_once(',').map(|(a, b)| (a.to_owned(), b.to_owned()))) {
        let day: u32 = d.trim().parse().unwrap_or(2);
        let (h, m) = t.split_once(':').map_or((6, 0), |(h, m)| (h.trim().parse().unwrap_or(6), m.trim().parse().unwrap_or(0)));
        s.now = day as f64 * sim::clock::DAY + sim::clock::hm(h, m);
    }
    for item in std::env::var("PRISON_CAMPAIGN_SET").unwrap_or_default().split(',').map(str::trim).filter(|x| !x.is_empty()) {
        match item.split_once('=') {
            Some((k, v)) => s.set(k, v.parse().unwrap_or(0)),
            None => s.flag(item),
        }
    }
    s
}

/// The end screen's recap of the player's choices.
fn story_summary(s: &Story) -> Vec<String> {
    use story::{FightChoice, MessTalk, Package, Stop};
    let mut out = Vec::new();
    if let Some(m) = s.mess_talk {
        out.push(tr(match m {
            MessTalk::AskedWho => "end.mess.who",
            MessTalk::Ignored => "end.mess.ignored",
            MessTalk::AskedEscape => "end.mess.escape",
        })
        .to_owned());
    }
    if let Some(f) = s.fight {
        out.push(tr(match f {
            FightChoice::BrokeUp => "end.fight.broke",
            FightChoice::Joined => "end.fight.joined",
            FightChoice::Snooped => "end.fight.snooped",
            FightChoice::Watched => "end.fight.watched",
        })
        .to_owned());
    }
    out.push(tr(match s.package {
        Package::None => "end.package.none",
        Package::Carried => "end.package.carried",
        Package::Hidden => "end.package.hidden",
        Package::Confiscated => "end.package.confiscated",
    })
    .to_owned());
    if let Some(st) = s.stop {
        out.push(tr(match st {
            Stop::TalkedOut => "end.stop.talked",
            Stop::Searched => "end.stop.searched",
            Stop::Fled => "end.stop.fled",
        })
        .to_owned());
    }
    if let Some(i) = s.in_on_it {
        out.push(tr(if i { "end.in.yes" } else { "end.in.no" }).to_owned());
    }
    out.push(trf("end.stats", &[("trust", &s.trust), ("suspicion", &format!("{:.0}", s.suspicion * 100.0))]));
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--sim-bench") {
        sim::bench::run(&args[1..]);
        return ExitCode::SUCCESS;
    }
    let shipped = atlas::core::paths::exe_dir().map(|d| d.join(PACK)).filter(|p| p.is_file());
    let data = match (args.first().map(String::as_str), shipped) {
        (Some("--bake"), _) => match args.get(1) {
            Some(out) => Data::Bake(std::path::absolute(out).unwrap_or_else(|_| PathBuf::from(out))),
            None => {
                eprintln!("usage: prison --bake <out.apak>");
                return ExitCode::FAILURE;
            }
        },
        (_, Some(pack)) => Data::Pack(pack),
        _ => Data::Dev,
    };
    // Shipped builds keep settings in the user's config folder (the install
    // folder may be read-only); a source checkout keeps its own.
    let settings = match &data {
        Data::Pack(_) => atlas::core::paths::user_config_dir(APP_ID).map_or_else(|| PathBuf::from("settings.cfg"), |d| d.join("settings.cfg")),
        _ => PathBuf::from("settings.cfg"),
    };
    // Video mode records with its own (low-quality) settings.
    #[cfg(feature = "video")]
    let settings = video::config().map_or(settings, video::settings_file);
    let _ = DATA.set(data);
    atlas::run::<Prison>(&AppDesc { title: "Prison", id: APP_ID, settings_path: &settings, base_language: Some(include_str!("../lang/en.lang")), dev_tools: !matches!(self::data(), Data::Pack(_)) })
}
