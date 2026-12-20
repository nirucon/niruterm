#!/bin/sh
# RETROMODE end to end in a private Xvfb: the full screen with its border,
# the built-ins (POKE colours kept for the next session, RETRO RESET, LOAD
# "$",8, LIST, RUN, MUSIC with a stand-in player that makes no sound, the
# music stopping when the screen locks), Ctrl+Minus, the cursor blinking
# with the screen otherwise idle, and the toggle that closes the window.
# Runs for bash, and for fish when it is installed.
# Everything runs with HOME and the XDG folders in a temporary folder.
# Usage: tests/retromode.sh PATH/TO/niruterm [SHOTS_DIR]
set -eu
BIN=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
SHOTS=${2:-}
SB=$(mktemp -d)
PIDS=""
cleanup() { for p in $PIDS; do kill "$p" 2>/dev/null || true; done; rm -rf "$SB"; }
trap cleanup EXIT INT TERM
export HOME=$SB/home XDG_CONFIG_HOME=$SB/config XDG_CACHE_HOME=$SB/cache \
    XDG_STATE_HOME=$SB/state XDG_RUNTIME_DIR=$SB/run
mkdir -p "$HOME/Music/SID" "$XDG_CONFIG_HOME/niruterm" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$XDG_RUNTIME_DIR" "$SB/bin"
chmod 700 "$XDG_RUNTIME_DIR"
# A tune with a real header, and a player that only waits.
python3 - "$HOME/Music/SID/test.sid" <<'PY'
import sys
d = bytearray(b"PSID" + bytes(0x7c - 4))
d[0x16:0x16 + 10] = b"Test Tune\0"
d[0x36:0x36 + 7] = b"NIRUX\0\0"
open(sys.argv[1], "wb").write(bytes(d))
PY
cat > "$SB/bin/sidplayfp" <<'SH'
#!/bin/sh
[ "$1" = --help ] && { echo "--residfp  emulation"; exit 0; }
exec sleep 3017
SH
chmod +x "$SB/bin/sidplayfp"
export PATH="$SB/bin:$PATH"
n=${NIRUTERM_TEST_DISPLAY:-$((60 + $$ % 20))}
while [ -e "/tmp/.X$n-lock" ] || [ -e "/tmp/.X11-unix/X$n" ]; do n=$((n + 1)); done
D=:$n
Xvfb "$D" -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
PIDS="$PIDS $!"
export DISPLAY=$D
sleep 1
fail() { echo "FAIL: $*" >&2; exit 1; }
grab() {
    if command -v import >/dev/null 2>&1; then
        import -window root -depth 8 "rgb:$1"
    else
        ffmpeg -loglevel error -y -f x11grab -video_size 1280x800 -i "$DISPLAY" \
            -frames:v 1 -f rawvideo -pix_fmt rgb24 "$1"
    fi
}
pixel() {
    grab "$SB/px.rgb"
    python3 -c 'import sys; d = open(sys.argv[1], "rb").read(); i = (int(sys.argv[3]) * 1280 + int(sys.argv[2])) * 3; print(d[i:i + 3].hex())' "$SB/px.rgb" "$1" "$2"
}
shot() {
    [ -n "$SHOTS" ] || return 0
    mkdir -p "$SHOTS"
    import -window root "$SHOTS/$1.png" 2>/dev/null || true
}
# Waits until a command succeeds (up to about 5 s).
until_ok() {
    i=0
    while ! eval "$1"; do
        i=$((i + 1))
        [ $i -lt 50 ] || return 1
        sleep 0.1
    done
}
type_line() {
    xdotool type --delay 15 -- "$1"
    xdotool key Return
    sleep 0.6
}

