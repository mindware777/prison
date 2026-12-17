//! Video mode: the whole demo plays by itself on a fixed clock and every
//! frame goes to ffmpeg, one file per scene, for editing. Only in builds
//! with the `video` cargo feature (shipped builds don't have it), and only
//! when `PRISON_VIDEO` names an output folder. tools/record_video.sh runs it
//! in a private X server at the recording size.
//!
//! - `PRISON_VIDEO=<dir>`       output folder (scene_01.mp4 .. scene_07.mp4, end.mp4)
//! - `PRISON_VIDEO_FPS=30`      frame rate (simulation steps 1/fps per frame)
//! - `PRISON_VIDEO_SCENES=1-7`  which scenes (1-based, inclusive)
//! - `PRISON_VIDEO_CRF=23`      x264 quality (lower is better)
//! - `PRISON_VIDEO_HUD=0`       hide the HUD (clean plates)
//! - `PRISON_VIEWER=1`          record the character viewer instead (viewer.mp4,
//!   plays itself: every motion on a turntable)
//! - `PRISON_VIDEO_FRAMES=N`    debugging: stop after N frames and also save
//!   the last one as `still.png` (lossless), e.g. with `PRISON_CAM` pinning
//!   the camera on a spot
//!
//! Rendering speed doesn't matter: a slow frame is still 1/fps of game
//! time, so the video plays at full speed however long it takes to make.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::OnceLock;

use atlas::{Engine, info, warn};

pub struct Config {
    pub dir: PathBuf,
    pub fps: u32,
    /// 0-based scene range, inclusive.
    pub first: usize,
    pub last: usize,
    pub crf: u32,
    pub hud: bool,
    /// Stop after this many frames, saving the last as a PNG.
    pub frames: Option<u64>,
}

static CONFIG: OnceLock<Option<Config>> = OnceLock::new();

/// The video settings, if this run records (`PRISON_VIDEO` set).
pub fn config() -> Option<&'static Config> {
    CONFIG
        .get_or_init(|| {
            let dir = PathBuf::from(std::env::var_os("PRISON_VIDEO")?);
            let num = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
            let (first, last) = std::env::var("PRISON_VIDEO_SCENES")
                .ok()
                .and_then(|v| {
                    let (a, b) = v.split_once('-').unwrap_or((&v, &v));
                    Some((a.trim().parse::<usize>().ok()?.max(1) - 1, b.trim().parse::<usize>().ok()?.max(1) - 1))
                })
                .unwrap_or((0, usize::MAX));
            Some(Config {
                dir,
                fps: num("PRISON_VIDEO_FPS", 30).clamp(1, 120),
                first,
                last: last.max(first),
                crf: num("PRISON_VIDEO_CRF", 23).min(51),
                hud: std::env::var("PRISON_VIDEO_HUD").map_or(true, |v| v != "0"),
                frames: std::env::var("PRISON_VIDEO_FRAMES").ok().and_then(|v| v.parse().ok()),
            })
        })
        .as_ref()
}

/// Low-quality settings for recording, written once into the output
/// folder (edit it there for a better pass: render size, shadows).
pub fn settings_file(c: &Config) -> PathBuf {
    let path = c.dir.join("video.cfg");
    if !path.exists() {
        let _ = std::fs::create_dir_all(&c.dir);
        let text = "# Video mode (src/video.rs). The output size is the X screen's\n\
                    # (tools/record_video.sh); render_* is the 3D resolution inside it.\n\
                    render_width = 960\nrender_height = 540\nvsync = false\naudio_device = none\n\
                    shadow_resolution = 1024\nshadow_filter = 0\ndraw_distance = 0.8\n";
        if let Err(e) = std::fs::write(&path, text) {
            warn!("video: {}: {e}", path.display());
        }
    }
    path
}

/// What the recorder is looking at this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shot {
    /// Not recorded (title, loading).
    None,
    Scene(usize),
    End,
    /// The character viewer (`PRISON_VIEWER`).
    Viewer,
    /// The campaign (`PRISON_CAMPAIGN`).
    Campaign,
}

struct Encoder {
    shot: Shot,
    child: Child,
    stdin: ChildStdin,
    size: (u32, u32),
    frames: u64,
}

pub struct Recorder {
    fps: u32,
    crf: u32,
    dir: PathBuf,
    /// What was drawn last frame (its pixels arrive this frame).
    drawn: Shot,
    enc: Option<Encoder>,
    pub end_frames: u64,
    total: u64,
    limit: Option<u64>,
}

