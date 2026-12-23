//! The letters of the machine name: two small bitmap fonts and the three
//! ways NIRUGREET draws them.
//!
//! * RETRO: a chunky 6 x 6 pixel font in the spirit of an 8-bit home
//!   computer (two pixel wide strokes), drawn with half blocks, so a name is
//!   three text rows tall.
//! * RUNES: a 5 pixel tall font drawn as solid blocks with a box-drawing
//!   shadow on the right and below (the "ANSI Shadow" look), six rows.
//! * TEXT: the same 5 pixel font as plain solid blocks, five rows.
//!
//! Every font has A to Z, 0 to 9 and the hyphen; lowercase letters are drawn
//! as capitals, and anything else (a dot, an underscore) as a space. Pure
//! ASCII variants exist for the Linux console without Unicode.

/// One glyph: rows of `#` (set) and `.` (clear), all of the same width.
type Glyph = &'static [&'static str];

/// The 5 pixel tall font (RUNES and TEXT). Vertical strokes are two pixels
/// wide, as in the ANSI Shadow figlet font this is modelled on.
fn block_glyph(c: char) -> Glyph {
    match c {
        'A' => &[".#####.", "##...##", "#######", "##...##", "##...##"],
        'B' => &["######.", "##...##", "######.", "##...##", "######."],
        'C' => &[".######", "##.....", "##.....", "##.....", ".######"],
        'D' => &["######.", "##...##", "##...##", "##...##", "######."],
        'E' => &["#######", "##.....", "#####..", "##.....", "#######"],
        'F' => &["#######", "##.....", "#####..", "##.....", "##....."],
        'G' => &[".######.", "##......", "##...###", "##....##", ".######."],
        'H' => &["##...##", "##...##", "#######", "##...##", "##...##"],
        'I' => &["##", "##", "##", "##", "##"],
        'J' => &[".....##", ".....##", ".....##", "##...##", ".#####."],
        'K' => &["##...##", "##..##.", "#####..", "##..##.", "##...##"],
        'L' => &["##.....", "##.....", "##.....", "##.....", "#######"],
        'M' => &[
            "###....###",
            "####..####",
            "##.####.##",
            "##..##..##",
            "##......##",
        ],
        'N' => &[
            "###....##",
            "####...##",
            "##.##..##",
            "##..##.##",
            "##...####",
        ],
        'O' => &[".######.", "##....##", "##....##", "##....##", ".######."],
        'P' => &["######.", "##...##", "######.", "##.....", "##....."],
        'Q' => &[".######.", "##....##", "##....##", "##..####", ".#######"],
        'R' => &["######.", "##...##", "######.", "##...##", "##...##"],
        'S' => &["#######", "##.....", "#######", ".....##", "#######"],
        'T' => &["########", "...##...", "...##...", "...##...", "...##..."],
        'U' => &["##....##", "##....##", "##....##", "##....##", ".######."],
        'V' => &["##....##", "##....##", "##....##", ".##..##.", "..####.."],
        'W' => &[
            "##.....##",
            "##.....##",
            "##..#..##",
            "##.###.##",
            ".###.###.",
        ],
        'X' => &["##...##", ".##.##.", "..###..", ".##.##.", "##...##"],
        'Y' => &["##....##", ".##..##.", "..####..", "...##...", "...##..."],
        'Z' => &["#######", "...###.", "..###..", ".###...", "#######"],
        '0' => &[".######.", "##..####", "##.##.##", "####..##", ".######."],
        '1' => &[".##", "###", ".##", ".##", ".##"],
        '2' => &["######.", ".....##", ".#####.", "##.....", "#######"],
        '3' => &["######.", ".....##", ".#####.", ".....##", "######."],
        '4' => &["##...##", "##...##", "#######", ".....##", ".....##"],
        '5' => &["#######", "##.....", "#######", ".....##", "#######"],
        '6' => &[".######.", "##......", "#######.", "##....##", ".######."],
        '7' => &["#######", ".....##", "....##.", "...##..", "...##.."],
        '8' => &[".#####.", "##...##", ".#####.", "##...##", ".#####."],
        '9' => &[".#####.", "##...##", ".######", ".....##", ".#####."],
        '-' => &[".....", ".....", "#####", ".....", "....."],
        _ => &["...", "...", "...", "...", "..."],
    }
}

