//! How the commands typed in RETROMODE reach its window. The window makes
//! a private folder in the runtime directory (`NIRUTERM_RETRO` inside);
//! a command (`niruterm retro-cmd`, run by the shell) leaves a request file
//! there, and the window, which watches the folder, reads and removes it.
//! The same folder holds the shell's start file, the commands typed so far
//! (LIST and RUN) and the tune that plays. One RETROMODE window runs at a
//! time: its process id is in `niruterm-retromode.pid` beside the folders,
//! which is how the key closes it again.
use std::path::{Path, PathBuf};

/// `$XDG_RUNTIME_DIR`, else a folder of this user in /tmp.
pub fn runtime_base() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_dir())
        .unwrap_or_else(|| {
            let uid = unsafe { libc::getuid() };
            let p = std::env::temp_dir().join(format!("niruterm-{uid}"));
            let _ = std::fs::create_dir_all(&p);
            p
        })
}

/// Makes the private folder of this window (mode 700), and removes the
/// ones left by windows that are gone.
pub fn make_dir(base: &Path) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    if let Ok(entries) = std::fs::read_dir(base) {
        for e in entries.flatten() {
            let name = e.file_name();
            let Some(pid) = name
                .to_str()
                .and_then(|n| n.strip_prefix("niruterm-retro-"))
                .and_then(|p| p.parse::<i32>().ok())
            else {
                continue;
            };
            if !alive(pid) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    let dir = base.join(format!("niruterm-retro-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    Ok(dir)
}

/// A process of this name runs with this id.
pub fn alive(pid: i32) -> bool {
    pid > 1
        && std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .is_ok_and(|c| c.trim() == "niruterm")
}

pub fn pid_file(base: &Path) -> PathBuf {
    base.join("niruterm-retromode.pid")
}

/// The RETROMODE window that runs now, if any.
pub fn running(base: &Path) -> Option<i32> {
    let pid = std::fs::read_to_string(pid_file(base))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    (alive(pid) && pid != std::process::id() as i32).then_some(pid)
}

/// Leaves a request for the window. The name sorts in the order they were
/// made; the file appears whole (written beside, then renamed).
pub fn request(dir: &Path, text: &str) -> std::io::Result<()> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let tmp = dir.join(format!(".req.{pid}"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, dir.join(format!("req.{nanos:024}.{pid}")))
}

/// The requests waiting, oldest first; they are removed.
pub fn take_requests(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("req."))
        })
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok();
            let _ = std::fs::remove_file(&p);
            text.map(|t| t.trim().to_string())
        })
        .collect()
}

/// The commands typed in this window so far, for LIST and RUN.
pub fn program_file(dir: &Path) -> PathBuf {
    dir.join("program")
}

/// The tune that plays: "title\tauthor", written by the window.
pub fn playing_file(dir: &Path) -> PathBuf {
    dir.join("playing")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_arrive_in_order_once() {
        let base = std::env::temp_dir().join(format!("niruterm-ctl-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        // A folder left by a window that is gone is removed.
        let stale = base.join("niruterm-retro-999999999");
        std::fs::create_dir_all(&stale).unwrap();
        let dir = make_dir(&base).unwrap();
        assert!(!stale.exists());
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        request(&dir, "music on").unwrap();
        request(&dir, "colors\n").unwrap();
        assert_eq!(take_requests(&dir), vec!["music on", "colors"]);
        assert!(take_requests(&dir).is_empty());
        assert!(running(&base).is_none());
        std::fs::write(pid_file(&base), "1\n").unwrap();
        assert!(running(&base).is_none());
        let _ = std::fs::remove_dir_all(&base);
    }
}
