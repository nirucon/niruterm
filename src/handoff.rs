//! NIRULINK session handoff (`nirux handoff HOST`): a terminal opens on the
//! machine you sit at in the folder it was in, and a tmux session that ran
//! in it is attached again over SSH.
//!
//! The state is the folder (`~`-relative under the home folder) and, when a
//! tmux client runs in the terminal, the tmux session's name. Nothing that
//! is on the screen or in the history is ever handed over: no scrollback.
//!
//! On the target (`NIRULINK_RESTORE`, read at start):
//! - the terminal starts in the same folder when it exists here;
//! - a tmux session is attached with `ssh -t SOURCE tmux attach -t NAME`,
//!   live on the source; with `--detach-remote` only the folder is opened.

use crate::nirulink_contract::{self as contract, Dump, Restore};
use crate::term::{Probe, Spawn};
use std::sync::Arc;

pub const APP: &str = "niruterm";

/// The file name of a process's program (tmux renames its own process to
/// "tmux: client", so `comm` will not do).
fn proc_exe_name(pid: i32) -> Option<String> {
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    Some(
        exe.file_name()?
            .to_string_lossy()
            .trim_end_matches(" (deleted)")
            .to_string(),
    )
}

fn children(pid: i32) -> Vec<i32> {
    std::fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .collect()
}

fn cmdline(pid: i32) -> Vec<String> {
    std::fs::read(format!("/proc/{pid}/cmdline"))
        .unwrap_or_default()
        .split(|b| *b == 0)
        .filter(|a| !a.is_empty())
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect()
}

/// A tmux client below `pid` (at most four levels down): its command line.
fn tmux_client(pid: i32) -> Option<Vec<String>> {
    let mut level = vec![pid];
    for _ in 0..4 {
        let mut next = Vec::new();
        for p in level {
            for c in children(p) {
                if proc_exe_name(c).as_deref() == Some("tmux") {
                    return Some(cmdline(c));
                }
                next.push(c);
            }
        }
        if next.is_empty() {
            break;
        }
        level = next;
    }
    None
}

/// The session a tmux client command line names: `-t NAME` of `attach`,
/// `-s NAME` of `new`. `None` when it names none (plain `tmux`).
pub fn tmux_session_name(argv: &[String]) -> Option<String> {
    let mut it = argv.iter().skip(1);
    let mut sub = None;
    while let Some(a) = it.next() {
        match a.as_str() {
            // Global options that take a value.
            "-L" | "-S" | "-f" | "-c" | "-T" if sub.is_none() => {
                it.next();
            }
            s if s.starts_with('-') && sub.is_none() => {}
            s if sub.is_none() => sub = Some(s.to_string()),
            "-t" if matches!(
                sub.as_deref(),
                Some("attach" | "attach-session" | "a" | "at")
            ) =>
            {
                return it.next().cloned().filter(|n| safe_name(n));
            }
            "-s" if matches!(sub.as_deref(), Some("new" | "new-session")) => {
                return it.next().cloned().filter(|n| safe_name(n));
            }
            _ => {}
        }
    }
    None
}

/// A session name that can go into a remote command as it is.
fn safe_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && !n.starts_with('-')
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-@".contains(c))
}

/// A host name `ssh` gets as its destination (never an option).
fn safe_host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && !h.starts_with('-')
        && h.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
}

/// This terminal's handoff state.
pub fn state(probe: &Probe) -> serde_json::Value {
    let cwd = probe
        .cwd()
        .map(|d| contract::home_relative(&d).unwrap_or_else(|| d.to_string_lossy().into_owned()));
    let tmux = probe
        .shell_pid()
        .and_then(|shell| {
            // The shell itself may be tmux (`niruterm -e tmux`).
            if proc_exe_name(shell).as_deref() == Some("tmux") {
                Some(cmdline(shell))
            } else {
                tmux_client(shell)
            }
        })
        .map(|argv| serde_json::json!({ "session": tmux_session_name(&argv) }));
    serde_json::json!({ "v": 1, "cwd": cwd, "tmux": tmux })
}

