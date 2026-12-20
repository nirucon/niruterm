//! RETROMODE: NIRUTERM as a home computer of the early eighties. The whole
//! screen, a border around the text, an 8x8 character set at a whole-number
//! scale, a blinking block cursor, READY. after every command, built-in
//! commands of the time (MUSIC, LOAD "$",8, LIST, RUN, POKE, SYS) and the
//! user's real shell for everything else.
//!
//! A machine is a profile (`profile.rs`, data only); the first is `c64`.
//! `niruterm retromode [PROFILE]` opens it (`nirux retromode`, Super+Ctrl+R),
//! `--toggle` closes the one that is open instead.
//!
//! Settings in `~/.config/niruterm/retromode.toml` (NIRUSETTINGS:
//! Appearance > RETROMODE):
//!
//! ```toml
//! profile = "last"          # or a profile name: the one a bare start opens
//! scale = 0                 # 0 picks it from the screen height, else 1-16
//! crt = true                # scan lines and a soft glow
//! music_on_start = false    # MUSIC ON at once
//! music_folder = "~/Music/SID"
//! ```
pub mod command;
pub mod control;
pub mod glyphs;
pub mod layout;
pub mod music;
pub mod profile;
pub mod shell;
pub mod state;

use std::path::{Path, PathBuf};

/// The settings of RETROMODE.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// "last" or a profile name.
    pub profile: String,
    /// 0 is automatic.
    pub scale: i32,
    pub crt: bool,
    pub music_on_start: bool,
    pub music_folder: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            profile: "last".into(),
            scale: 0,
            crt: true,
            music_on_start: false,
            music_folder: "~/Music/SID".into(),
        }
    }
}

pub fn config_path() -> PathBuf {
    crate::palette::config_home().join("niruterm/retromode.toml")
}

impl Config {
    pub fn parse(text: &str) -> Config {
        let mut c = Config::default();
        let Ok(v) = text.parse::<toml::Value>() else {
            return c;
        };
        if let Some(p) = v.get("profile").and_then(|x| x.as_str()) {
            if p == "last" || profile::valid_name(p) {
                c.profile = p.to_string();
            }
        }
        if let Some(n) = v.get("scale").and_then(|x| x.as_integer()) {
            c.scale = n.clamp(0, 16) as i32;
        }
        if let Some(b) = v.get("crt").and_then(|x| x.as_bool()) {
            c.crt = b;
        }
        if let Some(b) = v.get("music_on_start").and_then(|x| x.as_bool()) {
            c.music_on_start = b;
        }
        if let Some(f) = v
            .get("music_folder")
            .and_then(|x| x.as_str())
            .filter(|f| !f.trim().is_empty())
        {
            c.music_folder = f.to_string();
        }
        c
    }

    pub fn load() -> Config {
        std::fs::read_to_string(config_path())
            .map(|t| Config::parse(&t))
            .unwrap_or_default()
    }

    pub fn music_folder(&self) -> PathBuf {
        match self.music_folder.strip_prefix("~/") {
            Some(rest) => crate::palette::home().join(rest),
            None if self.music_folder == "~" => crate::palette::home(),
            None => PathBuf::from(&self.music_folder),
        }
    }
}

/// The profile a start opens: the one named, else the setting, else the
/// one used last, else c64.
pub fn choose_profile(named: Option<&str>, config: &Config, state: &state::State) -> String {
    if let Some(n) = named {
        return n.to_string();
    }
    if config.profile != "last" {
        return config.profile.clone();
    }
    state.profile.clone().unwrap_or_else(|| "c64".into())
}

/// The columns of the terminal on standard output.
fn columns() -> usize {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    // SAFETY: TIOCGWINSZ fills a winsize.
    let ok = unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) } == 0;
    if ok && ws.ws_col > 0 {
        ws.ws_col as usize
    } else {
        std::env::var("COLUMNS")
            .ok()
            .and_then(|c| c.parse().ok())
            .unwrap_or(40)
    }
}

/// `niruterm retro-cmd ...`: the built-ins, run by the shell inside a
/// RETROMODE window. Returns the exit status.
pub fn helper(args: Vec<String>) -> i32 {
    let dir = std::env::var_os("NIRUTERM_RETRO").map(PathBuf::from);
    let name = std::env::var("NIRUTERM_RETRO_PROFILE").unwrap_or_else(|_| "c64".into());
    let (Some(dir), Ok(p)) = (dir, profile::load(&name)) else {
        eprintln!("niruterm retro-cmd: only inside RETROMODE (niruterm retromode)");
        return 2;
    };
    let mut check = false;
    let mut echo = false;
    let mut shell = command::Shell::Fish;
    let mut it = args.into_iter();
    let mut line = String::new();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--check" => check = true,
            "--echo" => {
                echo = true;
                shell = command::Shell::Bash;
            }
            "--shell" => {
                shell = match it.next().as_deref() {
                    Some("bash") => command::Shell::Bash,
                    _ => command::Shell::Fish,
                }
            }
            "--boot" => {
                let out = command::boot(&p, &command::Figures::read(), columns());
                // The prompt follows on the line after the last one.
                print!("{}\r\n", out.render_fish());
                return 0;
            }
            "--" => {
                line = it.collect::<Vec<_>>().join(" ");
                break;
            }
            _ => {
                eprintln!("niruterm retro-cmd: unknown option {a}");
                return 2;
            }
        }
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| crate::palette::home());
    if check {
        return match command::check(&line, &p, &dir, &cwd, shell) {
            Some(answer) => {
                println!("{answer}");
                0
            }
            None => 1,
        };
    }
    let Some(cmd) = command::parse(&line, &p) else {
        return 1;
    };
    let cx = command::Context {
        profile: &p,
        dir: &dir,
        cwd: &cwd,
        cols: columns(),
    };
    let out = command::run(&cmd, &cx);
    let text = if echo {
        out.render_bash(&line)
    } else {
        out.render_fish()
    };
    use std::io::Write;
    let mut o = std::io::stdout();
    let _ = o.write_all(text.as_bytes());
    let _ = o.flush();
    0
}

