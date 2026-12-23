//! NIRUGREET: the NIRUX login banner and terminal greeting.
//!
//!   nirugreet [--full|--compact] [--style retro|runes|text]   show it now
//!   nirugreet auto [--login]     the shell hook: decides whether to show
//!   nirugreet preview            all three styles, full and compact
//!   nirugreet refresh [--loop S] (root, a timer) failed services -> state file
//!   nirugreet info               what it knows, as key=value lines
//!
//! More options: --colors theme|classic, --type auto|workstation|laptop|
//! server, --tagline TEXT, --ascii, --no-color, --width N, --time.
//!
//! The machine's settings: /etc/nirux/greet.toml (NIRUGREET_CONFIG for
//! tests). The terminal greeting of the user: `greeting` in
//! ~/.config/niruterm/config.toml. NO_COLOR turns colour off.
#[path = "../greet/mod.rs"]
mod greet;

use greet::info::{self, Kind};
use greet::{Caps, ColorMode, Greeting, Machine, Size, Style};
use std::io::Write;

const HELP: &str = "nirugreet: the NIRUX login banner and terminal greeting

usage: nirugreet [--full|--compact] [--style retro|runes|text] [options]
       nirugreet auto [--login]     (the shell hook; prints only when it should)
       nirugreet preview            (every style, full and compact)
       nirugreet refresh [--loop SECONDS]   (root: failed services for the banner)
       nirugreet info

options: --colors theme|classic  --type auto|workstation|laptop|server
         --tagline TEXT  --ascii  --no-color  --width N  --time
settings: /etc/nirux/greet.toml (machine), greeting = compact|full|off in
          ~/.config/niruterm/config.toml (terminal windows)";

struct Opts {
    size: Option<Size>,
    style: Option<Style>,
    ascii: bool,
    no_color: bool,
    width: Option<usize>,
    time: bool,
    login: bool,
    loop_secs: Option<u64>,
}

