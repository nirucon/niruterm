//! The built-in commands of RETROMODE. The shell asks before it runs a
//! line (`niruterm retro-cmd --check -- LINE`); a built-in is then run by
//! `niruterm retro-cmd -- LINE`, any other line by the shell as usual. Case
//! does not matter and spaces may be left out, as on the machines of the
//! time: `load"$",8` is `LOAD "$",8`.
//!
//! - MUSIC ON / OFF / NEXT: SID tunes (see `music.rs`).
//! - LOAD "$",8: the folder as a disk directory. LOAD "NAME",8 goes into a
//!   folder.
//! - LIST: the commands typed so far, as numbered program lines.
//! - RUN: the last of them again; RUN 30 the one numbered 30.
//! - POKE 53280,X / 53281,X / 646,X: border, background and text colour
//!   (kept for the next session); RETRO RESET restores the profile's.
//! - SYS 64738: a cold start, the start screen again.
//! - HELP, EXIT.
use super::profile::Profile;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cmd {
    MusicOn,
    MusicOff,
    MusicNext,
    /// LOAD "$"
    Directory,
    /// LOAD "NAME"
    Load(String),
    List,
    Run(Option<u32>),
    Poke(u32, u32),
    RetroReset,
    Sys(u32),
    Help,
    Exit,
    /// A built-in written wrong: the error to print.
    Error(&'static str),
}

pub const SYNTAX: &str = "SYNTAX";
pub const QUANTITY: &str = "ILLEGAL QUANTITY";
pub const NOT_FOUND: &str = "FILE NOT FOUND";
pub const NO_DEVICE: &str = "DEVICE NOT PRESENT";
pub const UNDEFINED: &str = "UNDEF'D STATEMENT";
pub const NO_NAME: &str = "MISSING FILE NAME";

/// A number of at most 10 digits.
fn number(s: &str) -> Option<u64> {
    let s = s.trim();
    (!s.is_empty() && s.len() <= 10 && s.chars().all(|c| c.is_ascii_digit()))
        .then(|| s.parse().ok())?
}

/// The built-in a line is, if any. `None` means the shell runs it.
pub fn parse(line: &str, p: &Profile) -> Option<Cmd> {
    let t = line.trim();
    let word_len = t
        .char_indices()
        .find(|(_, c)| !c.is_ascii_alphabetic())
        .map(|(i, _)| i)
        .unwrap_or(t.len());
    let word = t[..word_len].to_ascii_lowercase();
    let rest = t[word_len..].trim();
    if !p.knows(&word) {
        return None;
    }
    let lower = rest.to_ascii_lowercase();
    Some(match word.as_str() {
        "music" => match lower.as_str() {
            "on" => Cmd::MusicOn,
            "off" => Cmd::MusicOff,
            "next" => Cmd::MusicNext,
            _ => Cmd::Error(SYNTAX),
        },
        "load" => {
            let quoted = rest.strip_prefix('"')?;
            let (name, after) = match quoted.find('"') {
                Some(i) => (&quoted[..i], quoted[i + 1..].trim()),
                None => (quoted, ""),
            };
            // A device (,8) and a secondary address (,1) may follow.
            let device_ok = after.is_empty()
                || after
                    .strip_prefix(',')
                    .map(|d| d.split(',').all(|n| number(n).is_some()))
                    .unwrap_or(false);
            if !device_ok {
                Cmd::Error(SYNTAX)
            } else if name.is_empty() {
                Cmd::Error(NO_NAME)
            } else if name == "$" || name.starts_with("$0") {
                Cmd::Directory
            } else {
                Cmd::Load(name.to_string())
            }
        }
        "list" if rest.is_empty() => Cmd::List,
        "run" if rest.is_empty() => Cmd::Run(None),
        "run" => Cmd::Run(Some(number(rest)?.min(u32::MAX as u64) as u32)),
        "poke" => match rest.split_once(',') {
            Some((a, v)) => match (number(a), number(v)) {
                (Some(a), Some(v)) if a <= 65535 && v <= 255 => Cmd::Poke(a as u32, v as u32),
                (Some(_), Some(_)) => Cmd::Error(QUANTITY),
                _ => Cmd::Error(SYNTAX),
            },
            None => Cmd::Error(SYNTAX),
        },
        "retro" => match lower.as_str() {
            "reset" => Cmd::RetroReset,
            _ => Cmd::Error(SYNTAX),
        },
        "sys" => match number(rest)? {
            n if n <= 65535 => Cmd::Sys(n as u32),
            _ => Cmd::Error(QUANTITY),
        },
        "help" if rest.is_empty() => Cmd::Help,
        "exit" if rest.is_empty() => Cmd::Exit,
        _ => return None,
    })
}

/// The shell the answer of `--check` is for (how a path is quoted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    Fish,
    Bash,
}