/// What `niruterm retromode` asked for.
pub struct Start {
    pub profile: Profile,
    pub config: Config,
    pub dir: PathBuf,
    pub colors: profile::Colors,
}

pub use profile::Profile;

/// `niruterm retromode [PROFILE] [--toggle] [--list]`: prepares the window
/// (or closes the open one). `Ok(None)`: nothing more to do.
pub fn start(args: &[String], spawn: &mut crate::term::Spawn) -> Result<Option<Start>, String> {
    let mut named = None;
    let mut toggle = false;
    for a in args {
        match a.as_str() {
            "--toggle" => toggle = true,
            "--list" => {
                for n in profile::names() {
                    println!("{n}");
                }
                return Ok(None);
            }
            "--help" | "-h" => {
                println!(
                    "niruterm retromode [PROFILE] [--toggle] [--list]\n  \
                     A fullscreen retro terminal. PROFILE: {} (default: the one used last).\n  \
                     --toggle closes the open RETROMODE window instead of opening another.\n  \
                     Type HELP inside for the commands.",
                    profile::names().join(", ")
                );
                return Ok(None);
            }
            other if !other.starts_with('-') && named.is_none() => named = Some(other.to_string()),
            other => return Err(format!("retromode: unknown option {other}")),
        }
    }
    let base = control::runtime_base();
    if let Some(pid) = control::running(&base) {
        if toggle {
            // SAFETY: a signal to the RETROMODE window this user runs.
            unsafe { libc::kill(pid, libc::SIGTERM) };
            return Ok(None);
        }
    }
    let config = Config::load();
    let state_file = state::path();
    let mut st = state::State::load(&state_file);
    let name = choose_profile(named.as_deref(), &config, &st);
    let p = profile::load(&name)?;
    if st.profile.as_deref() != Some(name.as_str()) {
        st.profile = Some(name.clone());
        let _ = st.save(&state_file);
    }
    let colors = st.colors_for(&p);
    let dir = control::make_dir(&base).map_err(|e| format!("retromode: {e}"))?;
    let _ = std::fs::write(
        control::pid_file(&base),
        format!("{}\n", std::process::id()),
    );
    // The user's shell when it is fish or bash, else bash.
    let wanted = spawn
        .program
        .clone()
        .or_else(|| std::env::var("SHELL").ok())
        .unwrap_or_else(|| "bash".into());
    let (kind, program) = match shell::kind(&wanted) {
        Some(k) => (k, wanted),
        None => (shell::Kind::Bash, "bash".to_string()),
    };
    let bin = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "niruterm".into());
    let (program, args) =
        shell::prepare(kind, &program, &bin, &dir, &p).map_err(|e| format!("retromode: {e}"))?;
    spawn.program = Some(program);
    spawn.args = args;
    spawn
        .env
        .push(("NIRUTERM_RETRO".into(), dir.to_string_lossy().into_owned()));
    spawn
        .env
        .push(("NIRUTERM_RETRO_PROFILE".into(), p.name.clone()));
    Ok(Some(Start {
        profile: p,
        config,
        dir,
        colors,
    }))
}

/// Removes the window's folder and its process id file when it closes.
pub fn finish(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    let base = control::runtime_base();
    if std::fs::read_to_string(control::pid_file(&base))
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        == Some(std::process::id())
    {
        let _ = std::fs::remove_file(control::pid_file(&base));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_with_defaults_and_limits() {
        assert_eq!(Config::parse(""), Config::default());
        let c = Config::parse(
            "profile = \"c64\"\nscale = 40\ncrt = false\nmusic_on_start = true\nmusic_folder = \"/srv/sid\"\n",
        );
        assert_eq!(c.profile, "c64");
        assert_eq!(c.scale, 16);
        assert!(!c.crt && c.music_on_start);
        assert_eq!(c.music_folder(), PathBuf::from("/srv/sid"));
        assert_eq!(Config::parse("profile = \"../x\"").profile, "last");
        assert!(Config::default().music_folder().ends_with("Music/SID"));
    }

    #[test]
    fn a_bare_start_opens_the_profile_used_last() {
        let mut st = state::State::default();
        let mut c = Config::default();
        assert_eq!(choose_profile(None, &c, &st), "c64");
        st.profile = Some("amber".into());
        assert_eq!(choose_profile(None, &c, &st), "amber");
        assert_eq!(choose_profile(Some("c64"), &c, &st), "c64");
        c.profile = "c64".into();
        assert_eq!(choose_profile(None, &c, &st), "c64");
    }
}
