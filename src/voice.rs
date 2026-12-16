//! Spoken dialogue: English voice clips from `assets/voice/en/<key>.wav`
//! looked up by the localized subtitle text. Normal play sends them to the
//! engine audio mixer; video mode also records their scene time as cues so
//! `tools/mux_voice.py` can put the same game voices into the recorded MP4.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

use atlas::audio::{PlayParams, Sound};
use atlas::{Engine, info, warn};

use crate::assets::Assets;
use crate::options::BASE_LANGUAGE;
use crate::sfx::BUS_VOICE;

struct VoiceBank {
    /// Subtitle text -> (language key, decoded clip).
    by_text: HashMap<String, (String, Sound)>,
}

static BANK: OnceLock<VoiceBank> = OnceLock::new();

pub fn init(assets: &Assets) {
    let _ = BANK.set(VoiceBank::load(assets));
}

/// Length of the generated clip for this subtitle line, or 0 when none.
pub fn duration(text: &str) -> f32 {
    BANK.get()
        .and_then(|bank| bank.by_text.get(text))
        .map_or(0.0, |(_, sound)| sound.duration())
}

/// Plays the voice for `text` at game time `time` in scene `scene`.
/// In video mode, also logs the cue for the offline audio mix.
pub fn trigger(e: &mut Engine, scene: usize, time: f32, text: &str) {
    let Some(bank) = BANK.get() else { return };
    bank.trigger(e, scene, time, text);
}

impl VoiceBank {
    fn load(assets: &Assets) -> Self {
        let language = atlas::i18n::language();
        if !language.is_empty() && language != BASE_LANGUAGE {
            return Self { by_text: HashMap::new() };
        }
        let mut by_text = HashMap::new();
        for (key, text) in parse_language(include_str!("../lang/en.lang")) {
            let path = format!("voice/{BASE_LANGUAGE}/{key}.wav");
            let Ok(bytes) = assets.read(&path) else { continue };
            match Sound::from_wav(&bytes) {
                Ok(sound) => {
                    by_text.insert(text, (key, sound));
                }
                Err(e) => warn!("{path}: {e}"),
            }
        }
        info!("voice: {} clips loaded ({BASE_LANGUAGE})", by_text.len());
        Self { by_text }
    }

    fn trigger(&self, e: &mut Engine, scene: usize, time: f32, text: &str) {
        let Some((key, sound)) = self.by_text.get(text) else { return };
        if crate::video_on()
            && let Ok(dir) = std::env::var("PRISON_VIDEO")
        {
            let path = PathBuf::from(dir).join("voice_cues.tsv");
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(file, "{scene}\t{time:.3}\t{key}");
            }
        }
        e.audio().play(sound, PlayParams { volume: 1.0, bus: BUS_VOICE, ..Default::default() });
    }
}

fn parse_language(source: &'static str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim();
        if key.starts_with('@') {
            continue;
        }
        let value = value.trim().replace("\\n", "\n");
        out.push((key.to_owned(), value));
    }
    out
}
