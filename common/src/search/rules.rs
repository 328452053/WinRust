use super::{REQUEST_MAX, sort_paths};
use std::{fs, io, path::PathBuf};

/// One line of `%APPDATA%\WinRust\search-exclude.txt`. `D:\Builds` hides that folder and everything in it, `W:` the whole
/// drive; a line without a drive (`node_modules`, `AppData\Local\Temp`) hides files or folders with that name wherever
/// they are. Whole names, no wildcards, any case. Empty lines and lines starting with `#` are skipped.
#[derive(Clone, Debug, PartialEq)]
pub struct Exclude {
    pub drive: Option<char>,
    pub parts: Vec<String>, // lowercase folder names
}

impl Exclude {
    /// `comps`: a path's names below the drive's root, outermost first, as stored (any case).
    pub fn hides(&self, drive: char, comps: &[&str]) -> bool {
        let same = |c: &&str, p: &String| c.eq_ignore_ascii_case(p) || (!c.is_ascii() && lower_eq(c, p));
        match self.drive {
            Some(d) => d == drive.to_ascii_uppercase() && comps.len() >= self.parts.len() && comps.iter().zip(&self.parts).all(|(c, p)| same(c, p)),
            None => comps.windows(self.parts.len()).any(|w| w.iter().zip(&self.parts).all(|(c, p)| same(c, p))),
        }
    }

    /// The whole drive `d`.
    pub fn hides_drive(&self, d: char) -> bool {
        self.drive == Some(d.to_ascii_uppercase()) && self.parts.is_empty()
    }

    /// As it travels in a query: always with a `:` or a leading `\`, which no file name contains.
    fn line(&self) -> String {
        let rest = self.parts.join("\\");
        self.drive.map_or_else(|| format!("\\{rest}"), |d| format!("{d}:\\{rest}"))
    }
}

/// `name.to_lowercase() == lower` without building the lowered name: the service asks this for every hit, rule and
/// window, and a mismatch shows at the first character. `str::to_lowercase` writes a word-final `Σ` as `ς`, which
/// `char::to_lowercase` does not, so names with a `Σ` take the full path.
fn lower_eq(name: &str, lower: &str) -> bool {
    if name.contains('\u{3a3}') {
        return name.to_lowercase() == lower;
    }
    name.chars().flat_map(char::to_lowercase).eq(lower.chars())
}

pub fn parse_excludes(text: &str) -> Vec<Exclude> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let l = l.trim().replace('/', "\\");
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let b = l.as_bytes();
            let (drive, rest) = if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' { (Some(b[0].to_ascii_uppercase() as char), &l[2..]) } else { (None, &l[..]) };
            let parts: Vec<String> = rest.split('\\').map(str::trim).filter(|p| !p.is_empty()).map(str::to_lowercase).collect();
            (drive.is_some() || !parts.is_empty()).then_some(Exclude { drive, parts })
        })
        .collect()
}

pub fn exclude_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"WinRust\search-exclude.txt"))
}

/// The user's exclusions, read on every search: a few lines, and an edit applies at once.
pub fn excludes() -> Vec<Exclude> {
    exclude_file().and_then(|f| fs::read_to_string(f).ok()).map_or_else(Vec::new, |t| parse_excludes(&t))
}

/// A result path (`D:\a\b.txt`) one of the rules hides. Other lines (`... 5 more`) are never hidden.
pub fn hidden(rules: &[Exclude], path: &str) -> bool {
    if rules.is_empty() {
        return false;
    }
    let mut it = path.split('\\');
    let Some(d) = it.next().and_then(|r| r.strip_suffix(':')).filter(|r| r.len() == 1).and_then(|r| r.chars().next()) else { return false };
    // Content search checks every candidate against names like .git and node_modules.
    // Scan once without collecting components, sharing Unicode lowercase work across rules.
    if rules.iter().all(|r| r.drive.is_none() && r.parts.len() == 1) {
        return it.filter(|c| !c.is_empty()).any(|c| {
            let ascii = c.is_ascii();
            let mut lower = None;
            rules.iter().any(|r| {
                let name = r.parts[0].as_str();
                c.eq_ignore_ascii_case(name)
                    || (!ascii && lower.get_or_insert_with(|| c.to_lowercase()).as_str() == name)
            })
        });
    }
    let comps: Vec<&str> = it.filter(|c| !c.is_empty()).collect();
    rules.iter().any(|r| r.hides(d, &comps))
}

