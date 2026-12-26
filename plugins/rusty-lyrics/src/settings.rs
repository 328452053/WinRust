//! `%APPDATA%\WinRust\mods\settings\rusty-lyrics.ini`: `key = word` lines, read again and again while the program runs.
use std::path::PathBuf;
use winrust_common::style::{read_or_missing, write_atomic_bytes};

const DEFAULTS: &str = "\
# Rusty lyrics: change the word after a = and save.

# on or off. Off ends the program, \"Rusty lyrics: on\" in the search (Alt+Space) starts it again.
# While it is on, the artist, title and length of each song Spotify plays go to lrclib.net to find the lyrics.
show = off

# right (beside the tray) or left (the left end of the bar)
side = right
";

#[derive(Debug, PartialEq)]
pub struct Settings {
    pub show: bool,
    pub left: bool,
}

impl Settings {
    /// None for an empty file: an editor is just writing it.
    fn parse(ini: &str) -> Option<Settings> {
        let ini = ini.to_lowercase();
        let value = |key| ini.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map_or("", |(_, v)| v.trim());
        (!ini.trim().is_empty()).then(|| Settings { show: value("show") == "on", left: value("side") == "left" })
    }

    pub fn read() -> Option<Settings> {
        Self::parse(&std::fs::read_to_string(file()?).ok()?)
    }
}

fn file() -> Option<PathBuf> {
    winrust_common::mods::dir().map(|d| d.join(r"settings\rusty-lyrics.ini"))
}

/// The same file with another word after `show =`; everything else stays as the user wrote it.
fn with_show(ini: &str, on: bool) -> String {
    let word = format!("show = {}", if on { "on" } else { "off" });
    let is_show = |l: &str| l.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("show"));
    let mut lines: Vec<&str> = ini.lines().map(|l| if is_show(l) { word.as_str() } else { l }).collect();
    if !lines.contains(&word.as_str()) { lines.push(&word); }
    lines.join("\n") + "\n"
}

/// Makes the file if there is none, and switches the lyrics on or off if asked to.
pub fn prepare(show: Option<bool>) -> std::io::Result<()> {
    let Some(file) = file() else { return Ok(()) };
    let old = read_or_missing(&file)?; // a file that cannot be read is not replaced
    let text = if old.is_empty() { DEFAULTS } else { &old };
    let new = show.map_or_else(|| text.to_string(), |on| with_show(text, on));
    if new == old { Ok(()) } else { write_atomic_bytes(&file, new.as_bytes()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_shown_or_sent_until_it_is_switched_on() {
        assert_eq!(Settings::parse(DEFAULTS), Some(Settings { show: false, left: false }));
        assert_eq!(Settings::parse(&with_show(DEFAULTS, true)), Some(Settings { show: true, left: false }));
        assert_eq!(with_show(&with_show(DEFAULTS, true), false), DEFAULTS);
    }

    #[test]
    fn the_file_of_the_separate_program_still_works() {
        let ini = "# side: right or left\n Show=on\n side = Left \nlanguage = de\n";
        assert_eq!(Settings::parse(ini), Some(Settings { show: true, left: true }));
        assert_eq!(with_show(ini, false), "# side: right or left\nshow = off\n side = Left \nlanguage = de\n");
        assert_eq!(with_show("side = left", true), "side = left\nshow = on\n");
        assert_eq!(Settings::parse(" \n"), None); // an editor is just writing it: keep what we have
    }
}
