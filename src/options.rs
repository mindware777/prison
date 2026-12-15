//! Menus: the vertical list used by the title and pause screens, and the
//! options screen. Options are written to `settings.cfg` and, like the
//! resolution, take effect at the next start. Choosing a language that is
//! not installed downloads its pack first (`atlas::language`).

use atlas::i18n::{self, tr, trf};
use atlas::net::{Download, Progress};
use atlas::{Engine, Key, Settings, language};

use crate::hud::{ACCENT, DIM, Ui};

/// Built into the game; the others are downloadable packs.
pub const BASE_LANGUAGE: &str = "en";
/// (code, name in that language).
pub const LANGUAGES: &[(&str, &str)] = &[("en", "English"), ("ko", "한국어")];
const RESOLUTIONS: &[(u32, u32)] = &[(1280, 720), (1600, 900), (1920, 1080), (2560, 1440), (3840, 2160)];
/// Where packs are published (the game's repository). `PRISON_PACK_URL`
/// overrides it (a local mirror, `file://` for testing).
const PACK_URL: &str = "https://raw.githubusercontent.com/mindware777/prison/main/lang";

fn pack_base_url() -> String {
    std::env::var("PRISON_PACK_URL").unwrap_or_else(|_| PACK_URL.to_owned())
}

/// Up/down selection over a list of entries.
pub struct Menu {
    pub sel: usize,
    pub len: usize,
}

impl Menu {
    pub fn new(len: usize) -> Self {
        Self { sel: 0, len }
    }

    /// Moves the selection; returns the entry confirmed this frame.
    pub fn update(&mut self, e: &Engine) -> Option<usize> {
        let i = e.input();
        if i.was_pressed(Key::Up) || i.was_pressed(Key::W) {
            self.sel = (self.sel + self.len - 1) % self.len;
        }
        if i.was_pressed(Key::Down) || i.was_pressed(Key::S) {
            self.sel = (self.sel + 1) % self.len;
        }
        (i.was_pressed(Key::Enter) || i.was_pressed(Key::E) || i.was_pressed(Key::Space)).then_some(self.sel)
    }
}

const ROW_LANGUAGE: usize = 0;
const ROW_RESOLUTION: usize = 1;
const ROW_VOLUME: usize = 2;
const ROW_APPLY: usize = 3;
const ROW_BACK: usize = 4;

pub struct Options {
    menu: Menu,
    lang: usize,
    res: usize,
    /// Tenths.
    volume: u32,
    /// Settings to save once the pack is in.
    download: Option<(Settings, Download)>,
    status: Option<(String, bool)>,
    /// Offered resolutions (the running one included even if unusual).
    resolutions: Vec<(u32, u32)>,
    /// Per `LANGUAGES` entry: pack present (checked when it can change).
    installed: Vec<bool>,
}

impl Options {
    fn refresh(&mut self, e: &Engine) {
        let dir = e.language_dir();
        self.installed = LANGUAGES.iter().map(|l| language::is_installed(dir.as_deref(), BASE_LANGUAGE, l.0)).collect();
    }

    pub fn new(e: &Engine) -> Self {
        let s = e.settings();
        let lang = LANGUAGES.iter().position(|l| l.0 == s.language).unwrap_or(0);
        let mut resolutions = RESOLUTIONS.to_vec();
        let current = (s.render_width, s.render_height);
        if !resolutions.contains(&current) {
            resolutions.push(current);
            resolutions.sort_by_key(|r| r.0 * r.1);
        }
        let res = resolutions.iter().position(|r| *r == current).expect("current resolution");
        let mut o = Self { menu: Menu::new(5), lang, res, resolutions, volume: (s.master_volume * 10.0).round().clamp(0.0, 10.0) as u32, download: None, status: None, installed: Vec::new() };
        o.refresh(e);
        o
    }

    /// Returns true when the player backs out.
    pub fn update(&mut self, e: &mut Engine) -> bool {
        // A download in flight: wait (Esc cancels).
        if let Some((settings, d)) = &self.download {
            let name = LANGUAGES[self.lang].1;
            match d.progress() {
                Progress::Done => {
                    let s = settings.clone();
                    self.download = None;
                    self.refresh(e);
                    self.save(e, &s, Some(trf("options.pack_ready", &[("name", &name)])));
                }
                Progress::Failed(err) => {
                    self.download = None;
                    self.status = Some((trf("options.download_failed", &[("name", &name), ("error", &err)]), true));
                }
                _ => {
                    if e.input().was_pressed(Key::Escape) {
                        d.cancel();
                    }
                }
            }
            return false;
        }
        let input = e.input();
        if input.was_pressed(Key::Escape) {
            return true;
        }
        let step = input.was_pressed(Key::Right) as i32 - input.was_pressed(Key::Left) as i32 + input.was_pressed(Key::D) as i32 - input.was_pressed(Key::A) as i32;
        let confirmed = self.menu.update(e);
        if step != 0 {
            let wrap = |v: usize, n: usize| (v as i32 + step).rem_euclid(n as i32) as usize;
            match self.menu.sel {
                ROW_LANGUAGE => self.lang = wrap(self.lang, LANGUAGES.len()),
                ROW_RESOLUTION => self.res = wrap(self.res, self.resolutions.len()),
                ROW_VOLUME => self.volume = (self.volume as i32 + step).clamp(0, 10) as u32,
                _ => {}
            }
            self.status = None;
        }
        match confirmed {
            Some(ROW_APPLY) => self.apply(e),
            Some(ROW_BACK) => return true,
            Some(ROW_LANGUAGE) => self.lang = (self.lang + 1) % LANGUAGES.len(),
            _ => {}
        }
        false
    }

