//! RETROMODE profiles: everything that makes one machine, as data. The
//! built-in `c64` is `profiles/c64.toml`; a file of the same name in
//! `~/.config/niruterm/retromode/` replaces it, and a new file there is a
//! new profile (`nirux retromode NAME`).
use std::path::PathBuf;

/// A machine RETROMODE can be.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    /// The window title.
    pub title: String,
    /// The 16 colours the colour numbers name.
    pub palette: [u32; 16],
    /// The colour numbers at start (and after RETRO RESET).
    pub colors: Colors,
    /// The terminal's 16 colours as colour numbers.
    pub ansi: [u8; 16],
    /// Other colours take the nearest of the 16.
    pub quantize: bool,
    /// The built-in character set (`glyphs::SETS`).
    pub font: String,
    /// The border on every side, as a share of the screen height.
    pub border_size: f32,
    /// Rows: at least, ideally, at most.
    pub rows: (i32, i32, i32),
    pub cursor_blink_ms: u64,
    /// The start screen, with {ram} {free} {up} {user} {nirux}.
    pub boot: Vec<String>,
    /// What stands above the cursor when a command has finished.
    pub ready: String,
    /// The built-in commands this machine knows.
    pub commands: Vec<String>,
    pub poke_border: u32,
    pub poke_background: u32,
    pub poke_text: u32,
    pub cold_start: u32,
    pub disk_id: String,
    pub block_bytes: u64,
}

/// Border, background and text as colour numbers (0 to 15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub border: u8,
    pub background: u8,
    pub text: u8,
}

/// The profiles that come with NIRUTERM.
pub const BUILTIN: &[(&str, &str)] = &[("c64", include_str!("profiles/c64.toml"))];

/// The commands a profile may name.
pub const COMMANDS: &[&str] = &[
    "music", "load", "list", "run", "poke", "retro", "sys", "help", "exit",
];

/// A profile name is lower case letters, digits, `-` and `_`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// `~/.config/niruterm/retromode/`.
pub fn user_dir() -> PathBuf {
    crate::palette::config_home().join("niruterm/retromode")
}

/// Every profile: the built-in ones and the user's, sorted.
pub fn names() -> Vec<String> {
    let mut out: Vec<String> = BUILTIN.iter().map(|(n, _)| n.to_string()).collect();
    if let Ok(dir) = std::fs::read_dir(user_dir()) {
        for e in dir.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "toml") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    if valid_name(stem) && !out.iter().any(|n| n == stem) {
                        out.push(stem.to_string());
                    }
                }
            }
        }
    }
    out.sort();
    out
}

/// The profile by name: the user's file first, then the built-in one.
pub fn load(name: &str) -> Result<Profile, String> {
    if !valid_name(name) {
        return Err(format!("{name:?} is not a profile name"));
    }
    let file = user_dir().join(format!("{name}.toml"));
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(_) => BUILTIN
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| t.to_string())
            .ok_or_else(|| {
                format!(
                    "no RETROMODE profile {name:?} (there are: {})",
                    names().join(", ")
                )
            })?,
    };
    let mut p = parse(&text).map_err(|e| format!("profile {name}: {e}"))?;
    p.name = name.to_string();
    Ok(p)
}

fn hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok())?
}