/// The query as sent to a service: the typed text, then one exclusion per line (those that fit in `REQUEST_MAX`).
pub fn request(q: &str, rules: &[&Exclude]) -> String {
    let mut out = q.lines().next().unwrap_or("").to_string();
    for r in rules {
        let l = r.line();
        if out.len() + 1 + l.len() > REQUEST_MAX {
            break;
        }
        out.push('\n');
        out.push_str(&l);
    }
    out
}

/// Results the user pinned from the search card's right-click menu: %APPDATA%\WinRust\search-pins.txt, one path per line.
pub fn pins_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"WinRust\search-pins.txt"))
}

pub fn pins() -> Vec<String> {
    pins_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
        .unwrap_or_default()
}

pub fn is_pinned(pins: &[String], path: &str) -> bool {
    pins.iter().any(|x| x.eq_ignore_ascii_case(path))
}

/// Pins `path` or, when it is pinned already, unpins it. Returns whether it is pinned now.
pub fn toggle_pin(path: &str) -> io::Result<bool> {
    let f = pins_file().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no APPDATA"))?;
    let mut v = pins();
    let now = match v.iter().position(|x| x.eq_ignore_ascii_case(path)) {
        Some(i) => {
            v.remove(i);
            false
        }
        None => {
            v.push(path.to_string());
            true
        }
    };
    if let Some(dir) = f.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(f, v.join("\n"))?;
    Ok(now)
}

/// Moves the pins whose file name holds every query term (the service's own match rule) to the front of `paths`, best
/// match first, and returns how many there are. A matching pin the services did not return (cut by their 100-row limit,
/// or no service running) is added if `exists` says it is still there. An empty query pins nothing.
pub fn pin_first(paths: &mut Vec<String>, q: &str, pins: &[String], exists: impl Fn(&str) -> bool) -> usize {
    let terms: Vec<String> = q.split_whitespace().map(|t| t.to_lowercase()).collect();
    if terms.is_empty() || pins.is_empty() {
        return 0;
    }
    let mut front: Vec<String> = vec![];
    for pin in pins {
        let l = pin.to_lowercase();
        let file = l.rsplit('\\').next().unwrap_or(&l);
        if !terms.iter().all(|t| file.contains(t.as_str())) || front.iter().any(|f| f.eq_ignore_ascii_case(pin)) {
            continue;
        }
        match paths.iter().position(|p| p.eq_ignore_ascii_case(pin)) {
            Some(i) => front.push(paths.remove(i)),
            None if exists(pin) => front.push(pin.clone()),
            None => {}
        }
    }
    sort_paths(&mut front, q);
    let n = front.len();
    front.append(paths);
    *paths = front;
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_name_filter_agrees_with_component_matching() {
        let rules = parse_excludes(".git\nnode_modules\n\u{e4}rger\nk");
        for path in [r"C:\", r"C:\src\\.GIT\config", r"C:\node_modules.txt", "C:\\src\\\u{c4}RGER", "C:\\\u{212a}", r"C:\src\file"] {
            let comps: Vec<_> = path.split('\\').skip(1).filter(|c| !c.is_empty()).collect();
            assert_eq!(hidden(&rules, path), rules.iter().any(|r| r.hides('C', &comps)), "{path}");
        }
        assert!(!hidden(&rules, r"relative\.git"));
    }

    #[test]
    fn lazy_lowercase_agrees_with_str_to_lowercase() {
        let names = ["\u{c4}RGER", "\u{e4}rger", "\u{212a}", "\u{130}stanbul", "\u{3a3}", "O\u{3a3}", "\u{3a3}A", "\u{39f}\u{3a3}\u{39f}", "文档", "Zdj\u{118}cia", ""];
        for name in names {
            for other in names.iter().map(|n| n.to_lowercase()).chain(["k".into(), "i\u{307}stanbul".into(), "o\u{3c3}".into(), "o\u{3c2}".into()]) {
                assert_eq!(lower_eq(name, &other), name.to_lowercase() == other, "{name} vs {other}");
            }
        }
        let rule = &parse_excludes("\u{e4}rger\\zdj\u{119}cia")[0];
        assert!(rule.hides('C', &["Daten", "\u{c4}RGER", "ZDJ\u{118}CIA", "x.txt"]));
        assert!(!rule.hides('C', &["\u{c4}RGER", "Zdjecia"]));
    }
}