/// The 6 pixel tall chunky font (RETRO).
fn retro_glyph(c: char) -> Glyph {
    match c {
        'A' => &["..##..", ".####.", "##..##", "######", "##..##", "##..##"],
        'B' => &["#####.", "##..##", "#####.", "##..##", "##..##", "#####."],
        'C' => &[".####.", "##..##", "##....", "##....", "##..##", ".####."],
        'D' => &["####..", "##.##.", "##..##", "##..##", "##.##.", "####.."],
        'E' => &["######", "##....", "####..", "##....", "##....", "######"],
        'F' => &["######", "##....", "####..", "##....", "##....", "##...."],
        'G' => &[".####.", "##....", "##.###", "##..##", "##..##", ".####."],
        'H' => &["##..##", "##..##", "######", "##..##", "##..##", "##..##"],
        'I' => &["####", ".##.", ".##.", ".##.", ".##.", "####"],
        'J' => &["..####", "...##.", "...##.", "...##.", "##.##.", ".###.."],
        'K' => &["##..##", "##.##.", "####..", "####..", "##.##.", "##..##"],
        'L' => &["##....", "##....", "##....", "##....", "##....", "######"],
        'M' => &[
            "##...##", "###.###", "#######", "##.#.##", "##...##", "##...##",
        ],
        'N' => &["##..##", "###.##", "######", "##.###", "##..##", "##..##"],
        'O' => &[".####.", "##..##", "##..##", "##..##", "##..##", ".####."],
        'P' => &["#####.", "##..##", "##..##", "#####.", "##....", "##...."],
        'Q' => &[".####.", "##..##", "##..##", "##..##", ".####.", "...###"],
        'R' => &["#####.", "##..##", "##..##", "#####.", "##.##.", "##..##"],
        'S' => &[".####.", "##....", ".####.", "....##", "##..##", ".####."],
        'T' => &["######", "..##..", "..##..", "..##..", "..##..", "..##.."],
        'U' => &["##..##", "##..##", "##..##", "##..##", "##..##", ".####."],
        'V' => &["##..##", "##..##", "##..##", "##..##", ".####.", "..##.."],
        'W' => &[
            "##...##", "##...##", "##.#.##", "#######", "###.###", "##...##",
        ],
        'X' => &["##..##", "##..##", ".####.", ".####.", "##..##", "##..##"],
        'Y' => &["##..##", "##..##", ".####.", "..##..", "..##..", "..##.."],
        'Z' => &["######", "....##", "...##.", "..##..", ".##...", "######"],
        '0' => &[".####.", "##..##", "##.###", "###.##", "##..##", ".####."],
        '1' => &["..##..", ".###..", "..##..", "..##..", "..##..", ".####."],
        '2' => &[".####.", "##..##", "...##.", "..##..", ".##...", "######"],
        '3' => &[".####.", "##..##", "...##.", "....##", "##..##", ".####."],
        '4' => &["...##.", "..###.", ".####.", "##.##.", "######", "...##."],
        '5' => &["######", "##....", "#####.", "....##", "##..##", ".####."],
        '6' => &[".####.", "##....", "#####.", "##..##", "##..##", ".####."],
        '7' => &["######", "....##", "...##.", "..##..", "..##..", "..##.."],
        '8' => &[".####.", "##..##", ".####.", "##..##", "##..##", ".####."],
        '9' => &[".####.", "##..##", "##..##", ".#####", "....##", ".####."],
        '-' => &["....", "....", "####", "....", "....", "...."],
        _ => &["...", "...", "...", "...", "...", "..."],
    }
}

/// The characters a name is drawn with: capitals, digits and the hyphen.
pub fn normalize(name: &str) -> Vec<char> {
    name.chars()
        .map(|c| c.to_ascii_uppercase())
        .map(|c| {
            if c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-' {
                c
            } else {
                ' '
            }
        })
        .collect()
}

