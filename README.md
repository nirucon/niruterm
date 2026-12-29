# NIRUTERM

The terminal of the NIRU suite: fast, light, with pictures and the NIRUX theme.

**Status: beta** · Part of the [NIRUX](https://github.com/nirucon/nirux) suite · [MIT License](LICENSE)

## About

NIRUTERM opens in a few hundredths of a second and uses 12 to 25 MB of
memory. It is built on `alacritty_terminal`, the well-tested terminal engine
of Alacritty, so programs such as vim, htop, tmux, less, OpenCode and Claude
Code behave as they do in any good terminal. Everything on screen is drawn by
NIRUTERM itself on X11, like the other NIRU programs: the colours are the
NIRUX theme (the palette NIRUX writes for kitty), and it changes with the
theme live.

| | NIRUTERM | kitty |
|---|---|---|
| Window shown | about 40 ms | Python and OpenGL start first |
| 2,000,000 lines of output | 763 ms | 1,432 ms |
| Memory | 12 to 25 MB | more than 100 MB |
| Idle CPU | none | none |

Measured on the same machine in the same X server (Debian 13).

## Features

- **Pictures** through the kitty graphics protocol, the one `icat`, yazi,
  ranger, timg and chafa use: `niruterm icat photo.jpg` (PNG, JPEG, WebP, GIF,
  SVG, the first page of a PDF, a frame of a video). Sizes follow kitty: a
  picture given both columns and rows (`c=`, `r=`) is stretched to exactly
  that box, one of them keeps the aspect (scaled up or down), neither shows
  it at its own size. Enlarging is bilinear, shrinking a box filter, and a
  program that replaces a picture every frame under the same placement id
  (NIRUAUVI's visualiser) is drawn straight onto the window at 60 frames a
  second.
- **Exact box drawing:** lines, blocks, shades and powerline arrows are drawn
  as pixels, so frames join without gaps at every size.
- **Text:** bold, italic, every underline style (curly too), strike, dim,
  wide characters (CJK), combining marks, a fallback font for any missing
  character, true colour and the 256 colours.
- **Keyboard:** the xterm encoding programs expect, and the Swedish dead keys
  (`~` `^` `´` `` ` `` `¨`) work as on the desktop.
- **Mouse:** select to copy, double-click a word, triple-click a line,
  Shift+click to extend, middle-click to paste, the wheel for the history;
  programs that use the mouse (vim, htop) get it, and Shift overrides them.
- **Clipboard** shared with every program (CLIPBOARD and the selection), safe
  bracketed paste, OSC 52 from programs over SSH.
- **Paste protection:** a paste that would run at once (a line break while
  the program has no bracketed paste) or that uses `sudo`, `su`, `doas`,
  `pkexec` or pipes a download into a shell (`curl ... | sh`) is shown in a
  box with its first lines: Enter pastes it, Esc cancels. A single ordinary
  line is pasted at once, as is any paste into a shell with bracketed paste
  unless it is one of the dangerous kinds; full-screen programs with
  bracketed paste (editors) are never interrupted. Middle-click and
  Shift+Insert are checked the same way.
- **New window in the same folder:** Ctrl+Shift+N opens a NIRUTERM in the
  folder the shell is in: the one it reports (OSC 7, sent by NIRUPROMPT and
  fish), else the folder of the program in the foreground.
- **Session handoff:** `nirux handoff HOST` brings a terminal over in the
  folder it was in, and a tmux session that ran in it is attached again over
  SSH (`--detach-remote`: the folder only). The screen and the history stay
  on the source.
- **The scratchpad remembers its folder:** the NIRUWM scratchpad
  (`niruterm --class scratchpad`) opens in the folder it had last, after a
  restart or a new login. Only the path is kept, in
  `~/.local/state/niruterm/scratchpad-folder`.
- **Ligatures** for programming fonts (Nirufont Mono Lig, JetBrains Mono,
  Fira Code, Cascadia Code), off by default: `ligatures = true` joins operators such as `->`,
  `=>`, `!=`, `===`, `<=` and `&&` with the font's own rules. Only runs of
  symbols are joined, never letters, and every glyph stays on its cells.
- **Links:** Ctrl+click opens a URL or an OSC 8 link.
- **Keyboard hints:** Ctrl+Shift+E puts a letter on every link and file
  path on the screen; typing it opens a link with `xdg-open` and a
  `path:line` (compiler errors, grep output) in your editor at that line.
  The label in capitals types the link or path at the prompt instead.
- **Search the history:** Ctrl+Shift+F opens a search bar; every match in
  the history and on the screen is highlighted. Lower case finds either
  case, a capital letter makes the search exact.
- **Shell integration** through the prompt marks of OSC 133 (as kitty, foot
  and WezTerm): jump between prompts with Ctrl+Shift+Up and Down, copy the
  output of the last command with Ctrl+Shift+G. NIRUPROMPT sends the marks
  for bash and fish.
- **Notifications:** a command that ran for 10 seconds or more and ends
  while the window is not focused sends a desktop notification (to
  NIRUNOTIFY or any notification service), with its exit status.
- **Bell:** when the window is not focused, a bell marks it urgent, so
  NIRUWM and NIRUBAR show its workspace; focusing it clears the mark.
- **Drop files** on the window to type their paths, quoted for the shell.
- **History** of 10,000 lines (configurable), with its position shown while
  scrolled back.

## Using it

```text
niruterm [--working-directory DIR] [--title TITLE] [--class NAME] [--hold] [-e] [PROGRAM ARGS...]
niruterm icat [--width COLS] FILE...
```

kitty's options are understood (`--class`, `--hold`, `--directory`, a program
right after the options; `-o` is ignored), so `kitty` can be replaced by
`niruterm` in a command and window rules for its class keep working.

| Keys | |
|---|---|
| Ctrl+Shift+C, Ctrl+Shift+V | copy, paste |
| Shift+Insert, middle-click | paste the selection |
| Enter, Esc | paste or cancel a paste that waits in its box |
| Ctrl+Shift+N | new window in the same folder |
| Ctrl+Shift+Plus, Minus, 0 | font size |
| Shift+PgUp, PgDn, Home, End | history |
| Ctrl+click | open a link |
| Ctrl+Shift+F | search the history: Enter (or Up) the match above, Shift+Enter (or Down) the one below, Esc closes |
| Ctrl+Shift+E | hints: type a label to open it, the label in capitals to type it, Esc cancels |
| Ctrl+Shift+Up, Down | the previous or next prompt |
| Ctrl+Shift+G | copy the output of the last command |

The prompt keys need a shell that sends the OSC 133 marks: bash or fish with
`niruprompt install`, or fish 4, which sends them itself.

## Configuration

`~/.config/niruterm/config.toml` (every key is optional):

```toml
font = "Nirufont Mono"             # a fontconfig family (default: Nirufont Mono, then JetBrains Mono)
font_size = 12.0                    # points; kitty's size when unset
padding = 10
line_height = 1.0
shell = "fish"                      # kitty's shell, else the login shell
scrollback = 10000
cursor = "beam"                     # beam, block or underline
cursor_blink = false
copy_on_select = true
notify_after = 10                   # seconds; 0 turns notifications off
editor = "nvim"                     # for path:line hints; else $VISUAL, $EDITOR
paste_protection = true             # ask before a paste that runs at once or uses sudo
ligatures = false                   # programming ligatures (->, !=, =>) from the font
remember_folder = true              # the scratchpad opens in its last folder
greeting = "compact"                # compact, full or off: NIRUGREET in a new window

[colors]                            # on top of the NIRUX theme
background = "#101010"
color4 = "#88aacc"
```

The default font is Nirufont Mono, with JetBrainsMono Nerd Font, JetBrains
Mono and DejaVu Sans Mono after it when Nirufont is not installed; with
`ligatures = true` and no `font`, Nirufont Mono Lig. Nirufont icons that are
two cells wide are drawn over the blank cell after them. NIRUTERM sets
`NIRUFONT_ICONS=1` for the programs inside when its font has the Nirufont
icons (else `0`).

`ligatures` is read when the window opens. With ligatures on, a block
cursor shows the plain character under it.

A text file from a hint opens in the editor in a new NIRUTERM window, or in
its own window for editors that have one (VS Code, gedit, Kate and others);
folders and other files open with `xdg-open`. Notifications are sent with
`notify-send`, or `gdbus` when it is missing.

## RETROMODE

```text
niruterm retromode [PROFILE] [--toggle] [--list]
```

NIRUTERM as a home computer of the early eighties, on the whole screen: a
border around the text, light blue on blue, a blinking block cursor, and
READY. above the cursor when a command has finished. The first profile is
`c64` (`nirux retromode` and Super+Ctrl+R in NIRUX). The text is drawn in
NIRUPIX 8, an original 8x8 character set with upper and lower case, at a
whole-number scale chosen from the screen height (about 30 rows); the columns
fill the width. Ctrl+Plus and Ctrl+Minus change the scale, Ctrl+0 picks it
again. With the CRT look (default) there are scan lines and a soft glow; an
idle screen uses no CPU.

Your own shell runs every line (fish or bash, with their configuration;
another login shell gets bash). These built-ins work in any case, with or
without spaces:

| Command | |
|---|---|
| `MUSIC ON`, `MUSIC OFF`, `MUSIC NEXT` | SID tunes from `~/Music/SID` (sidplayfp); they stop when the screen locks and when the window closes |
| `LOAD "$",8` | the folder as a disk directory |
| `LOAD "NAME",8` | go into a folder |
| `LIST` | the commands typed so far, as program lines 10, 20, 30 |
| `RUN`, `RUN 20` | run the last one, or line 20, again |
| `POKE 53280,X`, `POKE 53281,X`, `POKE 646,X` | border, background and text colour (0 to 15), kept for the next session |
| `RETRO RESET` | the profile's colours again |
| `SYS 64738` | a cold start: the start screen |
| `HELP`, `EXIT` | |

`~/.config/niruterm/retromode.toml` (every key is optional; NIRUSETTINGS
shows them under Appearance):

```toml
profile = "last"          # the profile a bare start opens: last, or a name
scale = 0                 # 0 picks it from the screen height, else 1 to 16
crt = true                # scan lines and a soft glow
music_on_start = false    # start the music with the window
music_folder = "~/Music/SID"
```

A profile is data: `src/retro/profiles/c64.toml` lists its 16 colours, the
start colours, how the terminal's colours map to them, the character set,
the border, the rows it aims for, the start screen, the READY text and the
built-ins it knows. A file of the same name in
`~/.config/niruterm/retromode/` replaces it; a new file there is a new
profile (`niruterm retromode NAME`). The POKE colours and the profile used
last are kept in `~/.local/state/niruterm/retromode.toml`.

## NIRUGREET: the login banner and the terminal greeting

`nirugreet` comes with NIRUTERM. It greets a console or SSH login with a
banner about the machine, and NIRUTERM draws its compact form into every
new window itself (before the shell prints anything, so it works with
every shell and costs no start time).

```text
nirugreet [--full|--compact] [--style retro|runes|text]   show it now
nirugreet preview            every style, full and compact
nirugreet auto [--login]     the shell hook (prints only when it should)
nirugreet refresh            (root, a timer) note failed services for it
nirugreet info               what it knows, as key=value lines
```

- **Three looks.** RETRO (the default): the machine name in a chunky pixel
  font drawn with half blocks, an 8-bit header (`**** NIRUX OTHALA ****`
  and `31 GIB RAM SYSTEM  12 CORES  585G FREE`), thin raster bars and
  READY. at the end, in the theme's colours or, with `retro_colors =
  "classic"`, light blue on blue. RUNES: a shadowed block name with the name
  in Elder Futhark under it. TEXT: plain block letters.
- **Two sizes.** FULL: the name, then the system, uptime and load, heat (and
  a fan), memory, disks (`/` and other local disks such as `/srv` or a
  separate `/home`), LAN and Tailscale address, battery (charge and health),
  the NIRUX version, then "all well" or the warnings. COMPACT: two lines,
  the name, tagline and version, then the short facts and the warnings.
- **Warnings:** failed services (systemd, or runit's on Void, noted by the
  timer), a reboot that is due, a disk nearly full, a worn battery, a newer
  NIRUX, and any line in `/run/nirux/health` (`warn:` or `bad:` in front
  picks the colour).
- **Fast and safe:** everything is read from /proc and /sys, nothing from
  the network, in about a millisecond. A terminal narrower than 70 columns
  gets the compact form, the Linux console pure ASCII, and `NO_COLOR` no
  colour.
- **Never in the way:** the shell hook prints nothing without a terminal, so
  `ssh host command`, scp, sftp, rsync and git over SSH see nothing; not in
  tmux or screen, and not again in a sub-shell (`NIRUGREET_SHOWN`).
- **When:** the login banner at a login on the console or over SSH
  (OpenSSH and Tailscale SSH); the compact greeting in a new NIRUTERM
  window, and in a new kitty window through the shell. Never in the
  scratchpad or a dropdown, a window started to run a command, or tmux.

The settings of the machine are in `/etc/nirux/greet.toml`; they are never
synced between machines:

```toml
style = "retro"          # retro, runes or text
retro_colors = "theme"   # theme or classic
type = "auto"            # auto, workstation, laptop or server
tagline = ""             # empty: the machine type
login_banner = true
warnings = true
```

The type is found by itself: a laptop has a battery or says so in its
firmware, a server has no display manager, anything else is a workstation.
`greeting` in `~/.config/niruterm/config.toml` is the user's choice for
terminal windows. NIRUX installs the hooks (`/etc/profile.d`, fish's
`conf.d`, zsh's `zlogin`) and the timer; on a machine without NIRUX,
`sudo tools/greet-install.sh PATH/TO/nirugreet [--type server] [--tagline
TEXT]` does the same (`--remove` takes it away).

## NIRUPROMPT: prompt, aliases and history

`niruprompt` comes with NIRUTERM and works in any terminal, for bash and fish:

```text
niruprompt install bash|fish        load it in new shells
niruprompt style [NAME]             nirux, runes, ascii, powerline, minimal, c64
niruprompt styles                   preview every style
niruprompt icons [MODE]             auto, nirufont or classic
niruprompt alias list|add NAME COMMAND|rm NAME
```

- **Shell integration:** the prompt carries the OSC 133 marks (where the
  prompt, the command and its output start, and the exit status) and the
  folder (OSC 7), which NIRUTERM, kitty, foot and WezTerm understand. They
  are left out on the Linux console.
- **Prompt styles** in the theme's own colours: the folder, the git branch
  (and `*` for changes, with a 150 ms limit so big repositories never slow it
  down), the time of the last long command, background jobs, the Python
  virtual environment, and `user@host` over SSH or as root.
- **Nirufont icons** when the terminal has them: in NIRUTERM with Nirufont
  Mono (it sets `NIRUFONT_ICONS=1`) the nirux, powerline and minimal styles
  show the git states (staged, changed, untracked, conflicts, ahead, behind,
  stashes, clean), a repository or read-only folder, the exit status, jobs
  and the SSH session as icons. In other terminals the classic characters
  stay, which every font has. `~/.config/nirux/prompt.toml`:

  ```toml
  icons = "auto"        # auto (NIRUFONT_ICONS=1 decides), nirufont, classic
  git_untracked = true  # count untracked files (Nirufont icons only)
  git_changes = true    # run git status at all
  ```

  `NIRUPROMPT_ICONS` overrides `icons` for one shell. For kitty with Nirufont
  Mono, `env NIRUFONT_ICONS=1` in kitty.conf turns the icons on there too.
- **Aliases** from one file, `~/.config/nirux/aliases.toml`: aliases in
  bash, abbreviations in fish (they expand as you type).
- **bash** gets a large history shared between terminals without
  duplicates, prefix search on the arrow keys, case-insensitive completion,
  and Ctrl+R through fzf when it is installed. fish keeps its own
  autosuggestions and history.

## Building

```sh
cargo build --release
sh tests/xvfb.sh target/release/niruterm   # end-to-end test in a private Xvfb
sh tests/greet.sh target/release/niruterm  # the greeting in a private Xvfb (DIR: screenshots)
sh tests/shells.sh target/release/nirugreet  # bash, zsh and fish over SSH (docker)
```

Needs Rust 1.82 or later. At run time: an X server and fontconfig
(`fc-match`); for `icat` of formats other than PNG, the system thumbnailers
(gdk-pixbuf, ffmpegthumbnailer) and poppler-utils for PDF. NIRUX installs
them.
