//! Store project downloads, SHA-256 verification, zip extraction, and local install/removal.
use super::{IndexEntry, Manifest, fetch_deny_list, is_blocked, pin_matches};

/// True when `project` is safe to use as a folder name under `%LOCALAPPDATA%\WinRust\store`:
/// ASCII letters, digits, space, `.`, `_` and `-` only, not empty, not `.` or `..`.
pub fn safe_project_name(project: &str) -> bool {
    let n = project.trim();
    !n.is_empty()
        && n != "."
        && n != ".."
        && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-'))
}

/// Per-user install folder for an approved project (never under Program Files).
/// Returns `None` for a name that is not safe to use as a folder name.
pub fn install_dir(project: &str) -> Option<std::path::PathBuf> {
    if !safe_project_name(project) {
        return None;
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    Some(base.join("WinRust").join("store").join(project.trim()))
}

/// True if a project is installed per user.
pub fn is_installed(project: &str) -> bool {
    install_dir(project).is_some_and(|d| d.join("winrust.toml").is_file())
}

/// Remove a project installed per user. Returns Ok even if the folder is already gone.
pub fn remove_project(project: &str) -> Result<(), String> {
    let Some(d) = install_dir(project) else {
        return Err("unsafe project name".into());
    };
    if d.exists() {
        std::fs::remove_dir_all(&d).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The file name a download URL writes to when it is not a zip: the last path segment,
/// with any directory part stripped, falling back to `app.bin`.
pub fn download_file_name(url: &str) -> String {
    let last = url.rsplit('/').next().unwrap_or("");
    std::path::Path::new(last)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && *n != "." && *n != "..")
        .unwrap_or("app.bin")
        .to_string()
}

/// Fetch the raw manifest text from a repository at a pinned commit. None on failure.
pub fn fetch_manifest_text(repo: &str, commit: &str) -> Option<String> {
    if repo.trim().is_empty() || commit.trim().is_empty() {
        return None;
    }
    let url = format!("https://raw.githubusercontent.com/{repo}/{commit}/winrust.toml");
    let text = crate::mods::fetch(&url)?;
    let m = Manifest::parse(&text).ok()?;
    m.validate().ok()?;
    Some(text)
}

/// Fetch and validate a project's manifest from its repository at a pinned commit.
/// Returns None on network failure or invalid manifest.
pub fn fetch_manifest(repo: &str, commit: &str) -> Option<Manifest> {
    let m = fetch_manifest_text(repo, commit).and_then(|t| Manifest::parse(&t).ok())?;
    m.validate().ok()?;
    Some(m)
}

/// URL of an author's projects page (GitHub profile).
pub fn author_url(author: &str) -> String {
    format!("https://github.com/{author}")
}

/// Lower-case hex SHA-256 of `data`.
pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data).iter().map(|x| format!("{x:02x}")).collect()
}

/// Lower-case hex SHA-256 of everything `r` gives, read in pieces so that a large file never sits in memory. `go_on` gets
/// the bytes read so far after each piece; None when it said stop.
pub fn sha256_read(r: &mut impl std::io::Read, mut go_on: impl FnMut(u64) -> bool) -> std::io::Result<Option<String>> {
    use sha2::{Digest, Sha256};
    let (mut sha, mut buf, mut read) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 { break; }
        sha.update(&buf[..n]);
        read += n as u64;
        if !go_on(read) { return Ok(None); }
    }
    Ok(Some(sha.finalize().iter().map(|x| format!("{x:02x}")).collect()))
}

/// Download the bytes of an https URL (curl). None on failure.
pub fn download(url: &str) -> Option<Vec<u8>> {
    crate::mods::fetch_bytes(url)
}

/// Extract a zip archive's bytes into `dir` (creates it). Refuses path traversal.
pub fn extract_zip(data: &[u8], dir: &std::path::Path) -> Result<(), String> {
    use std::io::{Cursor, Read, Write};
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = file.enclosed_name() else { continue; };
        let outpath = dir.join(rel);
        let is_dir = file.name().map(|n| n.ends_with('/')).unwrap_or(false);
        if is_dir {
            std::fs::create_dir_all(&outpath).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = outpath.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut outfile = std::fs::File::create(&outpath).map_err(|e| e.to_string())?;
        let mut buf = [0u8; 8192];
        loop {
            let n = file.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            outfile.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Install an approved project per user: fetch manifest, check pin + deny list, download, verify sha256,
/// extract into install_dir, write winrust.toml. Returns the install dir.
pub fn install_project(entry: &IndexEntry) -> Result<std::path::PathBuf, String> {
    if entry.repo.trim().is_empty() {
        return Err("missing repo".into());
    }
    let manifest = fetch_manifest(&entry.repo, &entry.commit).ok_or_else(|| "could not fetch manifest".to_string())?;
    if !pin_matches(&manifest, entry, &entry.commit) {
        return Err("manifest does not match the pinned index entry".into());
    }
    let deny = fetch_deny_list(crate::mods::DENY_LIST);
    if is_blocked(&deny, &entry.commit, &manifest.sha256) {
        return Err("project is on the deny list".into());
    }
    let bytes = download(&manifest.download).ok_or_else(|| "download failed".to_string())?;
    if sha256_hex(&bytes).to_lowercase() != manifest.sha256.to_lowercase() {
        return Err("download hash does not match the manifest".into());
    }
    let dir = install_dir(&entry.name).ok_or_else(|| "unsafe project name".to_string())?;
    let _ = remove_project(&entry.name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if bytes.starts_with(b"PK") {
        extract_zip(&bytes, &dir)?;
    } else {
        let fname = download_file_name(&manifest.download);
        std::fs::write(dir.join(fname), &bytes).map_err(|e| e.to_string())?;
    }
    if let Some(text) = fetch_manifest_text(&entry.repo, &entry.commit) {
        let _ = std::fs::write(dir.join("winrust.toml"), text);
    } else {
        // ensure is_installed marker exists
        let _ = std::fs::write(dir.join("winrust.toml"), "");
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_read_in_pieces_has_the_checksum_of_the_whole() {
        assert_eq!(sha256_read(&mut &b"abc"[..], |_| true).unwrap().unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_read(&mut &b""[..], |_| true).unwrap().unwrap(), sha256_hex(b""));
        let big: Vec<u8> = (0..(2 << 20) + 7).map(|i| (i % 251) as u8).collect();
        let mut seen = vec![];
        assert_eq!(sha256_read(&mut &big[..], |n| { seen.push(n); true }).unwrap().unwrap(), sha256_hex(&big));
        assert_eq!(seen, [1 << 20, 2 << 20, (2 << 20) + 7]);
    }

    #[test]
    fn a_checksum_stops_when_asked() {
        let mut calls = 0;
        assert_eq!(sha256_read(&mut std::io::repeat(0), |_| { calls += 1; calls < 3 }).unwrap(), None);
        assert_eq!(calls, 3);
    }
}
