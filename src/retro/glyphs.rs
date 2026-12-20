//! NIRUPIX 8, the 8x8 character set of RETROMODE: an original design for
//! NIRUX (`nirupix8.txt`), in the spirit of the home computers of the early
//! eighties: two-pixel stems, one-pixel strokes across, mixed case, a gap
//! column between letters. It is drawn at a whole-number scale, pixel for
//! pixel; with the CRT look each lit pixel bleeds a little into the dark
//! one to its right, as on a television set of the time. The bleed is part
//! of the cached glyph, so it costs nothing per frame.
use std::collections::HashMap;
use std::sync::OnceLock;

/// The design: a line with the character, then 8 rows of pixels.
const NIRUPIX8: &str = include_str!("nirupix8.txt");

/// One glyph: 8 rows, bit 7 the leftmost pixel.
pub type Glyph = [u8; 8];

/// Reads a design file; the error names the first glyph that is wrong.
pub fn parse(text: &str) -> Result<HashMap<char, Glyph>, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() && lines[i].starts_with("# ") {
        i += 1;
    }
    let mut out = HashMap::new();
    while i < lines.len() && !lines[i].is_empty() {
        let head = lines[i];
        let c = match head.strip_prefix("U+") {
            Some(hex) => u32::from_str_radix(hex, 16)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| format!("bad code point {head}"))?,
            None => {
                let mut chars = head.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => c,
                    _ => return Err(format!("line {}: one character expected", i + 1)),
                }
            }
        };
        let rows = lines
            .get(i + 1..i + 9)
            .ok_or_else(|| format!("{c:?}: fewer than 8 rows"))?;
        let mut g = [0u8; 8];
        for (r, row) in rows.iter().enumerate() {
            if *row == "-" {
                continue;
            }
            if !(7..=8).contains(&row.len()) || row.chars().any(|ch| ch != '#' && ch != '.') {
                return Err(format!("{c:?}: row {r} is not 7 or 8 pixels of # and ."));
            }
            for (col, ch) in row.chars().enumerate() {
                if ch == '#' {
                    g[r] |= 0x80 >> col;
                }
            }
        }
        if out.insert(c, g).is_some() {
            return Err(format!("{c:?} is drawn twice"));
        }
        i += 9;
    }
    Ok(out)
}

/// The glyphs of a built-in character set by name.
pub fn set(name: &str) -> Option<&'static HashMap<char, Glyph>> {
    static PIX8: OnceLock<HashMap<char, Glyph>> = OnceLock::new();
    match name {
        "nirupix8" => Some(PIX8.get_or_init(|| parse(NIRUPIX8).unwrap_or_default())),
        _ => None,
    }
}

/// The names of the built-in character sets.
pub const SETS: &[&str] = &["nirupix8"];

/// How strongly a lit pixel bleeds into the dark one to its right (of 255).
const BLEED: u8 = 92;

/// The coverage of a glyph at a scale: (8 * scale) squared bytes, 255 where
/// a pixel is lit. With `glow`, a lit pixel followed by a dark one bleeds
/// into the first third of it.
pub fn coverage(g: &Glyph, scale: i32, glow: bool) -> Vec<u8> {
    let s = scale.max(1) as usize;
    let w = 8 * s;
    let mut out = vec![0u8; w * w];
    let bleed = if glow && s >= 2 { (s / 3).max(1) } else { 0 };
    for (r, bits) in g.iter().enumerate() {
        for col in 0..8 {
            let lit = bits & (0x80 >> col) != 0;
            let (x0, len, value) = if lit {
                (col * s, s, 255)
            } else if bleed > 0 && col > 0 && bits & (0x80 >> (col - 1)) != 0 {
                (col * s, bleed, BLEED)
            } else {
                continue;
            };
            for y in r * s..(r + 1) * s {
                let row = &mut out[y * w..(y + 1) * w];
                for v in &mut row[x0..x0 + len] {
                    *v = (*v).max(value);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_design_reads_and_has_every_printable_ascii_character() {
        let g = parse(NIRUPIX8).expect("nirupix8.txt");
        for c in (32u8..127).map(char::from) {
            assert!(g.contains_key(&c), "{c:?} is missing");
        }
        for c in "åäöÅÄÖéÉüÜ€£°•→←↑↓✓♪".chars() {
            assert!(g.contains_key(&c), "{c:?} is missing");
        }
        assert_eq!(g[&' '], [0; 8]);
        // Capitals stand on row 6; the gap column 7 stays dark.
        for c in ('A'..='Z').chain('0'..='9') {
            assert_ne!(g[&c][6], 0, "{c} does not reach the base line");
            assert_eq!(g[&c][7], 0, "{c} goes below the base line");
            assert!(g[&c].iter().all(|r| r & 1 == 0), "{c} touches the gap");
        }
        // Lower case with descenders uses row 7.
        for c in "gjpqy".chars() {
            assert_ne!(g[&c][7], 0, "{c} has no descender");
        }
        assert_eq!(set("nirupix8").map(|s| s.len()), Some(g.len()));
        assert!(set("nope").is_none());
    }

    #[test]
    fn a_broken_design_names_the_glyph() {
        assert!(parse("A\n##\n-\n-\n-\n-\n-\n-\n-\n")
            .unwrap_err()
            .contains("'A'"));
        assert!(parse("A\n-\n-\n").unwrap_err().contains("fewer"));
        let twice = "A\n-\n-\n-\n-\n-\n-\n-\n-\nA\n-\n-\n-\n-\n-\n-\n-\n-\n";
        assert!(parse(twice).unwrap_err().contains("twice"));
    }

    #[test]
    fn glyphs_scale_pixel_for_pixel_and_bleed_only_with_the_crt_look() {
        let g: Glyph = [0b1000_0000, 0, 0, 0, 0, 0, 0, 0];
        let plain = coverage(&g, 3, false);
        assert_eq!(plain.len(), 24 * 24);
        // The top-left pixel is a 3x3 block.
        for y in 0..3 {
            assert_eq!(&plain[y * 24..y * 24 + 4], &[255, 255, 255, 0]);
        }
        assert_eq!(plain[3 * 24], 0);
        let glow = coverage(&g, 3, true);
        assert_eq!(&glow[..5], &[255, 255, 255, BLEED, 0]);
        // Scale 1 has no room for a bleed.
        assert_eq!(coverage(&g, 1, true)[..2], [255, 0]);
    }
}