fn main() {
    let started = std::time::Instant::now();
    let mut args = std::env::args().skip(1).peekable();
    let mut cmd = "show".to_string();
    if let Some(a) = args.peek() {
        if !a.starts_with('-') {
            cmd = args.next().unwrap_or_default();
        }
    }
    let mut machine = greet::load_machine(&greet::machine_file());
    let mut o = Opts {
        size: None,
        style: None,
        ascii: false,
        no_color: false,
        width: None,
        time: false,
        login: false,
        loop_secs: None,
    };
    while let Some(a) = args.next() {
        let mut value = |name: &str| -> String {
            args.next().unwrap_or_else(|| {
                eprintln!("nirugreet: {name} needs a value");
                std::process::exit(2)
            })
        };
        match a.as_str() {
            "--full" => o.size = Some(Size::Full),
            "--compact" => o.size = Some(Size::Compact),
            "--style" => {
                let v = value("--style");
                o.style =
                    Some(Style::parse(&v).unwrap_or_else(|| {
                        bad(&format!("unknown style {v} (retro, runes, text)"))
                    }));
            }
            "--colors" | "--colours" => {
                machine.retro_colors = match value("--colors").as_str() {
                    "classic" => greet::RetroColors::Classic,
                    "theme" => greet::RetroColors::Theme,
                    v => bad(&format!("unknown colours {v} (theme, classic)")),
                }
            }
            "--type" => {
                let v = value("--type");
                machine.kind = if v == "auto" {
                    None
                } else {
                    Some(Kind::parse(&v).unwrap_or_else(|| bad(&format!("unknown type {v}"))))
                };
            }
            "--tagline" => machine.tagline = greet::clean(&value("--tagline"), 60),
            "--ascii" => o.ascii = true,
            "--no-color" | "--no-colour" => o.no_color = true,
            "--width" => o.width = value("--width").parse().ok(),
            "--time" => o.time = true,
            "--login" => o.login = true,
            "--loop" => o.loop_secs = value("--loop").parse().ok(),
            "--version" | "-V" => {
                println!("nirugreet {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!("{HELP}");
                return;
            }
            other => bad(&format!("unknown option {other} (see --help)")),
        }
    }
    let code = match cmd.as_str() {
        "show" => {
            let size = o.size.unwrap_or(Size::Full);
            print(&machine, o.style.unwrap_or(machine.style), size, &o);
            0
        }
        "auto" => auto(&machine, &o),
        "preview" => {
            preview(&machine, &o);
            0
        }
        "refresh" => refresh(o.loop_secs),
        "info" => {
            show_info(&machine);
            0
        }
        "help" => {
            println!("{HELP}");
            0
        }
        other => bad(&format!("unknown command {other} (see --help)")),
    };
    if o.time {
        eprintln!(
            "nirugreet: {:.2} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    std::process::exit(code);
}

fn bad(msg: &str) -> ! {
    eprintln!("nirugreet: {msg}");
    std::process::exit(2)
}

fn caps(o: &Opts) -> Caps {
    let mut c = Caps::detect();
    if let Some(w) = o.width {
        c.cols = w.max(20);
    }
    if o.ascii {
        c.unicode = false;
    }
    if o.no_color {
        c.color = ColorMode::None;
    }
    c
}

fn print(machine: &Machine, style: Style, size: Size, o: &Opts) {
    let lines = greet::greet(machine, style, size, caps(o));
    let mut out = String::new();
    for l in lines {
        out.push_str(&l);
        out.push('\n');
    }
    let _ = std::io::stdout().lock().write_all(out.as_bytes());
}

fn isatty(fd: i32) -> bool {
    unsafe { libc::isatty(fd) == 1 }
}

/// The shell hook. Shows the login banner for an interactive login on the
/// console or over SSH, the compact greeting in a new kitty window, and
/// nothing anywhere else: never without a terminal (scp, rsync, sftp, git,
/// `ssh host command`), never in tmux or screen, never twice.
fn auto(machine: &Machine, o: &Opts) -> i32 {
    let env = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
    if env("NIRUGREET_SHOWN") || env("TMUX") || env("STY") || env("NIRUGREET_OFF") {
        return 0;
    }
    if !(isatty(0) && isatty(1)) {
        return 0;
    }
    let term = std::env::var("TERM").unwrap_or_default();
    if term.is_empty() || term == "dumb" {
        return 0;
    }
    let ssh = env("SSH_CONNECTION") || env("SSH_TTY") || env("SSH_CLIENT");
    let console = tty_name().is_some_and(|t| is_console(&t));
    if o.login && (ssh || console) {
        if !machine.login_banner {
            return 0;
        }
        print(machine, machine.style, o.size.unwrap_or(Size::Full), o);
        return 0;
    }
    // A kitty window on this desktop (NIRUTERM draws its own greeting).
    if !ssh && env("KITTY_WINDOW_ID") && std::env::var("TERM_PROGRAM").as_deref() != Ok("niruterm")
    {
        if terminal_is_special() {
            return 0;
        }
        let size = match greet::user_greeting() {
            Greeting::Off => return 0,
            Greeting::Full => Size::Full,
            Greeting::Compact => Size::Compact,
        };
        print(machine, machine.style, o.size.unwrap_or(size), o);
    }
    0
}

fn tty_name() -> Option<String> {
    let p = unsafe { libc::ttyname(0) };
    if p.is_null() {
        return None;
    }
    Some(
        unsafe { std::ffi::CStr::from_ptr(p) }
            .to_string_lossy()
            .into_owned(),
    )
}

/// The Linux console (tty1 to tty63, the serial console), not a PTY.
fn is_console(t: &str) -> bool {
    t == "/dev/console"
        || t.strip_prefix("/dev/tty")
            .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()) || n.starts_with('S'))
}

/// The terminal around this shell is a scratchpad or dropdown (kitty
/// started with `--class scratchpad`): no greeting there.
fn terminal_is_special() -> bool {
    let mut pid = unsafe { libc::getppid() };
    for _ in 0..3 {
        if pid <= 1 {
            break;
        }
        let Ok(raw) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
            break;
        };
        let args: Vec<String> = raw
            .split(|b| *b == 0)
            .map(|a| String::from_utf8_lossy(a).to_lowercase())
            .collect();
        let is_terminal = args
            .first()
            .is_some_and(|a| a.ends_with("kitty") || a.contains("/kitty"));
        if is_terminal {
            return special_args(&args);
        }
        pid = parent_of(pid).unwrap_or(0);
    }
    false
}

