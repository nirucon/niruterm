//! Pictures: PNG decoding to premultiplied RGBA and scaling (a box filter
//! to shrink, bilinear to enlarge).
use crate::canvas::{Canvas, Image, Rect};

/// PNG to premultiplied RGBA.
pub fn decode_png(data: &[u8]) -> Option<Image> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as i32, info.height as i32);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    let channels = info.color_type.samples();
    for px in buf[..info.buffer_size()].chunks(channels) {
        let (r, g, b, a) = match channels {
            4 => (px[0], px[1], px[2], px[3]),
            2 => (px[0], px[0], px[0], px[1]),
            3 => (px[0], px[1], px[2], 255),
            _ => (px[0], px[0], px[0], 255),
        };
        let pm = |c: u8| ((c as u32 * a as u32 + 127) / 255) as u8;
        out.extend_from_slice(&[pm(r), pm(g), pm(b), a]);
    }
    Some(Image { w, h, data: out })
}

/// How a picture fills its box of cells: the kitty graphics protocol's rules
/// for the `c=` (columns) and `r=` (rows) keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fit {
    /// Neither given: the picture at its own size.
    Native,
    /// One given: scaled up or down to the box, keeping its aspect.
    Aspect,
    /// Both given: stretched to exactly the box.
    Stretch,
}

/// The size in pixels a `iw` x `ih` picture is drawn at in a `w` x `h` box.
pub fn fitted_size(iw: i32, ih: i32, w: i32, h: i32, fit: Fit) -> (i32, i32) {
    let (iw, ih) = (iw.max(1), ih.max(1));
    match fit {
        Fit::Native => (iw, ih),
        Fit::Stretch => (w.max(1), h.max(1)),
        Fit::Aspect => {
            let s = (w as f32 / iw as f32).min(h as f32 / ih as f32);
            (
                ((iw as f32 * s).round() as i32).max(1),
                ((ih as f32 * s).round() as i32).max(1),
            )
        }
    }
}

/// `img` scaled for a `w` x `h` box by the rules of `fit`.
pub fn scale(img: &Image, w: i32, h: i32, fit: Fit) -> Image {
    let mut out = Image {
        w: 0,
        h: 0,
        data: Vec::new(),
    };
    scale_into(img, w, h, fit, &mut out);
    out
}

/// As `scale`, into `out`, whose buffer is reused: a picture replaced every
/// frame (an animation, a visualiser) costs no allocation per frame.
pub fn scale_into(img: &Image, w: i32, h: i32, fit: Fit, out: &mut Image) {
    let (nw, nh) = fitted_size(img.w, img.h, w, h, fit);
    resize_into(img, nw, nh, out);
}

/// `img` resized to exactly `nw` x `nh`: a box filter where it shrinks,
/// bilinear where it grows (one axis may do each).
pub fn resize_into(img: &Image, nw: i32, nh: i32, out: &mut Image) {
    let (nw, nh) = (nw.max(1), nh.max(1));
    if img.w <= 0 || img.h <= 0 || img.data.len() < (img.w * img.h * 4) as usize {
        out.w = nw;
        out.h = nh;
        out.data.clear();
        out.data.resize((nw * nh * 4) as usize, 0);
        return;
    }
    if (nw, nh) == (img.w, img.h) {
        out.w = nw;
        out.h = nh;
        out.data.clear();
        out.data
            .extend_from_slice(&img.data[..(nw * nh * 4) as usize]);
    } else if nw <= img.w && nh <= img.h {
        shrink_into(img, nw, nh, out);
    } else if nw >= img.w && nh >= img.h {
        grow_into(img, nw, nh, out);
    } else {
        // Shrink the axis that shrinks, then grow the other.
        let mut mid = Image {
            w: 0,
            h: 0,
            data: Vec::new(),
        };
        shrink_into(img, nw.min(img.w), nh.min(img.h), &mut mid);
        grow_into(&mid, nw, nh, out);
    }
}

