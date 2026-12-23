//! NIRUGREET: the login banner and the terminal greeting of NIRUX.
//!
//! One renderer for three users: the login banner of a console or SSH login
//! (`nirugreet auto --login` from /etc/profile.d and fish's conf.d), the
//! greeting NIRUTERM draws into a new window itself, and `nirux banner`.
//!
//! Two sizes: FULL (the machine name in big letters, a row per subject,
//! then the warnings or "all well") and COMPACT (two lines). Three looks
//! for the name, chosen per machine: RETRO (the default: a chunky pixel
//! font, an 8-bit header with the real RAM and cores, raster bars and
//! READY.), RUNES (a shadowed block name and the name in Elder Futhark) and
//! TEXT (plain block letters).
//!
//! The settings of the machine are in /etc/nirux/greet.toml, which is never
//! synced between machines; the terminal greeting (compact, full or off) is
//! the user's, in ~/.config/niruterm/config.toml (`greeting`).
// Shared by NIRUTERM, which uses only the rendering, and nirugreet.
#![allow(dead_code)]
pub mod font;
pub mod info;

use info::{Info, Kind, Level, Warning};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Retro,
    Runes,
    Text,
}

impl Style {
    pub fn parse(s: &str) -> Option<Style> {
        match s.trim().to_ascii_lowercase().as_str() {
            "retro" => Some(Style::Retro),
            "runes" => Some(Style::Runes),
            "text" => Some(Style::Text),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Style::Retro => "retro",
            Style::Runes => "runes",
            Style::Text => "text",
        }
    }
    pub const ALL: [Style; 3] = [Style::Retro, Style::Runes, Style::Text];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Full,
    Compact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetroColors {
    /// The terminal's own ANSI colours: the NIRUX theme in NIRUTERM and kitty.
    Theme,
    /// Light blue on blue, as the home computer had it.
    Classic,
}

/// What a terminal window shows when it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Greeting {
    Compact,
    Full,
    Off,
}

impl Greeting {
    pub fn parse(s: &str) -> Option<Greeting> {
        match s.trim().to_ascii_lowercase().as_str() {
            "compact" | "on" | "true" => Some(Greeting::Compact),
            "full" => Some(Greeting::Full),
            "off" | "false" | "none" => Some(Greeting::Off),
            _ => None,
        }
    }
}

/// The settings of this machine (/etc/nirux/greet.toml).
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub style: Style,
    pub retro_colors: RetroColors,
    /// None: detected (Auto).
    pub kind: Option<Kind>,
    /// Empty: the machine type.
    pub tagline: String,
    pub login_banner: bool,
    pub warnings: bool,
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            style: Style::Retro,
            retro_colors: RetroColors::Theme,
            kind: None,
            tagline: String::new(),
            login_banner: true,
            warnings: true,
        }
    }
}

pub const MACHINE_FILE: &str = "/etc/nirux/greet.toml";

/// The machine settings file: `NIRUGREET_CONFIG` (tests), else
/// /etc/nirux/greet.toml.
pub fn machine_file() -> PathBuf {
    std::env::var_os("NIRUGREET_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(MACHINE_FILE))
}

pub fn load_machine(path: &Path) -> Machine {
    // Lossy: a tagline cut in the middle of a character by a shell tool
    // must not cost the other settings.
    std::fs::read(path)
        .map(|b| parse_machine(&String::from_utf8_lossy(&b)))
        .unwrap_or_default()
}

/// Unknown keys and bad values keep the defaults: a broken file never
/// stops a login.
pub fn parse_machine(s: &str) -> Machine {
    let mut m = Machine::default();
    let Ok(v) = s.parse::<toml::Table>() else {
        return m;
    };
    let get = |k: &str| v.get(k).or_else(|| v.get("greet").and_then(|g| g.get(k)));
    if let Some(x) = get("style").and_then(|x| x.as_str()).and_then(Style::parse) {
        m.style = x;
    }
    if let Some(x) = get("retro_colors").and_then(|x| x.as_str()) {
        m.retro_colors = match x {
            "classic" => RetroColors::Classic,
            _ => RetroColors::Theme,
        };
    }
    if let Some(x) = get("type").and_then(|x| x.as_str()) {
        m.kind = Kind::parse(x);
    }
    if let Some(x) = get("tagline").and_then(|x| x.as_str()) {
        m.tagline = clean(x, 60);
    }
    if let Some(x) = get("login_banner").and_then(|x| x.as_bool()) {
        m.login_banner = x;
    }
    if let Some(x) = get("warnings").and_then(|x| x.as_bool()) {
        m.warnings = x;
    }
    m
}

/// The user's terminal greeting from ~/.config/niruterm/config.toml.
pub fn user_greeting() -> Greeting {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| info::home().join(".config"));
    std::fs::read_to_string(dir.join("niruterm/config.toml"))
        .ok()
        .and_then(|s| s.parse::<toml::Table>().ok())
        .and_then(|t| {
            t.get("greeting")
                .and_then(|g| g.as_str())
                .and_then(Greeting::parse)
        })
        .unwrap_or(Greeting::Compact)
}

/// Text from a file or the network made safe to print: no control
/// characters (no escape sequences), at most `max` characters.
pub fn clean(s: &str, max: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

// ── Colours ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// One of the terminal's 256 colours; 0 to 15 are its theme colours.
    Idx(u8),
    Rgb(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    None,
    /// The 16 colours only (the Linux console).
    Basic,
    Ansi256,
    Truecolor,
}

/// What the terminal can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub cols: usize,
    pub unicode: bool,
    pub color: ColorMode,
}

