//! Tiny software renderer: premultiplied BGRA images (same layout as a Windows DIB),
//! nearest-neighbour scaling for pixel art, simple shapes, and text via fontdue.
use std::cell::RefCell;
use std::collections::HashMap;

/// 0xAARRGGBB, premultiplied alpha.
#[derive(Clone)]
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

#[inline]
pub fn premul(r: u8, g: u8, b: u8, a: u8) -> u32 {
    let a32 = a as u32;
    let m = |c: u8| (c as u32 * a32 + 127) / 255;
    (a32 << 24) | (m(r) << 16) | (m(g) << 8) | m(b)
}

/// Non-premultiplied 0xRRGGBB colour + alpha.
#[derive(Clone, Copy)]
pub struct Col(pub u8, pub u8, pub u8, pub u8);
impl Col {
    pub const fn rgb(c: u32) -> Col { Col((c >> 16) as u8, (c >> 8) as u8, c as u8, 255) }
    pub fn pm(self) -> u32 { premul(self.0, self.1, self.2, self.3) }
}

#[inline]
fn over(dst: u32, src: u32) -> u32 {
    let sa = src >> 24;
    if sa == 255 { return src; }
    if sa == 0 { return dst; }
    let inv = 255 - sa;
    let ch = |shift: u32| -> u32 {
        let s = (src >> shift) & 255;
        let d = (dst >> shift) & 255;
        (s + (d * inv + 127) / 255).min(255)
    };
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

#[inline]
fn scale_px(p: u32, k: u32) -> u32 {
    // multiply all premultiplied channels by k/255
    let ch = |shift: u32| (((p >> shift) & 255) * k + 127) / 255;
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

impl Img {
    pub fn new(w: i32, h: i32) -> Img { Img { w, h, px: vec![0; (w.max(1) * h.max(1)) as usize] } }

    pub fn from_png(bytes: &[u8]) -> Img {
        let dec = png::Decoder::new(bytes);
        let mut reader = dec.read_info().expect("png");
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).expect("png frame");
        let (w, h) = (info.width as i32, info.height as i32);
        let mut img = Img::new(w, h);
        let chans = match info.color_type {
            png::ColorType::Rgba => 4,
            png::ColorType::Rgb => 3,
            png::ColorType::GrayscaleAlpha => 2,
            _ => 1,
        };
        for i in 0..(w * h) as usize {
            let s = &buf[i * chans..i * chans + chans];
            let (r, g, b, a) = match chans {
                4 => (s[0], s[1], s[2], s[3]),
                3 => (s[0], s[1], s[2], 255),
                2 => (s[0], s[0], s[0], s[1]),
                _ => (s[0], s[0], s[0], 255),
            };
            img.px[i] = premul(r, g, b, a);
        }
        img
    }

    pub fn sub(&self, x: i32, y: i32, w: i32, h: i32) -> Img {
        let mut o = Img::new(w, h);
        for yy in 0..h {
            for xx in 0..w {
                o.px[(yy * w + xx) as usize] = self.px[((y + yy) * self.w + x + xx) as usize];
            }
        }
        o
    }

    pub fn scaled(&self, k: i32) -> Img {
        let mut o = Img::new(self.w * k, self.h * k);
        for y in 0..o.h {
            let sy = y / k;
            for x in 0..o.w {
                o.px[(y * o.w + x) as usize] = self.px[(sy * self.w + x / k) as usize];
            }
        }
        o
    }

    pub fn flipped(&self) -> Img {
        let mut o = Img::new(self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                o.px[(y * self.w + x) as usize] = self.px[(y * self.w + (self.w - 1 - x)) as usize];
            }
        }
        o
    }

    pub fn clear(&mut self) { self.px.iter_mut().for_each(|p| *p = 0); }

    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            self.px[i] = over(self.px[i], c);
        }
    }

    pub fn blit(&mut self, src: &Img, x: i32, y: i32) { self.blit_op(src, x, y, 255) }

    pub fn blit_op(&mut self, src: &Img, x: i32, y: i32, opacity: u32) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + src.w).min(self.w);
        let y1 = (y + src.h).min(self.h);
        for yy in y0..y1 {
            let srow = ((yy - y) * src.w) as usize;
            let drow = (yy * self.w) as usize;
            for xx in x0..x1 {
                let mut s = src.px[srow + (xx - x) as usize];
                if s >> 24 == 0 { continue; }
                if opacity < 255 { s = scale_px(s, opacity); }
                let d = &mut self.px[drow + xx as usize];
                *d = over(*d, s);
            }
        }
    }

    pub fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Col) {
        let p = c.pm();
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                let i = (y * self.w + x) as usize;
                self.px[i] = over(self.px[i], p);
            }
        }
    }

    /// Filled rounded rectangle with an outline of width `bw`.
    pub fn round_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: i32, fill: Col, border: Col, bw: i32) {
        let inside = |x: i32, y: i32, inset: i32| -> bool {
            let (ax0, ay0, ax1, ay1) = (x0 + inset, y0 + inset, x1 - inset, y1 - inset);
            if x < ax0 || x >= ax1 || y < ay0 || y >= ay1 { return false; }
            let rr = (r - inset).max(0);
            let cx = if x < ax0 + rr { ax0 + rr } else if x >= ax1 - rr { ax1 - rr - 1 } else { return true };
            let cy = if y < ay0 + rr { ay0 + rr } else if y >= ay1 - rr { ay1 - rr - 1 } else { return true };
            let (dx, dy) = ((x - cx) as f32, (y - cy) as f32);
            dx * dx + dy * dy <= (rr as f32 + 0.3) * (rr as f32 + 0.3)
        };
        let (pf, pb) = (fill.pm(), border.pm());
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                if inside(x, y, 0) {
                    let c = if inside(x, y, bw) { pf } else { pb };
                    let i = (y * self.w + x) as usize;
                    self.px[i] = over(self.px[i], c);
                }
            }
        }
    }

    /// Filled triangle (used for the speech-bubble tail).
    pub fn triangle(&mut self, p: [(f32, f32); 3], c: Col) {
        let minx = p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor() as i32;
        let maxx = p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as i32;
        let miny = p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor() as i32;
        let maxy = p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil() as i32;
        let e = |a: (f32, f32), b: (f32, f32), x: f32, y: f32| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
        let pc = c.pm();
        for y in miny..=maxy {
            for x in minx..=maxx {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let (w0, w1, w2) = (e(p[1], p[2], fx, fy), e(p[2], p[0], fx, fy), e(p[0], p[1], fx, fy));
                if (w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0) || (w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0) {
                    self.put(x, y, pc);
                }
            }
        }
    }

    pub fn alpha_at(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.px[(y * self.w + x) as usize] >> 24 }
    }
}

