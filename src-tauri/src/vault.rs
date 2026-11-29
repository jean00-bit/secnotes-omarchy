use crate::crypto::{self, SecretKey};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::{self, File, OpenOptions};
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
}

#[derive(Debug, PartialEq, Eq)]
pub enum VaultError {
    FolderMissing,
    AlreadyExists,
    NotFound,
    WrongPassword,
    Corrupt,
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

pub fn folder_state(dir: &Path) -> FolderState {
    if !dir.is_dir() {
        return FolderState::Missing;
    }
    if dir.join(VAULT_FILE).exists() {
        return FolderState::HasVault;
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
    if !dir.is_dir() {
        return Err(VaultError::FolderMissing);
    }
    if dir.join(VAULT_FILE).exists() {
        return Err(VaultError::AlreadyExists);
    }
    let mut salt = [0u8; 16];
    {
        use chacha20poly1305::aead::{rand_core::RngCore, OsRng};
        OsRng.fill_bytes(&mut salt);
    }
    let pw_key = crypto::derive_key_with(password, &salt, KDF_M_KIB, KDF_T, KDF_P)
        .map_err(|_| VaultError::Corrupt)?;
    let master = crypto::random_key();
    let wrapped = crypto::seal(&pw_key, VAULT_AAD, master.as_bytes());
    let file = VaultFile {
        formato: 1,
        kdf: Kdf {
            alg: "argon2id".into(),
            m_kib: KDF_M_KIB,
            t: KDF_T,
            p: KDF_P,
            salt: hex::encode(salt),
        },
        chave_mestra: hex::encode(wrapped),
    };
    let json = serde_json::to_vec_pretty(&file).map_err(|_| VaultError::Corrupt)?;
    write_atomic(dir, VAULT_FILE, &json)?;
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
    {
        return Err(VaultError::Corrupt);
    }
    let salt: [u8; 16] = hex::decode(&k.salt)
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or(VaultError::Corrupt)?;
    let wrapped = hex::decode(&file.chave_mestra).map_err(|_| VaultError::Corrupt)?;
    let pw_key = crypto::derive_key_with(password, &salt, k.m_kib, k.t, k.p)
        .map_err(|_| VaultError::Corrupt)?;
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

/// Writes `.<name>.tmp`, fsyncs it, renames over `name`, then fsyncs the dir.
pub fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let tmp = dir.join(format!(".{name}.tmp"));
    let dest = dir.join(name);
    let res = (|| {
        let mut opts = OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, &dest)?;
        File::open(dir)?.sync_all()
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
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
}
