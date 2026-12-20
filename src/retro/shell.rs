//! The shell inside RETROMODE: the user's own (fish or bash, with their
//! configuration), with a few lines added for this window only. There is no
//! prompt; READY. stands above the cursor once a command has finished, and
//! an empty line just moves the cursor down, as on the machines of the
//! time. Enter is caught first: a built-in (`command.rs`) runs in place, any
//! other line runs as usual and is kept for LIST and RUN.
//!
//! fish is told with `--init-command` after its own configuration; bash
//! reads a start file that reads `~/.bashrc` first. Any other login shell
//! gets bash when it is installed.
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fish,
    Bash,
}

/// Which integration a shell gets, by its program name.
pub fn kind(program: &str) -> Option<Kind> {
    let name = Path::new(program).file_name()?.to_str()?;
    match name {
        "fish" => Some(Kind::Fish),
        "bash" => Some(Kind::Bash),
        _ => None,
    }
}

/// A value for a fish script, in single quotes.
fn fish_quote(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// A value for a bash script, in single quotes.
fn bash_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The first words of the built-ins, for a quick look before asking.
fn words(commands: &[String]) -> String {
    commands.join("|")
}

const FISH: &str = r#"# RETROMODE for fish: written by NIRUTERM for one window, removed with it.
set -g __retro_bin @BIN@
set -g __retro_dir @DIR@
set -g __retro_ready @READY@
set -g __retro_title @TITLE@
set -g __retro_ran 1
# No suggestions in grey and no colours while typing: a plain screen.
set -g fish_autosuggestion_enabled 0
# (fish fills in its default colours later, so every name is set here.)
for __retro_v in normal command keyword quote redirection end error param valid_path \
        option comment operator escape autosuggestion cwd cwd_root user host \
        host_remote status cancel history_current
    set -g fish_color_$__retro_v normal
end
for __retro_v in progress background prefix completion description \
        secondary_background secondary_prefix secondary_completion secondary_description \
        selected_prefix selected_completion selected_description
    set -g fish_pager_color_$__retro_v normal
end
set -g fish_color_selection --reverse
set -g fish_color_search_match --reverse
set -g fish_pager_color_selected_background --reverse
set -e __retro_v
function fish_greeting; end
function fish_right_prompt; end
function fish_mode_prompt; end
function fish_title; echo $__retro_title; end
# READY. above the cursor after a command; the second line holds only a
# reset, so fish keeps it as the line the cursor is on.
function fish_prompt
    test "$__retro_ran" = 1; and printf '%s\n\e[m' $__retro_ready
end
# Output printed from a key binding: move below it, then let fish draw the
# prompt there (it goes up the prompt's height first).
function __retro_after
    printf '\n'
    test "$__retro_ran" = 1; and printf '\n'
    set -g __retro_ran $argv[1]
    commandline -r ''
    commandline -f repaint
end
function __retro_enter
    set -l line (commandline | string collect)
    if string match -qir '^\s*(@WORDS@)' -- $line
        set -l answer ($__retro_bin retro-cmd --check --shell fish -- $line)
        switch "$answer[1]"
            case run
                set -g __retro_ran 1
                commandline -r -- (string join \n -- $answer[2..-1])
                commandline -f execute
                return
            case exit
                exit
            case builtin
                $__retro_bin retro-cmd -- $line
                __retro_after 1
                return
        end
    end
    if string match -qr '\S' -- $line
        set -g __retro_ran 1
        if commandline --is-valid 2>/dev/null
            printf '%s\n' (string join '; ' -- (string split \n -- $line)) >>$__retro_dir/program
        end
        commandline -f execute
    else
        __retro_after 0
    end
end
for __retro_m in default insert
    bind -M $__retro_m \r __retro_enter
end
set -e __retro_m
$__retro_bin retro-cmd --boot
"#;

const BASH: &str = r#"# RETROMODE for bash: written by NIRUTERM for one window, removed with it.
[ -f "$HOME/.bashrc" ] && . "$HOME/.bashrc"
__retro_bin=@BIN@
__retro_dir=@DIR@
__retro_ready=@READY@
__retro_ran=1
PS1=''
PS2=''
PS0=''
trap - DEBUG
unset PROMPT_COMMAND
PROMPT_COMMAND=__retro_prompt
__retro_prompt() {
    [ "$__retro_ran" = 1 ] && printf '%s\n' "$__retro_ready"
    return 0
}
# Run before every Enter. bash clears the typed line before a key command,
# so a built-in prints it again (--echo).
__retro_enter() {
    local line=$READLINE_LINE answer kind
    if [[ ${line,,} =~ ^[[:space:]]*(@WORDS@) ]]; then
        answer=$("$__retro_bin" retro-cmd --check --shell bash -- "$line")
        kind=${answer%%$'\n'*}
        case $kind in
            run)
                READLINE_LINE=${answer#*$'\n'}
                READLINE_POINT=${#READLINE_LINE}
                __retro_ran=1
                return ;;
            exit)
                READLINE_LINE=exit
                READLINE_POINT=4
                return ;;
            builtin)
                "$__retro_bin" retro-cmd --echo -- "$line"
                READLINE_LINE=''
                READLINE_POINT=0
                __retro_ran=1
                return ;;
        esac
    fi
    if [[ $line =~ [^[:space:]] ]]; then
        __retro_ran=1
        printf '%s\n' "${line//$'\n'/; }" >>"$__retro_dir/program"
    else
        # An empty line moves the cursor down (readline prints no line
        # break for an empty line under an empty prompt).
        __retro_ran=0
        printf '\n'
    fi
}
for __retro_m in emacs vi-insert; do
    bind -m "$__retro_m" -x '"\C-x\C-r": __retro_enter'
    bind -m "$__retro_m" '"\C-j": accept-line'
    bind -m "$__retro_m" '"\C-m": "\C-x\C-r\C-j"'