impl Caps {
    /// From the environment and the terminal on stdout.
    pub fn detect() -> Caps {
        let term = std::env::var("TERM").unwrap_or_default();
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        let console = term == "linux" || term == "vt100" || term == "vt220";
        let locale = [env("LC_ALL"), env("LC_CTYPE"), env("LANG")]
            .into_iter()
            .find(|v| !v.is_empty())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let utf8 = locale.contains("utf-8") || locale.contains("utf8");
        let color = if no_color || term == "dumb" {
            ColorMode::None
        } else if console {
            ColorMode::Basic
        } else if matches!(env("COLORTERM").as_str(), "truecolor" | "24bit")
            || term.contains("kitty")
            || term.contains("direct")
            || env("TERM_PROGRAM") == "niruterm"
        {
            ColorMode::Truecolor
        } else if term.contains("256") {
            ColorMode::Ansi256
        } else {
            ColorMode::Basic
        };
        Caps {
            cols: terminal_columns().unwrap_or(80),
            // The Linux console's font has no runes or half blocks of its
            // own: pure ASCII there.
            unicode: utf8 && !console,
            color,
        }
    }
}

/// The width of the terminal on stdout (or stderr), else $COLUMNS.
pub fn terminal_columns() -> Option<usize> {
    for fd in [1, 2, 0] {
        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
        if unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) } == 0 && ws.ws_col > 0 {
            return Some(ws.ws_col as usize);
        }
    }
    std::env::var("COLUMNS").ok()?.parse().ok()
}

fn rgb_of(c: Color) -> (u8, u8, u8) {
    match c {
        Color::Rgb(v) => ((v >> 16) as u8, (v >> 8) as u8, v as u8),
        Color::Idx(n) if n < 16 => {
            let v = BASIC[n as usize];
            ((v >> 16) as u8, (v >> 8) as u8, v as u8)
        }
        Color::Idx(n) if n < 232 => {
            let n = n - 16;
            let l = |x: u8| if x == 0 { 0 } else { 55 + x * 40 };
            (l(n / 36), l(n / 6 % 6), l(n % 6))
        }
        Color::Idx(n) => {
            let g = 8 + (n - 232) * 10;
            (g, g, g)
        }
    }
}

/// xterm's 16 colours (the RGB of a theme index).
const BASIC: [u32; 16] = [
    0x000000, 0xcd0000, 0x00cd00, 0xcdcd00, 0x0000ee, 0xcd00cd, 0x00cdcd, 0xe5e5e5, 0x7f7f7f,
    0xff0000, 0x00ff00, 0xffff00, 0x5c5cff, 0xff00ff, 0x00ffff, 0xffffff,
];

fn nearest_basic(c: Color) -> u8 {
    let (r, g, b) = rgb_of(c);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    if max - min > 48 {
        // A clear colour keeps its hue: red, yellow, green, cyan, blue or
        // magenta, bright when it is light.
        let (rf, gf, bf) = (r as f32, g as f32, b as f32);
        let d = (max - min) as f32;
        let h = if max == r {
            60.0 * ((gf - bf) / d).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((bf - rf) / d + 2.0)
        } else {
            60.0 * ((rf - gf) / d + 4.0)
        };
        // Hue sectors in the order of the ANSI colours 1 to 6.
        let hues = [
            (1u8, 0.0f32),
            (3, 60.0),
            (2, 120.0),
            (6, 180.0),
            (4, 240.0),
            (5, 300.0),
        ];
        let dist = |a: f32| {
            let x = (h - a).abs() % 360.0;
            x.min(360.0 - x)
        };
        let (n, _) = hues
            .iter()
            .min_by(|a, b| dist(a.1).total_cmp(&dist(b.1)))
            .copied()
            .unwrap_or((7, 0.0));
        return if max > 200 { n + 8 } else { n };
    }
    let l = (r as u32 + g as u32 + b as u32) / 3;
    match l {
        0..=40 => 0,
        41..=150 => 8,
        151..=220 => 7,
        _ => 15,
    }
}

fn cube(c: Color) -> u8 {
    let (r, g, b) = rgb_of(c);
    let q = |v: u8| {
        if v < 48 {
            0
        } else if v < 115 {
            1
        } else {
            (v - 35) / 40
        }
    };
    16 + 36 * q(r) + 6 * q(g) + q(b)
}

/// The SGR parameters for a colour: `base` 30 (foreground) or 40.
fn sgr(c: Color, base: u8, mode: ColorMode) -> String {
    let idx16 = |n: u8| {
        if n < 8 {
            format!("{}", base + n)
        } else {
            format!("{}", base + 60 + n - 8)
        }
    };
    match (mode, c) {
        (ColorMode::None, _) => String::new(),
        (_, Color::Idx(n)) if n < 16 => idx16(n),
        (ColorMode::Basic, c) => idx16(nearest_basic(c)),
        (_, Color::Idx(n)) => format!("{};5;{n}", base + 8),
        (ColorMode::Ansi256, c) => format!("{};5;{}", base + 8, cube(c)),
        (ColorMode::Truecolor, Color::Rgb(v)) => {
            format!("{};2;{};{};{}", base + 8, v >> 16, v >> 8 & 255, v & 255)
        }
    }
}

/// One line of output and its width in columns.
#[derive(Default)]
pub struct Line {
    pub text: String,
    pub width: usize,
}

/// The colours of one look.
#[derive(Clone)]
struct Look {
    logo: Vec<Color>,
    title: Option<Color>,
    text: Option<Color>,
    label: Option<Color>,
    dim: Option<Color>,
    good: Option<Color>,
    warn: Option<Color>,
    bad: Option<Color>,
    accent: Option<Color>,
    /// Two raster bars: (upper half, lower half) colours.
    bars: [(Color, Color); 2],
    /// A background for the whole block (RETRO classic).
    bg: Option<Color>,
    /// The text on the accent colour (the RETRO name tab); None draws it
    /// in reverse video, the terminal's background on the accent, which
    /// reads in dark and light themes alike.
    on_accent: Option<Color>,
}

