#!/bin/sh
# Installs NIRUGREET on its own (a server without NIRUX): the binary in
# /usr/local/bin, the login hooks for sh/bash, zsh and fish, and the timer
# that notes failed services. Run as root:
#   tools/greet-install.sh PATH/TO/nirugreet [--type T] [--tagline TEXT]
#   tools/greet-install.sh --remove
# /etc/nirux/greet.toml is written only when it does not exist yet.
set -eu
DIR=$(cd "$(dirname "$0")/../assets/greet" && pwd)
[ "$(id -u)" = 0 ] || { echo "greet-install: run as root" >&2; exit 1; }
if [ "${1:-}" = --remove ]; then
    if [ -d /run/systemd/system ]; then systemctl disable --now nirugreet-refresh.timer 2>/dev/null || :; fi
    rm -f /etc/systemd/system/nirugreet-refresh.service /etc/systemd/system/nirugreet-refresh.timer \
        /etc/profile.d/nirugreet.sh /etc/fish/conf.d/nirugreet.fish /usr/local/bin/nirugreet /run/nirux/greet-state
    if [ -f /etc/zsh/zlogin ]; then sed -i '/# >>> NIRUGREET >>>/,/# <<< NIRUGREET <<</d' /etc/zsh/zlogin; fi
    echo "NIRUGREET removed (/etc/nirux/greet.toml kept)"
    exit 0
fi
BIN=$1; shift
TYPE=auto TAGLINE=
while [ $# -gt 0 ]; do
    case $1 in
        --type) TYPE=$2; shift 2 ;;
        --tagline) TAGLINE=$2; shift 2 ;;
        *) echo "greet-install: unknown option $1" >&2; exit 2 ;;
    esac
done
"$BIN" --version >/dev/null
install -m 755 "$BIN" /usr/local/bin/nirugreet.new && mv -f /usr/local/bin/nirugreet.new /usr/local/bin/nirugreet
install -m 644 "$DIR/nirugreet.sh" /etc/profile.d/nirugreet.sh
if [ -d /etc/fish ] || command -v fish >/dev/null 2>&1; then
    install -d -m 755 /etc/fish/conf.d
    install -m 644 "$DIR/nirugreet.fish" /etc/fish/conf.d/nirugreet.fish
fi
if command -v zsh >/dev/null 2>&1; then
    install -d -m 755 /etc/zsh
    touch /etc/zsh/zlogin
    if ! grep -q '# >>> NIRUGREET >>>' /etc/zsh/zlogin; then
        { echo '# >>> NIRUGREET >>>'; cat "$DIR/nirugreet.zlogin"; echo '# <<< NIRUGREET <<<'; } >> /etc/zsh/zlogin
    fi
fi
install -d -m 755 /etc/nirux
if [ ! -f /etc/nirux/greet.toml ]; then
    {
        cat "$DIR/greet.toml"
        echo
        [ "$TYPE" = auto ] || echo "type = \"$TYPE\""
        [ -z "$TAGLINE" ] || printf 'tagline = "%s"\n' "$(printf %s "$TAGLINE" | tr -d '"\\')"
    } > /etc/nirux/greet.toml
    chmod 644 /etc/nirux/greet.toml
fi
if [ -d /run/systemd/system ]; then
    install -m 644 "$DIR/nirugreet-refresh.service" /etc/systemd/system/
    install -m 644 "$DIR/nirugreet-refresh.timer" /etc/systemd/system/
    systemctl daemon-reload
    systemctl enable --now nirugreet-refresh.timer >/dev/null 2>&1
    systemctl start nirugreet-refresh.service
fi
echo "NIRUGREET $(/usr/local/bin/nirugreet --version | awk '{print $2}') installed: nirugreet --full shows the banner"
