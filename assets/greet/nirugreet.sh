# NIRUGREET: the NIRUX login banner, once per interactive login on the
# console or over SSH. nirugreet decides: it prints nothing without a
# terminal, so scp, sftp, rsync, git and `ssh host command` stay quiet, and
# nothing in tmux or a sub-shell. Settings: /etc/nirux/greet.toml.
case $- in
  *i*)
    if [ -z "${NIRUGREET_SHOWN-}" ] && [ -x /usr/local/bin/nirugreet ]; then
      /usr/local/bin/nirugreet auto --login
    fi
    NIRUGREET_SHOWN=1
    export NIRUGREET_SHOWN
    ;;
esac
