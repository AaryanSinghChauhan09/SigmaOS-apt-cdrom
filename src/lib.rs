//! SigmaOS-apt-cdrom — Debian CD-ROM/APT source management.
//!
//! SigmaOS-native component's `apt-cdrom`: manages `cdrom:` entries in
//! `sources.list` — identifying a disc (by `.disk/info` `DISK_LABEL` /
//! `DISK_TITLE`), validating it carries a usable `dists/` tree, and emitting
//! the correct one-line `deb cdrom:[label]/ distro component(s)` source.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// The path is not a usable APT disc (missing `.disk/info` or `dists/`).
    #[error("not an apt disc: {0}")]
    NotDisc(PathBuf),
    /// `.disk/info` existed but had no `DISK_LABEL`/`DISK_TITLE`.
    #[error("disc missing DISK_LABEL/DISK_TITLE: {0}")]
    NoLabel(PathBuf),
    /// The requested suite or component is not present on the disc.
    #[error("unavailable on disc: {0}")]
    NotAvailable(String),
    /// The sources.list already contains a cdrom entry for this label.
    #[error("cdrom entry already present: {0}")]
    AlreadyPresent(String),
    /// No cdrom entry matched the label/suite being removed.
    #[error("no matching cdrom entry: {0}")]
    NotFound(String),
    /// Underlying I/O failure.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}

/// Result alias for component operations.
pub type ComponentResult<T> = Result<T, ComponentError>;

/// A recognised APT CD-ROM source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CdromSource {
    /// The `cdrom:[label]` token used in sources.list.
    pub label: String,
    /// Filesystem path the disc is mounted at.
    pub mount: PathBuf,
    /// Suite/distribution directory under `dists/` (e.g. `stable`).
    pub suite: String,
    /// Components (e.g. `main`, `contrib`, `non-free`).
    pub components: Vec<String>,
}

impl CdromSource {
    /// Probe `path` as an APT disc: requires `.disk/info` with a label and a
    /// `dists/` directory. Returns the identified source (suite/components
    /// default to `stable`/`main` and can be overridden).
    pub fn probe(
        path: impl AsRef<Path>,
        suite: &str,
        components: &[&str],
    ) -> ComponentResult<Self> {
        let root = path.as_ref();
        let info = root.join(".disk").join("info");
        if !info.is_file() || !root.join("dists").is_dir() {
            return Err(ComponentError::NotDisc(root.to_path_buf()));
        }
        let text = fs::read_to_string(&info)?;
        let mut label = None;
        let mut title = None;
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("DISK_LABEL=") {
                label = Some(v.trim().to_string());
            }
            if let Some(v) = line.strip_prefix("DISK_TITLE=") {
                title = Some(v.trim().to_string());
            }
        }
        // Prefer the more descriptive title, else label.
        let name = title
            .or(label)
            .ok_or_else(|| ComponentError::NoLabel(root.to_path_buf()))?;
        Ok(Self {
            label: name,
            mount: root.to_path_buf(),
            suite: suite.to_string(),
            components: components.iter().map(|s| s.to_string()).collect(),
        })
    }

    /// The `deb cdrom:[...]` sources.list line for this disc.
    pub fn sources_line(&self) -> String {
        let comps = if self.components.is_empty() {
            "main".to_string()
        } else {
            self.components.join(" ")
        };
        format!("deb cdrom:[{}]/ {} {}", self.label, self.suite, comps)
    }

    /// Distributions present under `dists/`.
    pub fn available_suites(&self) -> ComponentResult<Vec<String>> {
        let dists = self.mount.join("dists");
        let mut out = Vec::new();
        for e in fs::read_dir(&dists)? {
            let e = e?;
            if e.file_type()?.is_dir() {
                out.push(e.file_name().to_string_lossy().into_owned());
            }
        }
        out.sort();
        Ok(out)
    }
}

impl fmt::Display for CdromSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.sources_line())
    }
}

/// A parsed `deb cdrom:[label]/ suite components` sources.list entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CdromEntry {
    /// 1-based line number in the sources file.
    pub line_no: usize,
    /// The `cdrom:[label]` token (label only, without `cdrom:[`/`]`).
    pub label: String,
    /// Suite/distribution (e.g. `stable`).
    pub suite: String,
    /// Components on that line (empty for flat-repo style).
    pub components: Vec<String>,
    /// Whether the line was commented out.
    pub commented: bool,
}