fn look(style: Style, colors: RetroColors) -> Look {
    use Color::{Idx, Rgb};
    match (style, colors) {
        (Style::Retro, RetroColors::Theme) => Look {
            logo: vec![Idx(14), Idx(12), Idx(4)],
            title: Some(Idx(14)),
            text: None,
            label: Some(Idx(6)),
            dim: Some(Idx(8)),
            good: Some(Idx(2)),
            warn: Some(Idx(3)),
            bad: Some(Idx(1)),
            accent: Some(Idx(14)),
            bars: [(Idx(1), Idx(3)), (Idx(6), Idx(4))],
            bg: None,
            on_accent: None,
        },
        (Style::Retro, RetroColors::Classic) => {
            let light_blue = Rgb(0x6c5eb5);
            Look {
                logo: vec![light_blue; 3],
                title: Some(light_blue),
                text: Some(Rgb(0xffffff)),
                label: Some(light_blue),
                dim: Some(light_blue),
                good: Some(Rgb(0x9ad284)),
                warn: Some(Rgb(0xb8c76f)),
                bad: Some(Rgb(0x9a6759)),
                accent: Some(light_blue),
                bars: [(Rgb(0x68372b), Rgb(0x6f4f25)), (Rgb(0x70a4b2), light_blue)],
                bg: Some(Rgb(0x352879)),
                on_accent: Some(Rgb(0x352879)),
            }
        }
        (Style::Runes, _) => Look {
            // Ice from light to deep, in the theme's own cyans and blues.
            logo: vec![Idx(14), Idx(14), Idx(6), Idx(6), Idx(12), Idx(4)],
            title: Some(Idx(14)),
            text: None,
            label: Some(Idx(8)),
            dim: Some(Idx(8)),
            good: Some(Idx(2)),
            warn: Some(Idx(3)),
            bad: Some(Idx(1)),
            accent: Some(Idx(6)),
            bars: [(Idx(6), Idx(4)), (Idx(6), Idx(4))],
            bg: None,
            on_accent: None,
        },
        (Style::Text, _) => Look {
            logo: vec![Idx(12)],
            title: None,
            text: None,
            label: Some(Idx(8)),
            dim: Some(Idx(8)),
            good: Some(Idx(2)),
            warn: Some(Idx(3)),
            bad: Some(Idx(1)),
            accent: Some(Idx(12)),
            bars: [(Idx(12), Idx(4)), (Idx(12), Idx(4))],
            bg: None,
            on_accent: None,
        },
    }
}

/// Writes coloured spans into lines.
struct Painter {
    caps: Caps,
    bg: Option<Color>,
    /// Lines are cut at this width.
    max: usize,
}

impl Painter {
    fn span(&self, line: &mut Line, fg: Option<Color>, bg: Option<Color>, bold: bool, text: &str) {
        let room = self.max.saturating_sub(line.width);
        if room == 0 || text.is_empty() {
            return;
        }
        let mut t: String = if self.caps.unicode {
            text.to_string()
        } else {
            text.chars().filter_map(ascii_char).collect()
        };
        let n = t.chars().count();
        if n > room {
            let ell = if self.caps.unicode { "…" } else { "." };
            t = t.chars().take(room.saturating_sub(1)).collect::<String>() + ell;
        }
        let w = t.chars().count();
        let bg = bg.or(self.bg);
        let mut codes: Vec<String> = Vec::new();
        if self.caps.color != ColorMode::None {
            if bold {
                codes.push("1".into());
            }
            if let Some(c) = fg {
                codes.push(sgr(c, 30, self.caps.color));
            }
            if let Some(c) = bg {
                codes.push(sgr(c, 40, self.caps.color));
            }
        }
        codes.retain(|c| !c.is_empty());
        if codes.is_empty() {
            line.text.push_str(&t);
        } else {
            line.text
                .push_str(&format!("\x1b[{}m{t}\x1b[0m", codes.join(";")));
        }
        line.width += w;
    }

    /// Text on the accent colour: `on` over it, or in reverse video.
    fn tab(&self, line: &mut Line, accent: Option<Color>, on: Option<Color>, text: &str) {
        match (on, accent) {
            (Some(on), _) => self.span(line, Some(on), accent, true, text),
            (None, Some(a)) if self.caps.color != ColorMode::None => {
                let w = text
                    .chars()
                    .count()
                    .min(self.max.saturating_sub(line.width));
                let t: String = text.chars().take(w).collect();
                line.text.push_str(&format!(
                    "\x1b[1;7;{}m{t}\x1b[0m",
                    sgr(a, 30, self.caps.color)
                ));
                line.width += w;
            }
            _ => self.span(line, accent, None, true, text),
        }
    }

    fn plain(&self, line: &mut Line, fg: Option<Color>, text: &str) {
        self.span(line, fg, None, false, text);
    }

    /// Pads a line with the block background to `width`.
    fn pad(&self, line: &mut Line, width: usize) {
        if self.bg.is_some() && line.width < width {
            let n = width - line.width;
            self.span(line, None, None, false, &" ".repeat(n));
        }
    }
}

