//! SID music for RETROMODE (MUSIC ON, MUSIC OFF, MUSIC NEXT): the tunes of
//! a folder (default `~/Music/SID`) in a shuffled order, played by
//! `sidplayfp` the way NIRULOCK plays them: in its own session without a
//! terminal (sidplayfp reads /dev/tty), output to /dev/null, killed when
//! the window ends (`PR_SET_PDEATHSIG`). Stopping never blocks the window:
//! it signals the player's process group, and the music thread reaps it.
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long one tune plays before the next one.
pub const TUNE_SECONDS: u32 = 180;
/// At most this many tunes are looked at, this deep.
const MAX_TUNES: usize = 20_000;
const MAX_DEPTH: usize = 6;

enum Ask {
    On,
    Off,
    Next,
    Quit,
}

pub struct Music {
    send: mpsc::Sender<Ask>,
    pgid: Arc<AtomicI32>,
    playing: bool,
}

/// The first executable `name` on PATH.
pub fn which(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| {
            std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// The `.sid` files under a folder, sorted.
pub fn scan(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(folder.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && depth < MAX_DEPTH {
                stack.push((p, depth + 1));
            } else if p
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x.eq_ignore_ascii_case("sid"))
            {
                out.push(p);
                if out.len() >= MAX_TUNES {
                    out.sort();
                    return out;
                }
            }
        }
    }
    out.sort();
    out
}

/// Title and author from a PSID/RSID header, else the file name.
pub fn tune_name(file: &Path) -> (String, String) {
    let fallback = || {
        file.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let Ok(data) = std::fs::read(file) else {
        return (fallback(), String::new());
    };
    header_names(&data).unwrap_or_else(|| (fallback(), String::new()))
}

/// The name and author fields (32 bytes each at 0x16 and 0x36).
pub fn header_names(data: &[u8]) -> Option<(String, String)> {
    if data.len() < 0x76 || !(data.starts_with(b"PSID") || data.starts_with(b"RSID")) {
        return None;
    }
    let field = |at: usize| -> String {
        let raw = &data[at..at + 32];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(32);
        // Latin-1, as the HVSC writes them.
        raw[..end]
            .iter()
            .map(|&b| char::from(b))
            .collect::<String>()
            .trim()
            .to_string()
    };
    let name = field(0x16);
    (!name.is_empty()).then(|| (name, field(0x36)))
}

/// A shuffled order of `n` tunes from a seed (xorshift; no tune twice in a
/// row across rounds).
pub fn shuffle(n: usize, mut seed: u64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    seed |= 1;
    for i in (1..n).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        order.swap(i, (seed % (i as u64 + 1)) as usize);
    }
    order
}

/// The emulation flag a sidplayfp needs (Void's sidlite-only build).
/// A player that does not know `--help` and starts playing is stopped
/// after a second.
fn engine_flag(program: &Path) -> Option<&'static str> {
    let mut child = Command::new(program)
        .arg("--help")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < Duration::from_secs(1) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let out = child.wait_with_output().ok()?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    let has = |f: &str| text.lines().any(|l| l.split_whitespace().next() == Some(f));
    (!has("--residfp") && !has("--resid") && has("--sidlite")).then_some("--sidlite")
}

fn spawn(program: &Path, engine: Option<&str>, file: &Path) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt;
    let parent = unsafe { libc::getpid() };
    let mut c = Command::new(program);
    c.args(engine)
        .args(["-q", "-os", &format!("-t{TUNE_SECONDS}")])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        c.pre_exec(move || {
            if libc::setsid() < 0
                || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0
                || libc::getppid() != parent
            {
                libc::_exit(127);
            }
            Ok(())
        });
    }
    c.spawn()
}