/// Parse a sources.list line into a cdrom entry, if it is one.
/// Accepts both `deb` and `deb-src`, with optional `[options]` between them
/// and the `cdrom:[...]` URI. Returns `None` for non-cdrom lines.
pub fn parse_cdrom_line(line_no: usize, raw: &str) -> Option<CdromEntry> {
    let trimmed = raw.trim();
    let commented = trimmed.starts_with('#');
    let body = trimmed.strip_prefix('#').unwrap_or(trimmed).trim();
    let (kind, after_kind) = match body.split_once(char::is_whitespace) {
        Some((k, r)) => (k, r.trim_start()),
        None => return None,
    };
    if kind != "deb" && kind != "deb-src" {
        return None;
    }
    // Skip optional `[options]` token(s) before the URI.
    let mut uri_part = after_kind;
    while uri_part.starts_with('[') {
        let close_opt = uri_part.find(']')?;
        uri_part = uri_part[close_opt + 1..].trim_start();
    }
    let inner = uri_part.strip_prefix("cdrom:[")?;
    let close = inner.find(']')?;
    let label = inner[..close].to_string();
    let after_label = inner[close + 1..].trim_start_matches('/').trim_start();
    let rest: Vec<&str> = after_label.split_whitespace().collect();
    if rest.is_empty() {
        return None;
    }
    Some(CdromEntry {
        line_no,
        label,
        suite: rest[0].to_string(),
        components: rest[1..].iter().map(|s| s.to_string()).collect(),
        commented,
    })
}

/// A sources.list-style file with cdrom-entry management.
///
/// Preserves comments and non-cdrom lines verbatim; `add`/`remove` operate
/// on `deb cdrom:[...]` lines only. This mirrors `apt-cdrom add/del`.
#[derive(Debug)]
pub struct SourcesFile {
    /// Path the file was loaded from (or will be written to).
    pub path: PathBuf,
    lines: Vec<String>,
}