// ------------------------------------------------------------------ text
pub struct Font {
    font: fontdue::Font,
    cache: RefCell<HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>>,
}

impl Font {
    pub fn load() -> Font {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        for f in ["segoeuib.ttf", "arialbd.ttf", "tahomabd.ttf"] {
            let p = format!("{}\\Fonts\\{}", windir, f);
            if let Ok(bytes) = std::fs::read(&p) {
                if let Ok(font) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
                    return Font { font, cache: RefCell::new(HashMap::new()) };
                }
            }
        }
        let font = fontdue::Font::from_bytes(crate::assets::FALLBACK_FONT, fontdue::FontSettings::default())
            .expect("fallback font");
        Font { font, cache: RefCell::new(HashMap::new()) }
    }

    fn glyph(&self, c: char, px: f32) -> (fontdue::Metrics, Vec<u8>) {
        let key = (c, (px * 10.0) as u32);
        if let Some(g) = self.cache.borrow().get(&key) { return g.clone(); }
        let g = self.font.rasterize(c, px);
        self.cache.borrow_mut().insert(key, g.clone());
        g
    }

    pub fn width(&self, s: &str, px: f32) -> f32 {
        s.chars().map(|c| self.glyph(c, px).0.advance_width).sum()
    }

    pub fn line_h(&self, px: f32) -> f32 {
        self.font.horizontal_line_metrics(px).map(|m| m.new_line_size).unwrap_or(px * 1.25)
    }

    /// Word-wrap `text` (which may contain '\n') to `max_w` pixels.
    pub fn wrap(&self, text: &str, px: f32, max_w: f32) -> Vec<String> {
        let mut out = vec![];
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let cand = if line.is_empty() { word.to_string() } else { format!("{} {}", line, word) };
                if self.width(&cand, px) <= max_w || line.is_empty() {
                    line = cand;
                } else {
                    out.push(std::mem::take(&mut line));
                    line = word.to_string();
                }
            }
            out.push(line);
        }
        out
    }

    /// Draw one line with its left edge at x and its top at y.
    pub fn draw(&self, img: &mut Img, s: &str, x: f32, y: f32, px: f32, c: Col) {
        let asc = self.font.horizontal_line_metrics(px).map(|m| m.ascent).unwrap_or(px * 0.8);
        let base = y + asc;
        let mut pen = x;
        for ch in s.chars() {
            let (m, cov) = self.glyph(ch, px);
            let gx = (pen + m.xmin as f32).round() as i32;
            let gy = (base - m.height as f32 - m.ymin as f32).round() as i32;
            for yy in 0..m.height as i32 {
                for xx in 0..m.width as i32 {
                    let a = cov[(yy * m.width as i32 + xx) as usize];
                    if a == 0 { continue; }
                    let al = (a as u32 * c.3 as u32 / 255) as u8;
                    img.put(gx + xx, gy + yy, premul(c.0, c.1, c.2, al));
                }
            }
            pen += m.advance_width;
        }
    }
}
