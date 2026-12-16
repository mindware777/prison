//! Presentation layer: objective panel, prompts, subtitles, key hints,
//! minimap, letterbox and fades. Everything is laid out for the fixed
//! render resolution and scaled from a 1920x1080 design.

use atlas::math::Vec2;
use atlas::render::{Color, FontId, UiList};

pub struct Fonts {
    pub regular: FontId,
    pub medium: FontId,
    pub bold: FontId,
}

pub struct Ui<'a> {
    pub ui: &'a mut UiList,
    pub fonts: &'a Fonts,
    /// Design pixels → screen pixels.
    pub s: f32,
    pub w: f32,
}

pub const ACCENT: Color = Color::hex(0xF29A38);
pub const DIM: Color = Color::rgba(200, 204, 210, 255);
pub const PANEL: Color = Color::rgba(8, 10, 12, 150);

pub struct Objective<'a> {
    pub title: &'a str,
    pub hint: &'a str,
    pub items: &'a [(&'a str, bool)],
    /// 0..1 fade-in.
    pub alpha: f32,
}

impl<'a> Ui<'a> {
    pub fn new(ui: &'a mut UiList, fonts: &'a Fonts) -> Self {
        let (w, h) = ui.size();
        Self { ui, fonts, s: h / 1080.0, w }
    }

    fn px(&self, v: f32) -> f32 {
        v * self.s
    }

    pub fn text(&mut self, font: FontId, x: f32, y: f32, size: f32, color: Color, text: &str) -> f32 {
        let (x, y, size) = (self.px(x), self.px(y), self.px(size));
        self.ui.font_text_shadowed(font, x, y, size, color, text) / self.s
    }

    pub fn width(&mut self, font: FontId, size: f32, text: &str) -> f32 {
        let size = self.px(size);
        self.ui.font_text_width(font, size, text) / self.s
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        let (x, y, w, h) = (self.px(x), self.px(y), self.px(w), self.px(h));
        self.ui.rect(x, y, w, h, c);
    }

    /// Design-space width of the screen.
    pub fn dw(&self) -> f32 {
        self.w / self.s
    }