/// Put a handed-over state into the start of this terminal (before the
/// shell starts). Returns a line for the log.
pub fn apply(r: &Restore, spawn: &mut Spawn) -> String {
    let s = &r.state;
    let mut said = Vec::new();
    if let Some(dir) = s
        .get("cwd")
        .and_then(|c| c.as_str())
        .and_then(|c| r.path(c))
        .filter(|d| d.is_dir())
    {
        said.push(format!("in {}", dir.display()));
        spawn.dir = Some(dir);
    }
    if let Some(t) = s.get("tmux").filter(|t| t.is_object()) {
        let name = t
            .get("session")
            .and_then(|n| n.as_str())
            .filter(|n| safe_name(n));
        if r.option("detach_remote") || !safe_host(&r.source) {
            // The folder only: the shell, not the program the source ran.
            spawn.program = None;
            spawn.args.clear();
            said.push("tmux left on the source".into());
        } else {
            let mut args = vec![
                "-t".to_string(),
                r.source.clone(),
                "tmux".into(),
                "attach".into(),
            ];
            if let Some(n) = name {
                args.push("-t".into());
                args.push(n.into());
            }
            said.push(format!("attached to tmux on {}", r.source));
            spawn.program = Some("ssh".into());
            spawn.args = args;
            spawn.shell_env = None;
        }
    }
    said.join(", ")
}

struct Contract {
    probe: Probe,
}

impl contract::Handler for Contract {
    fn dump(&self) -> Dump {
        Dump::one(APP, state(&self.probe))
    }
}

/// Answer handoff requests while the window is open.
pub fn serve(probe: Probe) -> Option<contract::Server> {
    contract::serve(Arc::new(Contract { probe })).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    fn spawn() -> Spawn {
        Spawn {
            shell_env: Some("/bin/bash".into()),
            program: Some("bash".into()),
            args: vec![],
            dir: None,
            scrollback: 100,
            icons: false,
            env: Vec::new(),
            greeting: None,
        }
    }

    #[test]
    fn tmux_session_names_come_from_the_command_line() {
        assert_eq!(tmux_session_name(&v(&["tmux"])), None);
        assert_eq!(tmux_session_name(&v(&["tmux", "a"])), None);
        assert_eq!(
            tmux_session_name(&v(&["tmux", "attach", "-t", "work"])).as_deref(),
            Some("work")
        );
        assert_eq!(
            tmux_session_name(&v(&["tmux", "-L", "x", "new-session", "-d", "-s", "dev.1"]))
                .as_deref(),
            Some("dev.1")
        );
        assert_eq!(
            tmux_session_name(&v(&["tmux", "new", "-s", "a b"])),
            None,
            "unsafe names are dropped"
        );
        assert_eq!(tmux_session_name(&v(&["tmux", "new", "-s", "-x"])), None);
    }

    #[test]
    fn a_tmux_terminal_attaches_over_ssh_or_opens_the_folder_only() {
        let home = std::env::var("HOME").unwrap();
        let mut r = Restore {
            app: APP.into(),
            source: "void3".into(),
            state: json!({"v": 1, "cwd": "~", "tmux": {"session": "work"}}),
            ..Default::default()
        };
        let mut s = spawn();
        apply(&r, &mut s);
        assert_eq!(s.dir.as_deref(), Some(Path::new(&home)));
        assert_eq!(s.program.as_deref(), Some("ssh"));
        assert_eq!(s.args, v(&["-t", "void3", "tmux", "attach", "-t", "work"]));

        r.options
            .insert("detach_remote".into(), serde_json::Value::Bool(true));
        let mut s = spawn();
        apply(&r, &mut s);
        assert_eq!(s.program, None, "the default shell");
        assert_eq!(s.dir.as_deref(), Some(Path::new(&home)));

        // A host name that would be an ssh option is never used.
        r.options.clear();
        r.source = "-oProxyCommand=x".into();
        let mut s = spawn();
        apply(&r, &mut s);
        assert_eq!(s.program, None);

        // Without tmux the command stays; a missing folder is ignored.
        let r = Restore {
            state: json!({"cwd": "~/surely/not/here", "tmux": null}),
            source: "void3".into(),
            ..Default::default()
        };
        let mut s = spawn();
        apply(&r, &mut s);
        assert_eq!(s.program.as_deref(), Some("bash"));
        assert_eq!(s.dir, None);
    }
}
