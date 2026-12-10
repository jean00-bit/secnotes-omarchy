use crate::crypto::SecretKey;
use crate::note::{decode_note, encode_note, new_note_id, Note};
use crate::vault::{write_atomic, write_new_atomic};
use notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, DebouncedEventBatch, Debouncer};
use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;

const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Most threads `scan` uses to read notes at once.
const SCAN_THREADS: usize = 8;

pub type Hash = [u8; 32];
pub type WatchHandle = Debouncer<notify::RecommendedWatcher>;

#[derive(Debug, Clone)]
pub struct Entry {
    pub file: String,
    pub note: Note,
    pub hash: Hash,
    pub conflito: bool,
}

#[derive(Debug)]
pub struct ScanResult {
    pub entries: Vec<Entry>,
    pub unreadable: usize,
    /// True when the folder itself could not be listed (e.g. Drive not mounted).
    pub pasta_indisponivel: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved { file: String, hash: Hash },
    Conflict { file: String, hash: Hash },
}

fn sha(bytes: &[u8]) -> Hash {
    Sha256::digest(bytes).into()
}

fn is_vault_name(name: &str) -> bool {
    name.starts_with("cofre") && name.ends_with(".json")
}

/// Read-only scan: never modifies, renames or deletes anything.
pub fn scan(dir: &Path, key: &SecretKey) -> ScanResult {
    let mut entries: Vec<Entry> = Vec::new();
    let mut unreadable = 0;
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return ScanResult { entries, unreadable, pasta_indisponivel: true },
    };
    let mut candidates = Vec::new();
    for de in rd {
        let de = match de {
            Ok(d) => d,
            Err(_) => {
                unreadable += 1;
                continue;
            }
        };
        let name = match de.file_name().into_string() {
            Ok(n) => n,
            Err(os) => {
                // Non-UTF-8 name: cannot be addressed by the UI; count if it looks like a note.
                if os.to_string_lossy().contains(".note") {
                    unreadable += 1;
                }
                continue;
            }
        };
        if name.starts_with('.') || is_vault_name(&name) {
            continue;
        }
        // Regular files only (symlinks and directories are ignored).
        let md = match de.metadata() {
            Ok(m) if m.is_file() => m,
            _ => continue,
        };
        let looks_note = name.contains(".note");
        if md.len() > MAX_FILE_BYTES {
            if looks_note {
                unreadable += 1;
            }
            continue;
        }
        candidates.push((name, de.path(), looks_note));
    }
    // Reading is the slow part on a network mount (each file is a round trip), so the files
    // are read and decrypted in parallel; the result is sorted below, so order does not matter.
    let workers = candidates.len().clamp(1, SCAN_THREADS);
    let chunk = candidates.len().div_ceil(workers).max(1);
    let results: Vec<(Vec<Entry>, usize)> = std::thread::scope(|scope| {
        let handles: Vec<_> = candidates
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    let mut found = Vec::new();
                    let mut bad = 0;
                    for (name, path, looks_note) in part {
                        let decoded = fs::read(path)
                            .ok()
                            .and_then(|bytes| decode_note(key, &bytes).ok().map(|note| (note, sha(&bytes))));
                        match decoded {
                            Some((note, hash)) => found.push(Entry { file: name.clone(), note, hash, conflito: false }),
                            None if *looks_note => bad += 1,
                            None => {}
                        }
                    }
                    (found, bad)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    for (found, bad) in results {
        entries.extend(found);
        unreadable += bad;
    }
    let mut counts = std::collections::HashMap::<String, usize>::new();
    for e in &entries {
        *counts.entry(e.note.id.clone()).or_default() += 1;
    }
    for e in &mut entries {
        e.conflito = counts[&e.note.id] > 1;
    }
    entries.sort_by(|a, b| {
        b.note.editada_em.cmp(&a.note.editada_em).then_with(|| a.file.cmp(&b.file))
    });
    ScanResult { entries, unreadable, pasta_indisponivel: false }
}

/// Reads and decrypts one note. Read-only. Same name/vault/size rules as `scan`/`save`.
pub fn read(dir: &Path, key: &SecretKey, file: &str) -> io::Result<(Note, Hash)> {
    check_name(file)?;
    check_not_vault(file)?;
    let path = dir.join(file);
    let md = fs::symlink_metadata(&path)?;
    if !md.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "não é um arquivo regular"));
    }
    if md.len() > MAX_FILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "arquivo grande demais"));
    }
    let bytes = fs::read(&path)?;
    let note = decode_note(key, &bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "não foi possível ler a nota"))?;
    Ok((note, sha(&bytes)))
}