fn special_args(args: &[String]) -> bool {
    let special = |v: &str| v.contains("scratch") || v.contains("dropdown") || v.contains("quake");
    args.windows(2)
        .any(|w| matches!(w[0].as_str(), "--class" | "--name") && special(&w[1]))
        || args.iter().any(|a| {
            a.strip_prefix("--class=")
                .or_else(|| a.strip_prefix("--name="))
                .is_some_and(special)
        })
}

fn parent_of(pid: i32) -> Option<i32> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    s.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn preview(machine: &Machine, o: &Opts) {
    let c = caps(o);
    for s in Style::ALL {
        let mut m = machine.clone();
        m.style = s;
        let mut out = format!("\n  {} (full)\n\n", s.name().to_uppercase());
        for l in greet::greet(&m, s, Size::Full, c) {
            out.push_str(&l);
            out.push('\n');
        }
        out.push_str(&format!("\n  {} (compact)\n\n", s.name().to_uppercase()));
        for l in greet::greet(&m, s, Size::Compact, c) {
            out.push_str(&l);
            out.push('\n');
        }
        let _ = std::io::stdout().lock().write_all(out.as_bytes());
    }
}

/// Writes the failed services for the banner; with --loop it repeats
/// (runit has no timers). Needs root to see every service.
fn refresh(loop_secs: Option<u64>) -> i32 {
    let path = std::path::Path::new(info::STATE_FILE);
    loop {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let state = info::refresh_state(now);
        let ok = (|| -> std::io::Result<()> {
            let dir = path.parent().unwrap_or(std::path::Path::new("/run"));
            std::fs::create_dir_all(dir)?;
            let tmp = dir.join(".greet-state.tmp");
            std::fs::write(&tmp, &state)?;
            std::fs::rename(&tmp, path)
        })();
        if let Err(e) = ok {
            eprintln!("nirugreet: could not write {}: {e}", path.display());
            if loop_secs.is_none() {
                return 1;
            }
        }
        match loop_secs {
            Some(s) => std::thread::sleep(std::time::Duration::from_secs(s.max(30))),
            None => return 0,
        }
    }
}

fn show_info(machine: &Machine) {
    let mut i = info::gather();
    let detected = info::detect_kind();
    i.kind = Some(machine.kind.unwrap_or(detected));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let warnings = info::warnings(&i, now);
    println!("host={}", i.host);
    println!("style={}", machine.style.name());
    println!("type={}", i.kind.map(|k| k.name()).unwrap_or(""));
    println!("type_detected={}", detected.name());
    println!("tagline={}", machine.tagline);
    println!("login_banner={}", machine.login_banner);
    println!("warnings_shown={}", machine.warnings);
    println!("os={}", i.os);
    println!("kernel={}", i.kernel);
    println!(
        "temp={}",
        i.temp.map(|t| format!("{t:.0}")).unwrap_or_default()
    );
    println!("fan={}", i.fan.map(|t| t.to_string()).unwrap_or_default());
    for d in &i.disks {
        println!("disk={} {}%", d.mount, d.percent());
    }
    println!("lan={}", i.lan.unwrap_or_default());
    println!("tailscale={}", i.tailscale.unwrap_or_default());
    if let Some(b) = i.battery {
        println!(
            "battery={}% {} health {}",
            b.percent,
            b.status,
            b.health.map(|h| h.to_string()).unwrap_or_default()
        );
    }
    println!("nirux={}", i.nirux.unwrap_or_default());
    for w in warnings {
        println!("warning={:?} {}", w.level, w.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consoles() {
        assert!(is_console("/dev/tty1"));
        assert!(is_console("/dev/ttyS0"));
        assert!(is_console("/dev/console"));
        assert!(!is_console("/dev/pts/3"));
    }

    #[test]
    fn scratchpads() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(special_args(&v(&["kitty", "--class", "scratchpad"])));
        assert!(special_args(&v(&["kitty", "--class=dropdown"])));
        assert!(!special_args(&v(&["kitty"])));
        assert!(!special_args(&v(&["kitty", "--class", "kitty"])));
    }
}