run_shell() {
    shell=$1
    echo "== RETROMODE with $shell"
    rm -rf "$XDG_STATE_HOME/niruterm"
    printf 'shell = "%s"\n' "$shell" > "$XDG_CONFIG_HOME/niruterm/config.toml"
    printf 'crt = false\n' > "$XDG_CONFIG_HOME/niruterm/retromode.toml"
    "$BIN" retromode c64 > "$SB/out.log" 2>&1 &
    pid=$!
    PIDS="$PIDS $pid"
    until_ok 'xdotool search --class retromode >/dev/null 2>&1' || fail "no RETROMODE window"
    win=$(xdotool search --class retromode | head -n 1)
    dir=$XDG_RUNTIME_DIR/niruterm-retro-$pid
    [ -d "$dir" ] || fail "no runtime folder"
    [ "$(cat "$XDG_RUNTIME_DIR/niruterm-retromode.pid")" = "$pid" ] || fail "pid file"
    sleep 1.5
    xdotool windowfocus "$win" 2>/dev/null || true
    # Light blue border, blue screen (CRT off: exact colours).
    [ "$(pixel 4 4)" = 6c5eb5 ] || fail "border is $(pixel 4 4)"
    [ "$(pixel 640 700)" = 352879 ] || fail "background is $(pixel 640 700)"
    shot "$shell-boot"
    type_line "echo hello"
    grep -qx "echo hello" "$dir/program" || fail "the command was not kept for LIST"
    type_line "POKE 53280,2"
    until_ok '[ "$(pixel 4 4)" = 68372b ]' || fail "POKE 53280 did not colour the border: $(pixel 4 4)"
    grep -q "border = 2" "$XDG_STATE_HOME/niruterm/retromode.toml" || fail "the colour was not kept"
    type_line "poke53281,0"
    until_ok '[ "$(pixel 640 700)" = 000000 ]' || fail "POKE 53281 did not colour the background"
    type_line 'LOAD"$",8'
    type_line "LIST"
    type_line "RUN"
    [ "$(grep -c "echo hello" "$dir/program")" = 1 ] || fail "RUN was kept as a new line"
    shot "$shell-commands"
    # MUSIC ON: the stand-in player runs, its tune is named.
    type_line "MUSIC ON"
    until_ok 'grep -q "Test Tune" "$dir/playing" 2>/dev/null' || fail "MUSIC ON played nothing"
    until_ok 'pgrep -f "sleep 3017" >/dev/null' || fail "no player"
    shot "$shell-music"
    type_line "music off"
    until_ok '! pgrep -f "sleep 3017" >/dev/null' || fail "MUSIC OFF did not stop the player"
    # A locked screen stops the music.
    type_line "MUSIC ON"
    until_ok 'pgrep -f "sleep 3017" >/dev/null' || fail "MUSIC ON again"
    xprop -root -f _NIRU_LOCK_READY 32x -set _NIRU_LOCK_READY "$win"
    until_ok '! pgrep -f "sleep 3017" >/dev/null' || fail "the lock did not stop the music"
    xprop -root -remove _NIRU_LOCK_READY
    # Ctrl+Minus: a smaller scale, more columns.
    type_line "stty size > $SB/size1"
    xdotool key ctrl+minus
    sleep 0.5
    type_line "stty size > $SB/size2"
    cols1=$(awk '{print $2}' "$SB/size1")
    cols2=$(awk '{print $2}' "$SB/size2")
    [ "$cols2" -gt "$cols1" ] || fail "Ctrl+Minus: $cols1 then $cols2 columns"
    xdotool key ctrl+0
    sleep 0.3
    type_line "RETRO RESET"
    until_ok '[ "$(pixel 4 4)" = 6c5eb5 ]' || fail "RETRO RESET kept the border $(pixel 4 4)"
    type_line "HELP"
    shot "$shell-help"
    # Idle: only the cursor blinks.
    sleep 1
    t0=$(awk '{print $14 + $15}' "/proc/$pid/stat")
    sleep 5
    t1=$(awk '{print $14 + $15}' "/proc/$pid/stat")
    echo "idle CPU over 5 s: $((t1 - t0)) ticks"
    [ $((t1 - t0)) -le 10 ] || fail "the idle window used $((t1 - t0)) ticks in 5 s"
    # The colours POKE chose come back next time.
    type_line "POKE 53280,5"
    until_ok '[ "$(pixel 4 4)" = 588d43 ]' || fail "POKE 53280,5"
    # The key closes it again (the window ends cleanly).
    "$BIN" retromode --toggle
    until_ok '! kill -0 $pid 2>/dev/null' || fail "--toggle did not close the window"
    [ ! -d "$dir" ] || fail "the runtime folder was left"
    [ ! -e "$XDG_RUNTIME_DIR/niruterm-retromode.pid" ] || fail "the pid file was left"
    # A bare start opens the profile used last, with the poked border.
    printf 'crt = true\n' > "$XDG_CONFIG_HOME/niruterm/retromode.toml"
    "$BIN" retromode > "$SB/out.log" 2>&1 &
    pid=$!
    PIDS="$PIDS $pid"
    until_ok 'xdotool search --class retromode >/dev/null 2>&1' || fail "no second window"
    sleep 1.5
    shot "$shell-crt"
    grab "$SB/px.rgb"
    python3 - "$SB/px.rgb" <<'PY' || fail "border after restart / CRT scan lines"
import sys
d = open(sys.argv[1], "rb").read()
col = {d[(y * 1280 + 4) * 3:(y * 1280 + 4) * 3 + 3].hex() for y in range(0, 40)}
# The green border is back, with darker scan lines in it.
assert "588d43" in col, col
assert len(col) >= 2, col
PY
    type_line "SYS 64738"
    type_line "EXIT"
    until_ok '! kill -0 $pid 2>/dev/null' || fail "EXIT did not close the window"
    echo "ok: $shell"
}

run_shell bash
if command -v fish >/dev/null 2>&1; then
    run_shell fish
else
    echo "(fish is not installed: skipped)"
fi
echo "RETROMODE: all checks passed"
