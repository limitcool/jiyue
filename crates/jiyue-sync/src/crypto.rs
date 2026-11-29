//! Client-side end-to-end encryption wrapper (`EncryptedStore`) for remote sync storage.
//!
//! File paths remain plain so bucket structure, selective sync, and S3 object versioning continue
//! to work. File contents are encrypted with XChaCha20-Poly1305 using per-file keys derived via
//! BLAKE3 keyed hashing from an Argon2id master key.
//!
//! Binary layout:
//! - `MAGIC`: 8 bytes (`b"JYE2EE01"`)
//! - `file_salt`: 16 random bytes
//! - `nonce`: 24 random bytes
//! - `ciphertext`: XChaCha20-Poly1305 ciphertext + 16-byte Poly1305 tag (AAD = `b"jiyue-e2ee-v1"`)
//!
//! Unencrypted remote objects (missing `MAGIC`) are returned verbatim by [`MasterKey::decrypt`] so
//! existing plaintext vaults can migrate smoothly without breaking reads.

use std::fmt;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use crate::{PutOptions, RemoteEntry, RemoteStore, StoreError};

/// Magic header identifying Jiyue E2EE v1 payloads.
pub const MAGIC: &[u8; 8] = b"JYE2EE01";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;
const HEADER_LEN: usize = MAGIC.len() + SALT_LEN + NONCE_LEN;
const MIN_CIPHERTEXT_LEN: usize = HEADER_LEN + TAG_LEN;
const AAD: &[u8] = b"jiyue-e2ee-v1";
const MASTER_SALT: &[u8] = b"jiyue-e2ee-v1-mk";

/// Argon2id parameters (~19 MiB, 2 iterations, 1 lane).
const ARGON2_M_COST_KIB: u32 = 19_456;
const ARGON2_T_COST: u32 = 2;
const ARGON2_P_COST: u32 = 1;

/// Derived 256-bit master key held in zeroized memory.
#[derive(Clone)]
pub struct MasterKey(Zeroizing<[u8; 32]>);

impl fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MasterKey").field(&"<redacted>").finish()
    }
}

impl MasterKey {
    /// Derives a master key from the user's passphrase using Argon2id.
    pub fn derive(passphrase: &str) -> Result<Self, StoreError> {
        let trimmed = passphrase.trim();
        if trimmed.is_empty() {
            return Err(StoreError::Other("端到端加密口令不能为空".into()));
        }
        let params = Params::new(ARGON2_M_COST_KIB, ARGON2_T_COST, ARGON2_P_COST, Some(32))
            .map_err(|e| StoreError::Other(format!("加密参数初始化失败：{e}")))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut out = Zeroizing::new([0u8; 32]);
        argon2
            .hash_password_into(trimmed.as_bytes(), MASTER_SALT, out.as_mut())
            .map_err(|e| StoreError::Other(format!("加密密钥派生失败：{e}")))?;
        Ok(Self(out))
    }

    /// Returns true when `data` begins with the Jiyue E2EE v1 magic header.
    pub fn is_encrypted(data: &[u8]) -> bool {
        data.starts_with(MAGIC)
    }

    /// Encrypts `plaintext` into a self-contained authenticated payload.
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, StoreError> {
        let mut file_salt = [0u8; SALT_LEN];
        let mut nonce_bytes = [0u8; NONCE_LEN];
        getrandom::getrandom(&mut file_salt)
            .map_err(|e| StoreError::Other(format!("随机数生成失败：{e}")))?;
        getrandom::getrandom(&mut nonce_bytes)
            .map_err(|e| StoreError::Other(format!("随机数生成失败：{e}")))?;

        let file_key = self.derive_file_key(&file_salt);
        let cipher = XChaCha20Poly1305::new(Key::from_slice(file_key.as_ref()));
        let nonce = XNonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: plaintext,
                    aad: AAD,
                },
            )
            .map_err(|_| StoreError::Other("端到端加密失败".into()))?;

        let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&file_salt);
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    /// Decrypts `data`. Plaintext payloads lacking [`MAGIC`] are returned as-is for migration.
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, StoreError> {
        if !Self::is_encrypted(data) {
            return Ok(data.to_vec());
        }
        if data.len() < MIN_CIPHERTEXT_LEN {
            return Err(StoreError::Other("端到端加密数据头损坏".into()));
        }
        let salt_start = MAGIC.len();
        let nonce_start = salt_start + SALT_LEN;
        let cipher_start = nonce_start + NONCE_LEN;

        let file_salt = &data[salt_start..nonce_start];
        let nonce_bytes = &data[nonce_start..cipher_start];
        let ciphertext = &data[cipher_start..];

        let file_key = self.derive_file_key(file_salt);
        let cipher = XChaCha20Poly1305::new(Key::from_slice(file_key.as_ref()));
        let nonce = XNonce::from_slice(nonce_bytes);

        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: ciphertext,
                    aad: AAD,
                },
            )
            .map_err(|_| {
                StoreError::Other(
                    "端到端加密解密失败：请检查加密口令是否正确或远端数据是否损坏".into(),
                )
            })
    }

    fn derive_file_key(&self, file_salt: &[u8]) -> Zeroizing<[u8; 32]> {
        let hash = blake3::keyed_hash(&self.0, file_salt);
        Zeroizing::new(*hash.as_bytes())
    }
}

/// Transparent client-side E2EE wrapper around any [`RemoteStore`].
pub struct EncryptedStore<S> {
    inner: S,
    key: MasterKey,
}

impl<S: fmt::Debug> fmt::Debug for EncryptedStore<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncryptedStore")
            .field("inner", &self.inner)
            .field("key", &self.key)
            .finish()
    }
}