/// The ASCII stand-in of a character (None drops it).
fn ascii_char(c: char) -> Option<char> {
    if c.is_ascii() {
        return Some(c);
    }
    Some(match c {
        '█' => '#',
        '▀' => '"',
        '▄' => '_',
        '═' => '-',
        '║' => '|',
        '╗' | '╔' | '╝' | '╚' => '+',
        '●' => '*',
        '·' => '-',
        '…' => '.',
        '▌' => '[',
        '▐' => ']',
        '°' => return None,
        'å' | 'ä' => 'a',
        'ö' => 'o',
        'Å' | 'Ä' => 'A',
        'Ö' => 'O',
        c if ('\u{16a0}'..='\u{16ff}').contains(&c) => return None,
        _ => '?',
    })
}

// ── The greeting ────────────────────────────────────────────────────────

/// Everything one greeting needs.
pub struct Request<'a> {
    pub info: &'a Info,
    pub machine: &'a Machine,
    pub style: Style,
    pub size: Size,
    pub caps: Caps,
}

/// Below this width the full banner becomes the compact one.
pub const FULL_MIN_COLS: usize = 70;

/// The greeting as lines (no line ends; the caller adds `\n` or `\r\n`).
pub fn render(r: &Request) -> Vec<String> {
    let kind = r.machine.kind.or(r.info.kind).unwrap_or(Kind::Workstation);
    let mut size = r.size;
    if size == Size::Full && r.caps.cols < FULL_MIN_COLS {
        size = Size::Compact;
    }
    let lk = look(r.style, r.machine.retro_colors);
    let p = Painter {
        caps: r.caps,
        bg: if r.style == Style::Retro { lk.bg } else { None },
        max: r.caps.cols.max(20),
    };
    let ctx = Ctx {
        r,
        kind,
        lk: &lk,
        p: &p,
    };
    let lines = match (size, r.style) {
        (Size::Compact, _) => ctx.compact(),
        (Size::Full, Style::Retro) => ctx.full_retro(),
        (Size::Full, Style::Runes) => ctx.full_runes(),
        (Size::Full, Style::Text) => ctx.full_text(),
    };
    lines.into_iter().map(|l| l.text).collect()
}

struct Ctx<'a> {
    r: &'a Request<'a>,
    kind: Kind,
    lk: &'a Look,
    p: &'a Painter,
}

#[derive(Clone, Copy)]
enum Role {
    Text,
    Dim,
    Warn,
    Bad,
}

type Spans = Vec<(Role, String)>;

