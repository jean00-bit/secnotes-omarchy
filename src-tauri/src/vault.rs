use crate::crypto::{self, SecretKey};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::{self, OpenOptions};
#[cfg(not(windows))]
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use zeroize::Zeroize;

const VAULT_FILE: &str = "cofre.json";
const VAULT_AAD: &[u8] = b"NSV1";

#[cfg(not(test))]
const KDF_M_KIB: u32 = 65536;
#[cfg(not(test))]
const KDF_T: u32 = 3;
// Cheaper parameters for tests only; unlock reads params from the file.
#[cfg(test)]
const KDF_M_KIB: u32 = 64;
#[cfg(test)]
const KDF_T: u32 = 1;
const KDF_P: u32 = 1;

// Upper bounds accepted from a file, to reject absurd/hostile parameters.
const MAX_M_KIB: u32 = 1 << 20;
const MAX_T: u32 = 100;
const MAX_P: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderState {
    Missing,
    Empty,
    HasVault,
    NotEmptyNoVault,
    VaultLookalike,
}

#[derive(Debug, PartialEq, Eq)]
pub enum VaultError {
    FolderMissing,
    AlreadyExists,
    NotFound,
    WrongPassword,
    Corrupt,
    Lookalike,
    Internal,
    Io(String),
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VaultError::FolderMissing => f.write_str("Pasta não encontrada"),
            VaultError::AlreadyExists => f.write_str("Já existe um cofre nesta pasta"),
            VaultError::NotFound => f.write_str("Nenhum cofre nesta pasta"),
            VaultError::WrongPassword => f.write_str("Senha incorreta"),
            VaultError::Corrupt => f.write_str("Arquivo do cofre danificado"),
            VaultError::Lookalike => f.write_str(
                "Esta pasta tem um arquivo parecido com o cofre (ex.: cópia de sincronização). Verifique a pasta antes de criar um cofre novo.",
            ),
            VaultError::Internal => f.write_str("Erro interno ao processar o cofre"),
            VaultError::Io(e) => write!(f, "Erro ao acessar a pasta: {e}"),
        }
    }
}

impl std::error::Error for VaultError {}

impl From<io::Error> for VaultError {
    fn from(e: io::Error) -> Self {
        VaultError::Io(e.to_string())
    }
}

#[derive(Serialize, Deserialize)]
struct Kdf {
    alg: String,
    m_kib: u32,
    t: u32,
    p: u32,
    salt: String,
}

#[derive(Serialize, Deserialize)]
struct VaultFile {
    formato: u32,
    kdf: Kdf,
    chave_mestra: String,
}

/// A name a sync tool may give the vault when it copies or renames it: starts with `cofre`,
/// contains `.json`, and is not `cofre.json` itself (e.g. `cofre (1).json`,
/// `cofre.json.conflict1`).
fn is_vault_lookalike(name: &str) -> bool {
    name != VAULT_FILE && name.starts_with("cofre") && name.contains(".json")
}

fn has_vault_lookalike(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|rd| rd.flatten().any(|e| is_vault_lookalike(&e.file_name().to_string_lossy())))
        .unwrap_or(false)
}

/// `VaultLookalike`: no `cofre.json`, but a copy of it (see `is_vault_lookalike`). The UI
/// warns and does not offer to create a vault, so a second PC does not create a second one.
pub fn folder_state(dir: &Path) -> FolderState {
    if !dir.is_dir() {
        return FolderState::Missing;
    }
    if dir.join(VAULT_FILE).exists() {
        return FolderState::HasVault;
    }
    if has_vault_lookalike(dir) {
        return FolderState::VaultLookalike;
    }
    match fs::read_dir(dir) {
        Ok(rd) => {
            let any = rd
                .flatten()
                .any(|e| !e.file_name().to_string_lossy().starts_with('.'));
            if any {
                FolderState::NotEmptyNoVault
            } else {
                FolderState::Empty
            }
        }
        Err(_) => FolderState::Missing,
    }
}

pub fn create_vault(dir: &Path, password: &str) -> Result<SecretKey, VaultError> {
    create_vault_with(dir, password, KDF_M_KIB, KDF_T, KDF_P)
}

