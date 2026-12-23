#!/bin/sh
# NIRUGREET and the shells, in a Debian container with OpenSSH: users with
# bash, zsh and fish as login shell. An interactive login shows the banner
# once (not again in a sub-shell); `ssh host command`, scp, sftp, rsync and
# git over SSH see nothing of it. Needs docker; not part of CI.
# Usage: tests/shells.sh PATH/TO/nirugreet (a build for glibc or musl)
set -eu
BIN=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
ROOT=$(cd "$(dirname "$0")/.." && pwd)
IMG=nirugreet-shells-test
docker build -q -t "$IMG" - >/dev/null <<'DOCKER'
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends openssh-server openssh-client zsh fish rsync git ca-certificates && rm -rf /var/lib/apt/lists/*
DOCKER
docker run --rm -i --network none -v "$BIN:/opt/nirugreet:ro" -v "$ROOT:/src:ro" "$IMG" sh -s <<'INNER'
set -eu
fail() { echo "FAIL: $*" >&2; exit 1; }
/src/tools/greet-install.sh /opt/nirugreet >/dev/null
ssh-keygen -A >/dev/null; mkdir -p /run/sshd; /usr/sbin/sshd
ssh-keygen -q -t ed25519 -N '' -f /root/.ssh/id_ed25519
S="ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o LogLevel=ERROR"
export TERM=xterm-256color LANG=C.UTF-8
echo data > /tmp/file
for sh in bash zsh fish; do
    u=u$sh
    useradd -m -s "$(command -v $sh)" "$u"
    install -d -m 700 -o "$u" "/home/$u/.ssh"
    install -m 600 -o "$u" /root/.ssh/id_ed25519.pub "/home/$u/.ssh/authorized_keys"
    # zsh: no first-run wizard; fish: no greeting of its own.
    [ $sh != zsh ] || su "$u" -c 'touch ~/.zshrc'
    [ $sh != fish ] || su "$u" -c 'mkdir -p ~/.config/fish && echo "set -U fish_greeting" > ~/.config/fish/config.fish'
    out=$($S $u@localhost true 2>&1) ; [ -z "$out" ] || fail "$sh: ssh true printed: $out"
    out=$($S $u@localhost echo hi 2>&1) ; [ "$out" = hi ] || fail "$sh: ssh echo: $out"
    out=$(scp -q -o BatchMode=yes -o StrictHostKeyChecking=no -o LogLevel=ERROR /tmp/file $u@localhost:/tmp/f.$sh 2>&1) || fail "$sh: scp: $out"
    [ -z "$out" ] && [ "$(cat /tmp/f.$sh)" = data ] || fail "$sh: scp output: $out"
    printf 'get /tmp/f.%s /tmp/back.%s\n' $sh $sh > /tmp/batch
    sftp -q -b /tmp/batch -o BatchMode=yes -o StrictHostKeyChecking=no $u@localhost >/tmp/sftp.out 2>&1 || fail "$sh: sftp: $(cat /tmp/sftp.out)"
    ! grep -q READY /tmp/sftp.out || fail "$sh: sftp saw the banner"
    mkdir -p /tmp/rs.$sh && echo x > /tmp/rs.$sh/a
    rsync -a -e "$S" /tmp/rs.$sh/ $u@localhost:rs/ || fail "$sh: rsync (an unclean shell breaks it)"
    su "$u" -c 'git init -q --bare ~/repo.git'
    GIT_SSH_COMMAND="$S" git ls-remote $u@localhost:repo.git >/dev/null || fail "$sh: git over ssh"
    # An interactive login: the banner once, also with a login sub-shell.
    out=$(printf 'exit\n' | timeout 20 $S -tt $u@localhost 2>&1 | tr -d '\r')
    [ "$(printf '%s\n' "$out" | grep -c 'READY\.')" = 1 ] || fail "$sh: interactive login: $out"
    printf '%s\n' "$out" | grep -q '\*\*\*\* NIRUX' || fail "$sh: no full banner: $out"
    out=$(printf '%s -l\nexit\nexit\n' $sh | timeout 20 $S -tt $u@localhost 2>&1 | tr -d '\r')
    [ "$(printf '%s\n' "$out" | grep -c 'READY\.')" = 1 ] || fail "$sh: banner again in a sub-shell"
    # Off in greet.toml: nothing.
    echo "login_banner = false" > /etc/nirux/greet.toml
    out=$(printf 'exit\n' | timeout 20 $S -tt $u@localhost 2>&1 | tr -d '\r')
    ! printf '%s\n' "$out" | grep -q 'READY\.' || fail "$sh: banner while off"
    : > /etc/nirux/greet.toml
    echo "$sh: ssh, scp, sftp, rsync and git quiet, banner once ok"
done
# The Linux console (TERM=linux): pure ASCII.
out=$(printf 'exit\n' | TERM=linux timeout 20 $S -tt ubash@localhost 2>&1 | tr -d '\r')
printf '%s\n' "$out" | grep -q 'READY\.' || fail "no banner on TERM=linux"
! printf '%s\n' "$out" | LC_ALL=C grep -q "$(printf '[\200-\377]')" || fail "non-ASCII on TERM=linux: $out"
echo "shells ok"
INNER
