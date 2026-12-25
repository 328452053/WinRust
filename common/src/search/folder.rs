//! Names inside one folder, from the index of its drive: what a file manager's "search in this folder" asks for.

use super::ask;
use crate::content::LIST;

/// First line of the reply to `folder_request`. A service from before it answers with another one, or with none.
pub const NAMED: &str = "\u{2}named";
/// More hits than this are not listed: the reply has no `NAMED` line, and the caller walks the folder.
pub const NAMED_MAX: usize = 10_000;

/// `\u{2}folder\u{2}\u{2}text`: the files and folders below `folder` with `text` (lowercase) in the name. A service that only
/// knows how to list files takes the text for an extension.
fn folder_request(folder: &str, text: &str) -> String { format!("{LIST}{folder}{LIST}{LIST}{text}") }

fn named(reply: &str) -> Option<Vec<String>> {
    reply.strip_prefix(NAMED)?.strip_prefix('\n').map(|paths| paths.lines().map(String::from).collect())
}

/// Full paths of everything below `folder` (`C:\dir`, no link on its way) with `text` in its name, in no order. None = no
/// index can tell: no service for the drive, one that is too old, or too many hits.
pub fn names_in(folder: &str, text: &str) -> Option<Vec<String>> {
    if text.is_empty() || text.contains(['\n', LIST]) || folder.contains(['\n', LIST]) { return None; }
    let request = folder_request(folder, &text.to_lowercase());
    if request.len() > super::REQUEST_MAX { return None; }
    named(&ask(folder.chars().next()?.to_ascii_uppercase(), &request)?.ok()?)
}

#[cfg(test)]
#[test]
fn only_a_reply_to_this_request_counts() {
    assert_eq!(folder_request(r"C:\a b", "x y"), "\u{2}C:\\a b\u{2}\u{2}x y");
    assert_eq!(named("\u{2}named\nC:\\a\nC:\\b"), Some(vec!["C:\\a".into(), "C:\\b".into()]));
    assert_eq!(named("\u{2}named\n"), Some(vec![]));
    assert_eq!(named("\u{2}ok\n"), None, "a service from before this request");
    assert_eq!(named(""), None);
}
