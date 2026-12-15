//! TrueType (glyf) font rasterizer, registered with the engine as a
//! [`FontSource`]. Handles cmap formats 4/12, simple and composite glyphs.
//! Outlines are flattened and rasterized with exact signed-area coverage.

use atlas::render::{FontSource, Glyph, LineMetrics};

pub struct TrueType {
    data: Vec<u8>,
    units_per_em: f32,
    ascent: f32,
    descent: f32,
    line_gap: f32,
    long_loca: bool,
    loca: usize,
    glyf: usize,
    hmtx: usize,
    num_hmetrics: u16,
    num_glyphs: u16,
    /// cmap subtable offset and format.
    cmap: (usize, u16),
}

fn rd16(d: &[u8], o: usize) -> u16 {
    d.get(o..o + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}
fn rdi16(d: &[u8], o: usize) -> i16 {
    rd16(d, o) as i16
}
fn rd32(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

impl TrueType {
    pub fn parse(data: Vec<u8>) -> Result<Self, String> {
        let n = rd16(&data, 4) as usize;
        let table = |tag: &[u8; 4]| -> Option<usize> {
            (0..n).find_map(|i| {
                let r = 12 + i * 16;
                (data.get(r..r + 4)? == tag).then(|| rd32(&data, r + 8) as usize)
            })
        };
        let need = |tag: &[u8; 4]| table(tag).ok_or_else(|| format!("font has no {} table", String::from_utf8_lossy(tag)));
        let head = need(b"head")?;
        let hhea = need(b"hhea")?;
        let maxp = need(b"maxp")?;
        let cmap = need(b"cmap")?;
        let (loca, glyf, hmtx) = (need(b"loca")?, need(b"glyf")?, need(b"hmtx")?);

        // Prefer a full-Unicode (format 12) subtable, else BMP format 4.
        let mut best: Option<(usize, u16)> = None;
        for i in 0..rd16(&data, cmap + 2) as usize {
            let r = cmap + 4 + i * 8;
            let (platform, encoding) = (rd16(&data, r), rd16(&data, r + 2));
            let sub = cmap + rd32(&data, r + 4) as usize;
            let format = rd16(&data, sub);
            let unicode = platform == 0 || (platform == 3 && (encoding == 1 || encoding == 10));
            if unicode && (format == 12 || (format == 4 && best.is_none())) {
                best = Some((sub, format));
            }
        }
        let cmap = best.ok_or("font has no Unicode cmap")?;
        Ok(Self {
            units_per_em: rd16(&data, head + 18).max(1) as f32,
            long_loca: rdi16(&data, head + 50) != 0,
            ascent: rdi16(&data, hhea + 4) as f32,
            descent: -(rdi16(&data, hhea + 6) as f32),
            line_gap: rdi16(&data, hhea + 8) as f32,
            num_hmetrics: rd16(&data, hhea + 34),
            num_glyphs: rd16(&data, maxp + 4),
            loca,
            glyf,
            hmtx,
            cmap,
            data,
        })
    }

    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        Self::parse(std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?)
    }

    fn glyph_index(&self, c: char) -> u16 {
        let d = &self.data;
        let cp = c as u32;
        let (sub, format) = self.cmap;
        if format == 12 {
            let groups = rd32(d, sub + 12) as usize;
            let (mut lo, mut hi) = (0, groups);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let g = sub + 16 + mid * 12;
                let (start, end) = (rd32(d, g), rd32(d, g + 4));
                if cp < start {
                    hi = mid;
                } else if cp > end {
                    lo = mid + 1;
                } else {
                    return (rd32(d, g + 8) + cp - start) as u16;
                }
            }
            return 0;
        }
        if cp > 0xFFFF {
            return 0;
        }
        let seg2 = rd16(d, sub + 6) as usize;
        let ends = sub + 14;
        let starts = ends + seg2 + 2;
        let deltas = starts + seg2;
        let ranges = deltas + seg2;
        for i in (0..seg2).step_by(2) {
            let end = rd16(d, ends + i) as u32;
            if cp > end {
                continue;
            }
            let start = rd16(d, starts + i) as u32;
            if cp < start {
                return 0;
            }
            let delta = rd16(d, deltas + i);
            let ro = rd16(d, ranges + i) as usize;
            if ro == 0 {
                return (cp as u16).wrapping_add(delta);
            }
            let gi = rd16(d, ranges + i + ro + (cp - start) as usize * 2);
            return if gi == 0 { 0 } else { gi.wrapping_add(delta) };
        }
        0
    }

    fn advance(&self, g: u16) -> f32 {
        let i = g.min(self.num_hmetrics.saturating_sub(1)) as usize;
        rd16(&self.data, self.hmtx + i * 4) as f32
    }

    fn glyph_range(&self, g: u16) -> Option<(usize, usize)> {
        if g >= self.num_glyphs {
            return None;
        }
        let d = &self.data;
        let (a, b) = if self.long_loca {
            (rd32(d, self.loca + g as usize * 4) as usize, rd32(d, self.loca + g as usize * 4 + 4) as usize)
        } else {
            (rd16(d, self.loca + g as usize * 2) as usize * 2, rd16(d, self.loca + g as usize * 2 + 2) as usize * 2)
        };
        (b > a).then_some((self.glyf + a, self.glyf + b))
    }

    /// Appends the glyph's outline as line segments in font units,
    /// transformed by `m` = [a, b, c, d, e, f] (x' = a x + c y + e).
    fn outline(&self, g: u16, m: [f32; 6], depth: u32, out: &mut Vec<[f32; 4]>) {
        let Some((start, _end)) = self.glyph_range(g) else { return };
        let d = &self.data;
        let contours = rdi16(d, start);
        let tf = |x: f32, y: f32| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
        if contours < 0 {
            if depth > 8 {
                return;
            }
            let mut p = start + 10;
            loop {
                let flags = rd16(d, p);
                let child = rd16(d, p + 2);
                p += 4;
                let (dx, dy) = if flags & 1 != 0 {
                    let v = (rdi16(d, p) as f32, rdi16(d, p + 2) as f32);
                    p += 4;
                    v
                } else {
                    let v = (d[p] as i8 as f32, d[p + 1] as i8 as f32);
                    p += 2;
                    v
                };
                let f2 = |o: usize| rdi16(d, o) as f32 / 16384.0;
                let (mut a, mut b, mut c, mut dd) = (1.0, 0.0, 0.0, 1.0);
                if flags & 0x08 != 0 {
                    a = f2(p);
                    dd = a;
                    p += 2;
                } else if flags & 0x40 != 0 {
                    a = f2(p);
                    dd = f2(p + 2);
                    p += 4;
                } else if flags & 0x80 != 0 {
                    a = f2(p);
                    b = f2(p + 2);
                    c = f2(p + 4);
                    dd = f2(p + 6);
                    p += 8;
                }
                // child transform, then ours
                let cm = [a, b, c, dd, dx, dy];
                let combined = [
                    m[0] * cm[0] + m[2] * cm[1],
                    m[1] * cm[0] + m[3] * cm[1],
                    m[0] * cm[2] + m[2] * cm[3],
                    m[1] * cm[2] + m[3] * cm[3],
                    m[0] * cm[4] + m[2] * cm[5] + m[4],
                    m[1] * cm[4] + m[3] * cm[5] + m[5],
                ];
                self.outline(child, combined, depth + 1, out);
                if flags & 0x20 == 0 {
                    break;
                }
            }
            return;
        }
        let nc = contours as usize;
        let ends: Vec<usize> = (0..nc).map(|i| rd16(d, start + 10 + i * 2) as usize).collect();
        let npts = ends.last().map_or(0, |&e| e + 1);
        let ins = rd16(d, start + 10 + nc * 2) as usize;
        let mut p = start + 12 + nc * 2 + ins;
        let mut flags = Vec::with_capacity(npts);
        while flags.len() < npts {
            let f = d.get(p).copied().unwrap_or(0);
            p += 1;
            flags.push(f);
            if f & 8 != 0 {
                let r = d.get(p).copied().unwrap_or(0);
                p += 1;
                for _ in 0..r {
                    flags.push(f);
                }
            }
        }
        flags.truncate(npts);
        let coord = |short: u8, same: u8, p: &mut usize| -> Vec<f32> {
            let mut v = 0i32;
            flags
                .iter()
                .map(|&f| {
                    if f & short != 0 {
                        let dv = d.get(*p).copied().unwrap_or(0) as i32;
                        *p += 1;
                        v += if f & same != 0 { dv } else { -dv };
                    } else if f & same == 0 {
                        v += rdi16(d, *p) as i32;
                        *p += 2;
                    }
                    v as f32
                })
                .collect()
        };
        let xs = coord(2, 16, &mut p);
        let ys = coord(4, 32, &mut p);

        let mut first = 0;
        for &end in &ends {
            if end < first || end >= npts {
                break;
            }
            let pts: Vec<(f32, f32, bool)> = (first..=end).map(|i| (xs[i], ys[i], flags[i] & 1 != 0)).collect();
            first = end + 1;
            if pts.len() < 2 {
                continue;
            }
            // Expand implied on-curve points between consecutive off-curve ones.
            let n = pts.len();
            let start_i = pts.iter().position(|p| p.2);
            let (sx, sy) = match start_i {
                Some(i) => (pts[i].0, pts[i].1),
                None => ((pts[0].0 + pts[1].0) * 0.5, (pts[0].1 + pts[1].1) * 0.5),
            };
            let offset = start_i.map_or(0, |i| i + 1);
            let (mut cx, mut cy) = (sx, sy);
            let mut ctrl: Option<(f32, f32)> = None;
            let seg = |ax: f32, ay: f32, bx: f32, by: f32, out: &mut Vec<[f32; 4]>| {
                let (p0, p1) = (tf(ax, ay), tf(bx, by));
                out.push([p0.0, p0.1, p1.0, p1.1]);
            };
            let quad = |x0: f32, y0: f32, qx: f32, qy: f32, x1: f32, y1: f32, out: &mut Vec<[f32; 4]>| {
                let steps = 6;
                let (mut px, mut py) = (x0, y0);
                for s in 1..=steps {
                    let t = s as f32 / steps as f32;
                    let u = 1.0 - t;
                    let nx = u * u * x0 + 2.0 * u * t * qx + t * t * x1;
                    let ny = u * u * y0 + 2.0 * u * t * qy + t * t * y1;
                    let (p0, p1) = (tf(px, py), tf(nx, ny));
                    out.push([p0.0, p0.1, p1.0, p1.1]);
                    (px, py) = (nx, ny);
                }
            };
            for k in 0..n {
                let (x, y, on) = pts[(offset + k) % n];
                match (on, ctrl) {
                    (true, None) => {
                        seg(cx, cy, x, y, out);
                        (cx, cy) = (x, y);
                    }
                    (true, Some((qx, qy))) => {
                        quad(cx, cy, qx, qy, x, y, out);
                        (cx, cy) = (x, y);
                        ctrl = None;
                    }
                    (false, None) => ctrl = Some((x, y)),
                    (false, Some((qx, qy))) => {
                        let (mx, my) = ((qx + x) * 0.5, (qy + y) * 0.5);
                        quad(cx, cy, qx, qy, mx, my, out);
                        (cx, cy) = (mx, my);
                        ctrl = Some((x, y));
                    }
                }
            }
            match ctrl {
                Some((qx, qy)) => quad(cx, cy, qx, qy, sx, sy, out),
                None => seg(cx, cy, sx, sy, out),
            }
        }
    }
}