/// Reads a profile file. Every key is needed except where a default is
/// obvious, so a mistake shows at once instead of as a strange screen.
pub fn parse(text: &str) -> Result<Profile, String> {
    let v: toml::Value = text.parse().map_err(|e| format!("{e}"))?;
    let str_of = |k: &str| -> Result<String, String> {
        v.get(k)
            .and_then(|x| x.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("{k} must be text"))
    };
    let int_of = |k: &str, max: i64| -> Result<i64, String> {
        v.get(k)
            .and_then(|x| x.as_integer())
            .filter(|n| (0..=max).contains(n))
            .ok_or_else(|| format!("{k} must be a number from 0 to {max}"))
    };
    let list_of = |k: &str| -> Result<Vec<toml::Value>, String> {
        v.get(k)
            .and_then(|x| x.as_array())
            .cloned()
            .ok_or_else(|| format!("{k} must be a list"))
    };
    let mut palette = [0u32; 16];
    let colours = list_of("palette")?;
    if colours.len() != 16 {
        return Err("palette must have 16 colours".into());
    }
    for (i, c) in colours.iter().enumerate() {
        palette[i] = c
            .as_str()
            .and_then(hex)
            .ok_or("palette colours are written #rrggbb")?;
    }
    let mut ansi = [0u8; 16];
    let numbers = list_of("ansi")?;
    if numbers.len() != 16 {
        return Err("ansi must have 16 colour numbers".into());
    }
    for (i, n) in numbers.iter().enumerate() {
        ansi[i] = n
            .as_integer()
            .filter(|n| (0..16).contains(n))
            .ok_or("ansi holds colour numbers 0 to 15")? as u8;
    }
    let colors = Colors {
        border: int_of("border", 15)? as u8,
        background: int_of("background", 15)? as u8,
        text: int_of("text", 15)? as u8,
    };
    let font = str_of("font")?;
    if !super::glyphs::SETS.contains(&font.as_str()) {
        return Err(format!(
            "font must be one of {}",
            super::glyphs::SETS.join(", ")
        ));
    }
    let rows = list_of("rows")?;
    let row = |i: usize| -> Result<i32, String> {
        rows.get(i)
            .and_then(|x| x.as_integer())
            .filter(|n| (4..=200).contains(n))
            .map(|n| n as i32)
            .ok_or_else(|| "rows is [least, ideal, most], each 4 to 200".to_string())
    };
    let rows = (row(0)?, row(1)?, row(2)?);
    if !(rows.0 <= rows.1 && rows.1 <= rows.2) {
        return Err("rows must be in order: least, ideal, most".into());
    }
    let border_size = v
        .get("border_size")
        .and_then(|x| x.as_float())
        .filter(|f| (0.0..=0.3).contains(f))
        .ok_or("border_size must be 0.0 to 0.3")? as f32;
    let strings = |k: &str| -> Result<Vec<String>, String> {
        list_of(k)?
            .iter()
            .map(|x| x.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| format!("{k} must be a list of text"))
    };
    let commands: Vec<String> = strings("commands")?
        .into_iter()
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if let Some(bad) = commands.iter().find(|c| !COMMANDS.contains(&c.as_str())) {
        return Err(format!(
            "unknown command {bad:?} (known: {})",
            COMMANDS.join(", ")
        ));
    }
    Ok(Profile {
        name: v
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        title: str_of("title")?,
        palette,
        colors,
        ansi,
        quantize: v.get("quantize").and_then(|x| x.as_bool()).unwrap_or(true),
        font,
        border_size,
        rows,
        cursor_blink_ms: int_of("cursor_blink_ms", 5000)?.max(100) as u64,
        boot: strings("boot")?,
        ready: str_of("ready")?,
        commands,
        poke_border: int_of("poke_border", 65535)? as u32,
        poke_background: int_of("poke_background", 65535)? as u32,
        poke_text: int_of("poke_text", 65535)? as u32,
        cold_start: int_of("cold_start", 65535)? as u32,
        disk_id: str_of("disk_id")?,
        block_bytes: int_of("block_bytes", 1 << 20)?.max(1) as u64,
    })
}

impl Profile {
    /// The RGB of a colour number.
    pub fn rgb(&self, n: u8) -> u32 {
        self.palette[(n & 15) as usize]
    }

    /// The colour number nearest to an RGB colour (by weighted distance).
    pub fn nearest(&self, rgb: u32) -> u8 {
        let part = |c: u32, s: u32| ((c >> s) & 0xff) as i64;
        let mut best = (i64::MAX, 0u8);
        for (i, &p) in self.palette.iter().enumerate() {
            let (dr, dg, db) = (
                part(rgb, 16) - part(p, 16),
                part(rgb, 8) - part(p, 8),
                part(rgb, 0) - part(p, 0),
            );
            let d = 3 * dr * dr + 4 * dg * dg + 2 * db * db;
            if d < best.0 {
                best = (d, i as u8);
            }
        }
        best.1
    }

    pub fn knows(&self, command: &str) -> bool {
        self.commands.iter().any(|c| c == command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_c64_profile_reads() {
        let p = parse(BUILTIN[0].1).unwrap();
        assert_eq!(p.name, "c64");
        assert_eq!(p.title, "RETROMODE C64");
        assert_eq!(
            p.colors,
            Colors {
                border: 14,
                background: 6,
                text: 14
            }
        );
        assert_eq!(p.rgb(6), 0x352879);
        assert_eq!(p.rows, (25, 30, 35));
        assert_eq!(
            (p.poke_border, p.poke_background, p.poke_text),
            (53280, 53281, 646)
        );
        assert_eq!(p.cold_start, 64738);
        assert!(p.boot.iter().any(|l| l.contains("NIRUX RETROMODE C64")));
        // The original character set, not a copied one.
        assert_eq!(p.font, "nirupix8");
        for c in COMMANDS {
            assert!(p.knows(c), "{c}");
        }
    }

    #[test]
    fn mistakes_in_a_profile_are_named() {
        let good = BUILTIN[0].1;
        let bad = good.replace("\"#000000\", ", "");
        assert!(parse(&bad).unwrap_err().contains("16"));
        let bad = good.replace("border = 14", "border = 16");
        assert!(parse(&bad).unwrap_err().contains("border"));
        let bad = good.replace("\"help\"", "\"dance\"");
        assert!(parse(&bad).unwrap_err().contains("dance"));
        let bad = good.replace("nirupix8", "romfont");
        assert!(parse(&bad).unwrap_err().contains("font"));
        let bad = good.replace("[25, 30, 35]", "[35, 30, 25]");
        assert!(parse(&bad).unwrap_err().contains("order"));
        assert!(valid_name("c64") && valid_name("amber-80"));
        assert!(!valid_name("../x") && !valid_name("C64") && !valid_name(""));
    }

    #[test]
    fn colours_are_quantized_to_the_nearest_of_the_sixteen() {
        let p = parse(BUILTIN[0].1).unwrap();
        assert_eq!(p.nearest(0x000000), 0);
        assert_eq!(p.nearest(0xfefefe), 1);
        assert_eq!(p.nearest(0x352879), 6);
        assert_eq!(p.nearest(0x9ad285), 13);
    }
}
