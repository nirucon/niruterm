# Changelog

## 0.8.0 (2026-12-29)

### Fixed

- Pictures fill the box a program asks for, as in kitty: with both columns
  and rows (`c=` and `r=`) a picture is stretched to exactly that box, also
  when it is smaller (it was drawn at its own size in the corner); with one
  of them it is scaled up as well as down, keeping its aspect. NIRUAUVI in
  a terminal now fills the window.
- A picture placed again under the same placement id (`p=`) replaces the
  last placement, as in kitty. Every frame of an animation used to add one,
  so NIRUAUVI made NIRUTERM draw more and more pictures per frame until it
  used a whole core. Deleting with `d=i` and `p=` removes only that
  placement.

### Faster

- Enlarged opaque pictures are drawn straight onto the window with bilinear
  filtering (no scaled copy, in bands on up to four cores for a large
  window), the background under them is not filled first, opaque rows are
  copied without blending, and raw RGB frames are not premultiplied. Scaled
  copies are kept only for pictures on screen.
- Pictures are read and decoded before the terminal is locked, so a large
  one no longer holds up drawing. The frames of an animation reuse the
  memory of the frame they replace.
- NIRUAUVI at 60 frames a second in a 3440x1440 window: every frame is
  drawn, in about 4 ms plus 4 ms to put it on screen (measured on urdr).
- `NIRUTERM_TIMING=1` also prints, every five seconds while drawing, the
  frames drawn per second and the time spent drawing and presenting.

## 0.7.1 (2026-12-23)

### Fixed

- NIRUGREET shows the fan of a Mac mini (applesmc keeps its readings in the
  hwmon device folder).

## 0.7.0 (2026-12-23)

- **NIRUGREET,** the NIRUX login banner and terminal greeting: a new program,
  `nirugreet`, in the release. A login on the console or over SSH gets a
  banner about the machine (system, uptime and load, heat and fan, memory,
  disks, LAN and Tailscale address, battery, the NIRUX version) and either
  "all well" or the warnings: failed services, a reboot that is due, a disk
  nearly full, a worn battery, a newer NIRUX, lines in /run/nirux/health.
  Three looks for the name, set per machine in /etc/nirux/greet.toml: RETRO
  (the default, a chunky pixel font with an 8-bit header, raster bars and
  READY.; theme or classic colours), RUNES (a shadowed block name and the
  name in Elder Futhark) and TEXT. A compact form has two lines. Everything
  is read locally in about a millisecond; a narrow terminal gets the compact
  form, the Linux console ASCII, NO_COLOR no colour. Nothing is printed
  without a terminal (scp, sftp, rsync, git and commands over SSH stay
  clean), in tmux or twice.
- **A new window greets you:** NIRUTERM draws the compact greeting into the
  window before the shell starts (`greeting = "compact"`, `"full"` or
  `"off"` in config.toml). Not in the scratchpad, a window that runs a
  command or a handoff. The shells inside see `NIRUGREET_SHOWN=1`.
- RETROMODE's start screen names the machine and its state
  (`OTHALA WORKSTATION  ALL WELL`, `{machine}` in a profile).
- NIRUPROMPT's bash code shows the greeting in a new kitty window.
- `tools/greet-install.sh` sets it up on a machine without NIRUX.

## 0.6.0 (2026-12-20)

- **RETROMODE.** `niruterm retromode [PROFILE]` turns NIRUTERM into a home
  computer of the early eighties: the whole screen, a border around the
  text, light blue on blue, a blinking block cursor and READY. above the
  cursor when a command has finished. The first profile is `c64`; a profile
  is a TOML file (palette, colours, character set, border, start screen,
  READY text, built-in commands), so other machines can be added as data,
  and a file in `~/.config/niruterm/retromode/` replaces or adds one.
- **NIRUPIX 8,** an original 8x8 character set with upper and lower case
  (and the Swedish letters), drawn at a whole-number scale chosen from the
  screen height (about 30 rows) with as many columns as fit the width, so a
  wide screen gets more of them. Ctrl+Plus and Ctrl+Minus change the scale,
  Ctrl+0 picks it again. Colours of programs are drawn with the 16 colours
  of the profile.
- **The CRT look** (on by default, `crt = false` turns it off): scan lines
  and a soft glow to the right of every lit pixel. Both are drawn with the
  frame, so an idle screen uses no CPU; the blinking cursor redraws only its
  own cell.
- **Your own shell** (fish or bash with their configuration; bash for other
  shells) runs every line. Built-ins, in any case: MUSIC ON, MUSIC OFF,
  MUSIC NEXT (SID tunes from `~/Music/SID` with sidplayfp; they stop when the
  screen locks and when the window closes), LOAD "$",8 (the folder as a disk
  directory), LOAD "NAME",8 (into a folder), LIST (the commands typed so far
  as program lines), RUN and RUN 20, POKE 53280,X / 53281,X / 646,X (border,
  background and text colour, kept for the next session), RETRO RESET, SYS
  64738 (cold start), HELP and EXIT.
- The start screen shows this machine: `**** NIRUX RETROMODE C64 ****` and
  its memory and free memory.
- `niruterm retromode --toggle` closes the open RETROMODE window (NIRUWM's
  Super+Ctrl+R); `--list` names the profiles. Settings in
  `~/.config/niruterm/retromode.toml`: `profile`, `scale`, `crt`,
  `music_on_start`, `music_folder`.
- tests/retromode.sh: RETROMODE end to end in a private Xvfb for bash and
  fish (colours, built-ins, music with a silent stand-in player, the lock,
  the scale, idle CPU, the toggle).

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