fn create_vault_with(dir: &Path, password: &str, m_kib: u32, t: u32, p: u32) -> Result<SecretKey, VaultError> {
    if !dir.is_dir() {
        return Err(VaultError::FolderMissing);
    }
    if dir.join(VAULT_FILE).exists() {
        return Err(VaultError::AlreadyExists);
    }
    if has_vault_lookalike(dir) {
        return Err(VaultError::Lookalike);
    }
    let mut salt = [0u8; 16];
    {
        use chacha20poly1305::aead::{rand_core::RngCore, OsRng};
        OsRng.fill_bytes(&mut salt);
    }
    let pw_key = crypto::derive_key_with(password, &salt, m_kib, t, p)
        .map_err(|_| VaultError::Internal)?;
    let master = crypto::random_key();
    let wrapped = crypto::seal(&pw_key, VAULT_AAD, master.as_bytes());
    let file = VaultFile {
        formato: 1,
        kdf: Kdf {
            alg: "argon2id".into(),
            m_kib,
            t,
            p,
            salt: hex::encode(salt),
        },
        chave_mestra: hex::encode(wrapped),
    };
    let json = serde_json::to_vec_pretty(&file).map_err(|_| VaultError::Internal)?;
    write_new_atomic(dir, VAULT_FILE, &json).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            VaultError::AlreadyExists
        } else {
            VaultError::from(e)
        }
    })?;
    Ok(master)
}

pub fn unlock_vault(dir: &Path, password: &str) -> Result<SecretKey, VaultError> {
    if !dir.is_dir() {
        return Err(VaultError::FolderMissing);
    }
    let bytes = match fs::read(dir.join(VAULT_FILE)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(VaultError::NotFound),
        Err(e) => return Err(e.into()),
    };
    let file: VaultFile = serde_json::from_slice(&bytes).map_err(|_| VaultError::Corrupt)?;
    let k = &file.kdf;
    if file.formato != 1
        || k.alg != "argon2id"
        || k.m_kib == 0
        || k.m_kib > MAX_M_KIB
        || k.t == 0
        || k.t > MAX_T
        || k.p == 0
        || k.p > MAX_P
        || k.m_kib < 8 * k.p
    {
        return Err(VaultError::Corrupt);
    }
    let salt: [u8; 16] = hex::decode(&k.salt)
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or(VaultError::Corrupt)?;
    let wrapped = hex::decode(&file.chave_mestra).map_err(|_| VaultError::Corrupt)?;
    let pw_key = crypto::derive_key_with(password, &salt, k.m_kib, k.t, k.p)
        .map_err(|_| VaultError::Internal)?;
    let mut raw = crypto::open(&pw_key, VAULT_AAD, &wrapped).map_err(|e| match e {
        crypto::CryptoError::Malformed => VaultError::Corrupt,
        _ => VaultError::WrongPassword,
    })?;
    let arr: Result<[u8; 32], _> = raw.as_slice().try_into();
    raw.zeroize();
    match arr {
        Ok(mut a) => {
            let key = SecretKey::from_bytes(a);
            a.zeroize();
            Ok(key)
        }
        Err(_) => Err(VaultError::Corrupt),
    }
}

fn write_tmp(dir: &Path, tmp_name: &str, bytes: &[u8]) -> io::Result<std::path::PathBuf> {
    let tmp = dir.join(tmp_name);
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let r = (|| {
        let mut f = opts.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    })();
    if let Err(e) = r {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(tmp)
}

/// Writes a unique `.<name>.<hex>.tmp`, fsyncs it, renames over `name` (replacing it), then
/// fsyncs the dir. The unique tmp name keeps concurrent saves of the same file from colliding.
pub fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let mut rnd = [0u8; 8];
    {
        use chacha20poly1305::aead::{rand_core::RngCore, OsRng};
        OsRng.fill_bytes(&mut rnd);
    }
    let tmp = write_tmp(dir, &format!(".{name}.{}.tmp", hex::encode(rnd)), bytes)?;
    let res = publish_replace(&tmp, &dir.join(name), dir);
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

#[cfg(not(windows))]
fn publish_replace(tmp: &Path, dest: &Path, dir: &Path) -> io::Result<()> {
    fs::rename(tmp, dest)?;
    File::open(dir)?.sync_all()
}

#[cfg(windows)]
fn publish_replace(tmp: &Path, dest: &Path, _dir: &Path) -> io::Result<()> {
    crate::windows::move_file(tmp, dest, true)
}

/// Like `write_atomic` but never replaces an existing `name`: fails with
/// `ErrorKind::AlreadyExists`. Prefers hard_link (atomic, no-clobber); on
/// filesystems without hard links (FUSE, FAT, some SMB) falls back to O_EXCL.
pub fn write_new_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let mut rnd = [0u8; 8];
    {
        use chacha20poly1305::aead::{rand_core::RngCore, OsRng};
        OsRng.fill_bytes(&mut rnd);
    }
    let tmp = write_tmp(dir, &format!(".{name}.{}.tmp", hex::encode(rnd)), bytes)?;
    publish_new(&tmp, dir, name, bytes)
}