impl Ctx<'_> {
    fn color(&self, role: Role) -> Option<Color> {
        match role {
            Role::Text => self.lk.text,
            Role::Dim => self.lk.dim,
            Role::Warn => self.lk.warn,
            Role::Bad => self.lk.bad,
        }
    }

    fn info(&self) -> &Info {
        self.r.info
    }

    /// The tagline: the owner's, else the machine type.
    fn tagline(&self) -> String {
        if self.r.machine.tagline.is_empty() {
            self.kind.name().to_string()
        } else {
            self.r.machine.tagline.clone()
        }
    }

    fn warnings(&self) -> Option<&[Warning]> {
        self.r.machine.warnings.then_some(&self.info().warnings[..])
    }

    fn temp_role(&self) -> Role {
        match self.info().temp {
            Some(t) if t >= 90.0 => Role::Bad,
            Some(t) if t >= 78.0 => Role::Warn,
            _ => Role::Text,
        }
    }

    fn degrees(&self, t: f32) -> String {
        format!("{:.0}°C", t)
    }

    /// The subject rows of the full banner.
    fn rows(&self) -> Vec<(&'static str, Spans)> {
        let i = self.info();
        let t = |s: String| (Role::Text, s);
        let d = |s: &str| (Role::Dim, s.to_string());
        let mut rows: Vec<(&'static str, Spans)> = Vec::new();
        rows.push((
            "system",
            vec![t(i.os.clone()), d("  kernel "), t(i.kernel.clone())],
        ));
        rows.push((
            "uptime",
            vec![
                t(info::uptime(i.uptime)),
                d("  load "),
                t(format!(
                    "{:.2} {:.2} {:.2}",
                    i.load[0], i.load[1], i.load[2]
                )),
                d(&format!(" ({} cores)", i.cores)),
            ],
        ));
        if i.temp.is_some() || i.fan.is_some() {
            let mut s = Vec::new();
            if let Some(c) = i.temp {
                s.push((self.temp_role(), self.degrees(c)));
            }
            if let Some(f) = i.fan {
                s.push(d(if s.is_empty() { "fan " } else { "  fan " }));
                s.push(t(format!("{f} rpm")));
            }
            rows.push(("heat", s));
        }
        if let Some(pct) = (i.mem_used * 100).checked_div(i.mem_total) {
            let g = |b: u64| b as f64 / 1_073_741_824.0;
            rows.push((
                "memory",
                vec![t(format!(
                    "{:.1} / {:.1} GiB ({}%)",
                    g(i.mem_used),
                    g(i.mem_total),
                    pct
                ))],
            ));
        }
        let mw = i
            .disks
            .iter()
            .map(|d| d.mount.chars().count())
            .max()
            .unwrap_or(1);
        for (n, disk) in i.disks.iter().enumerate() {
            let role = match info::disk_warning(disk).map(|w| w.level) {
                Some(Level::Bad) => Role::Bad,
                Some(Level::Warn) => Role::Warn,
                None => Role::Text,
            };
            rows.push((
                if n == 0 { "disks" } else { "" },
                vec![
                    t(format!("{:<mw$}  ", disk.mount)),
                    (
                        role,
                        format!(
                            "{} / {} ({}%)",
                            info::human(disk.used),
                            info::human(disk.size),
                            disk.percent()
                        ),
                    ),
                ],
            ));
        }
        let mut net = vec![t(i.lan.clone().unwrap_or_else(|| "no LAN".into()))];
        if let Some(ts) = &i.tailscale {
            net.push(d("  tailscale "));
            net.push(t(ts.clone()));
        }
        rows.push(("network", net));
        if let Some(b) = &i.battery {
            let mut s = vec![t(format!("{}%", b.percent))];
            if !b.status.is_empty() && b.status != "unknown" {
                s.push(t(format!(" {}", b.status)));
            }
            if let Some(h) = b.health {
                s.push(d("  health "));
                s.push((
                    if h < 70 { Role::Warn } else { Role::Text },
                    format!("{h}%"),
                ));
            }
            rows.push(("battery", s));
        }
        if let Some(v) = &i.nirux {
            let mut s = vec![t(v.clone())];
            match &i.nirux_latest {
                Some(l) if info::older(v, l) => {
                    s.push((Role::Warn, format!("  {l} waiting (nirux update)")))
                }
                _ => {}
            }
            rows.push(("nirux", s));
        }
        rows
    }

    fn row_lines(&self, upper: bool, indent: usize) -> Vec<Line> {
        self.rows()
            .into_iter()
            .map(|(label, spans)| {
                let mut l = Line::default();
                let label = if upper {
                    label.to_uppercase()
                } else {
                    label.to_string()
                };
                self.p.plain(&mut l, None, &" ".repeat(indent));
                self.p.plain(&mut l, self.lk.label, &format!("{label:<9}"));
                self.p.plain(&mut l, None, " ");
                for (role, s) in spans {
                    self.p.plain(&mut l, self.color(role), &s);
                }
                l
            })
            .collect()
    }

    /// "● all well" or one line per warning; nothing when warnings are off.
    fn status_lines(&self, indent: usize, upper: bool) -> Vec<Line> {
        let Some(w) = self.warnings() else {
            return Vec::new();
        };
        let pad = " ".repeat(indent);
        if w.is_empty() {
            let mut l = Line::default();
            self.p.plain(&mut l, None, &pad);
            self.p.plain(&mut l, self.lk.good, "●");
            self.p.plain(
                &mut l,
                self.color(Role::Text),
                if upper { " ALL WELL" } else { " all well" },
            );
            return vec![l];
        }
        w.iter()
            .map(|x| {
                let mut l = Line::default();
                self.p.plain(&mut l, None, &pad);
                let c = if x.level == Level::Bad {
                    self.lk.bad
                } else {
                    self.lk.warn
                };
                self.p.plain(&mut l, c, "●");
                self.p
                    .plain(&mut l, self.color(Role::Text), &format!(" {}", x.text));
                l
            })
            .collect()
    }

    fn blank(&self, width: usize) -> Line {
        let mut l = Line::default();
        self.p.pad(&mut l, width);
        l
    }

    fn bar(&self, which: usize, width: usize) -> Line {
        let mut l = Line::default();
        let (top, bottom) = self.lk.bars[which];
        if self.p.caps.unicode && self.p.caps.color != ColorMode::None {
            self.p
                .span(&mut l, Some(top), Some(bottom), false, &"▀".repeat(width));
        } else {
            self.p.plain(&mut l, Some(top), &"=".repeat(width));
        }
        l
    }

    fn centered(&self, text: &str, width: usize, fg: Option<Color>, bold: bool) -> Line {
        let mut l = Line::default();
        let n = text.chars().count();
        let left = width.saturating_sub(n) / 2;
        self.p.plain(&mut l, None, &" ".repeat(left));
        self.p.span(&mut l, fg, None, bold, text);
        self.p.pad(&mut l, width);
        l
    }

    fn full_retro(&self) -> Vec<Line> {
        let i = self.info();
        let host = i.host.to_uppercase();
        let logo = font::retro(&i.host, self.p.caps.unicode);
        let lw = font::width(&logo);
        let rows = self.row_lines(true, 2);
        let rows_w = rows.iter().map(|l| l.width).max().unwrap_or(0);
        let width = (lw + 4)
            .max(rows_w + 2)
            .max(56)
            .min(self.p.caps.cols.min(76));
        let mut out = vec![self.bar(0, width)];
        out.push(self.centered(
            &format!("**** NIRUX {host} ****"),
            width,
            self.lk.title,
            true,
        ));
        let ram = (i.mem_total as f64 / 1_073_741_824.0).round() as u64;
        let free = i
            .disks
            .first()
            .map(|d| info::human(d.free()))
            .unwrap_or_default();
        let mut figures = format!("{ram} GIB RAM SYSTEM  {} CORES", i.cores);
        if !free.is_empty() {
            figures.push_str(&format!("  {free} FREE"));
        }
        out.push(self.centered(&figures.to_uppercase(), width, self.lk.text, false));
        out.push(self.blank(width));
        for (n, row) in logo.iter().enumerate() {
            let mut l = Line::default();
            self.p.plain(&mut l, None, "  ");
            let c = self.lk.logo[n * self.lk.logo.len() / logo.len().max(1)];
            self.p.span(&mut l, Some(c), None, true, row);
            self.p.pad(&mut l, width);
            out.push(l);
        }
        let mut tag = Line::default();
        self.p.plain(&mut tag, None, "  ");
        self.p
            .plain(&mut tag, self.lk.accent, &self.kind.name().to_uppercase());
        if !self.r.machine.tagline.is_empty() {
            self.p.plain(&mut tag, self.lk.dim, " · ");
            self.p.plain(
                &mut tag,
                self.lk.text,
                &self.r.machine.tagline.to_uppercase(),
            );
        }
        self.p.pad(&mut tag, width);
        out.push(tag);
        out.push(self.bar(1, width));
        for mut l in rows {
            self.p.pad(&mut l, width);
            out.push(l);
        }
        let status = self.status_lines(2, true);
        if !status.is_empty() {
            out.push(self.blank(width));
            for mut l in status {
                self.p.pad(&mut l, width);
                out.push(l);
            }
        }
        out.push(self.blank(width));
        let mut ready = Line::default();
        self.p.plain(&mut ready, self.lk.title, "READY.");
        self.p.pad(&mut ready, width);
        out.push(ready);
        out
    }

    fn full_runes(&self) -> Vec<Line> {
        let i = self.info();
        let mut out = Vec::new();
        let logo = font::shadow(&i.host, self.p.caps.unicode);
        for (n, row) in logo.iter().enumerate() {
            let mut l = Line::default();
            let c = self.lk.logo[n * self.lk.logo.len() / logo.len().max(1)];
            self.p.plain(&mut l, Some(c), &format!(" {row}"));
            out.push(l);
        }
        let mut l = Line::default();
        self.p.plain(&mut l, None, " ");
        if self.p.caps.unicode {
            self.p.plain(&mut l, self.lk.accent, &font::runes(&i.host));
            self.p.plain(&mut l, None, "  ");
        }
        self.p.span(
            &mut l,
            self.lk.title,
            None,
            true,
            &format!("NIRUX {}", self.kind.name()),
        );
        if !self.r.machine.tagline.is_empty() {
            self.p.plain(
                &mut l,
                self.lk.dim,
                &format!(" ·  {}", self.r.machine.tagline),
            );
        }
        out.push(l);
        out.push(Line::default());
        out.extend(self.row_lines(false, 2));
        let status = self.status_lines(2, false);
        if !status.is_empty() {
            out.push(Line::default());
            out.extend(status);
        }
        out.push(Line::default());
        out
    }

    fn full_text(&self) -> Vec<Line> {
        let i = self.info();
        let mut out = Vec::new();
        for row in font::text(&i.host, self.p.caps.unicode) {
            let mut l = Line::default();
            self.p.plain(&mut l, None, " ");
            self.p.span(&mut l, self.lk.accent, None, false, &row);
            out.push(l);
        }
        let mut l = Line::default();
        self.p.plain(&mut l, None, " ");
        self.p
            .span(&mut l, self.lk.title, None, true, &self.tagline());
        if let Some(v) = &i.nirux {
            self.p.plain(&mut l, self.lk.dim, &format!(" · NIRUX {v}"));
        }
        out.push(l);
        out.push(Line::default());
        out.extend(self.row_lines(false, 2));
        let status = self.status_lines(2, false);
        if !status.is_empty() {
            out.push(Line::default());
            out.extend(status);
        }
        out.push(Line::default());
        out
    }

    fn compact(&self) -> Vec<Line> {
        let i = self.info();
        let host = i.host.to_uppercase();
        let mut first = Line::default();
        let version = i.nirux.as_ref().map(|v| format!("NIRUX {v}"));
        match self.r.style {
            Style::Retro => {
                if self.p.caps.unicode && self.p.caps.color != ColorMode::None {
                    // The name on a tab of the accent colour, half a cell
                    // wider on each side.
                    self.p.plain(&mut first, self.lk.accent, "▐");
                    self.p
                        .tab(&mut first, self.lk.accent, self.lk.on_accent, &host);
                    self.p.plain(&mut first, self.lk.accent, "▌");
                } else {
                    self.p
                        .span(&mut first, self.lk.accent, None, true, &format!("[{host}]"));
                }
                self.p.plain(
                    &mut first,
                    self.lk.text,
                    &format!(" {}", self.tagline().to_uppercase()),
                );
                if let Some(v) = &version {
                    self.p.plain(&mut first, self.lk.dim, &format!(" · {v}"));
                }
                self.p.plain(&mut first, self.lk.dim, " · ");
                self.p.plain(&mut first, self.lk.title, "READY.");
            }
            Style::Runes => {
                if self.p.caps.unicode {
                    self.p.plain(
                        &mut first,
                        self.lk.accent,
                        &format!("{} ", font::runes(&i.host)),
                    );
                }
                self.p.span(&mut first, self.lk.title, None, true, &host);
                self.p.plain(&mut first, self.lk.dim, " · ");
                self.p.plain(&mut first, self.lk.text, &self.tagline());
                if let Some(v) = &version {
                    self.p.plain(&mut first, self.lk.dim, &format!(" · {v}"));
                }
            }
            Style::Text => {
                self.p.span(&mut first, self.lk.accent, None, true, &host);
                self.p.plain(&mut first, self.lk.dim, " · ");
                self.p.plain(&mut first, self.lk.text, &self.tagline());
                if let Some(v) = &version {
                    self.p.plain(&mut first, self.lk.dim, &format!(" · {v}"));
                }
            }
        }
        // The info line: short facts, then all well or the warnings.
        let mut facts: Vec<(Role, String)> = vec![
            (Role::Text, i.os_short.clone()),
            (Role::Text, format!("up {}", info::uptime(i.uptime))),
            (Role::Text, format!("load {:.2}", i.load[0])),
        ];
        if let Some(t) = i.temp {
            facts.push((self.temp_role(), self.degrees(t)));
        }
        if let Some(pct) = (i.mem_used * 100).checked_div(i.mem_total) {
            facts.push((Role::Text, format!("mem {pct}%")));
        }
        if let Some(d) = i.disks.first() {
            facts.push((Role::Text, format!("{} {}%", d.mount, d.percent())));
        }
        if let Some(b) = &i.battery {
            facts.push((Role::Text, format!("bat {}%", b.percent)));
        }
        let mut second = Line::default();
        for (n, (role, s)) in facts.iter().enumerate() {
            if n > 0 {
                self.p.plain(&mut second, self.lk.dim, " · ");
            }
            self.p.plain(&mut second, self.color(*role), s);
        }
        if let Some(w) = self.warnings() {
            self.p.plain(&mut second, self.lk.dim, " · ");
            if w.is_empty() {
                self.p.plain(&mut second, self.lk.good, "●");
                self.p.plain(&mut second, self.lk.text, " all well");
            } else {
                let worst = w.iter().map(|x| x.level).max().unwrap_or(Level::Warn);
                let c = if worst == Level::Bad {
                    self.lk.bad
                } else {
                    self.lk.warn
                };
                self.p.plain(&mut second, c, "●");
                let text: Vec<&str> = w.iter().map(|x| x.text.as_str()).collect();
                self.p
                    .plain(&mut second, c, &format!(" {}", text.join(" · ")));
            }
        }
        let width = first.width.max(second.width);
        self.p.pad(&mut first, width);
        self.p.pad(&mut second, width);
        vec![first, second]
    }
}