impl<S> EncryptedStore<S> {
    /// Creates an encrypted store wrapping `inner` with a master key derived from `passphrase`.
    pub fn new(inner: S, passphrase: &str) -> Result<Self, StoreError> {
        let key = MasterKey::derive(passphrase)?;
        Ok(Self { inner, key })
    }

    /// Accesses the underlying plaintext remote store.
    pub fn inner(&self) -> &S {
        &self.inner
    }

    /// Decrypts raw bytes fetched from the remote store.
    pub fn decrypt_bytes(&self, data: &[u8]) -> Result<Vec<u8>, StoreError> {
        self.key.decrypt(data)
    }

    /// Encrypts plaintext bytes prior to upload.
    pub fn encrypt_bytes(&self, plaintext: &[u8]) -> Result<Vec<u8>, StoreError> {
        self.key.encrypt(plaintext)
    }
}

impl<S: RemoteStore> RemoteStore for EncryptedStore<S> {
    fn list(&self, prefix: &str) -> Result<Vec<RemoteEntry>, StoreError> {
        self.inner.list(prefix)
    }

    fn stat(&self, path: &str) -> Result<Option<RemoteEntry>, StoreError> {
        self.inner.stat(path)
    }

    fn get(&self, path: &str, version_id: Option<&str>) -> Result<Vec<u8>, StoreError> {
        let raw = self.inner.get(path, version_id)?;
        self.key.decrypt(&raw)
    }

    fn put(&self, path: &str, data: &[u8], opts: &PutOptions) -> Result<RemoteEntry, StoreError> {
        let encrypted = self.key.encrypt(data)?;
        self.inner.put(path, &encrypted, opts)
    }

    fn delete(&self, path: &str) -> Result<(), StoreError> {
        self.inner.delete(path)
    }

    fn list_versions(&self, path: &str) -> Result<Vec<RemoteEntry>, StoreError> {
        self.inner.list_versions(path)
    }

    fn supports_versions(&self) -> bool {
        self.inner.supports_versions()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::OpendalStore;
    use crate::{SyncOptions, run_sync, state};
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "jiyue-e2ee-test-{name}-{}-{}",
            std::process::id(),
            state::now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn roundtrip_and_tamper_detection() {
        let key = MasterKey::derive("correct horse battery staple").unwrap();
        let plain = b"# Hello\n\n\xe9\x9c\x81\xe6\x9c\x88 E2EE";
        let enc1 = key.encrypt(plain).unwrap();
        let enc2 = key.encrypt(plain).unwrap();

        assert!(MasterKey::is_encrypted(&enc1));
        assert_ne!(enc1, enc2, "each encryption uses fresh salt & nonce");
        assert_eq!(key.decrypt(&enc1).unwrap(), plain);
        assert_eq!(key.decrypt(&enc2).unwrap(), plain);

        // Empty payload
        let enc_empty = key.encrypt(b"").unwrap();
        assert!(MasterKey::is_encrypted(&enc_empty));
        assert_eq!(key.decrypt(&enc_empty).unwrap(), b"");

        // Wrong passphrase fails
        let wrong = MasterKey::derive("wrong passphrase").unwrap();
        assert!(wrong.decrypt(&enc1).is_err());

        // Single-byte tampering fails authentication
        let mut tampered = enc1.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(key.decrypt(&tampered).is_err());

        // Truncated header fails
        assert!(key.decrypt(&enc1[..MAGIC.len() + 4]).is_err());
    }

    #[test]
    fn empty_passphrase_is_rejected() {
        assert!(MasterKey::derive("").is_err());
        assert!(MasterKey::derive("   \t\n").is_err());
    }

    #[test]
    fn plaintext_objects_decrypt_for_migration_compatibility() {
        let key = MasterKey::derive("my-secret").unwrap();
        let legacy = b"# Legacy Plaintext Note\nStill readable";
        assert!(!MasterKey::is_encrypted(legacy));
        assert_eq!(key.decrypt(legacy).unwrap(), legacy);
    }

    #[test]
    fn two_devices_sync_via_encrypted_store() {
        let mem = OpendalStore::memory().unwrap();
        let store = EncryptedStore::new(mem, "vault-pass-2026").unwrap();

        let dev_a = temp_dir("dev-a");
        let dev_b = temp_dir("dev-b");
        fs::write(dev_a.join("note.md"), "# 加密笔记\n\n第一段\n").unwrap();

        let mut state_a = state::load_state(&dev_a).unwrap();
        let mut opts_a = SyncOptions::new("A");
        let rep_a = run_sync(&dev_a, &store, &mut state_a, &mut opts_a);
        assert!(rep_a.fatal.is_none(), "{:?}", rep_a.fatal);
        assert!(rep_a.errors.is_empty(), "{:?}", rep_a.errors);
        assert_eq!(rep_a.uploaded, vec!["note.md"]);

        // Raw object on the remote is encrypted, not plaintext.
        let raw_remote = store.inner().get("note.md", None).unwrap();
        assert!(MasterKey::is_encrypted(&raw_remote));
        assert!(
            !String::from_utf8_lossy(&raw_remote).contains("加密笔记"),
            "ciphertext must not leak plaintext"
        );

        // Device B downloads and decrypts transparently.
        let mut state_b = state::load_state(&dev_b).unwrap();
        let mut opts_b = SyncOptions::new("B");
        let rep_b = run_sync(&dev_b, &store, &mut state_b, &mut opts_b);
        assert!(rep_b.fatal.is_none());
        assert_eq!(rep_b.downloaded, vec!["note.md"]);
        assert_eq!(
            fs::read_to_string(dev_b.join("note.md")).unwrap(),
            "# 加密笔记\n\n第一段\n"
        );

        let _ = fs::remove_dir_all(&dev_a);
        let _ = fs::remove_dir_all(&dev_b);
    }
}