fn write_conflict_copy(dir: &Path, bytes: &[u8]) -> io::Result<SaveOutcome> {
    loop {
        let file = format!("{}.note", new_note_id());
        match write_new_atomic(dir, &file, bytes) {
            Ok(()) => return Ok(SaveOutcome::Conflict { file, hash: sha(bytes) }),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

pub fn save(
    dir: &Path,
    key: &SecretKey,
    note: &Note,
    file: Option<&str>,
    expected_hash: Option<Hash>,
) -> io::Result<SaveOutcome> {
    let bytes = encode_note(key, note);
    let hash = sha(&bytes);
    let file = match file {
        None => {
            let name = format!("{}.note", note.id);
            return match write_new_atomic(dir, &name, &bytes) {
                Ok(()) => Ok(SaveOutcome::Saved { file: name, hash }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => write_conflict_copy(dir, &bytes),
                Err(e) => Err(e),
            };
        }
        Some(f) => {
            check_name(f)?;
            check_not_vault(f)?;
            f
        }
    };
    let path = dir.join(file);
    let on_disk = match fs::read(&path) {
        Ok(b) => Some(sha(&b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let ok = match (on_disk, expected_hash) {
        (Some(d), Some(x)) => d == x,
        (None, None) => true,
        // Changed under us, vanished while expected, or appeared when none was expected.
        _ => false,
    };
    if !ok {
        return write_conflict_copy(dir, &bytes);
    }
    // TOCTOU: another writer (the sync tool) could replace the file between the hash check
    // above and this rename. Accepted: the sync tool is the only other writer and the window
    // is tiny.
    write_atomic(dir, file, &bytes)?;
    Ok(SaveOutcome::Saved { file: file.to_string(), hash })
}

fn check_name(file: &str) -> io::Result<()> {
    if file.is_empty()
        || file.contains('/')
        || file.contains('\\')
        || file.contains("..")
        || file.contains('\0')
        || file.starts_with('.')
    {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "nome de arquivo inválido"));
    }
    Ok(())
}

fn check_not_vault(file: &str) -> io::Result<()> {
    if is_vault_name(file) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "arquivo do cofre"));
    }
    Ok(())
}

/// Deletes only a version the caller has read: `expected_hash` is required (not an Option)
/// and must match the file's current sha256, otherwise nothing is removed. Vault files are
/// refused. (Same TOCTOU window as `save`.)
pub fn delete(dir: &Path, file: &str, expected_hash: Hash) -> io::Result<()> {
    check_name(file)?;
    check_not_vault(file)?;
    let path = dir.join(file);
    let md = fs::symlink_metadata(&path)?;
    if !md.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "não é um arquivo regular"));
    }
    if sha(&fs::read(&path)?) != expected_hash {
        return Err(io::Error::other("nota alterada por fora"));
    }
    fs::remove_file(path)
}

/// True for paths whose change should trigger a refresh: non-dot file names.
fn relevant(path: &Path) -> bool {
    path.file_name()
        .map(|n| !n.to_string_lossy().starts_with('.'))
        .unwrap_or(false)
}

