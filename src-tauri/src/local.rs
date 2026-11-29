//! Per-PC state (`local.json`): chosen folder and open-note geometry. No note text.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Geometry {
    pub workspace: String,
    pub monitor: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Serialize, Deserialize, Default)]
pub struct LocalState {
    pub pasta: Option<PathBuf>,
    #[serde(default)]
    pub abertas: BTreeMap<String, Geometry>,
}

pub fn local_path() -> PathBuf {
    let base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"),
    };
    base.join("notas-seguras").join("local.json")
}

/// Missing or corrupt file -> default (corrupt is kept as `.bad`). Any other read error
/// (e.g. permission denied) is logged to stderr and also yields the default; callers that
/// must not overwrite an unreadable file should use `load_local_from` and check the error.
pub fn load_local() -> LocalState {
    load_local_from(&local_path()).unwrap_or_else(|e| {
        eprintln!("notas-seguras: não foi possível ler local.json: {}", e.kind());
        LocalState::default()
    })
}

pub fn save_local(s: &LocalState) -> io::Result<()> {
    save_local_to(&local_path(), s)
}

/// NotFound -> Ok(default); parse error -> renamed to `.bad`, Ok(default);
/// other read errors -> Err (file untouched).
pub(crate) fn load_local_from(path: &Path) -> io::Result<LocalState> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(LocalState::default()),
        Err(e) => return Err(e),
    };
    Ok(match serde_json::from_slice(&bytes) {
        Ok(s) => s,
        Err(_) => {
            let mut bad = path.as_os_str().to_owned();
            bad.push(".bad");
            let _ = fs::rename(path, PathBuf::from(bad));
            LocalState::default()
        }
    })
}

pub(crate) fn save_local_to(path: &Path, s: &LocalState) -> io::Result<()> {
    let dir = path.parent().ok_or_else(|| io::Error::other("sem diretório"))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::other("nome inválido"))?;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let json = serde_json::to_vec_pretty(s).map_err(io::Error::other)?;
    crate::vault::write_atomic(dir, name, &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g() -> Geometry {
        Geometry { workspace: "3".into(), monitor: "eDP-1".into(), x: 10, y: -20, w: 300, h: 200 }
    }

    #[test]
    fn local_state_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("cfg").join("local.json");
        let mut s = LocalState::default();
        s.pasta = Some(PathBuf::from("/x/y"));
        s.abertas.insert("a".repeat(32), g());
        save_local_to(&p, &s).unwrap();
        let back = load_local_from(&p).unwrap();
        assert_eq!(back.pasta, s.pasta);
        assert_eq!(back.abertas, s.abertas);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(p.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
    }

    #[test]
    fn load_local_missing_is_default() {
        let d = tempfile::tempdir().unwrap();
        let s = load_local_from(&d.path().join("local.json")).unwrap();
        assert!(s.pasta.is_none() && s.abertas.is_empty());
    }

    #[test]
    fn load_local_invalid_file_is_preserved_as_bad() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("local.json");
        fs::write(&p, b"{not json").unwrap();
        let s = load_local_from(&p).unwrap();
        assert!(s.pasta.is_none() && s.abertas.is_empty());
        assert!(!p.exists());
        assert_eq!(fs::read(d.path().join("local.json.bad")).unwrap(), b"{not json");
    }
}
