//! Index loading and XDG-backed recent-path state.

use std::fmt;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use lastref_core::xdg::XdgDirs;
use lastref_core::{Index, IndexError, read_index, read_index_file};

/// File name under `$XDG_STATE_HOME/lastref/` holding recent index paths.
pub const RECENTS_FILE: &str = "recent-indexes";
/// Maximum number of recent index paths kept.
pub const MAX_RECENTS: usize = 10;

/// Where an index should be read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexSource {
    /// A file path.
    Path(PathBuf),
    /// Standard input (`-`).
    Stdin,
}

impl IndexSource {
    /// Interpret a CLI argument: `-` is stdin, anything else is a path.
    pub fn from_arg(arg: &str) -> Self {
        if arg == "-" {
            Self::Stdin
        } else {
            Self::Path(PathBuf::from(arg))
        }
    }

    /// Short human-readable label for headers and errors.
    pub fn describe(&self) -> String {
        match self {
            Self::Path(path) => path.display().to_string(),
            Self::Stdin => "stdin".to_string(),
        }
    }
}

/// Error returned when loading an index.
#[derive(Debug)]
pub struct LoadError {
    /// Source that failed to load.
    pub source: IndexSource,
    /// Underlying core index error.
    pub error: IndexError,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot read {}: {}", self.source.describe(), self.error)
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Load and validate an index from a path or stdin.
pub fn load_index(source: &IndexSource) -> Result<Index, LoadError> {
    load_index_with(source, || io::stdin().lock())
}

fn load_index_with<R: BufRead>(
    source: &IndexSource,
    stdin: impl FnOnce() -> R,
) -> Result<Index, LoadError> {
    let result = match source {
        IndexSource::Path(path) => read_index_file(path),
        IndexSource::Stdin => read_index(stdin()),
    };
    result.map_err(|error| LoadError {
        source: source.clone(),
        error,
    })
}

/// Resolve the recents state file path from XDG state.
pub fn recents_path(xdg: &XdgDirs) -> PathBuf {
    xdg.state_dir().join(RECENTS_FILE)
}

/// Load recent index paths; missing or unreadable state yields an empty list.
///
/// Paths that still exist are resolved to absolute canonical paths so they keep
/// working when the UI is launched from another directory.
pub fn load_recents(path: &Path) -> Vec<PathBuf> {
    match fs::read_to_string(path) {
        Ok(text) => parse_recents(&text)
            .into_iter()
            .map(|recent| fs::canonicalize(&recent).unwrap_or(recent))
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Parse one path per line, de-duplicated, newest first, capped at [`MAX_RECENTS`].
pub fn parse_recents(text: &str) -> Vec<PathBuf> {
    let mut recents = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let path = PathBuf::from(line);
        if recents.contains(&path) {
            continue;
        }
        recents.push(path);
        if recents.len() == MAX_RECENTS {
            break;
        }
    }
    recents
}

/// Move `path` to the front of `recents`, removing duplicates and trimming to the cap.
pub fn remember_recent(recents: &mut Vec<PathBuf>, path: &Path) {
    recents.retain(|existing| existing != path);
    recents.insert(0, path.to_path_buf());
    recents.truncate(MAX_RECENTS);
}

/// Persist recents best-effort (creating the state directory if needed).
pub fn save_recents(path: &Path, recents: &[PathBuf]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut body = String::new();
    for recent in recents.iter().take(MAX_RECENTS) {
        if let Some(text) = recent.to_str()
            && !text.contains('\n')
            && !text.contains('\r')
        {
            body.push_str(text);
            body.push('\n');
        }
    }
    fs::write(path, body)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    const V2_FIXTURE: &str = include_str!("../tests/fixtures/snapper-v2.jsonl");
    const V1_FIXTURE: &str = include_str!("../tests/fixtures/snapper-v1.jsonl");

    #[test]
    fn source_from_arg_treats_dash_as_stdin() {
        assert_eq!(IndexSource::from_arg("-"), IndexSource::Stdin);
        assert_eq!(
            IndexSource::from_arg("/tmp/a.jsonl"),
            IndexSource::Path(PathBuf::from("/tmp/a.jsonl"))
        );
    }

    #[test]
    fn loads_v2_fixture_from_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("index.jsonl");
        fs::write(&path, V2_FIXTURE).unwrap();

        let source = IndexSource::Path(path.clone());
        let index = load_index(&source).unwrap();
        assert_eq!(index.filesystem.mountpoint, "/");
        assert_eq!(index.snapshots.len(), 2);
        assert!(index.has_detail());
        assert_eq!(source.describe(), path.display().to_string());
    }

    #[test]
    fn loads_v1_fixture_from_path_for_compatibility() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("index-v1.jsonl");
        fs::write(&path, V1_FIXTURE).unwrap();

        let index = load_index(&IndexSource::Path(path)).unwrap();
        assert_eq!(index.snapshots.len(), 2);
        assert!(!index.has_detail());
        assert!(index.metadata_groups.is_empty());
    }

