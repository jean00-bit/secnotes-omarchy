use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
    XChaCha20Poly1305, XNonce,
};
use zeroize::{Zeroize, Zeroizing};

const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;

#[derive(Debug, PartialEq, Eq)]
pub enum CryptoError {
    Kdf,
    Decrypt,
    Malformed,
}

/// 32-byte secret key held in an mlock'ed heap buffer, zeroized on drop.
pub struct SecretKey {
    bytes: Box<[u8; 32]>,
}

impl SecretKey {
    fn new(bytes: [u8; 32]) -> Self {
        let bytes = Box::new(bytes);
        #[cfg(target_os = "linux")]
        unsafe {
            // Failure (e.g. RLIMIT_MEMLOCK) is non-fatal.
            let _ = libc::mlock(bytes.as_ptr() as *const libc::c_void, 32);
        }
        #[cfg(windows)]
        unsafe {
            let _ = windows_sys::Win32::System::Memory::VirtualLock(bytes.as_ptr().cast(), bytes.len());
        }
        SecretKey { bytes }
    }

    /// Builds a key from raw bytes (e.g. a decrypted master key). The
    /// by-value copy is zeroized here; callers must zeroize their own source.
    pub fn from_bytes(mut bytes: [u8; 32]) -> SecretKey {
        let key = SecretKey::new(bytes);
        bytes.zeroize();
        key
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

impl Zeroize for SecretKey {
    fn zeroize(&mut self) {
        self.bytes.zeroize();
    }
}

impl Drop for SecretKey {
    fn drop(&mut self) {
        self.zeroize();
        #[cfg(target_os = "linux")]
        unsafe {
            let _ = libc::munlock(self.bytes.as_ptr() as *const libc::c_void, 32);
        }
        #[cfg(windows)]
        unsafe {
            let _ = windows_sys::Win32::System::Memory::VirtualUnlock(self.bytes.as_ptr().cast(), self.bytes.len());
        }
    }
}

impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretKey(<redacted>)")
    }
}

pub fn derive_key(password: &str, salt: &[u8; 16]) -> Result<SecretKey, CryptoError> {
    derive_key_with(password, salt, 65536, 3, 1)
}

/// Argon2id with explicit parameters (memory in KiB, iterations, lanes). The password is
/// NFC-normalized first (`normalize_password`); vault create and unlock both go through here.
pub fn derive_key_with(
    password: &str,
    salt: &[u8; 16],
    m_kib: u32,
    t: u32,
    p: u32,
) -> Result<SecretKey, CryptoError> {
    let params = Params::new(m_kib, t, p, Some(32)).map_err(|_| CryptoError::Kdf)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; 32];
    let password = normalize_password(password);
    let res = argon.hash_password_into(password.as_bytes(), salt, &mut out);
    let key = res.map(|_| SecretKey::new(out)).map_err(|_| CryptoError::Kdf);
    out.zeroize();
    key
}

/// NFC form of the password, so the same password typed as precomposed (é) or decomposed
/// (e + ◌́) characters derives the same key. The buffer is sized up front (NFC grows a string
/// by at most 3x) so it never reallocates and leaves an unzeroized copy behind; it is zeroized
/// on drop.
pub fn normalize_password(p: &str) -> Zeroizing<String> {
    use unicode_normalization::UnicodeNormalization;
    let mut out = Zeroizing::new(String::with_capacity(p.len() * 3 + 4));
    for c in p.nfc() {
        out.push(c);
    }
    out
}

pub fn random_key() -> SecretKey {
    let mut k = XChaCha20Poly1305::generate_key(&mut OsRng);
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&k);
    let key = SecretKey::new(arr);
    arr.zeroize();
    k.zeroize();
    key
}

/// Returns `nonce(24) || ciphertext`.
pub fn seal(key: &SecretKey, aad: &[u8], plaintext: &[u8]) -> Vec<u8> {
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ct = cipher
        .encrypt(&nonce, Payload { msg: plaintext, aad })
        .expect("encryption failure");
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    out
}

pub fn open(key: &SecretKey, aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if sealed.len() < NONCE_LEN + TAG_LEN {
        return Err(CryptoError::Malformed);
    }
    let (nonce, ct) = sealed.split_at(NONCE_LEN);
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    cipher
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad })
        .map_err(|_| CryptoError::Decrypt)
}

/// Disable core dumps and ptrace/memory reads of this process.
pub fn harden_process() {
    #[cfg(target_os = "linux")]
    unsafe {
        let lim = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        libc::setrlimit(libc::RLIMIT_CORE, &lim);
        libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SALT: [u8; 16] = [7; 16];

    #[test]
    fn derive_key_is_deterministic() {
        let a = derive_key("senha", &SALT).unwrap();
        let b = derive_key("senha", &SALT).unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
        let c = derive_key("senha", &[8; 16]).unwrap();
        assert_ne!(a.as_bytes(), c.as_bytes());
    }

    #[test]
    fn seal_open_roundtrip() {
        let k = random_key();
        assert_eq!(open(&k, b"h", &seal(&k, b"h", b"oi")).unwrap(), b"oi");
    }

    #[test]
    fn open_with_wrong_key_fails() {
        let k = random_key();
        let s = seal(&k, b"h", b"oi");
        assert_eq!(open(&random_key(), b"h", &s), Err(CryptoError::Decrypt));
    }

    #[test]
    fn open_with_wrong_aad_fails() {
        let k = random_key();
        let s = seal(&k, b"h", b"oi");
        assert_eq!(open(&k, b"x", &s), Err(CryptoError::Decrypt));
    }

    #[test]
    fn seal_uses_fresh_nonce() {
        let k = random_key();
        assert_ne!(seal(&k, b"h", b"oi"), seal(&k, b"h", b"oi"));
    }

    #[test]
    fn open_truncated_is_malformed() {
        let k = random_key();
        assert_eq!(open(&k, b"h", &[0u8; 39]), Err(CryptoError::Malformed));
    }

    #[test]
    fn password_is_nfc_normalized() {
        assert_eq!(normalize_password("cafe\u{301}").as_str(), "caf\u{e9}");
        assert_eq!(normalize_password("caf\u{e9}").as_str(), "caf\u{e9}");
        assert_eq!(normalize_password("abc").as_str(), "abc");
        let a = derive_key_with("cafe\u{301}", &SALT, 8, 1, 1).unwrap();
        let b = derive_key_with("caf\u{e9}", &SALT, 8, 1, 1).unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
    }
}
