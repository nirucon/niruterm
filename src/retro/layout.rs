//! Where the RETROMODE screen goes: a whole-number scale chosen from the
//! screen height, as many columns as fit the width (an ultrawide screen
//! gets more of them), a border of a fixed share of the height on every
//! side, and the text area in the middle.

/// The text area on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub scale: i32,
    pub cols: usize,
    pub rows: usize,
    /// The top-left corner of the text area.
    pub x: i32,
    pub y: i32,
}

/// The border in pixels for a screen height.
pub fn border(h: i32, share: f32) -> i32 {
    ((h as f32) * share.clamp(0.0, 0.3)).round() as i32
}

/// The largest scale that still leaves `min_rows` rows.
pub fn max_scale(h: i32, cell: i32, share: f32, min_rows: i32) -> i32 {
    let inner = (h - 2 * border(h, share)).max(cell);
    (inner / (cell * min_rows.max(1))).max(1)
}

/// The scale for about `rows.1` rows, kept between `rows.0` and `rows.2`
/// when a whole number allows it.
pub fn auto_scale(h: i32, cell: i32, share: f32, rows: (i32, i32, i32)) -> i32 {
    let inner = (h - 2 * border(h, share)).max(cell);
    let (min, ideal, max) = rows;
    let fits = |s: i32| inner / (cell * s);
    let mut s = ((inner as f32 / (cell * ideal.max(1)) as f32).round() as i32).max(1);
    if fits(s) > max {
        s += 1;
    }
    while s > 1 && fits(s) < min && fits(s - 1) <= max {
        s -= 1;
    }
    s
}

/// The text area for a window of `w` x `h` at a scale.
pub fn layout(w: i32, h: i32, cell: i32, scale: i32, share: f32) -> Layout {
    let scale = scale.max(1);
    let px = cell * scale;
    let b = border(h, share);
    let cols = ((w - 2 * b) / px).max(2);
    let rows = ((h - 2 * b) / px).max(1);
    Layout {
        scale,
        cols: cols as usize,
        rows: rows as usize,
        x: ((w - cols * px) / 2).max(0),
        y: ((h - rows * px) / 2).max(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: (i32, i32, i32) = (25, 30, 35);

    #[test]
    fn common_screens_get_about_thirty_rows() {
        for (h, scale) in [
            (480, 2),
            (600, 2),
            (720, 3),
            (768, 3),
            (800, 3),
            (900, 3),
            (1080, 4),
            (1200, 4),
            (1440, 5),
            (1600, 6),
            (2160, 8),
            (2880, 11),
        ] {
            let s = auto_scale(h, 8, 0.06, ROWS);
            assert_eq!(s, scale, "height {h}");
            let rows = layout(1920, h, 8, s, 0.06).rows as i32;
            assert!((25..=35).contains(&rows), "height {h}: {rows} rows");
        }
    }

    #[test]
    fn columns_fill_the_width_and_the_text_is_centred() {
        let l = layout(1920, 1080, 8, 4, 0.06);
        assert_eq!((l.cols, l.rows), (55, 29));
        assert_eq!(l.x, (1920 - 55 * 32) / 2);
        assert_eq!(l.y, (1080 - 29 * 32) / 2);
        // An ultrawide screen of the same height has more columns, the
        // same rows.
        let wide = layout(3440, 1440, 8, auto_scale(1440, 8, 0.06, ROWS), 0.06);
        assert_eq!((wide.cols, wide.rows), (81, 31));
        // The border is at least the share of the height on every side.
        let b = border(1080, 0.06);
        assert!(l.x >= b && l.y >= b);
    }

    #[test]
    fn small_windows_and_extreme_scales_stay_usable() {
        assert_eq!(auto_scale(100, 8, 0.06, ROWS), 1);
        let l = layout(40, 20, 8, 9, 0.06);
        assert!(l.cols >= 2 && l.rows >= 1);
        assert_eq!(max_scale(1080, 8, 0.06, 10), 11);
        assert_eq!(max_scale(10, 8, 0.06, 10), 1);
    }
}
