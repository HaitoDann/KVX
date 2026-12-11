//! Parsing of `tools/limine.lock` and SHA-256 verification.

use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Debug, PartialEq)]
pub struct Lock {
    pub repo: String,
    pub tag: String,
    pub commit: String,
    /// (expected hex digest, file name)
    pub files: Vec<(String, String)>,
}

pub fn parse(text: &str) -> Result<Lock, String> {
    let (mut repo, mut tag, mut commit, mut files) = (None, None, None, Vec::new());
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let err = || format!("limine.lock:{}: malformed line `{line}`", n + 1);
        match fields.as_slice() {
            ["repo", v] => repo = Some(v.to_string()),
            ["tag", v] => tag = Some(v.to_string()),
            ["commit", v] if is_hex(v, 40) => commit = Some(v.to_string()),
            ["sha256", h, f] if is_hex(h, 64) && is_plain_name(f) => {
                files.push((h.to_string(), f.to_string()))
            }
            _ => return Err(err()),
        }
    }
    let missing = |k| format!("limine.lock: missing `{k}`");
    if files.is_empty() {
        return Err("limine.lock: no sha256 entries".into());
    }
    Ok(Lock {
        repo: repo.ok_or_else(|| missing("repo"))?,
        tag: tag.ok_or_else(|| missing("tag"))?,
        commit: commit.ok_or_else(|| missing("commit"))?,
        files,
    })
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Reject paths: lock entries must name files at the root of the checkout.
fn is_plain_name(s: &str) -> bool {
    !s.is_empty() && s != "." && s != ".." && !s.contains(['/', '\\'])
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Check every locked file in `dir`. Returns the list of problems.
pub fn verify_dir(lock: &Lock, dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for (expected, name) in &lock.files {
        match std::fs::read(dir.join(name)) {
            Ok(bytes) => {
                let actual = sha256_hex(&bytes);
                if &actual != expected {
                    problems.push(format!("{name}: sha256 {actual}, expected {expected}"));
                }
            }
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: &str = "5be26a73d7b7b4d4477d18be94e1d16e615adf56";
    const H: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn parses_valid_lock() {
        let l = parse(&format!(
            "# c\nrepo r\ntag t\ncommit {C}\nsha256 {H} a.bin\n"
        ))
        .unwrap();
        assert_eq!(l.commit, C);
        assert_eq!(l.files, vec![(H.to_string(), "a.bin".to_string())]);
    }

    #[test]
    fn rejects_short_commit_and_paths() {
        assert!(parse(&format!("repo r\ntag t\ncommit abc\nsha256 {H} a\n")).is_err());
        assert!(parse(&format!("repo r\ntag t\ncommit {C}\nsha256 {H} ../a\n")).is_err());
        assert!(parse(&format!("repo r\ntag t\ncommit {C}\n")).is_err());
    }

    #[test]
    fn sha256_of_empty_input() {
        assert_eq!(sha256_hex(b""), H);
    }

    #[test]
    fn detects_tampered_file() {
        let dir = std::env::temp_dir().join(format!("kvx-lock-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a"), b"").unwrap();
        std::fs::write(dir.join("b"), b"tampered").unwrap();
        let lock = Lock {
            repo: "r".into(),
            tag: "t".into(),
            commit: C.into(),
            files: vec![
                (H.into(), "a".into()),
                (H.into(), "b".into()),
                (H.into(), "c".into()),
            ],
        };
        let problems = verify_dir(&lock, &dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].starts_with("b:"));
        assert!(problems[1].starts_with("c:"));
    }
}