/// Make `out` a `w` x `h` picture whose every byte is about to be written
/// (no clearing: the buffer of the last frame is simply overwritten).
fn prepare(out: &mut Image, w: i32, h: i32) {
    out.w = w;
    out.h = h;
    let len = (w * h * 4) as usize;
    if out.data.len() != len {
        out.data.resize(len, 0);
    }
}

/// Box filter: every output pixel is the mean of the source pixels it covers.
fn shrink_into(img: &Image, nw: i32, nh: i32, out: &mut Image) {
    prepare(out, nw, nh);
    for y in 0..nh {
        let sy0 = y * img.h / nh;
        let sy1 = ((y + 1) * img.h / nh).max(sy0 + 1);
        for x in 0..nw {
            let sx0 = x * img.w / nw;
            let sx1 = ((x + 1) * img.w / nw).max(sx0 + 1);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for sy in sy0..sy1 {
                let row = (sy * img.w) as usize * 4;
                for sx in sx0..sx1 {
                    let i = row + sx as usize * 4;
                    for (a, v) in acc.iter_mut().zip(&img.data[i..i + 4]) {
                        *a += *v as u32;
                    }
                    n += 1;
                }
            }
            let o = ((y * nw + x) * 4) as usize;
            for (dst, a) in out.data[o..o + 4].iter_mut().zip(acc) {
                *dst = (a / n.max(1)) as u8;
            }
        }
    }
}

/// Blend two RGBA pixels packed in a u32: `a` towards `b` by `w`/256, all
/// four channels at once (two per multiply).
#[inline(always)]
fn lerp(a: u32, b: u32, w: u32) -> u32 {
    const M: u32 = 0x00ff_00ff;
    let iw = 256 - w;
    let rb = (((a & M) * iw + (b & M) * w) >> 8) & M;
    let ag = (((a >> 8) & M) * iw + ((b >> 8) & M) * w) & !M;
    rb | ag
}

/// For every output position along one axis: the two source positions
/// around its centre and the weight of the second (0..256).
fn taps(dst: usize, src: usize) -> Vec<(usize, usize, u32)> {
    (0..dst)
        .map(|i| {
            let f = ((i as f32 + 0.5) * src as f32 / dst as f32 - 0.5).max(0.0);
            let i0 = (f as usize).min(src - 1);
            let i1 = (i0 + 1).min(src - 1);
            let w = (((f - i0 as f32) * 256.0) as u32).min(255);
            (i0, i1, w)
        })
        .collect()
}

/// Bilinear enlargement, separable: each source row is interpolated across
/// once (two rows are kept), then each output row is a blend of two of them,
/// byte by byte (a loop the compiler turns into SIMD).
fn grow_into(img: &Image, nw: i32, nh: i32, out: &mut Image) {
    prepare(out, nw, nh);
    let (sw, sh) = (img.w as usize, img.h as usize);
    let (dw, dh) = (nw as usize, nh as usize);
    let xt = taps(dw, sw);
    let yt = taps(dh, sh);
    let src: Vec<u32> = img.data[..sw * sh * 4]
        .chunks_exact(4)
        .map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
        .collect();
    let across = |sy: usize, row: &mut [u8]| {
        let line = &src[sy * sw..(sy + 1) * sw];
        for (d, &(x0, x1, w)) in row.chunks_exact_mut(4).zip(&xt) {
            let a = line[x0];
            let v = if w == 0 { a } else { lerp(a, line[x1], w) };
            d.copy_from_slice(&v.to_le_bytes());
        }
    };
    let (mut r0, mut r1) = (vec![0u8; dw * 4], vec![0u8; dw * 4]);
    let (mut h0, mut h1) = (usize::MAX, usize::MAX);
    for (o, &(y0, y1, wy)) in out.data.chunks_exact_mut(dw * 4).zip(&yt) {
        if h0 != y0 {
            if h1 == y0 {
                std::mem::swap(&mut r0, &mut r1);
                std::mem::swap(&mut h0, &mut h1);
            } else {
                across(y0, &mut r0);
                h0 = y0;
            }
        }
        if wy == 0 {
            o.copy_from_slice(&r0);
            continue;
        }
        if h1 != y1 {
            across(y1, &mut r1);
            h1 = y1;
        }
        blend_rows(o, &r0, &r1, wy);
    }
}