/// A folder name quoted for the shell.
pub fn quote(s: &str, shell: Shell) -> String {
    match shell {
        Shell::Fish => format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'")),
        Shell::Bash => format!("'{}'", s.replace('\'', "'\\''")),
    }
}

/// The program lines (the commands typed so far), numbered 10, 20, ...
pub fn program(dir: &Path) -> Vec<(u32, String)> {
    std::fs::read_to_string(super::control::program_file(dir))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| (10 * (i as u32 + 1), l.to_string()))
        .collect()
}

/// The answer to `--check`: what the shell does with the line. `None` is
/// "run it yourself"; else the first line is `builtin`, `exit`, or `run`
/// followed by the command line to run instead.
pub fn check(line: &str, p: &Profile, dir: &Path, cwd: &Path, shell: Shell) -> Option<String> {
    Some(match parse(line, p)? {
        Cmd::Exit => "exit".into(),
        Cmd::Run(n) => {
            let lines = program(dir);
            let found = match n {
                None => lines.last(),
                Some(n) => lines.iter().find(|(k, _)| *k == n),
            };
            match found {
                Some((_, cmd)) => format!("run\n{cmd}"),
                None => "builtin".into(),
            }
        }
        Cmd::Load(name) => match folder(&name, cwd) {
            Some(dir) => format!("run\ncd -- {}", quote(&dir.to_string_lossy(), shell)),
            None => "builtin".into(),
        },
        _ => "builtin".into(),
    })
}

/// A LOAD name that is a folder: as written, or in any case.
fn folder(name: &str, cwd: &Path) -> Option<PathBuf> {
    let p = if let Some(rest) = name.strip_prefix("~/") {
        crate::palette::home().join(rest)
    } else {
        cwd.join(name)
    };
    if p.is_dir() {
        return Some(PathBuf::from(name));
    }
    // LOAD "DOCUMENTS" finds Documents.
    std::fs::read_dir(cwd)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name) && e.path().is_dir())
        .map(|e| PathBuf::from(e.file_name()))
}

/// What a built-in prints, and whether the screen is cleared first.
#[derive(Debug, Default, PartialEq)]
pub struct Out {
    pub clear: bool,
    pub lines: Vec<String>,
}

impl Out {
    fn line(s: impl Into<String>) -> Out {
        Out {
            clear: false,
            lines: vec![s.into()],
        }
    }

    pub fn error(what: &str) -> Out {
        Out::line(format!("?{what}  ERROR"))
    }

    /// For fish: every line starts with a line break, the last one ends
    /// without; the shell moves on to the prompt itself.
    pub fn render_fish(&self) -> String {
        let mut s = String::new();
        if self.clear {
            s.push_str("\x1b[H\x1b[2J\x1b[3J");
            s.push_str(&self.lines.join("\r\n"));
        } else {
            for l in &self.lines {
                s.push_str("\r\n");
                s.push_str(l);
            }
        }
        s
    }

    /// For bash, which clears the typed line before a key command: the
    /// line again, then every line with its line break.
    pub fn render_bash(&self, typed: &str) -> String {
        let mut s = String::new();
        if self.clear {
            s.push_str("\x1b[H\x1b[2J\x1b[3J");
        } else {
            s.push_str(typed);
            s.push_str("\r\n");
        }
        for l in &self.lines {
            s.push_str(l);
            s.push_str("\r\n");
        }
        s
    }
}