/// A name laid out as a bitmap: rows of pixels, glyphs `gap` pixels apart.
fn bitmap(name: &str, glyph: fn(char) -> Glyph, height: usize, gap: usize) -> Vec<Vec<bool>> {
    let mut rows = vec![Vec::new(); height];
    for (i, c) in normalize(name).into_iter().enumerate() {
        let g = glyph(c);
        for (r, row) in rows.iter_mut().enumerate() {
            if i > 0 {
                row.extend(std::iter::repeat_n(false, gap));
            }
            row.extend(g[r].bytes().map(|b| b == b'#'));
        }
    }
    rows
}

/// RETRO: three rows of half blocks (or six rows of `#` in ASCII).
pub fn retro(name: &str, unicode: bool) -> Vec<String> {
    let px = bitmap(name, retro_glyph, 6, 1);
    if !unicode {
        return px
            .iter()
            .map(|r| r.iter().map(|&p| if p { '#' } else { ' ' }).collect())
            .collect();
    }
    (0..3)
        .map(|pair| {
            let (top, bottom) = (&px[pair * 2], &px[pair * 2 + 1]);
            top.iter()
                .zip(bottom)
                .map(|(&t, &b)| match (t, b) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                })
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

/// TEXT: five rows of solid blocks (`#` in ASCII).
pub fn text(name: &str, unicode: bool) -> Vec<String> {
    let full = if unicode { '█' } else { '#' };
    bitmap(name, block_glyph, 5, 1)
        .iter()
        .map(|r| {
            r.iter()
                .map(|&p| if p { full } else { ' ' })
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

/// RUNES: the 5 pixel font with a shadow drawn in the free cells to the
/// right of and below each stroke, six rows. In ASCII the shadow is drawn
/// with `+`, `-` and `|`.
pub fn shadow(name: &str, unicode: bool) -> Vec<String> {
    let px = bitmap(name, block_glyph, 5, 1);
    let w = px.iter().map(Vec::len).max().unwrap_or(0) + 1;
    let at = |r: isize, c: isize| -> bool {
        r >= 0
            && c >= 0
            && px
                .get(r as usize)
                .and_then(|row| row.get(c as usize))
                .copied()
                .unwrap_or(false)
    };
    let mut out = Vec::new();
    for r in 0..6isize {
        let mut line = String::new();
        for c in 0..w as isize {
            let ch = if at(r, c) {
                if unicode {
                    '█'
                } else {
                    '#'
                }
            } else {
                // Which strokes touch this free cell: the one to the left
                // (its right edge), above (its bottom edge), above-left.
                let (l, u, ul) = (at(r, c - 1), at(r - 1, c), at(r - 1, c - 1));
                let box_char = match (l, u, ul) {
                    (true, true, _) => '╔',
                    (true, false, false) => '╗',
                    (true, false, true) => '║',
                    (false, true, false) => '╚',
                    (false, true, true) => '═',
                    (false, false, true) => '╝',
                    (false, false, false) => ' ',
                };
                if unicode {
                    box_char
                } else {
                    match box_char {
                        '╔' | '╗' | '╚' | '╝' => '+',
                        '═' => '-',
                        '║' => '|',
                        _ => ' ',
                    }
                }
            };
            line.push(ch);
        }
        out.push(line.trim_end().to_string());
    }
    out
}

/// The width in columns of a drawn name (the widest row).
pub fn width(rows: &[String]) -> usize {
    rows.iter().map(|r| r.chars().count()).max().unwrap_or(0)
}

/// A name in Elder Futhark: one rune per sound, `th` as ᚦ and `ng` as ᛜ;
/// digits and other characters stay as they are, a hyphen becomes ᛫.
pub fn runes(name: &str) -> String {
    let lower: Vec<char> = name.to_lowercase().chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < lower.len() {
        let next = lower.get(i + 1).copied();
        match (lower[i], next) {
            ('t', Some('h')) => {
                out.push('ᚦ');
                i += 2;
                continue;
            }
            ('n', Some('g')) => {
                out.push('ᛜ');
                i += 2;
                continue;
            }
            _ => {}
        }
        let r = match lower[i] {
            'a' => "ᚨ",
            'b' => "ᛒ",
            'c' | 'k' | 'q' => "ᚲ",
            'd' => "ᛞ",
            'e' => "ᛖ",
            'f' => "ᚠ",
            'g' => "ᚷ",
            'h' => "ᚺ",
            'i' | 'y' => "ᛁ",
            'j' => "ᛃ",
            'l' => "ᛚ",
            'm' => "ᛗ",
            'n' => "ᚾ",
            'o' => "ᛟ",
            'p' => "ᛈ",
            'r' => "ᚱ",
            's' => "ᛊ",
            't' => "ᛏ",
            'u' => "ᚢ",
            'v' | 'w' => "ᚹ",
            'x' => "ᚲᛊ",
            'z' => "ᛉ",
            '-' | '_' | '.' => "᛫",
            'å' => "ᚨ",
            'ä' => "ᛖ",
            'ö' => "ᛟ",
            _ => "",
        };
        if r.is_empty() {
            out.push(lower[i]);
        } else {
            out.push_str(r);
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-";

    #[test]
    fn every_glyph_is_rectangular_and_set() {
        for c in ALL.chars() {
            for (name, g, h) in [("block", block_glyph(c), 5), ("retro", retro_glyph(c), 6)] {
                assert_eq!(g.len(), h, "{name} {c}: rows");
                let w = g[0].len();
                assert!(w >= 2, "{name} {c}: width");
                for row in g {
                    assert_eq!(row.len(), w, "{name} {c}: ragged row {row}");
                    assert!(row.bytes().all(|b| b == b'#' || b == b'.'));
                }
                assert!(g.iter().any(|r| r.contains('#')), "{name} {c}: empty glyph");
            }
        }
    }

    #[test]
    fn every_glyph_differs_from_the_others() {
        for (name, f) in [
            ("block", block_glyph as fn(char) -> Glyph),
            ("retro", retro_glyph),
        ] {
            let mut seen: Vec<(char, Glyph)> = Vec::new();
            for c in ALL.chars() {
                let g = f(c);
                // S and 5 share a shape in the ANSI Shadow font.
                if let Some((o, _)) = seen
                    .iter()
                    .find(|(o, h)| *h == g && !matches!((*o, c), ('S', '5')))
                {
                    panic!("{name}: {c} looks like {o}");
                }
                seen.push((c, g));
            }
        }
    }

    #[test]
    fn retro_is_three_rows_of_half_blocks() {
        for c in ALL.chars() {
            let rows = retro(&c.to_string(), true);
            assert_eq!(rows.len(), 3, "{c}");
            assert!(rows.iter().all(|r| r.chars().all(|ch| " ▀▄█".contains(ch))));
            assert!(rows.iter().any(|r| !r.trim().is_empty()), "{c}");
            let ascii = retro(&c.to_string(), false);
            assert_eq!(ascii.len(), 6);
            assert!(ascii.iter().all(|r| r.is_ascii()));
        }
    }

    #[test]
    fn shadow_matches_the_ansi_shadow_look() {
        let a = shadow("A", true);
        assert_eq!(
            a,
            vec![
                " █████╗",
                "██╔══██╗",
                "███████║",
                "██╔══██║",
                "██║  ██║",
                "╚═╝  ╚═╝",
            ]
        );
        let n = shadow("NI", true);
        assert_eq!(n[0], "███╗   ██╗██╗");
        assert_eq!(n[5], "╚═╝  ╚═══╝╚═╝");
        for c in ALL.chars() {
            let rows = shadow(&c.to_string(), false);
            assert_eq!(rows.len(), 6);
            assert!(rows.iter().all(|r| r.is_ascii()), "{c}");
            let rows = text(&c.to_string(), true);
            assert_eq!(rows.len(), 5);
        }
    }

    #[test]
    fn names_are_capitals_digits_and_hyphens() {
        assert_eq!(
            normalize("void-3.lan"),
            "VOID-3 LAN".chars().collect::<Vec<_>>()
        );
        assert_eq!(width(&retro("othala", true)), 6 * 6 + 5);
    }

    #[test]
    fn rune_names() {
        assert_eq!(runes("othala"), "ᛟᚦᚨᛚᚨ");
        assert_eq!(runes("nifelheim"), "ᚾᛁᚠᛖᛚᚺᛖᛁᛗ");
        assert_eq!(runes("void3"), "ᚹᛟᛁᛞ3");
        assert_eq!(runes("niruxwork"), "ᚾᛁᚱᚢᚲᛊᚹᛟᚱᚲ");
        assert_eq!(runes("king"), "ᚲᛁᛜ");
    }
}