/// An opaque picture in the canvas's own pixel format (0x00RRGGBB).
pub struct Opaque {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// `img` as an `Opaque` picture, or None when any pixel lets the background
/// through.
pub fn opaque(img: &Image) -> Option<Opaque> {
    let n = (img.w.max(0) * img.h.max(0)) as usize;
    let data = img.data.get(..n * 4)?;
    if n == 0 || !data.chunks_exact(4).all(|p| p[3] == 255) {
        return None;
    }
    Some(Opaque {
        w: img.w,
        h: img.h,
        px: data
            .chunks_exact(4)
            .map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32)
            .collect(),
    })
}

/// Draw `img` enlarged into `dst` with bilinear filtering, straight onto the
/// canvas (inside its clip): no scaled copy is made, so an animation that
/// sends a new frame every time costs one pass over the visible pixels.
/// Each source row is interpolated across once, then every canvas row is a
/// blend of two of them (four channels per multiply, which the compiler
/// turns into SIMD).
pub fn stretch_onto(cv: &mut Canvas, img: &Opaque, dst: Rect) {
    let area = dst.intersect(&cv.clip());
    if area.w <= 0 || area.h <= 0 || img.w <= 0 || img.h <= 0 {
        return;
    }
    let (sw, sh) = (img.w as usize, img.h as usize);
    if img.px.len() < sw * sh {
        return;
    }
    let skip_x = (area.x - dst.x) as usize;
    let skip_y = (area.y - dst.y) as usize;
    let xt = &taps(dst.w as usize, sw)[skip_x..skip_x + area.w as usize];
    let yt = &taps(dst.h as usize, sh)[skip_y..skip_y + area.h as usize];
    // Across a row: the two source pixels of every column are gathered,
    // then blended with that column's weight byte by byte (vectorised).
    let weights: Vec<u16> = xt.iter().flat_map(|t| [t.2 as u16; 4]).collect();
    let (mut left, mut right) = (vec![0u32; xt.len()], vec![0u32; xt.len()]);
    let mut across = |sy: usize, row: &mut [u32]| {
        let line = &img.px[sy * sw..(sy + 1) * sw];
        for ((l, r), &(x0, x1, _)) in left.iter_mut().zip(right.iter_mut()).zip(xt) {
            *l = line[x0];
            *r = line[x1];
        }
        let out = as_bytes_mut(row);
        for (((d, &a), &b), &w) in out
            .iter_mut()
            .zip(as_bytes(&left))
            .zip(as_bytes(&right))
            .zip(&weights)
        {
            *d = ((a as u16 * (256 - w) + b as u16 * w) >> 8) as u8;
        }
    };
    let n = area.w as usize;
    let (mut r0, mut r1) = (vec![0u32; n], vec![0u32; n]);
    let (mut h0, mut h1) = (usize::MAX, usize::MAX);
    let stride = cv.w as usize;
    for (k, &(y0, y1, wy)) in yt.iter().enumerate() {
        let start = (area.y as usize + k) * stride + area.x as usize;
        let o = &mut cv.px[start..start + n];
        if h0 != y0 {
            if h1 == y0 {
                std::mem::swap(&mut r0, &mut r1);
                std::mem::swap(&mut h0, &mut h1);
            } else {
                across(y0, &mut r0);
                h0 = y0;
            }
        }
        if wy == 0 {
            o.copy_from_slice(&r0);
            continue;
        }
        if h1 != y1 {
            across(y1, &mut r1);
            h1 = y1;
        }
        blend_rows(as_bytes_mut(o), as_bytes(&r0), as_bytes(&r1), wy);
    }
}