/// Keep the returned debouncer alive to keep watching.
pub fn watch(
    dir: &Path,
    on_change: impl Fn() + Send + 'static,
) -> notify::Result<WatchHandle> {
    let mut deb = new_debouncer(Duration::from_millis(500), move |res: DebounceEventResult| {
        match res {
            Ok(DebouncedEventBatch::Events(events)) => {
                if events.iter().any(|e| relevant(&e.path)) {
                    on_change();
                }
            }
            // Missed events: anything may have changed.
            Ok(DebouncedEventBatch::Rescan) => on_change(),
            Ok(_) => {}
            Err(_) => on_change(),
        }
    })?;
    deb.watcher().watch(dir, RecursiveMode::NonRecursive)?;
    Ok(deb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::random_key;
    use crate::note::Color;
    use std::collections::BTreeMap;
    use tempfile::TempDir;

    fn mk(id: &str, html: &str, ed: i64) -> Note {
        Note { id: id.into(), cor: Color::Amarelo, html: html.into(), criada_em: 1, editada_em: ed }
    }

    fn snapshot(d: &Path) -> BTreeMap<String, Vec<u8>> {
        fs::read_dir(d)
            .unwrap()
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().into_owned(), fs::read(e.path()).unwrap_or_default()))
            .collect()
    }

    fn saved(o: SaveOutcome) -> (String, Hash) {
        match o {
            SaveOutcome::Saved { file, hash } => (file, hash),
            other => panic!("esperava Saved, veio {other:?}"),
        }
    }

    #[test]
    fn save_new_then_scan_finds_it() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        let n = mk(&new_note_id(), "<b>oi</b>", 5);
        let (file, hash) = saved(save(d.path(), &k, &n, None, None).unwrap());
        assert_eq!(file, format!("{}.note", n.id));
        let r = scan(d.path(), &k);
        assert_eq!(r.unreadable, 0);
        assert_eq!(r.entries.len(), 1);
        assert_eq!(r.entries[0].note, n);
        assert_eq!(r.entries[0].hash, hash);
        assert!(!r.entries[0].conflito);
    }

    #[test]
    fn save_after_external_change_writes_conflict_copy() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        let n = mk(&new_note_id(), "v1", 5);
        let (file, hash) = saved(save(d.path(), &k, &n, None, None).unwrap());
        // external change
        let remote = mk(&n.id, "remoto", 6);
        fs::write(d.path().join(&file), encode_note(&k, &remote)).unwrap();
        let local = mk(&n.id, "local", 7);
        let out = save(d.path(), &k, &local, Some(&file), Some(hash)).unwrap();
        let cfile = match out {
            SaveOutcome::Conflict { file, .. } => file,
            o => panic!("esperava Conflict, veio {o:?}"),
        };
        assert_ne!(cfile, file);
        assert!(d.path().join(&file).exists() && d.path().join(&cfile).exists());
        let r = scan(d.path(), &k);
        assert_eq!(r.entries.len(), 2);
        assert!(r.entries.iter().all(|e| e.note.id == n.id && e.conflito));
        // remote version untouched
        let orig = r.entries.iter().find(|e| e.file == file).unwrap();
        assert_eq!(orig.note.html, "remoto");
    }

    #[test]
    fn save_when_file_vanished_or_exists_unexpectedly_conflicts() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        let n = mk(&new_note_id(), "x", 5);
        let (file, hash) = saved(save(d.path(), &k, &n, None, None).unwrap());
        // new-note save when <id>.note already exists
        assert!(matches!(save(d.path(), &k, &n, None, None).unwrap(), SaveOutcome::Conflict { .. }));
        fs::remove_file(d.path().join(&file)).unwrap();
        assert!(matches!(
            save(d.path(), &k, &n, Some(&file), Some(hash)).unwrap(),
            SaveOutcome::Conflict { .. }
        ));
        assert!(!d.path().join(&file).exists());
    }

    #[test]
    fn save_with_matching_hash_overwrites() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        let n = mk(&new_note_id(), "v1", 5);
        let (file, hash) = saved(save(d.path(), &k, &n, None, None).unwrap());
        let n2 = mk(&n.id, "v2", 6);
        let (file2, hash2) = saved(save(d.path(), &k, &n2, Some(&file), Some(hash)).unwrap());
        assert_eq!(file2, file);
        assert_ne!(hash2, hash);
        let r = scan(d.path(), &k);
        assert_eq!(r.entries.len(), 1);
        assert_eq!(r.entries[0].note.html, "v2");
        assert_eq!(r.entries[0].hash, hash2);
        assert_eq!(snapshot(d.path()).len(), 1, "sem tmp sobrando");
    }

    #[test]
    fn scan_handles_sync_artifacts() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        let a = mk(&new_note_id(), "a", 1);
        let b = mk(&new_note_id(), "b", 2);
        fs::write(d.path().join("a (1).note"), encode_note(&k, &a)).unwrap();
        fs::write(d.path().join("b.note.conflict1"), encode_note(&k, &b)).unwrap();
        fs::write(d.path().join(".c.note.tmp"), b"meio escrito").unwrap();
        fs::write(d.path().join("junk.note"), [7u8; 100]).unwrap();
        fs::write(d.path().join("cofre (1).json"), b"{}").unwrap();
        fs::write(d.path().join("readme.txt"), b"oi").unwrap();
        fs::create_dir(d.path().join("sub.note")).unwrap();
        let before = snapshot(d.path());
        let r = scan(d.path(), &k);
        assert_eq!(r.entries.len(), 2);
        assert_eq!(r.unreadable, 1);
        assert_eq!(snapshot(d.path()), before);
    }

    #[test]
    fn scan_oversized_note_is_unreadable_without_reading() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        fs::write(d.path().join("big.note"), vec![0u8; (MAX_FILE_BYTES + 1) as usize]).unwrap();
        fs::write(d.path().join("big.bin"), vec![0u8; (MAX_FILE_BYTES + 1) as usize]).unwrap();
        let r = scan(d.path(), &k);
        assert_eq!((r.entries.len(), r.unreadable), (0, 1));
    }

    #[test]
    fn scan_with_wrong_key_counts_unreadable_and_keeps_files() {
        let d = TempDir::new().unwrap();
        let n = mk(&new_note_id(), "a", 1);
        save(d.path(), &random_key(), &n, None, None).unwrap();
        let before = snapshot(d.path());
        let r = scan(d.path(), &random_key());
        assert_eq!((r.entries.len(), r.unreadable), (0, 1));
        assert_eq!(snapshot(d.path()), before);
    }

    #[test]
    fn delete_rejects_path_traversal() {
        let d = TempDir::new().unwrap();
        let sub = d.path().join("pasta");
        fs::create_dir(&sub).unwrap();
        fs::write(d.path().join("fora.note"), b"x").unwrap();
        fs::write(sub.join("dentro.note"), b"x").unwrap();
        fs::write(sub.join(".oculto"), b"x").unwrap();
        for bad in ["../fora.note", "a/b", "a\\b", "..", "", ".oculto", "x..y"] {
            let e = delete(&sub, bad, [0; 32]).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::InvalidInput, "{bad}");
        }
        assert!(d.path().join("fora.note").exists() && sub.join(".oculto").exists());
        // directories are refused
        fs::create_dir(sub.join("d.note")).unwrap();
        assert!(delete(&sub, "d.note", [0; 32]).is_err());
    }

    #[test]
    fn delete_requires_matching_hash_and_refuses_vault() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        fs::write(d.path().join("cofre.json"), b"{}").unwrap();
        let e = delete(d.path(), "cofre.json", sha(b"{}")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        assert!(d.path().join("cofre.json").exists());
        let n = mk(&new_note_id(), "x", 1);
        let (file, hash) = saved(save(d.path(), &k, &n, None, None).unwrap());
        assert!(delete(d.path(), &file, [9; 32]).is_err());
        assert!(d.path().join(&file).exists());
        delete(d.path(), &file, hash).unwrap();
        assert!(!d.path().join(&file).exists());
        // save to a vault name is refused
        let e = save(d.path(), &k, &n, Some("cofre.json"), Some(sha(b"{}"))).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(fs::read(d.path().join("cofre.json")).unwrap(), b"{}");
    }

    #[test]
    fn scan_missing_dir_is_unavailable() {
        let d = TempDir::new().unwrap();
        let r = scan(&d.path().join("nao-existe"), &random_key());
        assert!(r.pasta_indisponivel && r.entries.is_empty());
        assert!(!scan(d.path(), &random_key()).pasta_indisponivel);
    }

    #[test]
    fn scan_sorted_by_edited_desc() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        for (h, ed) in [("a", 10), ("b", 30), ("c", 20)] {
            save(d.path(), &k, &mk(&new_note_id(), h, ed), None, None).unwrap();
        }
        let r = scan(d.path(), &k);
        let order: Vec<_> = r.entries.iter().map(|e| e.note.html.as_str()).collect();
        assert_eq!(order, ["b", "c", "a"]);
    }

    #[test]
    fn relevant_filters_dotfiles() {
        assert!(relevant(Path::new("/x/abc.note")));
        assert!(!relevant(Path::new("/x/.abc.note.1f.tmp")));
    }

    #[test]
    fn watch_fires_on_new_file() {
        let d = TempDir::new().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let _w = watch(d.path(), move || {
            let _ = tx.send(());
        })
        .unwrap();
        fs::write(d.path().join(".oculto.tmp"), b"x").unwrap();
        fs::write(d.path().join("novo.note"), b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(3)).is_ok());
    }

    #[test]
    fn read_returns_note_and_scan_hash() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        let n = mk(&new_note_id(), "<b>oi</b>", 5);
        let (file, hash) = saved(save(d.path(), &k, &n, None, None).unwrap());
        let (got, h) = read(d.path(), &k, &file).unwrap();
        assert_eq!(got, n);
        assert_eq!(h, hash);
        assert_eq!(scan(d.path(), &k).entries[0].hash, h);
    }

    #[test]
    fn read_refuses_bad_names_vault_and_undecryptable() {
        let d = TempDir::new().unwrap();
        let k = random_key();
        fs::write(d.path().join("cofre.json"), b"{}").unwrap();
        fs::write(d.path().join("lixo.note"), b"lixo").unwrap();
        for f in ["../x.note", ".x.note.tmp", "cofre.json", "lixo.note", "nao-existe.note"] {
            assert!(read(d.path(), &k, f).is_err(), "{f}");
        }
        assert!(d.path().join("lixo.note").exists());
    }
}
