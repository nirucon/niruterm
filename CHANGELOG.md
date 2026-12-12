# Changelog

## 0.5.0 (2026-12-12)

- **Nirufont Mono is the default font.** The default family is now
  `Nirufont Mono,JetBrainsMono Nerd Font,JetBrains Mono,DejaVu Sans Mono`, so
  the old fonts remain the fallback on a system without Nirufont. With
  `ligatures = true` and no `font` set, NIRUTERM takes Nirufont Mono Lig
  first. A `font` in config.toml still wins.
- **Nirufont icons on two cells.** A terminal gives a private-use character
  one column; a 2-cell Nirufont icon (git-branch, dir-repo, ...) followed by a
  blank cell is now drawn over both cells at full size instead of shrunk.
- **`NIRUFONT_ICONS`.** NIRUTERM sets `NIRUFONT_ICONS=1` for the programs
  inside when its font draws the Nirufont icons, and `0` when it does not (an
  inherited value is replaced).
- **NIRUPROMPT with Nirufont icons.** When the terminal says it has them
  (`NIRUFONT_ICONS=1`), the nirux, powerline and minimal styles draw the git
  states (branch, staged, changed, untracked, conflicts, ahead, behind,
  stashes, clean), the repository or read-only folder, the exit status, jobs,
  the SSH session, root and the Python environment with Nirufont icons, and
  the powerline arrows from Nirufont. Everywhere else (kitty, the console, a
  font without the icons) the prompt keeps the classic characters it had, so
  it stays readable. The runes, ascii and c64 styles keep their own look.
- New prompt settings in `~/.config/nirux/prompt.toml`: `icons = "auto"`
  (default; `"nirufont"` or `"classic"` decide for good, also as
  `NIRUPROMPT_ICONS`) and `git_untracked = true` (count untracked files with
  the icons; `false` for very large work trees). `niruprompt icons [MODE]`
  shows or sets the mode. The git marks use one `git status --porcelain=v2`
  with the same 150 ms limit as before.

## 0.4.0

- **Session handoff** (`nirux handoff HOST`, NIRULINK 0.2): a terminal comes
  over in the folder it was in. A terminal that ran tmux attaches to the same
  session on the source with `ssh -t HOST tmux attach -t NAME`, live; with
  `nirux handoff HOST --detach-remote` it opens the folder only. The screen
  and the history are never handed over. NIRUTERM answers the NIRULINK app
  contract on `$XDG_RUNTIME_DIR/nirulink/app/PID.sock` (one thread blocked in
  `accept`, no wakeups) and takes a handed-over state at start from
  `NIRULINK_RESTORE`, which it never passes on to the shell. Only safe host
  and session names reach `ssh`.
- Binary 2,120,344 to 2,241,600 bytes (+5.7 %: `serde_json` and the contract
  socket); first frame unchanged within noise (median 66 ms against 84 ms for
  0.3.0 in the same busy Xvfb), RSS 13.1 to 13.2 MB.
- `tests/xvfb.sh` checks the handoff (folder, tmux over SSH with a stand-in
  `ssh`, `--detach-remote`, the dump) and takes `NIRUTERM_TEST_DISPLAY` to
  pick its display.

## 0.3.0

- **Paste protection.** A paste that would run at once (a line break while
  the program has no bracketed paste) or that uses `sudo`, `su`, `doas`,
  `pkexec`, `run0` or pipes text or a download into a shell (`curl ... | sh`,
  `bash <(curl ...)`) waits in a box in the middle of the window, with its
  first six lines: Enter pastes it, Esc (or Ctrl+C) cancels. Ordinary single
  lines are pasted at once; with bracketed paste only the dangerous kinds
  ask, and full-screen programs with bracketed paste (editors) never ask.
  Middle-click, Shift+Insert and dropped files are checked the same way.
  `paste_protection = false` turns it off.
- **New window in the same folder** (Ctrl+Shift+N) now uses the folder the
  shell reports with OSC 7 while the shell is in the foreground, else the
  folder of the program in the foreground, else the shell's. Reports from
  another machine (a shell over SSH) are ignored.
- **NIRUPROMPT** sends OSC 7 with the prompt marks, so NIRUTERM, kitty, foot
  and WezTerm know the shell's folder.
- **The scratchpad remembers its folder.** A window of class `scratchpad`
  (the NIRUWM scratchpad) keeps the folder of its shell in
  `$XDG_STATE_HOME/niruterm/scratchpad-folder` (when the shell reports a new
  one, when the scratchpad is hidden, and on exit) and opens there next time
  unless `--working-directory` is given. Only the path is stored.
  `remember_folder = false` turns it off.
- **Ligatures** for programming fonts, off by default (`ligatures = true`).
  Runs of ASCII symbols in one colour and style are shaped with rustybuzz
  (the font's `calt` and `liga` rules) and drawn on their own cells, so the
  grid never moves; letters are never joined.
- The end-to-end test takes its screenshots with ImageMagick or, when it is
  missing, ffmpeg, and checks the new features.

## 0.2.1

- Commands in fish 4 are named from its C mark (`cmdline_url`), so
  notifications and the copied output know the command line.

## 0.2.0

- History search, shell integration (OSC 133), notifications, keyboard
  hints, urgent bell.

## 0.1.5

- A new picture under a reused id replaces the old one (NPLAY album covers).

## 0.1.4

- SHELL is the shell NIRUTERM runs.

## 0.1.3

- kitty's options (`--class`, `--hold`, a program after the options).

## 0.1.2

- kitty's shell is used when none is set.

## 0.1.1

- The keyboard map is read again when it changes (layout switch, xdotool).

## 0.1.0

- The first release: a terminal on alacritty_terminal with its own
  rendering, the NIRUX palette, the kitty graphics protocol, `icat` and
  NIRUPROMPT.