    pub fn objective(&mut self, o: &Objective<'_>) {
        let a = (o.alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a == 0 {
            return;
        }
        let (x, y) = (64.0, 70.0);
        let f = self.fonts;
        // A soft dark panel behind the text, so it reads over bright walls
        // and sunlit yards.
        let mut w = self.width(f.bold, 32.0, o.title).max(self.width(f.medium, 18.0, atlas::i18n::tr("hud.objective")));
        if !o.hint.is_empty() {
            w = w.max(self.width(f.regular, 20.0, o.hint));
        }
        for (label, _) in o.items {
            w = w.max(30.0 + self.width(f.regular, 21.0, label));
        }
        let h = 76.0 + (o.items.len() + !o.hint.is_empty() as usize) as f32 * 34.0;
        self.rect(x, y - 14.0, w + 48.0, h + 18.0, PANEL.with_alpha((a as u32 * 2 / 3) as u8));
        self.rect(x, y, 4.0, 76.0 + o.items.len() as f32 * 34.0, ACCENT.with_alpha(a));
        self.text(f.medium, x + 20.0, y - 4.0, 18.0, ACCENT.with_alpha(a), atlas::i18n::tr("hud.objective"));
        self.text(f.bold, x + 20.0, y + 20.0, 32.0, Color::WHITE.with_alpha(a), o.title);
        let mut cy = y + 66.0;
        if !o.hint.is_empty() {
            self.text(f.regular, x + 20.0, cy, 20.0, DIM.with_alpha(a), o.hint);
            cy += 34.0;
        }
        for (label, done) in o.items {
            let c = if *done { Color::rgba(150, 150, 150, a) } else { Color::WHITE.with_alpha(a) };
            // Checkbox.
            self.rect(x + 22.0, cy + 6.0, 16.0, 16.0, Color::rgba(255, 255, 255, a / 3));
            self.rect(x + 24.0, cy + 8.0, 12.0, 12.0, Color::rgba(10, 10, 10, a / 2));
            if *done {
                self.rect(x + 25.0, cy + 9.0, 10.0, 10.0, ACCENT.with_alpha(a));
            }
            self.text(f.regular, x + 50.0, cy, 21.0, c, label);
            cy += 34.0;
        }
    }

    /// "[E] label" near the bottom center.
    pub fn prompt(&mut self, key: &str, label: &str, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a == 0 {
            return;
        }
        let f = self.fonts;
        let lw = self.width(f.medium, 24.0, label);
        let total = 44.0 + 14.0 + lw;
        let x = (self.dw() - total) * 0.5;
        let y = 1080.0 * 0.70;
        self.rect(x - 14.0, y - 10.0, total + 28.0, 60.0, PANEL.with_alpha(a / 2 + a / 4));
        self.rect(x, y, 40.0, 40.0, Color::WHITE.with_alpha(a));
        let kw = self.width(f.bold, 22.0, key);
        self.ui.font_text(f.bold, self.px(x + (40.0 - kw) * 0.5), self.px(y + 4.0), self.px(22.0), Color::rgba(10, 10, 10, a), key);
        self.text(f.medium, x + 54.0, y + 2.0, 24.0, Color::WHITE.with_alpha(a), label);
    }

    /// Subtitle line: optional speaker in the accent color.
    pub fn subtitle(&mut self, speaker: &str, line: &str, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a == 0 {
            return;
        }
        let f = self.fonts;
        let sp = if speaker.is_empty() { String::new() } else { format!("{speaker}  ") };
        let sw = if sp.is_empty() { 0.0 } else { self.width(f.bold, 28.0, &sp) };
        let lw = self.width(f.medium, 28.0, line);
        let x = (self.dw() - sw - lw) * 0.5;
        let y = 1080.0 - 176.0;
        self.rect(x - 22.0, y - 10.0, sw + lw + 44.0, 58.0, Color::rgba(0, 0, 0, (a as u32 * 140 / 255) as u8));
        if !sp.is_empty() {
            self.text(f.bold, x, y, 28.0, ACCENT.with_alpha(a), &sp);
        }
        self.text(f.medium, x + sw, y, 28.0, Color::WHITE.with_alpha(a), line);
    }

    /// The protagonist's inner voice (italic-ish dim line above subtitles).
    pub fn thought(&mut self, line: &str, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a == 0 {
            return;
        }
        let f = self.fonts;
        let lw = self.width(f.regular, 26.0, line);
        let x = (self.dw() - lw) * 0.5;
        self.text(f.regular, x, 1080.0 - 250.0, 26.0, Color::rgba(235, 228, 210, a), line);
    }

    /// Bottom-right control hints.
    pub fn key_hints(&mut self, hints: &[(&str, &str)], alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        // Recordings play themselves: no controls to show.
        if a == 0 || crate::video_on() {
            return;
        }
        let f = self.fonts;
        let row = 40.0;
        let x = self.dw() - 330.0;
        let mut y = 1080.0 - 60.0 - hints.len() as f32 * row;
        self.rect(x - 22.0, y - 14.0, 300.0, hints.len() as f32 * row + 22.0, PANEL.with_alpha(a / 2 + a / 4));
        for (label, key) in hints {
            self.text(f.regular, x, y, 21.0, DIM.with_alpha(a), label);
            let kw = self.width(f.bold, 19.0, key);
            let bx = x + 256.0 - kw - 16.0;
            self.rect(bx, y + 1.0, kw + 16.0, 28.0, Color::rgba(255, 255, 255, a / 5));
            self.text(f.bold, bx + 8.0, y + 1.0, 19.0, Color::WHITE.with_alpha(a), key);
            y += row;
        }
    }

    /// Top-right minimap: rectangles in world XZ plus the player.
    pub fn minimap(&mut self, map: &Minimap, player: Vec2, heading: f32, others: &[Vec2], alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a == 0 {
            return;
        }
        let size = 250.0;
        let (x0, y0) = (self.dw() - size - 56.0, 56.0);
        self.rect(x0 - 6.0, y0 - 6.0, size + 12.0, size + 12.0, Color::rgba(0, 0, 0, a / 2));
        self.rect(x0, y0, size, size, Color::rgba(28, 32, 36, (a as u32 * 210 / 255) as u8));
        // View centered on the player, north (+z hall side) up.
        let scale = size / 26.0;
        let to = |p: Vec2| Vec2::new(x0 + size * 0.5 + (p.x - player.x) * scale, y0 + size * 0.5 + (player.y - p.y) * scale);
        for (min, max, kind) in &map.rects {
            let (p0, p1) = (to(Vec2::new(min.x, max.y)), to(Vec2::new(max.x, min.y)));
            let (cx0, cy0) = (p0.x.max(x0), p0.y.max(y0));
            let (cx1, cy1) = (p1.x.min(x0 + size), p1.y.min(y0 + size));
            if cx1 <= cx0 || cy1 <= cy0 {
                continue;
            }
            let c = match kind {
                0 => Color::rgba(70, 76, 82, a),
                1 => Color::rgba(120, 126, 132, a),
                _ => Color::rgba(180, 140, 70, a),
            };
            self.rect(cx0, cy0, cx1 - cx0, cy1 - cy0, c);
        }
        for o in others {
            let p = to(*o);
            if p.x > x0 + 4.0 && p.x < x0 + size - 4.0 && p.y > y0 + 4.0 && p.y < y0 + size - 4.0 {
                self.rect(p.x - 4.0, p.y - 4.0, 8.0, 8.0, Color::rgba(90, 160, 255, a));
            }
        }
        // Player: a dot and a heading tick.
        let c = to(player);
        for i in 0..6 {
            let t = i as f32 * 2.2;
            let p = Vec2::new(c.x + heading.sin() * t, c.y - heading.cos() * t);
            self.rect(p.x - 2.5, p.y - 2.5, 5.0, 5.0, ACCENT.with_alpha(a));
        }
        self.rect(c.x - 5.0, c.y - 5.0, 10.0, 10.0, ACCENT.with_alpha(a));
        let f = self.fonts;
        self.text(f.bold, x0 + 10.0, y0 + size - 30.0, 18.0, Color::WHITE.with_alpha(a), map.label);
    }

    pub fn letterbox(&mut self, amount: f32) {
        if amount <= 0.0 {
            return;
        }
        let bar = 120.0 * amount;
        let w = self.dw();
        self.rect(0.0, 0.0, w, bar, Color::BLACK);
        self.rect(0.0, 1080.0 - bar, w, bar, Color::BLACK);
    }

    pub fn fade(&mut self, black: f32) {
        if black <= 0.0 {
            return;
        }
        let w = self.dw();
        self.rect(0.0, 0.0, w, 1080.0, Color::rgba(0, 0, 0, (black.clamp(0.0, 1.0) * 255.0) as u8));
    }

    /// Small top-center scene label and the skip button hint.
    pub fn scene_bar(&mut self, time: &str, title: &str, index: usize, count: usize) {
        let f = self.fonts;
        let label = format!("{time}  {title}");
        let w = self.width(f.medium, 20.0, &label);
        let x = (self.dw() - w) * 0.5;
        self.rect(x - 16.0, 18.0, w + 32.0, 38.0, PANEL);
        self.text(f.medium, x, 21.0, 20.0, DIM, &label);
        if crate::video_on() {
            return;
        }
        // Skip button (bottom-left).
        let txt = atlas::i18n::trf("scene.next", &[("n", &(index + 1)), ("count", &count)]);
        let tw = self.width(f.medium, 20.0, &txt);
        let (bx, by) = (56.0, 1080.0 - 92.0);
        self.rect(bx, by, tw + 80.0, 44.0, PANEL);
        self.rect(bx + 8.0, by + 7.0, 30.0, 30.0, Color::WHITE);
        let kw = self.width(f.bold, 18.0, "N");
        self.ui.font_text(f.bold, self.px(bx + 8.0 + (30.0 - kw) * 0.5), self.px(by + 9.0), self.px(18.0), Color::rgba(10, 10, 10, 255), "N");
        self.text(f.medium, bx + 52.0, by + 8.0, 20.0, Color::WHITE, &txt);
    }

    /// Dialogue choice: a prompt and numbered options (1, 2, 3 or ↑↓ Enter).
    pub fn choices(&mut self, prompt: &str, options: &[&str], selected: usize, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a == 0 {
            return;
        }
        let f = self.fonts;
        let row = 50.0;
        let w = 760.0;
        let x = (self.dw() - w) * 0.5;
        let y = 1080.0 - 200.0 - options.len() as f32 * row - 60.0;
        self.rect(x - 24.0, y - 18.0, w + 48.0, options.len() as f32 * row + 76.0, Color::rgba(8, 10, 14, (a as u32 * 220 / 255) as u8));
        self.text(f.medium, x, y, 22.0, DIM.with_alpha(a), prompt);
        for (i, o) in options.iter().enumerate() {
            let cy = y + 44.0 + i as f32 * row;
            let sel = i == selected;
            if sel {
                self.rect(x - 10.0, cy - 6.0, w + 20.0, row - 6.0, ACCENT.with_alpha(a / 4));
            }
            self.rect(x, cy, 30.0, 30.0, if sel { ACCENT.with_alpha(a) } else { Color::rgba(255, 255, 255, a / 3) });
            let n = format!("{}", i + 1);
            let kw = self.width(f.bold, 18.0, &n);
            self.text(f.bold, x + (30.0 - kw) * 0.5, cy + 2.0, 18.0, Color::rgba(10, 10, 10, a), &n);
            self.text(f.medium, x + 46.0, cy - 2.0, 25.0, Color::WHITE.with_alpha(a), o);
        }
    }

    /// Horizontal meter under the scene bar (suspicion).
    pub fn meter(&mut self, label: &str, value: f32, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a == 0 {
            return;
        }
        let f = self.fonts;
        let (w, h) = (300.0, 12.0);
        let x = (self.dw() - w) * 0.5;
        let y = 76.0;
        self.rect(x - 14.0, y - 34.0, w + 28.0, 62.0, PANEL.with_alpha(a / 2 + a / 4));
        let v = value.clamp(0.0, 1.0);
        let c = if v < 0.35 { Color::rgba(120, 200, 140, a) } else if v < 0.65 { Color::rgba(240, 190, 70, a) } else { Color::rgba(235, 80, 60, a) };
        self.text(f.bold, x, y - 30.0, 17.0, c, label);
        let pct = format!("{:.0}%", v * 100.0);
        let pw = self.width(f.bold, 17.0, &pct);
        self.text(f.bold, x + w - pw, y - 30.0, 17.0, c, &pct);
        self.rect(x, y, w, h, Color::rgba(255, 255, 255, a / 6));
        self.rect(x, y, w * v, h, c);
    }

    /// A paper note in the middle of the screen.
    pub fn note(&mut self, body: &str, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if a == 0 {
            return;
        }
        let f = self.fonts;
        let lines: Vec<&str> = body.lines().collect();
        let (w, row) = (720.0, 42.0);
        let h = lines.len() as f32 * row + 80.0;
        let x = (self.dw() - w) * 0.5;
        let y = (1080.0 - h) * 0.5 - 60.0;
        self.rect(x, y, w, h, Color::rgba(222, 212, 186, a));
        for (i, l) in lines.iter().enumerate() {
            self.ui.font_text(f.medium, self.px(x + 44.0), self.px(y + 40.0 + i as f32 * row), self.px(26.0), Color::rgba(40, 34, 28, a), l);
        }
    }

    /// Vertical menu; `items` are (label, value). Returns nothing — input is
    /// handled by the caller.
    pub fn menu(&mut self, title: &str, items: &[(String, String)], selected: usize, y: f32, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        let f = self.fonts;
        let w = 720.0;
        let x = (self.dw() - w) * 0.5;
        if !title.is_empty() {
            self.centered(f.bold, y, 44.0, Color::WHITE.with_alpha(a), title);
        }
        let row = 58.0;
        for (i, (label, value)) in items.iter().enumerate() {
            let cy = y + 80.0 + i as f32 * row;
            let sel = i == selected;
            self.rect(x, cy, w, row - 10.0, if sel { ACCENT.with_alpha(a / 3) } else { PANEL.with_alpha(a / 2) });
            if sel {
                self.rect(x, cy, 5.0, row - 10.0, ACCENT.with_alpha(a));
            }
            self.text(f.medium, x + 24.0, cy + 7.0, 26.0, Color::WHITE.with_alpha(a), label);
            if !value.is_empty() {
                let vw = self.width(f.medium, 24.0, value);
                self.text(f.medium, x + w - 24.0 - vw, cy + 8.0, 24.0, if sel { Color::WHITE.with_alpha(a) } else { DIM.with_alpha(a) }, value);
            }
        }
    }

    /// Centered big text block (title cards).
    pub fn centered(&mut self, font: FontId, y: f32, size: f32, color: Color, text: &str) {
        let w = self.width(font, size, text);
        let x = (self.dw() - w) * 0.5;
        self.text(font, x, y, size, color, text);
    }
}

/// Top-down shapes for the minimap: (min, max, kind) in world XZ.
/// kind 0 = room floor, 1 = walls/solid, 2 = highlight.
#[derive(Default)]
pub struct Minimap {
    pub rects: Vec<(Vec2, Vec2, u8)>,
    pub label: &'static str,
}