/// The machine's figures for the start screen.
#[derive(Clone, Debug, Default)]
pub struct Figures {
    pub ram: String,
    pub free: String,
    pub up: String,
    pub user: String,
    pub nirux: String,
    /// The machine as NIRUGREET's RETRO greeting names it, and its state:
    /// `OTHALA WORKSTATION  ALL WELL`.
    pub machine: String,
}

impl Figures {
    pub fn read() -> Figures {
        let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let uptime = std::fs::read_to_string("/proc/uptime").unwrap_or_default();
        let mut f = Figures::from(&meminfo, &uptime);
        f.user = ["USER", "LOGNAME"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default()
            .to_uppercase();
        f.nirux = std::env::var("NIRUX_VERSION").unwrap_or_default();
        f.machine = machine_line();
        f
    }

    /// "16G" RAM and "12345 MB" free, from /proc/meminfo and /proc/uptime.
    pub fn from(meminfo: &str, uptime: &str) -> Figures {
        let kb = |key: &str| -> Option<u64> {
            meminfo
                .lines()
                .find(|l| l.starts_with(key))?
                .split_whitespace()
                .nth(1)?
                .parse()
                .ok()
        };
        let total = kb("MemTotal:").unwrap_or(65_536);
        let avail = kb("MemAvailable:").or_else(|| kb("MemFree:")).unwrap_or(0);
        let ram = if total >= 1_048_576 {
            format!("{}G", ((total as f64) / 1_048_576.0).round() as u64)
        } else {
            format!("{}K", total)
        };
        let up = uptime
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<f64>().ok())
            .map(|s| {
                let s = s as u64;
                let (d, h, m) = (s / 86_400, s / 3600 % 24, s / 60 % 60);
                if d > 0 {
                    format!("{d}D {h}H")
                } else {
                    format!("{h}:{m:02}")
                }
            })
            .unwrap_or_default();
        Figures {
            ram,
            free: format!("{} MB", avail / 1024),
            up,
            ..Figures::default()
        }
    }
}

/// RETROMODE always greets the RETRO way: the machine's name and tagline
/// (its type unless the owner set one) and whether all is well, in
/// capitals for the 8-bit font.
fn machine_line() -> String {
    use crate::greet::info;
    let machine = crate::greet::load_machine(&crate::greet::machine_file());
    let mut i = info::gather();
    let kind = machine.kind.unwrap_or_else(info::detect_kind);
    i.kind = Some(kind);
    let tag = if machine.tagline.is_empty() {
        kind.name().to_string()
    } else {
        machine.tagline.clone()
    };
    let mut line = format!("{} {}", i.host, tag);
    if machine.warnings {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let w = info::warnings(&i, now);
        match w.len() {
            0 => line.push_str("  ALL WELL"),
            1 => line.push_str(&format!("  {}", w[0].text)),
            n => line.push_str(&format!("  {n} WARNINGS")),
        }
    }
    line.to_uppercase()
        .chars()
        .take(40)
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// The start screen, centred on `cols` columns.
pub fn boot(p: &Profile, f: &Figures, cols: usize) -> Out {
    let lines = p
        .boot
        .iter()
        .map(|l| {
            let text = l
                .replace("{ram}", &f.ram)
                .replace("{free}", &f.free)
                .replace("{up}", &f.up)
                .replace("{user}", &f.user)
                .replace("{nirux}", &f.nirux)
                .replace("{machine}", &f.machine);
            let n = text.chars().count();
            if text.is_empty() || n >= cols {
                text
            } else {
                format!("{}{text}", " ".repeat((cols - n) / 2))
            }
        })
        .collect();
    Out { clear: true, lines }
}

/// A folder as a disk directory, the way a disk drive of the time listed
/// it: the disk name (the folder) in reverse, then one line per entry with
/// its size in blocks, the name in quotes and the kind, then the blocks
/// free on the file system.
pub fn directory(dir: &Path, p: &Profile, free_bytes: u64) -> Vec<String> {
    let mut entries: Vec<(String, u64, &'static str)> = Vec::new();
    if let Ok(list) = std::fs::read_dir(dir) {
        for e in list.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(meta) = e.path().symlink_metadata() else {
                continue;
            };
            let kind = if meta.file_type().is_symlink() {
                if e.path().is_dir() {
                    "DIR"
                } else {
                    "USR"
                }
            } else if meta.is_dir() {
                "DIR"
            } else {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o111 != 0 {
                    "PRG"
                } else {
                    "SEQ"
                }
            };
            let blocks = if meta.is_file() {
                meta.len().div_ceil(p.block_bytes)
            } else {
                0
            };
            entries.push((name, blocks, kind));
        }
    }
    entries.sort_by_key(|e| e.0.to_lowercase());
    let disk = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_uppercase())
        .unwrap_or_else(|| "/".into());
    let disk: String = disk.chars().take(16).collect();
    let mut out = vec![format!("0 \x1b[7m\"{disk:<16}\" {}\x1b[27m", p.disk_id)];
    for (name, blocks, kind) in entries {
        let quoted = format!("\"{name}\"");
        out.push(format!("{blocks:<5}{quoted:<18} {kind}"));
    }
    out.push(format!("{} BLOCKS FREE.", free_bytes / p.block_bytes));
    out
}