/// Signed-area coverage accumulation (one cell per pixel).
fn rasterize(lines: &[[f32; 4]], w: usize, h: usize) -> Vec<u8> {
    let mut acc = vec![0f32; w * h + 2];
    for l in lines {
        let (x0, y0, x1, y1) = (l[0], l[1], l[2], l[3]);
        if (y0 - y1).abs() < 1e-9 {
            continue;
        }
        let (dir, x0, y0, x1, y1) = if y0 < y1 { (1.0, x0, y0, x1, y1) } else { (-1.0, x1, y1, x0, y0) };
        let dxdy = (x1 - x0) / (y1 - y0);
        let mut x = x0;
        let y_start = y0.max(0.0);
        if y0 < 0.0 {
            x -= y0 * dxdy;
        }
        let y_end = y1.min(h as f32);
        let mut y = y_start as usize;
        while (y as f32) < y_end {
            let row = y * w;
            let dy = ((y + 1) as f32).min(y_end) - (y as f32).max(y_start);
            let xnext = x + dxdy * dy;
            let d = dy * dir;
            let (xa, xb) = if x < xnext { (x, xnext) } else { (xnext, x) };
            let x0i = xa.floor();
            let x0c = x0i as isize;
            if x0c >= w as isize {
                // fully right of the bitmap: nothing to add
            } else if xb <= x0i + 1.0 {
                // within one pixel column
                let xm = 0.5 * (x + xnext) - x0i;
                let c = x0c.max(0) as usize;
                if x0c < 0 {
                    acc[row] += d;
                } else {
                    acc[row + c] += d - d * xm;
                    acc[row + c + 1] += d * xm;
                }
            } else {
                let s = 1.0 / (xb - xa);
                let x1i = xb.ceil();
                let x1c = x1i as isize;
                let a0 = 0.5 * s * (x0i + 1.0 - xa) * (x0i + 1.0 - xa);
                let am = 0.5 * s * (xb - x1i + 1.0) * (xb - x1i + 1.0);
                let idx = |c: isize| row + c.clamp(0, w as isize) as usize;
                acc[idx(x0c)] += d * a0;
                if x1c == x0c + 2 {
                    acc[idx(x0c + 1)] += d * (1.0 - a0 - am);
                } else {
                    let a1 = s * (1.5 + x0i - xa);
                    acc[idx(x0c + 1)] += d * (a1 - a0);
                    for xi in (x0c + 2)..(x1c - 1) {
                        acc[idx(xi)] += d * s;
                    }
                    let a2 = a1 + (x1c - x0c - 3) as f32 * s;
                    acc[idx(x1c - 1)] += d * (1.0 - a2 - am);
                }
                acc[idx(x1c)] += d * am;
            }
            x = xnext;
            y += 1;
        }
    }
    // Closed outlines sum to zero per row, so one running sum is exact.
    let mut out = vec![0u8; w * h];
    let mut sum = 0.0;
    for (i, o) in out.iter_mut().enumerate() {
        sum += acc[i];
        *o = (sum.abs().min(1.0) * 255.0 + 0.5) as u8;
    }
    out
}

