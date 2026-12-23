#!/bin/sh
# NIRUGREET in NIRUTERM, in a private Xvfb: the greeting is drawn into a new
# window (compact by default), never with a command, in the scratchpad or
# when it is off; screenshots of every style and size in a dark and a light
# theme, and of RETROMODE's start screen.
# Usage: tests/greet.sh PATH/TO/niruterm [SHOT_DIR]   (nirugreet next to it)
set -eu
BIN=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
SHOTS=${2:-}
SB=$(mktemp -d)
PIDS=""
cleanup() { for p in $PIDS; do kill "$p" 2>/dev/null || true; done; rm -rf "$SB"; }
trap cleanup EXIT INT TERM
export HOME=$SB/home XDG_CONFIG_HOME=$SB/config XDG_CACHE_HOME=$SB/cache \
    XDG_STATE_HOME=$SB/state XDG_RUNTIME_DIR=$SB/run
mkdir -p "$HOME" "$XDG_CONFIG_HOME/niruterm" "$XDG_CONFIG_HOME/nirux/theme" \
    "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
export NIRUGREET_CONFIG=$SB/greet.toml PS1='$ ' ENV=
unset NIRUGREET_SHOWN TMUX NO_COLOR
n=${NIRUTERM_TEST_DISPLAY:-$((60 + $$ % 20))}
while [ -e "/tmp/.X$n-lock" ] || [ -e "/tmp/.X11-unix/X$n" ]; do n=$((n + 1)); done
Xvfb ":$n" -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
PIDS="$PIDS $!"
export DISPLAY=:$n
sleep 1
fail() { echo "FAIL: $*" >&2; exit 1; }
theme() {
    case $1 in
        noir) bg=0f0f10 fg=e5e5e5 set="0f0f10 b87878 83a18b b5a47e 819eb5 a390b0 83a9a7 e5e5e5 808086 d69a9a a4c5aa d2c092 a4bfd3 c0a9cc a4cbca ffffff" ;;
        light) bg=f4f1ea fg=2b2b2b set="2b2b2b a33b3b 3d7a4a 8a6d1f 2f5f8f 7a4a8a 2f7a78 d8d4cc 6b6b6b c04848 4a9058 a07f22 3a72aa 8f5aa0 237572 1a1a1a" ;;
    esac
    {
        echo "background #$bg"
        echo "foreground #$fg"
        i=0
        for c in $set; do echo "color$i #$c"; i=$((i + 1)); done
    } > "$XDG_CONFIG_HOME/nirux/theme/kitty.conf"
    # The bright cyan of the theme: the RETRO name tab.
    CYAN=$(echo "$set" | awk '{print $15}')
}
# How many pixels of colour $1 the top 70 pixel rows of the screen have.
count() {
    import -window root -depth 8 "rgb:$SB/s.rgb"
    python3 -c '
import sys
d = open(sys.argv[1], "rb").read(); c = bytes.fromhex(sys.argv[2]); n = 0
for y in range(0, 70):
    row = d[y * 1280 * 3:(y + 1) * 1280 * 3]
    n += sum(1 for x in range(0, 1280 * 3, 3) if row[x:x + 3] == c)
print(n)' "$SB/s.rgb" "$1"
}
# Open a window ($@ = niruterm arguments), wait, run the check, close it.
T=
open_term() {
    "$BIN" "$@" 2>>"$SB/err" &
    T=$!
    PIDS="$PIDS $T"
    sleep 1.5
    W=$(xdotool search --onlyvisible --pid "$T" 2>/dev/null | head -1)
    [ -n "$W" ] && xdotool windowmove "$W" 0 0 && xdotool windowsize "$W" 1280 800
    sleep 0.6
}
close_term() { kill "$T" 2>/dev/null || true; wait "$T" 2>/dev/null || true; }
shot() {
    [ -n "$SHOTS" ] || return 0
    mkdir -p "$SHOTS"
    import -window root "$SHOTS/$1.png"
}
printf 'shell = "sh"\n' > "$XDG_CONFIG_HOME/niruterm/config.toml"
theme noir
: > "$NIRUGREET_CONFIG"
# The default: the compact RETRO greeting.
open_term
px=$(count "$CYAN")
[ "$px" -gt 300 ] || fail "no RETRO name tab in a new window ($px pixels)"
shot niruterm-retro-compact-noir
close_term
echo "compact greeting in a new window ok ($px pixels of the tab)"
# Not with a command, not in the scratchpad.
open_term -e sh
px=$(count "$CYAN"); close_term
[ "$px" -lt 20 ] || fail "a greeting with a command ($px)"
open_term --class scratchpad
px=$(count "$CYAN"); close_term
[ "$px" -lt 20 ] || fail "a greeting in the scratchpad ($px)"
printf 'shell = "sh"\ngreeting = "off"\n' > "$XDG_CONFIG_HOME/niruterm/config.toml"
open_term
px=$(count "$CYAN"); close_term
[ "$px" -lt 20 ] || fail "a greeting while it is off ($px)"
echo "no greeting with a command, in the scratchpad or when off ok"
# The shell inside knows it was greeted: no second greeting from its hook.
printf 'shell = "sh"\n' > "$XDG_CONFIG_HOME/niruterm/config.toml"
open_term
xdotool type --delay 15 "printf %s \"\$NIRUGREET_SHOWN\" > $SB/shown"; xdotool key Return; sleep 0.5
close_term
[ "$(cat "$SB/shown" 2>/dev/null)" = 1 ] || fail 'NIRUGREET_SHOWN is not set inside'
echo "NIRUGREET_SHOWN inside ok"
# Screenshots: every style, full and compact, dark and light.
if [ -n "$SHOTS" ]; then
    for look in noir light; do
        theme "$look"
        for style in retro retro-classic runes text; do
            case $style in
                retro-classic) printf 'style = "retro"\nretro_colors = "classic"\n' > "$NIRUGREET_CONFIG" ;;
                *) printf 'style = "%s"\n' "$style" > "$NIRUGREET_CONFIG" ;;
            esac
            for size in full compact; do
                printf 'shell = "sh"\ngreeting = "%s"\n' "$size" > "$XDG_CONFIG_HOME/niruterm/config.toml"
                open_term
                shot "niruterm-$style-$size-$look"
                close_term
            done
        done
    done
    # RETROMODE greets the RETRO way on its start screen.
    theme noir
    : > "$NIRUGREET_CONFIG"
    printf 'shell = "bash"\n' > "$XDG_CONFIG_HOME/niruterm/config.toml"
    "$BIN" retromode 2>>"$SB/err" &
    R=$!
    PIDS="$PIDS $R"
    sleep 3
    shot niruterm-retromode
    kill "$R" 2>/dev/null || true
    wait "$R" 2>/dev/null || true
    echo "screenshots in $SHOTS"
fi
echo "greet ok"