/// The free bytes of the file system a path is on.
pub fn free_bytes(path: &Path) -> u64 {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return 0;
    };
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a valid path and an out-pointer to a zeroed statvfs.
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return 0;
    }
    s.f_bavail as u64 * s.f_frsize as u64
}

/// HELP: the built-ins of the profile, in its own numbers.
pub fn help(p: &Profile) -> Vec<String> {
    let mut out = vec![format!("{} COMMANDS", p.title)];
    let rows: &[(&str, String, &str)] = &[
        ("music", "MUSIC ON/OFF/NEXT".into(), "SID TUNES"),
        ("load", "LOAD \"$\",8".into(), "THIS FOLDER"),
        ("load", "LOAD \"NAME\",8".into(), "GO TO A FOLDER"),
        ("list", "LIST".into(), "YOUR COMMANDS"),
        ("run", "RUN / RUN 20".into(), "RUN ONE AGAIN"),
        ("poke", format!("POKE {},0-15", p.poke_border), "BORDER"),
        (
            "poke",
            format!("POKE {},0-15", p.poke_background),
            "BACKGROUND",
        ),
        ("poke", format!("POKE {},0-15", p.poke_text), "TEXT"),
        ("retro", "RETRO RESET".into(), "FIRST COLOURS"),
        ("sys", format!("SYS {}", p.cold_start), "COLD START"),
        ("exit", "EXIT".into(), "BACK TO NIRUX"),
    ];
    for (cmd, form, what) in rows {
        if p.knows(cmd) {
            out.push(format!("{form:<19} {what}"));
        }
    }
    out.push("ANYTHING ELSE RUNS IN YOUR SHELL.".into());
    out
}

/// What the helper needs from the window it runs in.
pub struct Context<'a> {
    pub profile: &'a Profile,
    /// The window's folder (`NIRUTERM_RETRO`).
    pub dir: &'a Path,
    pub cwd: &'a Path,
    pub cols: usize,
}