    fn apply(&mut self, e: &mut Engine) {
        let mut s = e.settings().clone();
        let code = LANGUAGES[self.lang].0;
        s.language = code.to_owned();
        (s.render_width, s.render_height) = self.resolutions[self.res];
        s.master_volume = self.volume as f32 / 10.0;
        let dir = e.language_dir();
        if !language::is_installed(dir.as_deref(), BASE_LANGUAGE, code) {
            let Some(dir) = dir else {
                self.status = Some((trf("options.save_failed", &[("error", &"no user data directory")]), true));
                return;
            };
            atlas::info!("downloading the `{code}` language pack");
            self.download = Some((s, language::download(&pack_base_url(), &dir, code)));
            return;
        }
        self.save(e, &s, None);
    }

    fn save(&mut self, e: &mut Engine, s: &Settings, first: Option<String>) {
        if let Err(err) = e.save_settings(s) {
            self.status = Some((trf("options.save_failed", &[("error", &err)]), true));
            return;
        }
        let running = e.settings();
        let changed = s.language != i18n::language() || (s.render_width, s.render_height) != (running.render_width, running.render_height) || (s.master_volume - running.master_volume).abs() > 1e-3;
        let msg = if changed { tr("options.restart") } else { tr("options.saved_now") };
        self.status = Some((first.map_or_else(|| msg.to_owned(), |f| format!("{f} {msg}")), false));
    }

    pub fn draw(&self, u: &mut Ui<'_>) {
        u.fade(0.75);
        let (code, name) = LANGUAGES[self.lang];
        let tag = if code == i18n::language() {
            tr("options.current")
        } else if self.installed.get(self.lang).copied().unwrap_or(false) {
            tr("options.installed")
        } else {
            tr("options.pack_needed")
        };
        let (w, h) = self.resolutions[self.res];
        let items = [
            (tr("options.language").to_owned(), format!("‹  {name}  ({tag})  ›")),
            (tr("options.resolution").to_owned(), format!("‹  {w} × {h}  ›")),
            (tr("options.volume").to_owned(), format!("‹  {}%  ›", self.volume * 10)),
            (tr("options.apply").to_owned(), String::new()),
            (tr("options.back").to_owned(), String::new()),
        ];
        u.menu(tr("options.title"), &items, self.menu.sel, 260.0, 1.0);
        let f = u.fonts;
        let y = 260.0 + 80.0 + items.len() as f32 * 58.0 + 30.0;
        if let Some((_, d)) = &self.download {
            let pct = d.progress().fraction().map_or_else(|| "…".to_owned(), |p| format!("{:.0}%", p * 100.0));
            u.centered(f.medium, y, 24.0, ACCENT, &trf("options.downloading", &[("name", &name), ("percent", &pct)]));
        } else if let Some((msg, err)) = &self.status {
            u.centered(f.medium, y, 24.0, if *err { atlas::render::Color::rgba(240, 110, 90, 255) } else { ACCENT }, msg);
        }
        u.centered(f.regular, 980.0, 20.0, DIM, tr("menu.hint"));
    }
}

#[cfg(test)]
mod tests {
    use atlas::i18n::Pack;

    fn placeholders(s: &str) -> Vec<&str> {
        let mut v: Vec<&str> = s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|x| x.0)).collect();
        v.sort_unstable();
        v
    }

    /// Every shipped pack parses, covers the base pack and keeps its
    /// placeholders.
    #[test]
    fn packs_are_complete() {
        let en = Pack::parse(include_str!("../lang/en.lang")).expect("en");
        assert_eq!(en.language, super::BASE_LANGUAGE);
        for (code, text) in [("ko", include_str!("../lang/ko.lang"))] {
            let pack = Pack::parse(text).expect(code);
            assert_eq!(pack.language, code);
            assert!(super::LANGUAGES.iter().any(|l| l.0 == code));
            assert_eq!(pack.missing(&en), Vec::<&str>::new(), "{code}: missing keys");
            for key in en.keys() {
                assert_eq!(placeholders(en.get(key).unwrap()), placeholders(pack.get(key).unwrap()), "{code}: {key}");
            }
            assert!(pack.keys().all(|k| en.get(k).is_some()), "{code}: has keys the base pack lacks");
        }
    }
}