    #[test]
    fn loads_fixture_from_stdin_reader() {
        let index = load_index_with(&IndexSource::Stdin, || Cursor::new(V2_FIXTURE)).unwrap();
        assert_eq!(index.snapshots.len(), 2);
        assert_eq!(index.live_roots.len(), 1);
    }

    #[test]
    fn missing_path_reports_read_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing.jsonl");
        let error = load_index(&IndexSource::Path(path)).unwrap_err();
        assert!(error.to_string().contains("cannot read"));
        assert!(error.to_string().contains("missing.jsonl"));
    }

    #[test]
    fn malformed_index_reports_parse_error() {
        let error = load_index_with(&IndexSource::Stdin, || Cursor::new(b"{bad}\n")).unwrap_err();
        assert!(error.to_string().contains("malformed index"));
    }

    #[test]
    fn unsupported_newer_version_reports_error() {
        let newer = V2_FIXTURE.replacen("\"version\":2", "\"version\":99", 1);
        let error =
            load_index_with(&IndexSource::Stdin, || Cursor::new(newer.as_bytes())).unwrap_err();
        assert!(error.to_string().contains("unsupported index version 99"));
    }

    #[test]
    fn parse_recents_trims_dedupes_and_caps() {
        let mut text = String::from("\n /a.jsonl \n/a.jsonl\n/b.jsonl\n");
        for n in 0..20 {
            text.push_str(&format!("/extra-{n}.jsonl\n"));
        }
        let recents = parse_recents(&text);
        assert_eq!(recents.len(), MAX_RECENTS);
        assert_eq!(recents[0], PathBuf::from("/a.jsonl"));
        assert_eq!(recents[1], PathBuf::from("/b.jsonl"));
        assert_eq!(recents[2], PathBuf::from("/extra-0.jsonl"));
    }

    #[test]
    fn remember_recent_moves_to_front_and_caps() {
        let mut recents = vec![PathBuf::from("/a"), PathBuf::from("/b")];
        remember_recent(&mut recents, Path::new("/b"));
        assert_eq!(recents, vec![PathBuf::from("/b"), PathBuf::from("/a")]);

        for n in 0..20 {
            remember_recent(&mut recents, Path::new(&format!("/p{n}")));
        }
        assert_eq!(recents.len(), MAX_RECENTS);
        assert_eq!(recents[0], PathBuf::from("/p19"));
        assert_eq!(recents[9], PathBuf::from("/p10"));
    }

    #[test]
    fn save_and_load_recents_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("nested").join(RECENTS_FILE);
        let recents = vec![PathBuf::from("/b.jsonl"), PathBuf::from("/a.jsonl")];
        save_recents(&file, &recents).unwrap();
        assert_eq!(load_recents(&file), recents);
        assert_eq!(
            load_recents(&dir.path().join("missing")),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn recents_path_uses_xdg_state_dir() {
        let xdg = XdgDirs::from_lookup(|name| match name {
            "XDG_STATE_HOME" => Some("/tmp/state".into()),
            "HOME" => Some("/home/test".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(
            recents_path(&xdg),
            PathBuf::from("/tmp/state/lastref/recent-indexes")
        );
    }
}