done
unset __retro_m
"$__retro_bin" retro-cmd --boot
"#;

/// The start file for a shell.
pub fn script(kind: Kind, bin: &str, dir: &Path, profile: &super::profile::Profile) -> String {
    let (template, q): (&str, fn(&str) -> String) = match kind {
        Kind::Fish => (FISH, fish_quote),
        Kind::Bash => (BASH, bash_quote),
    };
    template
        .replace("@BIN@", &q(bin))
        .replace("@DIR@", &q(&dir.to_string_lossy()))
        .replace("@READY@", &q(&profile.ready))
        .replace("@TITLE@", &q(&profile.title))
        .replace("@WORDS@", &words(&profile.commands))
}

/// Writes the start file into the window's folder and returns the program
/// and arguments that start the shell with it.
pub fn prepare(
    kind: Kind,
    program: &str,
    bin: &str,
    dir: &Path,
    profile: &super::profile::Profile,
) -> std::io::Result<(String, Vec<String>)> {
    let (file, args) = match kind {
        Kind::Fish => {
            let f = dir.join("init.fish");
            let a = vec![
                "--init-command".to_string(),
                format!("source {}", fish_quote(&f.to_string_lossy())),
            ];
            (f, a)
        }
        Kind::Bash => {
            let f = dir.join("init.bash");
            let a = vec![
                "--rcfile".to_string(),
                f.to_string_lossy().into_owned(),
                "-i".to_string(),
            ];
            (f, a)
        }
    };
    std::fs::write(&file, script(kind, bin, dir, profile))?;
    Ok((program.to_string(), args))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c64() -> super::super::profile::Profile {
        super::super::profile::parse(super::super::profile::BUILTIN[0].1).unwrap()
    }

    #[test]
    fn shells_are_told_apart_by_name() {
        assert_eq!(kind("/usr/bin/fish"), Some(Kind::Fish));
        assert_eq!(kind("bash"), Some(Kind::Bash));
        assert_eq!(kind("/bin/zsh"), None);
    }

    #[test]
    fn the_start_files_carry_the_profile_and_quote_paths() {
        let p = c64();
        let dir = Path::new("/run/user/1000/niruterm-retro-42");
        let f = script(Kind::Fish, "/opt/it's/niruterm", dir, &p);
        assert!(f.contains("set -g __retro_bin '/opt/it\\'s/niruterm'"));
        assert!(f.contains("set -g __retro_ready 'READY.'"));
        assert!(f.contains("(music|load|list|run|poke|retro|sys|help|exit)"));
        assert!(!f.contains('@'));
        let b = script(Kind::Bash, "/opt/it's/niruterm", dir, &p);
        assert!(b.contains("__retro_bin='/opt/it'\\''s/niruterm'"));
        assert!(b.contains("__retro_dir='/run/user/1000/niruterm-retro-42'"));
        assert!(!b.contains('@'));
        // bash reads the user's own file first.
        assert!(b.find(".bashrc").unwrap() < b.find("PS1=").unwrap());
    }
}