/// `out` = `a` blended towards `b` by `w`/256, byte by byte: 16-bit lanes,
/// which every x86-64 vectorises (a 32-bit multiply per pixel does not).
fn blend_rows(out: &mut [u8], a: &[u8], b: &[u8], w: u32) {
    let (w, iw) = (w as u16, 256 - w as u16);
    for ((d, &a), &b) in out.iter_mut().zip(a).zip(b) {
        *d = ((a as u16 * iw + b as u16 * w) >> 8) as u8;
    }
}

fn as_bytes(v: &[u32]) -> &[u8] {
    // SAFETY: u32 has no padding and u8 no alignment; same memory, 4x len.
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 4) }
}

fn as_bytes_mut(v: &mut [u32]) -> &mut [u8] {
    // SAFETY: as `as_bytes`; every byte pattern is a valid u32.
    unsafe { std::slice::from_raw_parts_mut(v.as_mut_ptr() as *mut u8, v.len() * 4) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: i32, h: i32, px: [u8; 4]) -> Image {
        Image {
            w,
            h,
            data: px.repeat((w * h) as usize),
        }
    }

    #[test]
    fn the_fit_rules_follow_kitty() {
        // Neither c nor r: the picture's own size, also in a smaller box.
        assert_eq!(fitted_size(100, 50, 40, 40, Fit::Native), (100, 50));
        // Both: exactly the box, larger or smaller, aspect not kept.
        assert_eq!(
            fitted_size(320, 200, 3440, 1440, Fit::Stretch),
            (3440, 1440)
        );
        assert_eq!(fitted_size(320, 200, 100, 100, Fit::Stretch), (100, 100));
        // One: the aspect kept, scaled up as well as down.
        assert_eq!(fitted_size(100, 50, 400, 300, Fit::Aspect), (400, 200));
        assert_eq!(fitted_size(100, 50, 50, 300, Fit::Aspect), (50, 25));
    }

    #[test]
    fn a_small_picture_is_stretched_to_fill_its_box() {
        let img = solid(4, 2, [10, 20, 30, 255]);
        let out = scale(&img, 90, 60, Fit::Stretch);
        assert_eq!((out.w, out.h), (90, 60));
        assert!(out.data.chunks(4).all(|p| p == [10, 20, 30, 255]));
    }

    #[test]
    fn a_large_picture_is_shrunk_with_its_aspect() {
        let img = solid(400, 100, [200, 100, 50, 255]);
        let out = scale(&img, 100, 100, Fit::Aspect);
        assert_eq!((out.w, out.h), (100, 25));
        assert!(out.data.chunks(4).all(|p| p == [200, 100, 50, 255]));
    }

    #[test]
    fn one_axis_may_shrink_while_the_other_grows() {
        let img = solid(200, 10, [1, 2, 3, 255]);
        let out = scale(&img, 50, 80, Fit::Stretch);
        assert_eq!((out.w, out.h), (50, 80));
        assert!(out.data.chunks(4).all(|p| p == [1, 2, 3, 255]));
    }

    #[test]
    fn enlarging_blends_smoothly_between_pixels() {
        // Black then white: the middle of the enlargement is grey, the ends
        // keep their colours, and the row rises steadily.
        let img = Image {
            w: 2,
            h: 1,
            data: vec![0, 0, 0, 255, 255, 255, 255, 255],
        };
        let out = scale(&img, 8, 1, Fit::Stretch);
        let reds: Vec<u8> = out.data.chunks(4).map(|p| p[0]).collect();
        assert_eq!(reds[0], 0);
        assert!(reds[7] >= 254, "{reds:?}");
        assert!(reds.windows(2).all(|w| w[0] <= w[1]), "{reds:?}");
        assert!((100..160).contains(&reds[4]), "{reds:?}");
        assert!(out.data.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn the_buffer_of_the_last_frame_is_reused() {
        let mut out = Image {
            w: 0,
            h: 0,
            data: Vec::new(),
        };
        scale_into(&solid(8, 8, [9, 9, 9, 255]), 64, 32, Fit::Stretch, &mut out);
        let ptr = out.data.as_ptr();
        scale_into(&solid(8, 8, [7, 7, 7, 255]), 64, 32, Fit::Stretch, &mut out);
        assert_eq!(out.data.as_ptr(), ptr);
        assert!(out.data.chunks(4).all(|p| p == [7, 7, 7, 255]));
    }

    #[test]
    fn stretching_onto_the_canvas_fills_the_box_and_keeps_the_clip() {
        let img = Image {
            w: 2,
            h: 1,
            data: vec![0, 0, 0, 255, 255, 255, 255, 255],
        };
        let op = opaque(&img).unwrap();
        let mut cv = Canvas::new(20, 10);
        cv.px.fill(0x123456);
        cv.set_clip(Rect::new(0, 0, 20, 8));
        stretch_onto(&mut cv, &op, Rect::new(2, 2, 16, 10));
        // Outside the box and below the clip: untouched.
        assert_eq!(cv.px[0], 0x123456);
        assert_eq!(cv.px[2 * 20 + 1], 0x123456);
        assert_eq!(cv.px[9 * 20 + 5], 0x123456);
        // Inside: black on the left, white on the right, grey between.
        assert_eq!(cv.px[2 * 20 + 2], 0);
        assert_eq!(cv.px[7 * 20 + 17], 0xffffff);
        let mid = cv.px[5 * 20 + 10] & 0xff;
        assert!((100..160).contains(&mid), "{mid}");
        // The same as scaling first and drawing after.
        let mut ref_cv = Canvas::new(20, 10);
        ref_cv.px.fill(0x123456);
        ref_cv.set_clip(Rect::new(0, 0, 20, 8));
        ref_cv.image(2, 2, &scale(&img, 16, 10, Fit::Stretch), 255);
        let diff = cv
            .px
            .iter()
            .zip(&ref_cv.px)
            .map(|(a, b)| ((a & 0xff) as i32 - (b & 0xff) as i32).abs())
            .max()
            .unwrap();
        assert!(diff <= 1, "{diff}");
    }

    #[test]
    fn a_picture_that_lets_the_background_through_is_not_opaque() {
        assert!(opaque(&solid(3, 3, [1, 2, 3, 255])).is_some());
        let mut img = solid(3, 3, [1, 2, 3, 255]);
        img.data[4 * 4 + 3] = 128;
        assert!(opaque(&img).is_none());
    }

    /// A visualiser frame (1500 x 600) stretched to a 3440 x 1440 window, as
    /// NIRUAUVI does 60 times a second: `cargo test --release -- --ignored
    /// --nocapture big_frame`.
    #[test]
    #[ignore]
    fn big_frame_timing() {
        let img = solid(1500, 600, [40, 80, 120, 255]);
        let mut out = scale(&img, 3440, 1440, Fit::Stretch);
        let n = 60;
        let t = std::time::Instant::now();
        for _ in 0..n {
            scale_into(&img, 3440, 1440, Fit::Stretch, &mut out);
        }
        let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        eprintln!("stretch 1500x600 -> 3440x1440: {per:.2} ms per frame");
        let mut cv = crate::canvas::Canvas::new(3440, 1440);
        let t = std::time::Instant::now();
        for _ in 0..n {
            cv.image(0, 0, &out, 255);
        }
        let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        eprintln!("draw 3440x1440 opaque: {per:.2} ms per frame");
        let t = std::time::Instant::now();
        for _ in 0..n {
            let op = opaque(&img).unwrap();
            stretch_onto(&mut cv, &op, Rect::new(0, 0, 3440, 1440));
        }
        let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        eprintln!("opaque + stretch onto the canvas: {per:.2} ms per frame");
        let op = opaque(&img).unwrap();
        let t = std::time::Instant::now();
        for _ in 0..n {
            stretch_onto(&mut cv, &op, Rect::new(0, 0, 3440, 1440));
        }
        let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        eprintln!("stretch onto the canvas alone: {per:.2} ms per frame");
    }
}