/// Runs a built-in and returns what it prints. Requests for the window
/// (colours, music) are left in its folder.
pub fn run(cmd: &Cmd, cx: &Context) -> Out {
    let p = cx.profile;
    match cmd {
        Cmd::Error(e) => Out::error(e),
        Cmd::Help => Out {
            clear: false,
            lines: help(p),
        },
        Cmd::Directory => {
            let mut lines = vec!["SEARCHING FOR $".to_string(), "LOADING".to_string()];
            lines.extend(directory(cx.cwd, p, free_bytes(cx.cwd)));
            Out {
                clear: false,
                lines,
            }
        }
        // A LOAD of a folder is a cd, done by the shell (see `check`).
        Cmd::Load(name) => Out {
            clear: false,
            lines: vec![
                format!("SEARCHING FOR {}", name.to_uppercase()),
                format!("?{NOT_FOUND}  ERROR"),
            ],
        },
        Cmd::List => Out {
            clear: false,
            lines: program(cx.dir)
                .into_iter()
                .map(|(n, l)| format!("{n} {l}"))
                .collect(),
        },
        // RUN with a program line is replaced by the shell (see `check`).
        Cmd::Run(_) => Out::error(UNDEFINED),
        Cmd::Exit => Out::default(),
        Cmd::Poke(addr, value) => poke(*addr, *value, cx),
        Cmd::RetroReset => {
            let file = super::state::path();
            let mut s = super::state::State::load(&file);
            s.colors.remove(&p.name);
            let _ = s.save(&file);
            let _ = super::control::request(cx.dir, "colors");
            Out::default()
        }
        Cmd::Sys(n) if *n == p.cold_start => boot(p, &Figures::read(), cx.cols),
        // Other addresses jump into nothing in particular.
        Cmd::Sys(_) => Out::default(),
        Cmd::MusicOn | Cmd::MusicNext => music(cmd == &Cmd::MusicNext, cx),
        Cmd::MusicOff => {
            let _ = super::control::request(cx.dir, "music off");
            Out::default()
        }
    }
}

fn poke(addr: u32, value: u32, cx: &Context) -> Out {
    let p = cx.profile;
    let colour = (value & 15) as u8;
    let file = super::state::path();
    let mut s = super::state::State::load(&file);
    let mut c = s.colors_for(p);
    if addr == p.poke_border {
        c.border = colour;
    } else if addr == p.poke_background {
        c.background = colour;
    } else if addr == p.poke_text {
        c.text = colour;
    } else {
        // Memory that shows nothing: fine, as on the real thing.
        return Out::default();
    }
    s.colors.insert(p.name.clone(), c);
    if s.save(&file).is_err() {
        return Out::error(NO_DEVICE);
    }
    let _ = super::control::request(cx.dir, "colors");
    Out::default()
}

