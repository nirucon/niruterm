// Shared with NIRUFM; some helpers are unused here.
#![allow(dead_code)]
//! A client-side framebuffer (0x00RRGGBB per pixel) with the few drawing
//! operations a file manager needs. Everything is drawn here and sent to the
//! window in one copy (MIT-SHM when the server offers it), so a redraw never
//! flickers and costs one memory copy instead of many X requests.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
    pub fn intersect(&self, o: &Rect) -> Rect {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = (self.x + self.w).min(o.x + o.w);
        let y1 = (self.y + self.h).min(o.y + o.h);
        Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
    }
    pub fn inset(&self, d: i32) -> Rect {
        Rect::new(
            self.x + d,
            self.y + d,
            (self.w - 2 * d).max(0),
            (self.h - 2 * d).max(0),
        )
    }
}

/// Premultiplied RGBA image (as tiny-skia produces it), row-major.
pub struct Image {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    clip: Rect,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        let w = w.max(1);
        let h = h.max(1);
        Self {
            w,
            h,
            px: vec![0; (w * h) as usize],
            clip: Rect::new(0, 0, w, h),
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        let w = w.max(1);
        let h = h.max(1);
        if w != self.w || h != self.h {
            self.w = w;
            self.h = h;
            self.px = vec![0; (w * h) as usize];
        }
        self.clip = Rect::new(0, 0, w, h);
    }

    pub fn clip(&self) -> Rect {
        self.clip
    }

    pub fn set_clip(&mut self, r: Rect) {
        self.clip = r.intersect(&Rect::new(0, 0, self.w, self.h));
    }

    pub fn reset_clip(&mut self) {
        self.clip = Rect::new(0, 0, self.w, self.h);
    }

    pub fn fill(&mut self, r: Rect, color: u32) {
        let r = r.intersect(&self.clip);
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        for y in r.y..r.y + r.h {
            let row = (y * self.w) as usize;
            self.px[row + r.x as usize..row + (r.x + r.w) as usize].fill(color);
        }
    }

    /// A one pixel frame inside `r`.
    pub fn frame(&mut self, r: Rect, color: u32) {
        self.fill(Rect::new(r.x, r.y, r.w, 1), color);
        self.fill(Rect::new(r.x, r.y + r.h - 1, r.w, 1), color);
        self.fill(Rect::new(r.x, r.y, 1, r.h), color);
        self.fill(Rect::new(r.x + r.w - 1, r.y, 1, r.h), color);
    }

    /// Blend `color` with coverage 0..=255 at one pixel (already clipped).
    #[inline]
    fn blend_at(&mut self, i: usize, color: u32, a: u32) {
        if a == 0 {
            return;
        }
        if a >= 255 {
            self.px[i] = color;
            return;
        }
        let d = self.px[i];
        let inv = 255 - a;
        let ch = |s: u32, d: u32| (s * a + d * inv + 127) / 255;
        self.px[i] = (ch((color >> 16) & 0xff, (d >> 16) & 0xff) << 16)
            | (ch((color >> 8) & 0xff, (d >> 8) & 0xff) << 8)
            | ch(color & 0xff, d & 0xff);
    }

    /// Draw a coverage mask (one byte per pixel) in `color` at (x, y).
    pub fn mask(&mut self, x: i32, y: i32, w: i32, h: i32, coverage: &[u8], color: u32) {
        let area = Rect::new(x, y, w, h).intersect(&self.clip);
        for py in area.y..area.y + area.h {
            let src_row = ((py - y) * w) as usize;
            let dst_row = (py * self.w) as usize;
            for px in area.x..area.x + area.w {
                let a = coverage[src_row + (px - x) as usize] as u32;
                self.blend_at(dst_row + px as usize, color, a);
            }
        }
    }

