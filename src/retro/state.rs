//! What RETROMODE remembers between sessions, in
//! `~/.local/state/niruterm/retromode.toml`: the profile used last (a bare
//! `nirux retromode` starts it again) and, per profile, the colours POKE
//! chose. RETRO RESET forgets the colours.
use super::profile::Colors;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub profile: Option<String>,
    pub colors: BTreeMap<String, Colors>,
}

pub fn path() -> PathBuf {
    crate::palette::state_home().join("niruterm/retromode.toml")
}

impl State {
    pub fn parse(text: &str) -> State {
        let mut s = State::default();
        let Ok(v) = text.parse::<toml::Value>() else {
            return s;
        };
        s.profile = v
            .get("profile")
            .and_then(|x| x.as_str())
            .filter(|n| super::profile::valid_name(n))
            .map(str::to_string);
        if let Some(t) = v.get("colors").and_then(|x| x.as_table()) {
            for (name, c) in t {
                let n = |k: &str| {
                    c.get(k)
                        .and_then(|x| x.as_integer())
                        .filter(|n| (0..16).contains(n))
                        .map(|n| n as u8)
                };
                if let (Some(border), Some(background), Some(text)) =
                    (n("border"), n("background"), n("text"))
                {
                    if super::profile::valid_name(name) {
                        s.colors.insert(
                            name.clone(),
                            Colors {
                                border,
                                background,
                                text,
                            },
                        );
                    }
                }
            }
        }
        s
    }

    pub fn render(&self) -> String {
        let mut out = String::from(
            "# RETROMODE remembers this (NIRUTERM). RETRO RESET clears the colours.\n",
        );
        if let Some(p) = &self.profile {
            out.push_str(&format!("profile = \"{p}\"\n"));
        }
        for (name, c) in &self.colors {
            out.push_str(&format!(
                "\n[colors.{name}]\nborder = {}\nbackground = {}\ntext = {}\n",
                c.border, c.background, c.text
            ));
        }
        out
    }

    pub fn load(path: &Path) -> State {
        std::fs::read_to_string(path)
            .map(|t| State::parse(&t))
            .unwrap_or_default()
    }

    /// Written to a new file that replaces the old one, so a reader never
    /// sees half of it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
        std::fs::write(&tmp, self.render())?;
        std::fs::rename(&tmp, path)
    }

    /// The colours of a profile: what POKE chose, else its own.
    pub fn colors_for(&self, profile: &super::profile::Profile) -> Colors {
        self.colors
            .get(&profile.name)
            .copied()
            .unwrap_or(profile.colors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_survives_a_round_trip_and_ignores_rubbish() {
        let mut s = State {
            profile: Some("c64".into()),
            ..State::default()
        };
        s.colors.insert(
            "c64".into(),
            Colors {
                border: 2,
                background: 0,
                text: 5,
            },
        );
        let back = State::parse(&s.render());
        assert_eq!(back, s);
        assert_eq!(State::parse("not toml ["), State::default());
        let odd = "profile = \"../etc\"\n[colors.c64]\nborder = 99\nbackground = 0\ntext = 1\n";
        assert_eq!(State::parse(odd), State::default());
    }

    #[test]
    fn saving_replaces_the_file_and_poked_colours_win() {
        let dir = std::env::temp_dir().join(format!("niruterm-state-{}", std::process::id()));
        let file = dir.join("deep/retromode.toml");
        let p = super::super::profile::parse(super::super::profile::BUILTIN[0].1).unwrap();
        let mut s = State::load(&file);
        assert_eq!(s.colors_for(&p), p.colors);
        s.colors.insert(
            "c64".into(),
            Colors {
                border: 1,
                background: 2,
                text: 3,
            },
        );
        s.save(&file).unwrap();
        let again = State::load(&file);
        assert_eq!(again.colors_for(&p).background, 2);
        assert_eq!(
            std::fs::read_dir(file.parent().unwrap()).unwrap().count(),
            1
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