#[cfg(not(windows))]
fn publish_new(tmp: &Path, dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let result = fs::hard_link(tmp, dir.join(name));
    let _ = fs::remove_file(tmp);
    match result {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(e),
        Err(_) => publish_create_new(dir, name, bytes)?,
    }
    File::open(dir)?.sync_all()
}

#[cfg(windows)]
fn publish_new(tmp: &Path, dir: &Path, name: &str, _bytes: &[u8]) -> io::Result<()> {
    let result = crate::windows::move_file(tmp, &dir.join(name), false);
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

/// Fallback publish: create the destination with O_EXCL and write it directly.
/// A partial file we created is removed on failure.
#[cfg(any(not(windows), test))]
fn publish_create_new(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let dest = dir.join(name);
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&dest)?; // AlreadyExists propagates untouched
    let r = f.write_all(bytes).and_then(|_| f.sync_all());
    if r.is_err() {
        drop(f);
        let _ = fs::remove_file(&dest);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use tempfile::TempDir;

    fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fs::read_dir(dir)
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                (
                    e.file_name().to_string_lossy().into_owned(),
                    fs::read(e.path()).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn create_then_unlock_returns_same_master_key() {
        let d = TempDir::new().unwrap();
        let a = create_vault(d.path(), "segredo").unwrap();
        let b = unlock_vault(d.path(), "segredo").unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
        assert_eq!(folder_state(d.path()), FolderState::HasVault);
    }

    #[test]
    fn unlock_wrong_password_errors_and_leaves_folder_untouched() {
        let d = TempDir::new().unwrap();
        create_vault(d.path(), "segredo").unwrap();
        let before = snapshot(d.path());
        assert_eq!(
            unlock_vault(d.path(), "errada").unwrap_err(),
            VaultError::WrongPassword
        );
        assert_eq!(before, snapshot(d.path()));
    }

    #[test]
    fn create_refuses_when_vault_exists() {
        let d = TempDir::new().unwrap();
        create_vault(d.path(), "a").unwrap();
        let before = snapshot(d.path());
        assert_eq!(
            create_vault(d.path(), "b").unwrap_err(),
            VaultError::AlreadyExists
        );
        assert_eq!(before, snapshot(d.path()));
    }

    #[test]
    fn open_missing_folder_returns_folder_missing() {
        let d = TempDir::new().unwrap();
        let gone = d.path().join("nao-existe");
        assert_eq!(folder_state(&gone), FolderState::Missing);
        assert_eq!(
            unlock_vault(&gone, "x").unwrap_err(),
            VaultError::FolderMissing
        );
        assert_eq!(VaultError::FolderMissing.to_string(), "Pasta não encontrada");
    }

    #[test]
    fn vault_json_contains_no_password_or_key() {
        let d = TempDir::new().unwrap();
        let pw = "senha-super-secreta";
        let master = create_vault(d.path(), pw).unwrap();
        let bytes = fs::read(d.path().join("cofre.json")).unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(!text.contains(pw));
        assert!(!text.contains(&hex::encode(master.as_bytes())));
        assert!(!bytes.windows(32).any(|w| w == master.as_bytes()));
        assert!(text.contains("\"alg\": \"argon2id\""));
    }

    #[test]
    fn write_atomic_leaves_no_tmp() {
        let d = TempDir::new().unwrap();
        write_atomic(d.path(), "x.note", b"um").unwrap();
        write_atomic(d.path(), "x.note", b"dois").unwrap();
        assert_eq!(fs::read(d.path().join("x.note")).unwrap(), b"dois");
        let names: Vec<_> = snapshot(d.path()).into_keys().collect();
        assert_eq!(names, vec!["x.note".to_string()]);
    }

    #[test]
    fn write_new_atomic_never_overwrites() {
        let d = TempDir::new().unwrap();
        fs::write(d.path().join("cofre.json"), b"original").unwrap();
        let e = write_new_atomic(d.path(), "cofre.json", b"novo").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(d.path().join("cofre.json")).unwrap(), b"original");
        let names: Vec<_> = snapshot(d.path()).into_keys().collect();
        assert_eq!(names, vec!["cofre.json".to_string()]);
        write_new_atomic(d.path(), "outro.json", b"ok").unwrap();
        assert_eq!(fs::read(d.path().join("outro.json")).unwrap(), b"ok");
    }

    #[test]
    fn unlock_corrupt_files_return_corrupt_and_stay_untouched() {
        let salt = [3u8; 16];
        let pw = crypto::derive_key_with("pw", &salt, 64, 1, 1).unwrap();
        let good = hex::encode(crypto::seal(&pw, VAULT_AAD, &[9u8; 32]));
        let short_key = hex::encode(crypto::seal(&pw, VAULT_AAD, &[9u8; 16]));
        let trunc = hex::encode(&hex::decode(&good).unwrap()[..20]);
        let mk = |alg: &str, m: u32, salt_hex: &str, cm: &str| {
            format!(
                r#"{{"formato":1,"kdf":{{"alg":"{alg}","m_kib":{m},"t":1,"p":1,"salt":"{salt_hex}"}},"chave_mestra":"{cm}"}}"#
            )
        };
        let sh = hex::encode(salt);
        let cases: Vec<(&str, String, VaultError)> = vec![
            ("json invalido", "{nao e json".into(), VaultError::Corrupt),
            ("salt hex ruim", mk("argon2id", 64, "zz", &good), VaultError::Corrupt),
            ("chave hex ruim", mk("argon2id", 64, &sh, "zz"), VaultError::Corrupt),
            ("salt curto", mk("argon2id", 64, "0011", &good), VaultError::Corrupt),
            ("alg errado", mk("argon2i", 64, &sh, &good), VaultError::Corrupt),
            ("m_kib absurdo", mk("argon2id", MAX_M_KIB + 1, &sh, &good), VaultError::Corrupt),
            ("chave truncada", mk("argon2id", 64, &sh, &trunc), VaultError::Corrupt),
            ("chave com tamanho errado", mk("argon2id", 64, &sh, &short_key), VaultError::Corrupt),
            ("senha errada", mk("argon2id", 64, &sh, &good), VaultError::WrongPassword),
        ];
        for (name, content, expected) in cases {
            let d = TempDir::new().unwrap();
            fs::write(d.path().join("cofre.json"), &content).unwrap();
            let pwd = if expected == VaultError::WrongPassword { "outra" } else { "pw" };
            assert_eq!(unlock_vault(d.path(), pwd).unwrap_err(), expected, "{name}");
            assert_eq!(fs::read(d.path().join("cofre.json")).unwrap(), content.as_bytes(), "{name}");
            assert_eq!(snapshot(d.path()).len(), 1, "{name}");
        }
        // sanity: the good file unlocks
        let d = TempDir::new().unwrap();
        fs::write(d.path().join("cofre.json"), mk("argon2id", 64, &sh, &good)).unwrap();
        assert_eq!(unlock_vault(d.path(), "pw").unwrap().as_bytes(), &[9u8; 32]);
    }

    #[test]
    fn publish_create_new_fallback_writes_and_refuses_existing() {
        let d = TempDir::new().unwrap();
        publish_create_new(d.path(), "cofre.json", b"conteudo").unwrap();
        assert_eq!(fs::read(d.path().join("cofre.json")).unwrap(), b"conteudo");
        let e = publish_create_new(d.path(), "cofre.json", b"outro").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(d.path().join("cofre.json")).unwrap(), b"conteudo");
        assert_eq!(snapshot(d.path()).len(), 1);
    }

    #[test]
    fn folder_state_detects_vault_lookalikes() {
        for name in ["cofre (1).json", "cofre.json.conflict1", "cofre-conflito.json", "cofre.json~"] {
            let d = TempDir::new().unwrap();
            fs::write(d.path().join(name), b"{}").unwrap();
            fs::write(d.path().join("x.note"), b"x").unwrap();
            assert_eq!(folder_state(d.path()), FolderState::VaultLookalike, "{name}");
            // Creation is refused too, and nothing is written.
            let before = snapshot(d.path());
            assert_eq!(create_vault(d.path(), "segredo").unwrap_err(), VaultError::Lookalike, "{name}");
            assert_eq!(before, snapshot(d.path()), "{name}");
        }
        // The real vault wins over a look-alike.
        let d = TempDir::new().unwrap();
        create_vault(d.path(), "segredo").unwrap();
        fs::write(d.path().join("cofre (1).json"), b"{}").unwrap();
        assert_eq!(folder_state(d.path()), FolderState::HasVault);
        // Hidden temp files and unrelated names are not look-alikes.
        let d = TempDir::new().unwrap();
        fs::write(d.path().join(".cofre.json.0011.tmp"), b"x").unwrap();
        assert_eq!(folder_state(d.path()), FolderState::Empty);
        fs::write(d.path().join("cofrinho.txt"), b"x").unwrap();
        assert_eq!(folder_state(d.path()), FolderState::NotEmptyNoVault);
    }

    #[test]
    fn nfc_and_nfd_passwords_open_the_same_vault() {
        let nfc = "caf\u{e9}-segredo";
        let nfd = "cafe\u{301}-segredo";
        assert_ne!(nfc, nfd);
        let d = TempDir::new().unwrap();
        let a = create_vault(d.path(), nfd).unwrap();
        let b = unlock_vault(d.path(), nfc).unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
        let d = TempDir::new().unwrap();
        let a = create_vault(d.path(), nfc).unwrap();
        let b = unlock_vault(d.path(), nfd).unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
    }

    fn golden_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/golden-v1")
    }
    const GOLDEN_PW: &str = "senha dourada caf\u{e9}";
    const GOLDEN_ID: &str = "00112233445566778899aabbccddeeff";
    const GOLDEN_HTML: &str = "<b>Ol\u{e1}</b>, <i>mundo</i><ul><li>um</li></ul>";

    /// Pins the on-disk format: a vault and a note written by format v1 must keep opening.
    #[test]
    fn golden_vault_and_note_still_open() {
        let dir = golden_dir();
        let key = unlock_vault(&dir, GOLDEN_PW).unwrap();
        let bytes = fs::read(dir.join(format!("{GOLDEN_ID}.note"))).unwrap();
        assert_eq!(&bytes[..6], b"NSN1\x01\x00");
        let n = crate::note::decode_note(&key, &bytes).unwrap();
        assert_eq!(n.id, GOLDEN_ID);
        assert_eq!(n.cor, crate::note::Color::Verde);
        assert_eq!(n.html, GOLDEN_HTML);
        assert_eq!((n.criada_em, n.editada_em), (1_700_000_000_000, 1_700_000_001_000));
        assert_eq!(unlock_vault(&dir, "senha errada").unwrap_err(), VaultError::WrongPassword);
    }

    /// Writes the golden fixture. Run once: `cargo test -- --ignored gerar_golden`.
    #[test]
    #[ignore]
    fn gerar_golden() {
        let dir = golden_dir();
        fs::create_dir_all(&dir).unwrap();
        assert!(fs::read_dir(&dir).unwrap().next().is_none(), "a pasta do golden já tem arquivos");
        let key = create_vault_with(&dir, GOLDEN_PW, 8, 1, 1).unwrap();
        let n = crate::note::Note {
            id: GOLDEN_ID.into(),
            cor: crate::note::Color::Verde,
            html: GOLDEN_HTML.into(),
            criada_em: 1_700_000_000_000,
            editada_em: 1_700_000_001_000,
        };
        fs::write(dir.join(format!("{GOLDEN_ID}.note")), crate::note::encode_note(&key, &n)).unwrap();
    }
}
