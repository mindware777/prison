//! Scene sounds. Each one is loaded from `assets/sounds/<name>.wav` when the
//! file exists; until real recordings are added, a synthesized placeholder
//! with the right length and character is used instead.

use atlas::audio::Sound;
use atlas::info;

use crate::assets::Assets;

const RATE: u32 = 44_100;

/// Mixing buses (the engine only knows numbers).
pub const BUS_SFX: u8 = 0;
pub const BUS_AMBIENCE: u8 = 1;
pub const BUS_VOICE: u8 = 2;

pub struct Sfx {
    /// Electric wake-up bell over the PA.
    pub bell: Sound,
    /// Cell door sliding open on its rail, ending in a latch clank.
    pub door_slide: Sound,
    /// Hands rattling the bars.
    pub rattle: Sound,
    pub step: Sound,
    pub boot: Sound,
    pub water: Sound,
    pub creak: Sound,
    /// Looping room tone: ventilation hum and distant block noise.
    pub room_tone: Sound,
}

impl Sfx {
    pub fn load(assets: &Assets) -> Self {
        let mut real = 0;
        let mut get = |name: &str, synth: fn() -> Vec<f32>| -> Sound {
            let path = format!("sounds/{name}.wav");
            if let Ok(bytes) = assets.read(&path) {
                match Sound::from_wav(&bytes) {
                    Ok(s) => {
                        real += 1;
                        return s;
                    }
                    Err(e) => atlas::warn!("{path}: {e}; using the placeholder"),
                }
            }
            Sound::from_pcm(synth(), 1, RATE).expect("placeholder sound")
        };
        let s = Self {
            bell: get("bell", bell),
            door_slide: get("door_slide", door_slide),
            rattle: get("rattle", rattle),
            step: get("step", || step(0.9)),
            boot: get("boot", || step(0.65)),
            water: get("water", water),
            creak: get("creak", creak),
            room_tone: get("room_tone", room_tone),
        };
        info!("sounds: {real} recorded, {} synthesized placeholders", 8 - real);
        s
    }
}

// --- Synthesis helpers -----------------------------------------------------

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        // xorshift32
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// One-pole low-pass with cutoff `hz`.
struct Lp {
    a: f32,
    y: f32,
}