impl FontSource for TrueType {
    fn metrics(&self, px: f32) -> LineMetrics {
        let s = px / self.units_per_em;
        LineMetrics { ascent: self.ascent * s, descent: self.descent * s, line_gap: self.line_gap * s }
    }

    fn glyph(&mut self, c: char, px: f32) -> Option<Glyph> {
        let g = self.glyph_index(c);
        if g == 0 && c != '\u{0}' {
            return None;
        }
        let s = px / self.units_per_em;
        let advance = self.advance(g) * s;
        let mut lines = Vec::new();
        // y flipped: font units are y-up, bitmaps are y-down.
        self.outline(g, [s, 0.0, 0.0, -s, 0.0, 0.0], 0, &mut lines);
        if lines.is_empty() {
            return Some(Glyph { advance, ..Default::default() });
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for l in &lines {
            x0 = x0.min(l[0]).min(l[2]);
            x1 = x1.max(l[0]).max(l[2]);
            y0 = y0.min(l[1]).min(l[3]);
            y1 = y1.max(l[1]).max(l[3]);
        }
        let (ox, oy) = (x0.floor(), y0.floor());
        let w = (x1.ceil() - ox) as usize + 1;
        let h = (y1.ceil() - oy) as usize + 1;
        for l in &mut lines {
            l[0] -= ox;
            l[2] -= ox;
            l[1] -= oy;
            l[3] -= oy;
        }
        let coverage = rasterize(&lines, w, h);
        Some(Glyph { width: w as u32, height: h as u32, left: ox, top: -oy, advance, coverage })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_coverage() {
        // A 2x2 square from (1,1) to (3,3), clockwise in y-down space.
        let sq = [[1.0, 1.0, 3.0, 1.0], [3.0, 1.0, 3.0, 3.0], [3.0, 3.0, 1.0, 3.0], [1.0, 3.0, 1.0, 1.0]];
        let c = rasterize(&sq, 4, 4);
        assert_eq!(c[5], 255);
        assert_eq!(c[0], 0);
        assert_eq!(c[15], 0);
        let half = [[0.5, 0.0, 1.5, 0.0], [1.5, 0.0, 1.5, 1.0], [1.5, 1.0, 0.5, 1.0], [0.5, 1.0, 0.5, 0.0]];
        let c = rasterize(&half, 3, 1);
        assert!((c[0] as i32 - 128).abs() <= 1 && (c[1] as i32 - 128).abs() <= 1, "{c:?}");
    }
}