impl SourcesFile {
    /// Load a sources file, creating an empty one if it does not exist.
    pub fn load(path: impl AsRef<Path>) -> ComponentResult<Self> {
        let path = path.as_ref().to_path_buf();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.into()),
        };
        Ok(Self {
            path,
            lines: text.lines().map(|l| l.to_string()).collect(),
        })
    }

    /// All cdrom entries (active and commented) with line numbers.
    pub fn cdrom_entries(&self) -> Vec<CdromEntry> {
        self.lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| parse_cdrom_line(i + 1, l))
            .collect()
    }

    /// Active (uncommented) cdrom entries only.
    pub fn active_entries(&self) -> Vec<CdromEntry> {
        self.cdrom_entries()
            .into_iter()
            .filter(|e| !e.commented)
            .collect()
    }

    /// Append a disc's `deb cdrom:` line unless already present.
    /// Validates `suite`/`components` against the disc's `dists/` tree.
    pub fn add(&mut self, source: &CdromSource) -> ComponentResult<()> {
        let suites = source.available_suites()?;
        if !suites.iter().any(|s| s == &source.suite) {
            return Err(ComponentError::NotAvailable(format!(
                "suite {} (available: {})",
                source.suite,
                suites.join(", ")
            )));
        }
        if source.components.is_empty() {
            return Err(ComponentError::NotAvailable(
                "no components requested".to_string(),
            ));
        }
        let exists = self
            .cdrom_entries()
            .iter()
            .any(|e| !e.commented && e.label == source.label && e.suite == source.suite);
        if exists {
            return Err(ComponentError::AlreadyPresent(source.label.clone()));
        }
        self.lines.push(source.sources_line());
        Ok(())
    }

    /// Remove all `deb cdrom:` lines matching `label` (commented or not).
    /// Returns how many lines were removed.
    pub fn remove(&mut self, label: &str) -> ComponentResult<usize> {
        let before = self.lines.len();
        self.lines.retain(|l| match parse_cdrom_line(0, l) {
            Some(e) => e.label != label,
            None => true,
        });
        let removed = before - self.lines.len();
        if removed == 0 {
            return Err(ComponentError::NotFound(label.to_string()));
        }
        Ok(removed)
    }

    /// Write the file back atomically (temp + rename).
    pub fn write(&self) -> ComponentResult<()> {
        let mut out = self.lines.join("\n");
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        let mut tmp_os = self.path.clone().into_os_string();
        tmp_os.push(".tmp");
        let tmp = PathBuf::from(tmp_os);
        fs::write(&tmp, out)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    /// Current file contents as text.
    pub fn contents(&self) -> String {
        let mut out = self.lines.join("\n");
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_disc(root: &Path, label: &str) -> PathBuf {
        let disk = root.join(".disk");
        fs::create_dir_all(&disk).unwrap();
        fs::write(
            disk.join("info"),
            format!("DISK_LABEL={}\nDISK_TITLE={}\n", label, label),
        )
        .unwrap();
        fs::create_dir_all(root.join("dists").join("stable")).unwrap();
        fs::create_dir_all(root.join("dists").join("testing")).unwrap();
        root.to_path_buf()
    }

    #[test]
    fn probe_identifies_disc() {
        let dir = std::env::temp_dir().join(format!("cdrom-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mnt = make_disc(&dir, "Debian 12.5 amd64");
        let src = CdromSource::probe(&mnt, "stable", &["main", "contrib"]).unwrap();
        assert_eq!(src.label, "Debian 12.5 amd64");
        assert_eq!(src.suite, "stable");
        assert_eq!(src.components, vec!["main", "contrib"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sources_line_format() {
        let src = CdromSource {
            label: "Debian 12".into(),
            mount: PathBuf::from("/media/cdrom"),
            suite: "stable".into(),
            components: vec!["main".into(), "non-free".into()],
        };
        assert_eq!(
            src.sources_line(),
            "deb cdrom:[Debian 12]/ stable main non-free"
        );
    }

    #[test]
    fn rejects_non_disc() {
        let dir = std::env::temp_dir().join(format!("notdisc-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(matches!(
            CdromSource::probe(&dir, "stable", &["main"]),
            Err(ComponentError::NotDisc(_))
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lists_available_suites() {
        let dir = std::env::temp_dir().join(format!("cdrom2-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mnt = make_disc(&dir, "X");
        let src = CdromSource::probe(&mnt, "stable", &["main"]).unwrap();
        let suites = src.available_suites().unwrap();
        assert_eq!(suites, vec!["stable", "testing"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_cdrom_variants() {
        let e = parse_cdrom_line(1, "deb cdrom:[Debian 12]/ stable main contrib").unwrap();
        assert_eq!(e.label, "Debian 12");
        assert_eq!(e.suite, "stable");
        assert_eq!(e.components, vec!["main", "contrib"]);
        assert!(!e.commented);

        let e = parse_cdrom_line(2, "deb-src [trusted=yes] cdrom:[X]/ stable main").unwrap();
        assert_eq!(e.label, "X");
        assert!(e.commented == false);

        let e = parse_cdrom_line(3, "# deb cdrom:[Old]/ oldstable main").unwrap();
        assert!(e.commented);

        assert!(parse_cdrom_line(4, "deb http://x/ stable main").is_none());
        assert!(parse_cdrom_line(5, "# just a comment").is_none());
        assert!(parse_cdrom_line(6, "deb cdrom:[NoSuite]").is_none());
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cdromsf-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sources_add_remove_roundtrip() {
        let dir = temp_dir("rt");
        let mnt = make_disc(&dir.join("mnt"), "Debian 12.5 amd64");
        let src = CdromSource::probe(&mnt, "stable", &["main"]).unwrap();

        let list_path = dir.join("sources.list");
        fs::write(
            &list_path,
            "# comment\ndeb http://deb.debian.org stable main\n",
        )
        .unwrap();
        let mut sf = SourcesFile::load(&list_path).unwrap();
        sf.add(&src).unwrap();
        sf.write().unwrap();

        let text = fs::read_to_string(&list_path).unwrap();
        assert!(text.contains("deb cdrom:[Debian 12.5 amd64]/ stable main"));
        assert!(text.contains("deb http://deb.debian.org"));

        let sf2 = SourcesFile::load(&list_path).unwrap();
        assert_eq!(sf2.active_entries().len(), 1);
        assert_eq!(sf2.active_entries()[0].label, "Debian 12.5 amd64");

        // duplicate add rejected
        let mut sf3 = SourcesFile::load(&list_path).unwrap();
        assert!(matches!(
            sf3.add(&src),
            Err(ComponentError::AlreadyPresent(_))
        ));

        let mut sf4 = SourcesFile::load(&list_path).unwrap();
        assert_eq!(sf4.remove("Debian 12.5 amd64").unwrap(), 1);
        assert!(matches!(
            sf4.remove("Debian 12.5 amd64"),
            Err(ComponentError::NotFound(_))
        ));
        sf4.write().unwrap();
        let text2 = fs::read_to_string(&list_path).unwrap();
        assert!(!text2.contains("cdrom:"));
        assert!(text2.contains("deb http://deb.debian.org"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sources_add_rejects_bad_suite() {
        let dir = temp_dir("bad");
        let mnt = make_disc(&dir.join("mnt"), "X");
        let src = CdromSource::probe(&mnt, "nonexistent", &["main"]).unwrap();
        let list_path = dir.join("sources.list");
        let mut sf = SourcesFile::load(&list_path).unwrap();
        assert!(matches!(sf.add(&src), Err(ComponentError::NotAvailable(_))));
        let _ = fs::remove_dir_all(&dir);
    }
}