    /// Draw a premultiplied RGBA image at (x, y), scaled by `alpha` (0..=255).
    pub fn image(&mut self, x: i32, y: i32, img: &Image, alpha: u32) {
        let area = Rect::new(x, y, img.w, img.h).intersect(&self.clip);
        for py in area.y..area.y + area.h {
            let src_row = ((py - y) * img.w) as usize * 4;
            let dst_row = (py * self.w) as usize;
            if alpha >= 255 {
                // An opaque row (photos, a visualiser's frames) is a plain
                // copy, which the compiler vectorises.
                let s0 = src_row + (area.x - x) as usize * 4;
                let src = &img.data[s0..s0 + area.w as usize * 4];
                if src.chunks_exact(4).all(|p| p[3] == 255) {
                    let d0 = dst_row + area.x as usize;
                    for (d, p) in self.px[d0..d0 + area.w as usize]
                        .iter_mut()
                        .zip(src.chunks_exact(4))
                    {
                        *d = (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32;
                    }
                    continue;
                }
            }
            for px in area.x..area.x + area.w {
                let s = src_row + (px - x) as usize * 4;
                let (r, g, b, a) = (
                    img.data[s] as u32,
                    img.data[s + 1] as u32,
                    img.data[s + 2] as u32,
                    img.data[s + 3] as u32,
                );
                let (r, g, b, a) = if alpha >= 255 {
                    (r, g, b, a)
                } else {
                    (
                        r * alpha / 255,
                        g * alpha / 255,
                        b * alpha / 255,
                        a * alpha / 255,
                    )
                };
                if a == 0 {
                    continue;
                }
                let i = dst_row + px as usize;
                let d = self.px[i];
                let inv = 255 - a;
                let ch = |s: u32, d: u32| (s + (d * inv + 127) / 255).min(255);
                self.px[i] = (ch(r, (d >> 16) & 0xff) << 16)
                    | (ch(g, (d >> 8) & 0xff) << 8)
                    | ch(b, d & 0xff);
            }
        }
    }

    /// Fill `r` except `hole` (which is drawn over anyway, by an opaque
    /// picture).
    pub fn fill_around(&mut self, r: Rect, hole: Rect, color: u32) {
        let hole = hole.intersect(&r);
        if hole.w <= 0 || hole.h <= 0 {
            self.fill(r, color);
            return;
        }
        let (r1, h1) = (r.y + r.h, hole.y + hole.h);
        self.fill(Rect::new(r.x, r.y, r.w, hole.y - r.y), color);
        self.fill(Rect::new(r.x, h1, r.w, r1 - h1), color);
        self.fill(Rect::new(r.x, hole.y, hole.x - r.x, hole.h), color);
        let hx1 = hole.x + hole.w;
        self.fill(Rect::new(hx1, hole.y, r.x + r.w - hx1, hole.h), color);
    }

    /// Blend a translucent rectangle (selection rubber band, hover).
    pub fn tint(&mut self, r: Rect, color: u32, a: u32) {
        let r = r.intersect(&self.clip);
        for py in r.y..r.y + r.h {
            let row = (py * self.w) as usize;
            for px in r.x..r.x + r.w {
                self.blend_at(row + px as usize, color, a);
            }
        }
    }

    /// Draw `img` stretched into `dst` (which may reach outside the canvas)
    /// with nearest sampling: used for zooming in on a photo.
    pub fn image_scaled(&mut self, img: &Image, dst: Rect) {
        if dst.w <= 0 || dst.h <= 0 || img.w <= 0 || img.h <= 0 {
            return;
        }
        let area = dst.intersect(&self.clip);
        for py in area.y..area.y + area.h {
            let sy = (((py - dst.y) as i64 * img.h as i64) / dst.h as i64)
                .clamp(0, img.h as i64 - 1) as usize;
            let row = (py * self.w) as usize;
            for px in area.x..area.x + area.w {
                let sx = (((px - dst.x) as i64 * img.w as i64) / dst.w as i64)
                    .clamp(0, img.w as i64 - 1) as usize;
                let s = (sy * img.w as usize + sx) * 4;
                let (r, g, b, a) = (
                    img.data[s] as u32,
                    img.data[s + 1] as u32,
                    img.data[s + 2] as u32,
                    img.data[s + 3] as u32,
                );
                if a == 0 {
                    continue;
                }
                let i = row + px as usize;
                let d = self.px[i];
                let inv = 255 - a;
                let ch = |s: u32, d: u32| (s + (d * inv + 127) / 255).min(255);
                self.px[i] = (ch(r, (d >> 16) & 0xff) << 16)
                    | (ch(g, (d >> 8) & 0xff) << 8)
                    | ch(b, d & 0xff);
            }
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: u32 has no padding; the slice covers exactly the pixels.
        unsafe { std::slice::from_raw_parts(self.px.as_ptr() as *const u8, self.px.len() * 4) }
    }
}

/// `a` moved towards `b` by `amount` (0..1), per channel.
pub fn mix(a: u32, b: u32, amount: f32) -> u32 {
    let ch = |x: u32, y: u32| {
        let (x, y) = ((x & 0xff) as f32, (y & 0xff) as f32);
        (x + (y - x) * amount).round().clamp(0.0, 255.0) as u32
    };
    (ch(a >> 16, b >> 16) << 16) | (ch(a >> 8, b >> 8) << 8) | ch(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_is_clipped_to_the_canvas_and_the_clip_rect() {
        let mut c = Canvas::new(10, 10);
        c.fill(Rect::new(-5, -5, 8, 8), 0xffffff);
        assert_eq!(c.px[0], 0xffffff);
        assert_eq!(c.px[3], 0);
        c.set_clip(Rect::new(5, 5, 5, 5));
        c.fill(Rect::new(0, 0, 10, 10), 0x123456);
        assert_eq!(c.px[4 * 10 + 4], 0);
        assert_eq!(c.px[5 * 10 + 5], 0x123456);
    }

    #[test]
    fn opaque_rows_are_copied_and_translucent_ones_blended() {
        let mut c = Canvas::new(3, 2);
        c.px.fill(0x0000ff);
        // Row 0 opaque red; row 1 red at half coverage (premultiplied).
        let img = Image {
            w: 3,
            h: 2,
            data: [[255, 0, 0, 255]; 3]
                .concat()
                .into_iter()
                .chain([[128, 0, 0, 128]; 3].concat())
                .collect(),
        };
        c.image(0, 0, &img, 255);
        assert_eq!(c.px[0], 0xff0000);
        assert_eq!(c.px[2], 0xff0000);
        let v = c.px[3];
        assert!(
            (v >> 16) >= 126 && (v >> 16) <= 130 && (v & 0xff) >= 125,
            "{v:06x}"
        );
    }

    #[test]
    fn fill_around_leaves_only_the_hole() {
        let mut c = Canvas::new(10, 10);
        c.px.fill(7);
        c.fill_around(Rect::new(0, 0, 10, 10), Rect::new(2, 3, 4, 5), 1);
        for y in 0..10 {
            for x in 0..10 {
                let inside = (2..6).contains(&x) && (3..8).contains(&y);
                assert_eq!(c.px[y * 10 + x], if inside { 7 } else { 1 }, "{x},{y}");
            }
        }
        c.fill_around(Rect::new(0, 0, 10, 10), Rect::default(), 2);
        assert!(c.px.iter().all(|p| *p == 2));
    }

    #[test]
    fn half_coverage_blends_halfway() {
        let mut c = Canvas::new(1, 1);
        c.mask(0, 0, 1, 1, &[128], 0xffffff);
        let v = c.px[0] & 0xff;
        assert!((126..=130).contains(&v), "{v}");
    }
}