/// MUSIC ON and NEXT: the window plays; this waits a moment for the name
/// of the tune, to show it like a program being loaded.
fn music(next: bool, cx: &Context) -> Out {
    if super::music::which("sidplayfp").is_none() {
        return Out::error(NO_DEVICE);
    }
    let folder = super::Config::load().music_folder();
    if super::music::scan(&folder).is_empty() {
        return Out {
            clear: false,
            lines: vec!["SEARCHING FOR *.SID".into(), format!("?{NOT_FOUND}  ERROR")],
        };
    }
    let playing = super::control::playing_file(cx.dir);
    let before = std::fs::read_to_string(&playing).ok();
    let ask = if next { "music next" } else { "music on" };
    if super::control::request(cx.dir, ask).is_err() {
        return Out::error(NO_DEVICE);
    }
    let until = std::time::Instant::now() + std::time::Duration::from_millis(1500);
    let mut now = None;
    while std::time::Instant::now() < until {
        let current = std::fs::read_to_string(&playing).ok();
        if current.is_some() && (!next || current != before) {
            now = current;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let now = now.or(before).unwrap_or_default();
    let mut parts = now.trim_end().splitn(2, '\t');
    let title = parts.next().unwrap_or("").to_uppercase();
    let author = parts.next().unwrap_or("").to_uppercase();
    let mut lines = vec!["SEARCHING FOR *.SID".to_string()];
    if title.is_empty() {
        lines.push("LOADING".into());
    } else if author.is_empty() {
        lines.push(format!("LOADING {title}"));
    } else {
        lines.push(format!("LOADING {title}"));
        lines.push(format!("BY {author}"));
    }
    Out {
        clear: false,
        lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c64() -> Profile {
        super::super::profile::parse(super::super::profile::BUILTIN[0].1).unwrap()
    }

    #[test]
    fn built_ins_are_found_in_any_case_and_spacing() {
        let p = c64();
        let ok = |l: &str, c: Cmd| assert_eq!(parse(l, &p), Some(c), "{l}");
        ok("MUSIC ON", Cmd::MusicOn);
        ok("music off", Cmd::MusicOff);
        ok("  Music   Next ", Cmd::MusicNext);
        ok("LOAD \"$\",8", Cmd::Directory);
        ok("load\"$\",8", Cmd::Directory);
        ok("LOAD \"$\"", Cmd::Directory);
        ok("LOAD\"$", Cmd::Directory);
        ok("LOAD \"Documents\",8,1", Cmd::Load("Documents".into()));
        ok("LIST", Cmd::List);
        ok("run", Cmd::Run(None));
        ok("RUN 20", Cmd::Run(Some(20)));
        ok("POKE 53280,2", Cmd::Poke(53280, 2));
        ok("poke53281 , 0", Cmd::Poke(53281, 0));
        ok("retro reset", Cmd::RetroReset);
        ok("RETRO  RESET", Cmd::RetroReset);
        ok("SYS 64738", Cmd::Sys(64738));
        ok("sys49152", Cmd::Sys(49152));
        ok("HELP", Cmd::Help);
        ok("Exit", Cmd::Exit);
    }

    #[test]
    fn built_ins_written_wrong_give_the_old_errors() {
        let p = c64();
        let err = |l: &str, e: &'static str| assert_eq!(parse(l, &p), Some(Cmd::Error(e)), "{l}");
        err("MUSIC", SYNTAX);
        err("MUSIC LOUD", SYNTAX);
        err("POKE 53280", SYNTAX);
        err("POKE A,B", SYNTAX);
        err("POKE 53280,256", QUANTITY);
        err("POKE 70000,1", QUANTITY);
        err("SYS 99999", QUANTITY);
        err("RETRO", SYNTAX);
        err("LOAD \"\",8", NO_NAME);
        err("LOAD \"$\",X", SYNTAX);
        assert_eq!(Out::error(SYNTAX).lines, vec!["?SYNTAX  ERROR"]);
    }

    #[test]
    fn everything_else_is_left_to_the_shell() {
        let p = c64();
        for l in [
            "ls -la",
            "",
            "listen",
            "list files",
            "run-parts /etc/cron.daily",
            "runuser",
            "sysctl -a",
            "sys",
            "helpme",
            "help cd",
            "exit 1",
            "load module",
            "loadkeys se",
            "pokemon",
            "make run",
            "retroarch",
        ] {
            assert_eq!(parse(l, &p), None, "{l:?}");
        }
        // A profile without a command leaves it to the shell.
        let mut q = p.clone();
        q.commands.retain(|c| c != "music");
        assert_eq!(parse("MUSIC ON", &q), None);
    }

    fn sandbox(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("niruterm-cmd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn check_tells_the_shell_what_to_do() {
        let p = c64();
        let dir = sandbox("check");
        let cwd = dir.join("home");
        std::fs::create_dir_all(cwd.join("Documents")).unwrap();
        std::fs::create_dir_all(cwd.join("it's")).unwrap();
        let ck = |l: &str, s: Shell| check(l, &p, &dir, &cwd, s);
        assert_eq!(ck("ls", Shell::Fish), None);
        assert_eq!(ck("EXIT", Shell::Fish).as_deref(), Some("exit"));
        assert_eq!(ck("MUSIC ON", Shell::Bash).as_deref(), Some("builtin"));
        // RUN without a program is an error the built-in prints.
        assert_eq!(ck("RUN", Shell::Fish).as_deref(), Some("builtin"));
        std::fs::write(
            super::super::control::program_file(&dir),
            "ls -la\necho hi\n\ncd /tmp\n",
        )
        .unwrap();
        assert_eq!(ck("run", Shell::Fish).as_deref(), Some("run\ncd /tmp"));
        assert_eq!(ck("RUN 20", Shell::Bash).as_deref(), Some("run\necho hi"));
        assert_eq!(ck("RUN 50", Shell::Bash).as_deref(), Some("builtin"));
        assert_eq!(
            ck("LOAD \"DOCUMENTS\",8", Shell::Fish).as_deref(),
            Some("run\ncd -- 'Documents'")
        );
        assert_eq!(
            ck("LOAD \"it's\",8", Shell::Bash).as_deref(),
            Some("run\ncd -- 'it'\\''s'")
        );
        assert_eq!(
            ck("LOAD \"it's\",8", Shell::Fish).as_deref(),
            Some("run\ncd -- 'it\\'s'")
        );
        assert_eq!(
            ck("LOAD \"nothing\",8", Shell::Fish).as_deref(),
            Some("builtin")
        );
        let listed: Vec<String> = program(&dir)
            .into_iter()
            .map(|(n, l)| format!("{n} {l}"))
            .collect();
        assert_eq!(listed, vec!["10 ls -la", "20 echo hi", "30 cd /tmp"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_folder_lists_like_a_disk() {
        let p = c64();
        let dir = sandbox("disk").join("games");
        std::fs::create_dir_all(dir.join("Saves")).unwrap();
        std::fs::write(dir.join("readme.txt"), vec![b'x'; 600]).unwrap();
        std::fs::write(dir.join(".hidden"), b"x").unwrap();
        let tool = dir.join("start");
        std::fs::write(&tool, b"#!/bin/sh\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let lines = directory(&dir, &p, 254 * 664);
        assert_eq!(lines[0], "0 \x1b[7m\"GAMES           \" NX 2A\x1b[27m");
        assert_eq!(lines[1], "3    \"readme.txt\"       SEQ");
        assert_eq!(lines[2], "0    \"Saves\"            DIR");
        assert_eq!(lines[3], "1    \"start\"            PRG");
        assert_eq!(lines.last().unwrap(), "664 BLOCKS FREE.");
        assert_eq!(lines.len(), 5);
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn the_start_screen_shows_this_machine_centred() {
        let p = c64();
        let f = Figures::from(
            "MemTotal:       16314284 kB\nMemFree: 1 kB\nMemAvailable:   12641280 kB\n",
            "3700.5 100.0\n",
        );
        assert_eq!(
            (f.ram.as_str(), f.free.as_str(), f.up.as_str()),
            ("16G", "12345 MB", "1:01")
        );
        let out = boot(&p, &f, 55);
        assert!(out.clear);
        assert_eq!(out.lines[0], "");
        assert_eq!(
            out.lines[1],
            format!("{}**** NIRUX RETROMODE C64 ****", " ".repeat(13))
        );
        assert!(out.lines[3]
            .trim_start()
            .starts_with("16G RAM SYSTEM  12345 MB FREE"));
        assert_eq!(out.lines.len(), 7);
        // Too narrow to centre: the text as it is.
        assert_eq!(boot(&p, &f, 10).lines[1], "**** NIRUX RETROMODE C64 ****");
    }

    #[test]
    fn output_is_laid_out_for_each_shell() {
        let out = Out {
            clear: false,
            lines: vec!["A".into(), "B".into()],
        };
        assert_eq!(out.render_fish(), "\r\nA\r\nB");
        assert_eq!(out.render_bash("MUSIC ON"), "MUSIC ON\r\nA\r\nB\r\n");
        assert_eq!(Out::default().render_fish(), "");
        assert_eq!(Out::default().render_bash("X"), "X\r\n");
        let cold = Out {
            clear: true,
            lines: vec!["".into(), "T".into()],
        };
        assert_eq!(cold.render_fish(), "\x1b[H\x1b[2J\x1b[3J\r\nT");
        assert_eq!(
            cold.render_bash("SYS 64738"),
            "\x1b[H\x1b[2J\x1b[3J\r\nT\r\n"
        );
    }

    #[test]
    fn help_lists_the_profile_numbers() {
        let h = help(&c64());
        assert_eq!(h[0], "RETROMODE C64 COMMANDS");
        assert!(h.iter().any(|l| l.starts_with("POKE 53280,0-15")));
        assert!(h.iter().any(|l| l.starts_with("SYS 64738")));
        assert!(h.iter().all(|l| l.chars().count() <= 40), "{h:?}");
    }
}