/// The greeting for this machine now: gathers the facts and renders.
pub fn greet(machine: &Machine, style: Style, size: Size, caps: Caps) -> Vec<String> {
    let mut info = info::gather();
    info.kind = Some(machine.kind.unwrap_or_else(info::detect_kind));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if machine.warnings {
        info.warnings = info::warnings(&info, now);
    }
    render(&Request {
        info: &info,
        machine,
        style,
        size,
        caps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Info {
        Info {
            host: "othala".into(),
            os: "Debian GNU/Linux 13 (trixie)".into(),
            os_short: "Debian 13".into(),
            kernel: "6.12.48+deb13-amd64".into(),
            uptime: 3 * 86400 + 8 * 3600,
            load: [1.2, 0.8, 0.5],
            cores: 12,
            temp: Some(52.0),
            fan: None,
            mem_total: 32 * 1_073_741_824,
            mem_used: 12 * 1_073_741_824,
            disks: vec![info::Disk {
                mount: "/".into(),
                used: 245 * 1_073_741_824,
                size: 884 * 1_073_741_824,
            }],
            lan: Some("192.168.50.10".into()),
            tailscale: Some("100.64.0.7".into()),
            battery: None,
            nirux: Some("0.15.66".into()),
            nirux_latest: Some("0.15.66".into()),
            kind: Some(Kind::Workstation),
            warnings: Vec::new(),
        }
    }

    fn caps(cols: usize) -> Caps {
        Caps {
            cols,
            unicode: true,
            color: ColorMode::Truecolor,
        }
    }

    fn strip(s: &str) -> String {
        let mut out = String::new();
        let mut esc = false;
        for c in s.chars() {
            if esc {
                if c.is_ascii_alphabetic() {
                    esc = false;
                }
            } else if c == '\x1b' {
                esc = true;
            } else {
                out.push(c);
            }
        }
        out
    }

    fn run(style: Style, size: Size, c: Caps, m: &Machine, i: &Info) -> Vec<String> {
        render(&Request {
            info: i,
            machine: m,
            style,
            size,
            caps: c,
        })
    }

    #[test]
    fn full_styles_have_their_parts() {
        let i = sample();
        let m = Machine::default();
        let retro: Vec<String> = run(Style::Retro, Size::Full, caps(100), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert!(
            retro.iter().any(|l| l.contains("**** NIRUX OTHALA ****")),
            "{retro:#?}"
        );
        assert!(
            retro
                .iter()
                .any(|l| l.contains("32 GIB RAM SYSTEM  12 CORES  639G FREE")),
            "{retro:#?}"
        );
        assert!(retro.iter().any(|l| l.trim() == "WORKSTATION"));
        assert_eq!(retro.last().unwrap().trim(), "READY.");
        assert!(retro.iter().any(|l| l.contains("● ALL WELL")));
        let runes: Vec<String> = run(Style::Runes, Size::Full, caps(100), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert!(
            runes.iter().any(|l| l.contains("ᛟᚦᚨᛚᚨ  NIRUX workstation")),
            "{runes:#?}"
        );
        assert!(runes[0].contains("╗"));
        let text: Vec<String> = run(Style::Text, Size::Full, caps(100), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert!(text.iter().all(|l| !l.contains('ᛟ') && !l.contains('╗')));
        assert!(text
            .iter()
            .any(|l| l.contains("workstation · NIRUX 0.15.66")));
    }

    #[test]
    fn compact_lines() {
        let i = sample();
        let m = Machine::default();
        let c: Vec<String> = run(Style::Retro, Size::Compact, caps(120), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0], "▐OTHALA▌ WORKSTATION · NIRUX 0.15.66 · READY.");
        assert_eq!(
            c[1],
            "Debian 13 · up 3d 8h · load 1.20 · 52°C · mem 37% · / 28% · ● all well"
        );
        let r: Vec<String> = run(Style::Runes, Size::Compact, caps(120), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert_eq!(r[0], "ᛟᚦᚨᛚᚨ OTHALA · workstation · NIRUX 0.15.66");
        let t: Vec<String> = run(Style::Text, Size::Compact, caps(120), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert_eq!(t[0], "OTHALA · workstation · NIRUX 0.15.66");
    }

    #[test]
    fn warnings_replace_all_well() {
        let mut i = sample();
        i.warnings = vec![
            Warning {
                level: Level::Warn,
                text: "reboot required".into(),
            },
            Warning {
                level: Level::Bad,
                text: "1 failed service: x.service".into(),
            },
        ];
        let m = Machine::default();
        let c = run(Style::Retro, Size::Compact, caps(200), &m, &i);
        let plain = strip(&c[1]);
        assert!(
            plain.ends_with("● reboot required · 1 failed service: x.service"),
            "{plain}"
        );
        // The worst level colours the dot: red (colour 1).
        assert!(c[1].contains("\x1b[31m●"), "{:?}", c[1]);
        let full: Vec<String> = run(Style::Runes, Size::Full, caps(100), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert!(full.iter().any(|l| l.trim() == "● reboot required"));
        assert!(!full.iter().any(|l| l.contains("all well")));
        // Warnings off: neither.
        let off = Machine {
            warnings: false,
            ..Machine::default()
        };
        let c = run(Style::Text, Size::Compact, caps(200), &off, &i);
        assert!(!strip(&c[1]).contains('●'));
    }

    #[test]
    fn narrow_terminals_get_the_compact_greeting() {
        let i = sample();
        let m = Machine::default();
        for s in Style::ALL {
            let lines = run(s, Size::Full, caps(60), &m, &i);
            assert_eq!(lines.len(), 2, "{s:?}");
            for l in &lines {
                assert!(strip(l).chars().count() <= 60, "{l}");
            }
        }
        let wide = run(Style::Retro, Size::Full, caps(80), &m, &i);
        assert!(wide.len() > 10);
        for l in &wide {
            assert!(strip(l).chars().count() <= 80, "{l}");
        }
    }

    #[test]
    fn ascii_and_no_colour() {
        let i = sample();
        let m = Machine::default();
        let ascii = Caps {
            cols: 100,
            unicode: false,
            color: ColorMode::Basic,
        };
        for s in Style::ALL {
            for size in [Size::Full, Size::Compact] {
                for l in run(s, size, ascii, &m, &i) {
                    assert!(l.is_ascii(), "{s:?} {size:?}: {l}");
                }
            }
        }
        let none = Caps {
            cols: 100,
            unicode: true,
            color: ColorMode::None,
        };
        for s in Style::ALL {
            for l in run(s, Size::Full, none, &m, &i) {
                assert!(!l.contains('\x1b'), "{l:?}");
            }
        }
        let classic = Machine {
            retro_colors: RetroColors::Classic,
            ..Machine::default()
        };
        let lines = run(Style::Retro, Size::Full, none, &classic, &i);
        assert!(lines.iter().all(|l| !l.contains('\x1b')));
    }

    #[test]
    fn classic_paints_the_block_blue() {
        let i = sample();
        let m = Machine {
            retro_colors: RetroColors::Classic,
            ..Machine::default()
        };
        let lines = run(Style::Retro, Size::Full, caps(100), &m, &i);
        let widths: Vec<usize> = lines.iter().map(|l| strip(l).chars().count()).collect();
        assert!(widths.iter().all(|w| *w == widths[0]), "{widths:?}");
        assert!(lines[1].contains("48;2;53;40;121"));
        let c256 = Caps {
            color: ColorMode::Ansi256,
            ..caps(100)
        };
        assert!(run(Style::Retro, Size::Full, c256, &m, &i)[1].contains("48;5;"));
    }

    #[test]
    fn taglines_and_types() {
        let mut i = sample();
        i.host = "nifelheim".into();
        let m = Machine {
            kind: Some(Kind::Server),
            tagline: "realm of mist and ice".into(),
            ..Machine::default()
        };
        let full: Vec<String> = run(Style::Retro, Size::Full, caps(100), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert!(
            full.iter()
                .any(|l| l.trim() == "SERVER · REALM OF MIST AND ICE"),
            "{full:#?}"
        );
        let c: Vec<String> = run(Style::Retro, Size::Compact, caps(100), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert!(c[0].starts_with("▐NIFELHEIM▌ REALM OF MIST AND ICE"));
        let runes: Vec<String> = run(Style::Runes, Size::Full, caps(100), &m, &i)
            .iter()
            .map(|l| strip(l))
            .collect();
        assert!(runes
            .iter()
            .any(|l| l.contains("ᚾᛁᚠᛖᛚᚺᛖᛁᛗ  NIRUX server ·  realm of mist and ice")));
    }

    #[test]
    fn machine_file() {
        let m = parse_machine(
            "style = \"runes\"\nretro_colors = \"classic\"\ntype = \"server\"\ntagline = \"realm\\u001b[31m of ice\"\nlogin_banner = false\nwarnings = false\n",
        );
        assert_eq!(m.style, Style::Runes);
        assert_eq!(m.retro_colors, RetroColors::Classic);
        assert_eq!(m.kind, Some(Kind::Server));
        assert_eq!(m.tagline, "realm [31m of ice");
        assert!(!m.login_banner && !m.warnings);
        assert_eq!(parse_machine("this is = not toml ["), Machine::default());
        assert_eq!(
            parse_machine("type = \"auto\"\nstyle = \"bogus\"").kind,
            None
        );
    }

    #[test]
    fn basic_colours_keep_their_hue() {
        assert_eq!(nearest_basic(Color::Idx(114)), 10);
        assert_eq!(nearest_basic(Color::Idx(214)), 11);
        assert_eq!(nearest_basic(Color::Idx(203)), 9);
        assert_eq!(nearest_basic(Color::Idx(245)), 8);
        assert_eq!(nearest_basic(Color::Rgb(0x352879)), 4);
    }

    #[test]
    fn every_name_character_in_every_style() {
        let mut i = sample();
        let m = Machine::default();
        for name in ["abcdefghijklm", "nopqrstuvwxyz", "0123456789-x"] {
            i.host = name.into();
            for s in Style::ALL {
                let lines = run(s, Size::Full, caps(200), &m, &i);
                assert!(lines.len() > 8, "{name} {s:?}");
            }
        }
    }
}