impl Lp {
    fn new(hz: f32) -> Self {
        Self { a: 1.0 - (-std::f32::consts::TAU * hz / RATE as f32).exp(), y: 0.0 }
    }
    fn run(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
}

fn len(seconds: f32) -> usize {
    (seconds * RATE as f32) as usize
}

fn t(i: usize) -> f32 {
    i as f32 / RATE as f32
}

/// A struck metal object: inharmonic partials with their own decays.
fn metal_hit(out: &mut [f32], at: usize, freqs: &[(f32, f32, f32)], gain: f32) {
    for (i, o) in out.iter_mut().enumerate().skip(at) {
        let tt = t(i - at);
        let mut s = 0.0;
        for &(f, amp, decay) in freqs {
            s += (tt * f * std::f32::consts::TAU).sin() * amp * (-tt * decay).exp();
        }
        *o += s * gain;
    }
}

fn normalize(v: &mut [f32], peak: f32) {
    let m = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if m > 0.0 {
        for x in v {
            *x *= peak / m;
        }
    }
}

fn fade_edges(v: &mut [f32], fade_in: f32, fade_out: f32) {
    let (a, b) = (len(fade_in).max(1), len(fade_out).max(1));
    for (i, x) in v.iter_mut().take(a).enumerate() {
        *x *= i as f32 / a as f32;
    }
    for (i, x) in v.iter_mut().rev().take(b).enumerate() {
        *x *= i as f32 / b as f32;
    }
}

// --- Placeholders ----------------------------------------------------------

fn bell() -> Vec<f32> {
    // A striker hitting a gong ~24 times a second, for 2.4 s.
    let mut v = vec![0.0; len(2.6)];
    let partials = [(880.0, 1.0, 9.0), (2290.0, 0.55, 14.0), (3720.0, 0.3, 20.0), (1310.0, 0.4, 11.0)];
    let mut k = 0.0;
    while k < 2.4 {
        metal_hit(&mut v, len(k), &partials, 1.0);
        k += 1.0 / 24.0;
    }
    // PA speaker: band-limited and a touch of distortion.
    let mut lp = Lp::new(3500.0);
    for x in &mut v {
        *x = lp.run((*x * 0.25).tanh());
    }
    fade_edges(&mut v, 0.005, 0.15);
    normalize(&mut v, 0.8);
    v
}

fn door_slide() -> Vec<f32> {
    let total = 2.6;
    let mut v = vec![0.0; len(total)];
    let mut n = Noise(0x1234_5678);
    let (mut rumble, mut grind) = (Lp::new(180.0), Lp::new(1400.0));
    for (i, x) in v.iter_mut().enumerate() {
        let tt = t(i);
        // Rollers on the rail: low rumble plus a rattling mid grind.
        let env = (tt / 0.15).min(1.0) * ((2.1 - tt) / 0.3).clamp(0.0, 1.0);
        let rattle = 0.5 + 0.5 * (tt * 37.0 * std::f32::consts::TAU).sin();
        *x = (rumble.run(n.next()) * 3.0 + grind.run(n.next()) * rattle * 0.6) * env;
    }
    // Latch clank at the end of the travel.
    metal_hit(&mut v, len(2.1), &[(180.0, 1.0, 7.0), (470.0, 0.7, 10.0), (1130.0, 0.4, 16.0), (2650.0, 0.2, 25.0)], 0.9);
    fade_edges(&mut v, 0.01, 0.2);
    normalize(&mut v, 0.9);
    v
}

fn rattle() -> Vec<f32> {
    let mut v = vec![0.0; len(1.0)];
    for (j, &at) in [0.0f32, 0.11, 0.19, 0.33, 0.41, 0.58].iter().enumerate() {
        let g = 1.0 - j as f32 * 0.12;
        metal_hit(&mut v, len(at), &[(310.0, 1.0, 18.0), (820.0, 0.6, 24.0), (1960.0, 0.3, 35.0)], g);
    }
    fade_edges(&mut v, 0.002, 0.1);
    normalize(&mut v, 0.8);
    v
}

fn step(tone: f32) -> Vec<f32> {
    let mut v = vec![0.0; len(0.16)];
    let mut n = Noise(0x0bad_f00d);
    let (mut body, mut scuff) = (Lp::new(260.0 * tone), Lp::new(2400.0 * tone));
    for (i, x) in v.iter_mut().enumerate() {
        let tt = t(i);
        let heel = (-tt * 60.0).exp();
        let toe = if tt > 0.045 { (-(tt - 0.045) * 45.0).exp() } else { 0.0 };
        *x = body.run(n.next()) * 4.0 * (heel + 0.6 * toe) + scuff.run(n.next()) * 0.4 * (heel * 0.5 + toe);
    }
    normalize(&mut v, 0.9);
    v
}

fn water() -> Vec<f32> {
    let mut v = vec![0.0; len(2.8)];
    let mut n = Noise(0x5eed_1234);
    let (mut lp, mut wob) = (Lp::new(2200.0), Lp::new(6.0));
    let mut hp = 0.0f32;
    for x in &mut v {
        let s = lp.run(n.next());
        let w = 0.7 + 2.5 * wob.run(n.next()).abs();
        hp += 0.02 * (s - hp);
        *x = (s - hp) * w;
    }
    fade_edges(&mut v, 0.12, 0.5);
    normalize(&mut v, 0.6);
    v
}

fn creak() -> Vec<f32> {
    let mut v = vec![0.0; len(0.7)];
    let mut phase = 0.0f32;
    let mut lp = Lp::new(1800.0);
    for (i, x) in v.iter_mut().enumerate() {
        let tt = t(i);
        // Stick-slip of steel springs: a wobbling buzz.
        let f = 140.0 + 60.0 * (tt * 7.0).sin() + 25.0 * (tt * 23.0).sin();
        phase = (phase + f / RATE as f32).fract();
        let saw = phase * 2.0 - 1.0;
        let env = (tt / 0.05).min(1.0) * ((0.7 - tt) / 0.25).clamp(0.0, 1.0);
        *x = lp.run(saw) * env;
    }
    normalize(&mut v, 0.5);
    v
}

fn room_tone() -> Vec<f32> {
    // 6 s loop; the tail is crossfaded into the head so it repeats seamlessly.
    let n_out = len(6.0);
    let fade = len(1.0);
    let mut raw = vec![0.0; n_out + fade];
    let mut n = Noise(0xfeed_beef);
    let (mut brown, mut air) = (Lp::new(90.0), Lp::new(700.0));
    for (i, x) in raw.iter_mut().enumerate() {
        let tt = t(i);
        let hum = (tt * 60.0 * std::f32::consts::TAU).sin() * 0.05 + (tt * 120.0 * std::f32::consts::TAU).sin() * 0.025;
        *x = brown.run(n.next()) * 2.5 + air.run(n.next()) * 0.25 + hum;
    }
    let mut v = raw[..n_out].to_vec();
    for i in 0..fade {
        let k = i as f32 / fade as f32;
        v[i] = v[i] * k + raw[n_out + i] * (1.0 - k);
    }
    normalize(&mut v, 0.5);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    type Synth = fn() -> Vec<f32>;

    #[test]
    fn placeholders_are_sane() {
        let all: [(&str, Synth, f32); 7] = [
            ("bell", bell, 2.6),
            ("door_slide", door_slide, 2.6),
            ("rattle", rattle, 1.0),
            ("step", || step(0.9), 0.16),
            ("water", water, 2.8),
            ("creak", creak, 0.7),
            ("room_tone", room_tone, 6.0),
        ];
        for (name, f, secs) in all {
            let v = f();
            assert_eq!(v.len(), len(secs), "{name} length");
            assert!(v.iter().all(|x| x.is_finite()), "{name} has NaN");
            let peak = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.3 && peak <= 0.91, "{name} peak {peak}");
        }
        // The loop seam: the last sample flows into the first.
        let r = room_tone();
        let jump = (r[0] - r[r.len() - 1]).abs();
        let typical = r.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / r.len() as f32;
        assert!(jump < typical * 8.0, "loop seam jump {jump} vs typical {typical}");
    }
}
