# NIRUGREET: the NIRUX login banner (a login on the console or over SSH)
# and the greeting of a new kitty window, once. Nothing for scripts and
# commands over SSH (not interactive), nothing in tmux or a sub-shell.
if status is-interactive
    if not set -q NIRUGREET_SHOWN; and test -x /usr/local/bin/nirugreet
        if status is-login
            /usr/local/bin/nirugreet auto --login
        else
            /usr/local/bin/nirugreet auto
        end
    end
    set -gx NIRUGREET_SHOWN 1
end