impl Recorder {
    pub fn start(e: &mut Engine, c: &Config) -> Recorder {
        e.set_fixed_dt(Some(1.0 / c.fps as f32));
        if !e.renderer().set_capture(true) {
            warn!("video: this swapchain can't be copied; nothing will be written");
        }
        info!("video: recording to {} at {} fps", c.dir.display(), c.fps);
        let _ = std::fs::remove_file(c.dir.join("voice_cues.tsv"));
        Recorder { fps: c.fps, crf: c.crf, dir: c.dir.clone(), drawn: Shot::None, enc: None, end_frames: 0, total: 0, limit: c.frames }
    }

    /// Call once per frame with what this frame draws.
    pub fn frame(&mut self, e: &mut Engine, now: Shot) {
        if e.frame_count().is_multiple_of(150) && e.frame_count() > 0 {
            let t = e.timings();
            let s = e.renderer().stats();
            info!("video: frame {}: update {:.0} ms, render {:.0} ms, wait {:.0} ms; {} draws, {} shadow, {}k tris",
                e.frame_count(), t.update, t.render, t.wait, s.draw_calls, s.shadow_instances, s.triangles / 1000);
        }
        if let Some(f) = e.renderer().take_capture() {
            self.write(self.drawn, f);
        }
        if now == Shot::End {
            self.end_frames += 1;
        }
        self.drawn = now;
    }

    /// The frame limit (`PRISON_VIDEO_FRAMES`) is reached.
    pub fn done(&self) -> bool {
        self.limit.is_some_and(|n| self.total >= n)
    }

    /// Seconds of `End` recorded so far.
    pub fn end_seconds(&self) -> f32 {
        self.end_frames as f32 / self.fps as f32
    }

    fn write(&mut self, shot: Shot, f: atlas::render::CapturedFrame) {
        if shot == Shot::None {
            return;
        }
        if self.enc.as_ref().is_some_and(|enc| enc.shot != shot || enc.size != (f.width, f.height)) {
            self.close();
        }
        if self.enc.is_none() {
            let name = match shot {
                Shot::Scene(i) => format!("scene_{:02}.mp4", i + 1),
                Shot::Viewer => "viewer.mp4".to_owned(),
                Shot::Campaign => "campaign.mp4".to_owned(),
                _ => "end.mp4".to_owned(),
            };
            let path = self.dir.join(&name);
            let child = Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", if f.bgra { "bgra" } else { "rgba" }])
                .args(["-s", &format!("{}x{}", f.width, f.height), "-r", &self.fps.to_string(), "-i", "-"])
                .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", &self.crf.to_string(), "-pix_fmt", "yuv420p"])
                .arg(&path)
                .stdin(Stdio::piped())
                .spawn();
            match child {
                Ok(mut child) => {
                    let stdin = child.stdin.take().expect("piped stdin");
                    info!("video: {} ({}x{})", path.display(), f.width, f.height);
                    self.enc = Some(Encoder { shot, child, stdin, size: (f.width, f.height), frames: 0 });
                }
                Err(err) => {
                    warn!("video: can't start ffmpeg ({err}); is it installed?");
                    return;
                }
            }
        }
        let enc = self.enc.as_mut().unwrap();
        if let Err(err) = enc.stdin.write_all(&f.pixels) {
            warn!("video: ffmpeg: {err}");
            self.enc = None;
            return;
        }
        enc.frames += 1;
        self.total += 1;
        if self.done() {
            self.still(&f);
        }
        if self.total.is_multiple_of(self.fps as u64 * 10) {
            info!("video: {:.0} s recorded", self.total as f32 / self.fps as f32);
        }
    }

    /// Saves a frame as `still.png` (lossless, unlike the mp4).
    fn still(&self, f: &atlas::render::CapturedFrame) {
        let path = self.dir.join("still.png");
        let child = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", if f.bgra { "bgra" } else { "rgba" }])
            .args(["-s", &format!("{}x{}", f.width, f.height), "-i", "-", "-frames:v", "1"])
            .arg(&path)
            .stdin(Stdio::piped())
            .spawn();
        match child {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(&f.pixels);
                }
                let _ = child.wait();
                info!("video: {}", path.display());
            }
            Err(err) => warn!("video: can't start ffmpeg ({err})"),
        }
    }

    fn close(&mut self) {
        if let Some(enc) = self.enc.take() {
            drop(enc.stdin);
            let mut child = enc.child;
            let ok = child.wait().is_ok_and(|s| s.success());
            info!("video: {:?} done, {} frames ({:.1} s){}", enc.shot, enc.frames, enc.frames as f32 / self.fps as f32, if ok { "" } else { " — ffmpeg failed" });
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.close();
        info!("video: {} frames in total", self.total);
    }
}