impl Music {
    /// The music thread, idle until asked to play. The tune that starts is
    /// written to `playing` (the window watches its folder).
    pub fn new(folder: PathBuf, playing: PathBuf) -> Music {
        let (send, receive) = mpsc::channel();
        let pgid = Arc::new(AtomicI32::new(0));
        let group = pgid.clone();
        let _ = std::thread::Builder::new()
            .name("retromode-music".into())
            .spawn(move || player(&folder, &playing, &receive, &group));
        Music {
            send,
            pgid,
            playing: false,
        }
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    pub fn on(&mut self) {
        let _ = self.send.send(Ask::On);
        self.playing = true;
    }

    pub fn off(&mut self) {
        if self.playing {
            let _ = self.send.send(Ask::Off);
            self.signal();
        }
        self.playing = false;
    }

    pub fn next(&mut self) {
        let _ = self.send.send(Ask::Next);
        self.signal();
        self.playing = true;
    }

    fn signal(&self) {
        let g = self.pgid.load(Ordering::Acquire);
        if g > 1 {
            // SAFETY: kill(2) on the player's own process group.
            unsafe { libc::kill(-g, libc::SIGTERM) };
        }
    }
}

impl Drop for Music {
    fn drop(&mut self) {
        let _ = self.send.send(Ask::Quit);
        self.signal();
    }
}

fn player(folder: &Path, playing: &Path, receive: &mpsc::Receiver<Ask>, pgid: &AtomicI32) {
    let mut tunes: Vec<PathBuf> = Vec::new();
    let mut order: Vec<usize> = Vec::new();
    let mut at = 0usize;
    let mut engine: Option<Option<&'static str>> = None;
    let mut on = false;
    let mut failures = 0;
    loop {
        if !on {
            let _ = std::fs::remove_file(playing);
            match receive.recv() {
                Ok(Ask::On) | Ok(Ask::Next) => on = true,
                Ok(Ask::Off) => {}
                Ok(Ask::Quit) | Err(_) => return,
            }
            continue;
        }
        let Some(program) = which("sidplayfp") else {
            on = false;
            continue;
        };
        if tunes.is_empty() {
            tunes = scan(folder);
            if tunes.is_empty() {
                on = false;
                continue;
            }
        }
        if at >= order.len() {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(7);
            let last = order.last().copied();
            order = shuffle(tunes.len(), seed);
            if order.len() > 1 && order.first().copied() == last {
                order.swap(0, 1);
            }
            at = 0;
        }
        let file = tunes[order[at]].clone();
        at += 1;
        let flag = *engine.get_or_insert_with(|| engine_flag(&program));
        let started = Instant::now();
        let mut child = match spawn(&program, flag, &file) {
            Ok(c) => c,
            Err(_) => {
                on = false;
                continue;
            }
        };
        pgid.store(child.id() as i32, Ordering::Release);
        let (title, author) = tune_name(&file);
        let _ = std::fs::write(playing, format!("{title}\t{author}\n"));
        let status = child.wait();
        pgid.store(0, Ordering::Release);
        let mut last = None;
        while let Ok(a) = receive.try_recv() {
            last = Some(a);
        }
        match last {
            Some(Ask::Quit) => return,
            Some(Ask::Off) => {
                on = false;
                failures = 0;
            }
            Some(_) => failures = 0,
            None => {
                // A player that fails at once, again and again, gives up.
                let quick = started.elapsed() < Duration::from_secs(2)
                    && !status.is_ok_and(|s| s.success());
                failures = if quick { failures + 1 } else { 0 };
                if failures >= 5 {
                    on = false;
                    failures = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sid_headers_give_title_and_author() {
        let mut d = b"PSID".to_vec();
        d.resize(0x76, 0);
        d[0x16..0x16 + 8].copy_from_slice(b"Commando");
        d[0x36..0x36 + 11].copy_from_slice(b"Rob Hubbard");
        assert_eq!(
            header_names(&d),
            Some(("Commando".into(), "Rob Hubbard".into()))
        );
        assert_eq!(header_names(b"MP3 file"), None);
    }

    #[test]
    fn the_shuffle_is_a_permutation() {
        for n in [0, 1, 2, 10, 97] {
            let mut o = shuffle(n, 12345);
            o.sort();
            assert_eq!(o, (0..n).collect::<Vec<_>>());
        }
        assert_ne!(shuffle(20, 1), shuffle(20, 2));
    }

    #[test]
    fn the_scan_finds_sid_files_in_folders() {
        let dir = std::env::temp_dir().join(format!("niruterm-sid-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Hubbard")).unwrap();
        std::fs::write(dir.join("a.sid"), b"x").unwrap();
        std::fs::write(dir.join("Hubbard/b.SID"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let found = scan(&dir);
        assert_eq!(found.len(), 2);
        assert!(scan(&dir.join("none")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
