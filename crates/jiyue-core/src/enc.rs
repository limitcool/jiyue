//! Self-describing Markdown encrypted blocks (`jiyue-enc`) and app-lock verifiers.
//!
//! Block format (v1, pure ASCII key-value lines inside a fenced code block):
//!
//! ````markdown
//! ```jiyue-enc
//! v: 1
//! kdf: argon2id
//! m: 19456
//! t: 2
//! p: 1
//! cipher: xchacha20-poly1305
//! salt: <base64(16 random bytes)>
//! nonce: <base64(24 random bytes)>
//! data: <base64(ciphertext + 16-byte Poly1305 tag)>
//! ```
//! ````
//!
//! Every block uses a fresh 16-byte random salt and 24-byte random nonce. Its canonical header
//! parameters are authenticated as XChaCha20-Poly1305 AAD so tampering with version, KDF cost,
//! cipher, salt, or nonce fails decryption.

use std::fmt;
use std::ops::Range;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Fenced code block info-string identifier (case-insensitive first token).
pub const ENC_FENCE_LANG: &str = "jiyue-enc";
/// Current format version.
pub const FORMAT_VERSION: u32 = 1;
/// Default Argon2id memory cost (19 MiB).
pub const DEFAULT_M_COST_KIB: u32 = 19_456;
/// Default Argon2id time cost (iterations).
pub const DEFAULT_T_COST: u32 = 2;
/// Default Argon2id parallelism.
pub const DEFAULT_P_COST: u32 = 1;

const MIN_M_COST_KIB: u32 = 8_192;
const MAX_M_COST_KIB: u32 = 262_144;
const MIN_T_COST: u32 = 1;
const MAX_T_COST: u32 = 10;
const MIN_P_COST: u32 = 1;
const MAX_P_COST: u32 = 8;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;
const KEY_LEN: usize = 32;

/// Number of points required for Picture Click lock.
pub const PIC_POINTS_LEN: usize = 3;
/// Default normalized distance tolerance for Picture Click (fraction of picture side).
pub const PIC_TOLERANCE: f32 = 0.06;
/// Grid resolution used when Picture Click falls back to an Argon2id verifier without a keychain.
pub const PIC_GRID_DIM: u32 = 8;
/// Minimum taps in a Tap Rhythm secret (intervals = taps - 1).
pub const RHYTHM_MIN_TAPS: usize = 4;
/// Maximum taps in a Tap Rhythm secret.
pub const RHYTHM_MAX_TAPS: usize = 12;
/// Allowed relative deviation when matching normalized tap-rhythm intervals via keychain.
pub const RHYTHM_RATIO_TOLERANCE: f32 = 0.40;
/// Minimum nodes in a 3x3 pattern gesture.
pub const PATTERN_MIN_LEN: usize = 4;
/// Minimum steps in an arrow-key secret.
pub const ARROWS_MIN_LEN: usize = 4;
/// Maximum steps in an arrow-key secret.
pub const ARROWS_MAX_LEN: usize = 16;

const LOCK_PREFIX: &str = "jiyue-lock:v1:";

/// Error returned by encryption, decryption, parsing, or verifier helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncError {
    EmptyPassphrase,
    InvalidFormat(String),
    UnsupportedVersion(u32),
    InvalidParams(String),
    RandomFailed(String),
    CryptoFailed(String),
    DecryptFailed,
}

impl fmt::Display for EncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncError::EmptyPassphrase => write!(f, "口令不能为空"),
            EncError::InvalidFormat(msg) => write!(f, "加密块格式无效：{msg}"),
            EncError::UnsupportedVersion(v) => write!(f, "不支持的加密块版本：v{v}"),
            EncError::InvalidParams(msg) => write!(f, "加密参数不合法：{msg}"),
            EncError::RandomFailed(msg) => write!(f, "随机数生成失败：{msg}"),
            EncError::CryptoFailed(msg) => write!(f, "加密失败：{msg}"),
            EncError::DecryptFailed => write!(f, "解密失败：口令错误或密文已被篡改"),
        }
    }
}

impl std::error::Error for EncError {}

/// Parsed metadata and raw bytes of a `jiyue-enc` fenced block.
#[derive(Clone, PartialEq, Eq)]
pub struct EncBlock {
    pub version: u32,
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub salt: [u8; SALT_LEN],
    pub nonce: [u8; NONCE_LEN],
    pub salt_b64: String,
    pub nonce_b64: String,
    pub ciphertext: Vec<u8>,
}

impl fmt::Debug for EncBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncBlock")
            .field("version", &self.version)
            .field("m_cost_kib", &self.m_cost_kib)
            .field("t_cost", &self.t_cost)
            .field("p_cost", &self.p_cost)
            .field("ciphertext_len", &self.ciphertext.len())
            .finish()
    }
}

/// Byte span of a `jiyue-enc` fenced block inside a Markdown document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncBlockSpan {
    /// Byte range covering the opening fence line through the closing fence line (and trailing `\n` when present).
    pub range: Range<usize>,
    /// The opening fence characters (e.g. ```` ``` ```` or `~~~`).
    pub fence: String,
}

/// A 256-bit key derived from a passphrase + salt + Argon2id parameters, zeroized on drop.
#[derive(Clone)]
pub struct BlockKey {
    bytes: Zeroizing<[u8; KEY_LEN]>,
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub salt: [u8; SALT_LEN],
}

impl fmt::Debug for BlockKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlockKey")
            .field("bytes", &"<redacted>")
            .field("m_cost_kib", &self.m_cost_kib)
            .field("t_cost", &self.t_cost)
            .field("p_cost", &self.p_cost)
            .finish()
    }
}

impl BlockKey {
    pub fn derive(
        passphrase: &str,
        m_cost_kib: u32,
        t_cost: u32,
        p_cost: u32,
        salt: [u8; SALT_LEN],
    ) -> Result<Self, EncError> {
        let trimmed = passphrase.trim();
        if trimmed.is_empty() {
            return Err(EncError::EmptyPassphrase);
        }
        validate_kdf_params(m_cost_kib, t_cost, p_cost)?;
        let params = Params::new(m_cost_kib, t_cost, p_cost, Some(KEY_LEN))
            .map_err(|e| EncError::InvalidParams(e.to_string()))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut out = Zeroizing::new([0u8; KEY_LEN]);
        argon2
            .hash_password_into(trimmed.as_bytes(), &salt, out.as_mut())
            .map_err(|e| EncError::CryptoFailed(e.to_string()))?;
        Ok(Self {
            bytes: out,
            m_cost_kib,
            t_cost,
            p_cost,
            salt,
        })
    }

    pub fn matches_block(&self, block: &EncBlock) -> bool {
        self.m_cost_kib == block.m_cost_kib
            && self.t_cost == block.t_cost
            && self.p_cost == block.p_cost
            && self.salt == block.salt
    }
}

// ---------------------------------------------------------------------------
// Fence detection and stripping (zero crypto cost, used by search/AI/export)
// ---------------------------------------------------------------------------

/// True when a fenced code block's info string identifies a `jiyue-enc` block.
pub fn is_enc_fence(info: &str) -> bool {
    info.split_whitespace()
        .next()
        .is_some_and(|tok| tok.eq_ignore_ascii_case(ENC_FENCE_LANG))
}

/// True when the whole block text begins with a `jiyue-enc` opening fence.
pub fn is_enc_block(block: &str) -> bool {
    let first = block.lines().next().unwrap_or("");
    parse_opening_fence(first).is_some_and(|(_, _, info)| is_enc_fence(info))
}

fn parse_opening_fence(line: &str) -> Option<(char, usize, &str)> {
    let trimmed_start = line.trim_start_matches(' ');
    let leading_spaces = line.len() - trimmed_start.len();
    if leading_spaces > 3 {
        return None;
    }
    let ch = trimmed_start.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let count = trimmed_start.chars().take_while(|&c| c == ch).count();
    if count < 3 {
        return None;
    }
    let info = &trimmed_start[count..];
    if ch == '`' && info.contains('`') {
        return None;
    }
    Some((ch, count, info))
}

fn parse_closing_fence(line: &str, ch: char, min_len: usize) -> bool {
    let trimmed_start = line.trim_start_matches(' ');
    if line.len() - trimmed_start.len() > 3 {
        return false;
    }
    let count = trimmed_start.chars().take_while(|&c| c == ch).count();
    count >= min_len && trimmed_start[count..].trim().is_empty()
}

/// Finds every `jiyue-enc` fenced block in `text` (including unclosed blocks running to EOF).
pub fn find_enc_blocks(text: &str) -> Vec<EncBlockSpan> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    let mut active_fence: Option<(char, usize)> = None;
    let mut enc_start: Option<(usize, String)> = None;

    for raw_line in text.split_inclusive('\n') {
        let line_no_nl = raw_line.trim_end_matches(['\r', '\n']);
        let line_end = offset + raw_line.len();

        match active_fence {
            None => {
                if let Some((ch, count, info)) = parse_opening_fence(line_no_nl) {
                    active_fence = Some((ch, count));
                    if is_enc_fence(info) {
                        enc_start = Some((offset, std::iter::repeat_n(ch, count).collect()));
                    }
                }
            }
            Some((ch, count)) => {
                if parse_closing_fence(line_no_nl, ch, count) {
                    active_fence = None;
                    if let Some((start, fence)) = enc_start.take() {
                        out.push(EncBlockSpan {
                            range: start..line_end,
                            fence,
                        });
                    }
                }
            }
        }
        offset = line_end;
    }

    if !text.ends_with('\n') && offset < text.len() {
        let line_no_nl = text[offset..].trim_end_matches(['\r', '\n']);
        if let Some((ch, count)) = active_fence
            && parse_closing_fence(line_no_nl, ch, count)
            && let Some((start, fence)) = enc_start.take()
        {
            out.push(EncBlockSpan {
                range: start..text.len(),
                fence,
            });
        }
    }

    if let Some((start, fence)) = enc_start.take() {
        out.push(EncBlockSpan {
            range: start..text.len(),
            fence,
        });
    }

    out
}

/// Removes all `jiyue-enc` fenced blocks from `text` so neither ciphertext noise nor secrets enter
/// search indexes, AI prompts, or embedding vectors.
pub fn strip_enc_blocks(text: &str) -> String {
    let spans = find_enc_blocks(text);
    if spans.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for span in spans {
        out.push_str(&text[cursor..span.range.start]);
        cursor = span.range.end;
    }
    out.push_str(&text[cursor..]);
    out
}

// ---------------------------------------------------------------------------
// Content-block encryption & decryption
// ---------------------------------------------------------------------------

fn validate_kdf_params(m: u32, t: u32, p: u32) -> Result<(), EncError> {
    if !(MIN_M_COST_KIB..=MAX_M_COST_KIB).contains(&m) {
        return Err(EncError::InvalidParams(format!("m={m} 超出安全范围")));
    }
    if !(MIN_T_COST..=MAX_T_COST).contains(&t) {
        return Err(EncError::InvalidParams(format!("t={t} 超出安全范围")));
    }
    if !(MIN_P_COST..=MAX_P_COST).contains(&p) {
        return Err(EncError::InvalidParams(format!("p={p} 超出安全范围")));
    }
    Ok(())
}

fn canonical_aad(version: u32, m: u32, t: u32, p: u32, salt_b64: &str, nonce_b64: &str) -> String {
    format!(
        "jiyue-enc:v={version};kdf=argon2id;m={m};t={t};p={p};cipher=xchacha20-poly1305;salt={salt_b64};nonce={nonce_b64}"
    )
}

fn random_bytes<const N: usize>() -> Result<[u8; N], EncError> {
    let mut buf = [0u8; N];
    getrandom::getrandom(&mut buf).map_err(|e| EncError::RandomFailed(e.to_string()))?;
    Ok(buf)
}

/// Generates a URL-safe random token (`len` entropy bytes, base64url without padding).
pub fn random_token_url(len: usize) -> Result<String, EncError> {
    let mut buf = vec![0u8; len];
    getrandom::getrandom(&mut buf).map_err(|e| EncError::RandomFailed(e.to_string()))?;
    Ok(base64_encode(&buf)
        .replace('+', "-")
        .replace('/', "_")
        .trim_end_matches('=')
        .to_string())
}

/// Encrypts `plaintext` into a self-describing ```` ```jiyue-enc ... ``` ```` Markdown block.
pub fn encrypt_block(plaintext: &str, passphrase: &str) -> Result<String, EncError> {
    let salt = random_bytes::<SALT_LEN>()?;
    let nonce_bytes = random_bytes::<NONCE_LEN>()?;
    let key = BlockKey::derive(
        passphrase,
        DEFAULT_M_COST_KIB,
        DEFAULT_T_COST,
        DEFAULT_P_COST,
        salt,
    )?;
    encrypt_block_with_nonce(plaintext, &key, nonce_bytes)
}

fn encrypt_block_with_nonce(
    plaintext: &str,
    key: &BlockKey,
    nonce_bytes: [u8; NONCE_LEN],
) -> Result<String, EncError> {
    let salt_b64 = base64_encode(&key.salt);
    let nonce_b64 = base64_encode(&nonce_bytes);
    let aad = canonical_aad(
        FORMAT_VERSION,
        key.m_cost_kib,
        key.t_cost,
        key.p_cost,
        &salt_b64,
        &nonce_b64,
    );
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key.bytes.as_ref()));
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ct = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext.as_bytes(),
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| EncError::CryptoFailed("AEAD 加密失败".into()))?;
    let data_b64 = base64_encode(&ct);

    Ok(format!(
        "```{ENC_FENCE_LANG}\n\
v: {FORMAT_VERSION}\n\
kdf: argon2id\n\
m: {}\n\
t: {}\n\
p: {}\n\
cipher: xchacha20-poly1305\n\
salt: {salt_b64}\n\
nonce: {nonce_b64}\n\
data: {data_b64}\n\
```",
        key.m_cost_kib, key.t_cost, key.p_cost
    ))
}

/// Parses a `jiyue-enc` block (either with surrounding fence lines or just its inner body).
pub fn parse_block(block_text: &str) -> Result<EncBlock, EncError> {
    let mut lines: Vec<&str> = block_text
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    if let Some(first) = lines.first()
        && let Some((ch, count, info)) = parse_opening_fence(first)
    {
        if !is_enc_fence(info) {
            return Err(EncError::InvalidFormat("不是 jiyue-enc 代码块".into()));
        }
        lines.remove(0);
        if let Some(last) = lines.last()
            && parse_closing_fence(last, ch, count)
        {
            lines.pop();
        }
    }

    let mut version: Option<u32> = None;
    let mut kdf: Option<&str> = None;
    let mut m: Option<u32> = None;
    let mut t: Option<u32> = None;
    let mut p: Option<u32> = None;
    let mut cipher: Option<&str> = None;
    let mut salt_b64: Option<&str> = None;
    let mut nonce_b64: Option<&str> = None;
    let mut data_b64: Option<&str> = None;

    for raw in lines {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            return Err(EncError::InvalidFormat(format!("无法解析字段：{line}")));
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "v" => {
                version = Some(
                    val.parse()
                        .map_err(|_| EncError::InvalidFormat("v 无效".into()))?,
                )
            }
            "kdf" => kdf = Some(val),
            "m" => {
                m = Some(
                    val.parse()
                        .map_err(|_| EncError::InvalidFormat("m 无效".into()))?,
                )
            }
            "t" => {
                t = Some(
                    val.parse()
                        .map_err(|_| EncError::InvalidFormat("t 无效".into()))?,
                )
            }
            "p" => {
                p = Some(
                    val.parse()
                        .map_err(|_| EncError::InvalidFormat("p 无效".into()))?,
                )
            }
            "cipher" => cipher = Some(val),
            "salt" => salt_b64 = Some(val),
            "nonce" => nonce_b64 = Some(val),
            "data" => data_b64 = Some(val),
            other => {
                return Err(EncError::InvalidFormat(format!("未知字段：{other}")));
            }
        }
    }

    let version = version.ok_or_else(|| EncError::InvalidFormat("缺少 v 字段".into()))?;
    if version != FORMAT_VERSION {
        return Err(EncError::UnsupportedVersion(version));
    }
    if kdf != Some("argon2id") {
        return Err(EncError::InvalidFormat("仅支持 argon2id KDF".into()));
    }
    if cipher != Some("xchacha20-poly1305") {
        return Err(EncError::InvalidFormat("仅支持 xchacha20-poly1305".into()));
    }
    let m_cost_kib = m.ok_or_else(|| EncError::InvalidFormat("缺少 m 字段".into()))?;
    let t_cost = t.ok_or_else(|| EncError::InvalidFormat("缺少 t 字段".into()))?;
    let p_cost = p.ok_or_else(|| EncError::InvalidFormat("缺少 p 字段".into()))?;
    validate_kdf_params(m_cost_kib, t_cost, p_cost)?;

    let salt_b64 = salt_b64
        .ok_or_else(|| EncError::InvalidFormat("缺少 salt 字段".into()))?
        .to_string();
    let nonce_b64 = nonce_b64
        .ok_or_else(|| EncError::InvalidFormat("缺少 nonce 字段".into()))?
        .to_string();
    let data_b64 = data_b64.ok_or_else(|| EncError::InvalidFormat("缺少 data 字段".into()))?;

    let salt_vec =
        base64_decode(&salt_b64).map_err(|_| EncError::InvalidFormat("salt Base64 无效".into()))?;
    let salt: [u8; SALT_LEN] = salt_vec
        .try_into()
        .map_err(|_| EncError::InvalidFormat("salt 长度必须为 16 字节".into()))?;

    let nonce_vec = base64_decode(&nonce_b64)
        .map_err(|_| EncError::InvalidFormat("nonce Base64 无效".into()))?;
    let nonce: [u8; NONCE_LEN] = nonce_vec
        .try_into()
        .map_err(|_| EncError::InvalidFormat("nonce 长度必须为 24 字节".into()))?;

    let ciphertext =
        base64_decode(data_b64).map_err(|_| EncError::InvalidFormat("data Base64 无效".into()))?;
    if ciphertext.len() < TAG_LEN {
        return Err(EncError::InvalidFormat("密文数据被截断".into()));
    }

    Ok(EncBlock {
        version,
        m_cost_kib,
        t_cost,
        p_cost,
        salt,
        nonce,
        salt_b64,
        nonce_b64,
        ciphertext,
    })
}

/// Decrypts a `jiyue-enc` block with `passphrase` and returns zeroized plaintext plus the derived key.
pub fn decrypt_block(
    block_text: &str,
    passphrase: &str,
) -> Result<(Zeroizing<String>, BlockKey), EncError> {
    let block = parse_block(block_text)?;
    let key = BlockKey::derive(
        passphrase,
        block.m_cost_kib,
        block.t_cost,
        block.p_cost,
        block.salt,
    )?;
    let plain = decrypt_parsed(&block, &key)?;
    Ok((plain, key))
}

/// Decrypts an already-parsed block using a previously derived [`BlockKey`].
pub fn decrypt_parsed(block: &EncBlock, key: &BlockKey) -> Result<Zeroizing<String>, EncError> {
    if !key.matches_block(block) {
        return Err(EncError::DecryptFailed);
    }
    let aad = canonical_aad(
        block.version,
        block.m_cost_kib,
        block.t_cost,
        block.p_cost,
        &block.salt_b64,
        &block.nonce_b64,
    );
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key.bytes.as_ref()));
    let nonce = XNonce::from_slice(&block.nonce);
    let raw = cipher
        .decrypt(
            nonce,
            Payload {
                msg: &block.ciphertext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| EncError::DecryptFailed)?;
    let text =
        String::from_utf8(raw).map_err(|_| EncError::InvalidFormat("明文不是合法 UTF-8".into()))?;
    Ok(Zeroizing::new(text))
}

// ---------------------------------------------------------------------------
// App-lock verifiers and fun unlock encodings
// ---------------------------------------------------------------------------

/// Hashes a lock secret (password, PIN, pattern, arrow sequence, grid, or rhythm) using Argon2id
/// with a fresh 16-byte random salt.
pub fn hash_secret(secret: &str) -> Result<String, EncError> {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return Err(EncError::EmptyPassphrase);
    }
    let salt = random_bytes::<SALT_LEN>()?;
    let digest = derive_verifier_bytes(
        trimmed,
        DEFAULT_M_COST_KIB,
        DEFAULT_T_COST,
        DEFAULT_P_COST,
        &salt,
    )?;
    Ok(format!(
        "{LOCK_PREFIX}m={DEFAULT_M_COST_KIB},t={DEFAULT_T_COST},p={DEFAULT_P_COST}:{}:{}",
        base64_encode(&salt),
        base64_encode(digest.as_ref())
    ))
}

/// Verifies `secret` against a stored verifier string using constant-time byte comparison.
pub fn verify_secret(secret: &str, stored: &str) -> bool {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return false;
    }
    let Some(rest) = stored.strip_prefix(LOCK_PREFIX) else {
        return false;
    };
    let mut parts = rest.split(':');
    let (Some(param_str), Some(salt_b64), Some(hash_b64), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let (Some(m), Some(t), Some(p)) = parse_verifier_params(param_str) else {
        return false;
    };
    if validate_kdf_params(m, t, p).is_err() {
        return false;
    }
    let Ok(salt_vec) = base64_decode(salt_b64) else {
        return false;
    };
    let Ok(salt): Result<[u8; SALT_LEN], _> = salt_vec.try_into() else {
        return false;
    };
    let Ok(expected) = base64_decode(hash_b64) else {
        return false;
    };
    if expected.len() != KEY_LEN {
        return false;
    }
    let Ok(actual) = derive_verifier_bytes(trimmed, m, t, p, &salt) else {
        return false;
    };
    constant_time_eq(actual.as_ref(), &expected)
}

fn parse_verifier_params(s: &str) -> (Option<u32>, Option<u32>, Option<u32>) {
    let (mut m, mut t, mut p) = (None, None, None);
    for pair in s.split(',') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "m" => m = v.parse().ok(),
                "t" => t = v.parse().ok(),
                "p" => p = v.parse().ok(),
                _ => {}
            }
        }
    }
    (m, t, p)
}

fn derive_verifier_bytes(
    secret: &str,
    m: u32,
    t: u32,
    p: u32,
    salt: &[u8; SALT_LEN],
) -> Result<Zeroizing<[u8; KEY_LEN]>, EncError> {
    let params =
        Params::new(m, t, p, Some(KEY_LEN)).map_err(|e| EncError::InvalidParams(e.to_string()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; KEY_LEN]);
    argon2
        .hash_password_into(secret.as_bytes(), salt, out.as_mut())
        .map_err(|e| EncError::CryptoFailed(e.to_string()))?;
    Ok(out)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Validates a numeric PIN of length 4 or 6.
pub fn is_valid_pin(pin: &str) -> bool {
    (pin.len() == 4 || pin.len() == 6) && pin.bytes().all(|b| b.is_ascii_digit())
}

/// Encodes a 3x3 gesture pattern (`0..=8`, at least 4 unique dots) for Argon2id hashing.
pub fn encode_pattern(nodes: &[u8]) -> Result<String, EncError> {
    if nodes.len() < PATTERN_MIN_LEN {
        return Err(EncError::InvalidParams(format!(
            "手势至少需要连接 {PATTERN_MIN_LEN} 个点"
        )));
    }
    let mut seen = [false; 9];
    let mut out = String::from("pattern:");
    for (i, &n) in nodes.iter().enumerate() {
        if n >= 9 {
            return Err(EncError::InvalidParams("手势节点越界".into()));
        }
        if seen[n as usize] {
            return Err(EncError::InvalidParams("手势节点不能重复".into()));
        }
        seen[n as usize] = true;
        if i > 0 {
            out.push('-');
        }
        out.push((b'0' + n) as char);
    }
    Ok(out)
}

/// Arrow direction for blind arrow-key unlock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowDir {
    Up,
    Down,
    Left,
    Right,
}

impl ArrowDir {
    pub fn as_char(self) -> char {
        match self {
            ArrowDir::Up => 'U',
            ArrowDir::Down => 'D',
            ArrowDir::Left => 'L',
            ArrowDir::Right => 'R',
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            ArrowDir::Up => "↑",
            ArrowDir::Down => "↓",
            ArrowDir::Left => "←",
            ArrowDir::Right => "→",
        }
    }
}

/// Encodes an arrow sequence (`4..=16` steps) for Argon2id hashing.
pub fn encode_arrows(dirs: &[ArrowDir]) -> Result<String, EncError> {
    if dirs.len() < ARROWS_MIN_LEN || dirs.len() > ARROWS_MAX_LEN {
        return Err(EncError::InvalidParams(format!(
            "方向键暗码长度需在 {ARROWS_MIN_LEN}~{ARROWS_MAX_LEN} 步之间"
        )));
    }
    let mut out = String::from("arrows:");
    for d in dirs {
        out.push(d.as_char());
    }
    Ok(out)
}

/// Normalized click coordinate inside the lock picture (`0.0..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClickPoint {
    pub x: f32,
    pub y: f32,
}

impl ClickPoint {
    pub fn clamped(x: f32, y: f32) -> Self {
        Self {
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
        }
    }
}

/// Verifies `actual` picture click points against `expected` within Euclidean `tolerance`.
pub fn verify_pic_points(expected: &[ClickPoint], actual: &[ClickPoint], tolerance: f32) -> bool {
    if expected.len() != PIC_POINTS_LEN || actual.len() != PIC_POINTS_LEN {
        return false;
    }
    expected.iter().zip(actual.iter()).all(|(e, a)| {
        let dx = e.x - a.x;
        let dy = e.y - a.y;
        (dx * dx + dy * dy).sqrt() <= tolerance
    })
}

/// Quantizes click points to an `8x8` grid string for Argon2id fallback when no OS keychain is available.
pub fn encode_pic_grid(points: &[ClickPoint]) -> Result<String, EncError> {
    if points.len() != PIC_POINTS_LEN {
        return Err(EncError::InvalidParams(format!(
            "图片密码需要恰好 {PIC_POINTS_LEN} 个点击位置"
        )));
    }
    let mut out = String::from("pic:");
    for (i, p) in points.iter().enumerate() {
        let gx = ((p.x.clamp(0.0, 0.9999)) * PIC_GRID_DIM as f32) as u32;
        let gy = ((p.y.clamp(0.0, 0.9999)) * PIC_GRID_DIM as f32) as u32;
        if i > 0 {
            out.push('-');
        }
        out.push_str(&format!("{gx},{gy}"));
    }
    Ok(out)
}

pub fn serialize_pic_points(points: &[ClickPoint]) -> Result<String, EncError> {
    if points.len() != PIC_POINTS_LEN {
        return Err(EncError::InvalidParams(format!(
            "图片密码需要恰好 {PIC_POINTS_LEN} 个点击位置"
        )));
    }
    serde_json::to_string(points).map_err(|e| EncError::InvalidFormat(e.to_string()))
}

pub fn deserialize_pic_points(raw: &str) -> Option<Vec<ClickPoint>> {
    let pts: Vec<ClickPoint> = serde_json::from_str(raw).ok()?;
    (pts.len() == PIC_POINTS_LEN).then_some(pts)
}

/// Converts raw tap intervals (ms) into normalized ratios relative to the median interval.
pub fn normalize_rhythm(intervals_ms: &[u64]) -> Result<Vec<f32>, EncError> {
    let taps = intervals_ms.len() + 1;
    if !(RHYTHM_MIN_TAPS..=RHYTHM_MAX_TAPS).contains(&taps) {
        return Err(EncError::InvalidParams(format!(
            "敲击节奏需在 {RHYTHM_MIN_TAPS}~{RHYTHM_MAX_TAPS} 下之间"
        )));
    }
    if intervals_ms.contains(&0) {
        return Err(EncError::InvalidParams("敲击间隔过短".into()));
    }
    let mut sorted = intervals_ms.to_vec();
    sorted.sort_unstable();
    let median = if sorted.len().is_multiple_of(2) {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) as f32 / 2.0
    } else {
        sorted[sorted.len() / 2] as f32
    };
    if median <= 0.0 {
        return Err(EncError::InvalidParams("敲击节奏无效".into()));
    }
    Ok(intervals_ms.iter().map(|&v| v as f32 / median).collect())
}

/// Quantizes tap intervals into short (`S`) / long (`L`) Morse pattern for Argon2id fallback.
pub fn encode_rhythm_pattern(intervals_ms: &[u64]) -> Result<String, EncError> {
    let ratios = normalize_rhythm(intervals_ms)?;
    let mut out = String::from("rhythm:");
    for r in ratios {
        out.push(if r < 1.35 { 'S' } else { 'L' });
    }
    Ok(out)
}

/// Verifies normalized tap-rhythm intervals stored in an OS keychain with forgiving tolerance.
pub fn verify_rhythm_ratios(expected: &[f32], actual_intervals_ms: &[u64], tolerance: f32) -> bool {
    let Ok(actual) = normalize_rhythm(actual_intervals_ms) else {
        return false;
    };
    if expected.len() != actual.len() {
        return false;
    }
    expected.iter().zip(actual.iter()).all(|(&e, &a)| {
        let base = e.max(0.25);
        ((a - e).abs() / base) <= tolerance
    })
}

pub fn serialize_rhythm_ratios(ratios: &[f32]) -> Result<String, EncError> {
    serde_json::to_string(ratios).map_err(|e| EncError::InvalidFormat(e.to_string()))
}

pub fn deserialize_rhythm_ratios(raw: &str) -> Option<Vec<f32>> {
    let v: Vec<f32> = serde_json::from_str(raw).ok()?;
    let taps = v.len() + 1;
    (RHYTHM_MIN_TAPS..=RHYTHM_MAX_TAPS)
        .contains(&taps)
        .then_some(v)
}

/// Simple exponential lockout state after repeated failed unlock attempts.
#[derive(Debug, Clone, Default)]
pub struct LockoutState {
    pub failures: u32,
    pub locked_until_ms: i64,
}

impl LockoutState {
    pub fn remaining_secs(&self, now_ms: i64) -> u64 {
        if now_ms >= self.locked_until_ms {
            0
        } else {
            ((self.locked_until_ms - now_ms) as u64).div_ceil(1000)
        }
    }

    pub fn record_failure(&mut self, now_ms: i64) -> u64 {
        self.failures = self.failures.saturating_add(1);
        let penalty_secs = if self.failures < 5 {
            0
        } else {
            let step = (self.failures - 5).min(3);
            match step {
                0 => 10,
                1 => 30,
                2 => 60,
                _ => 120,
            }
        };
        if penalty_secs > 0 {
            self.locked_until_ms = now_ms + (penalty_secs as i64) * 1000;
        }
        penalty_secs
    }

    pub fn reset(&mut self) {
        self.failures = 0;
        self.locked_until_ms = 0;
    }
}

// ---------------------------------------------------------------------------
// Minimal RFC 4648 standard Base64 with padding
// ---------------------------------------------------------------------------

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_TABLE[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_TABLE[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, EncError> {
    let bytes: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if !bytes.len().is_multiple_of(4) {
        return Err(EncError::InvalidFormat("Base64 长度无效".into()));
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.as_chunks::<4>().0 {
        let v0 = b64_val(chunk[0])?;
        let v1 = b64_val(chunk[1])?;
        let p2 = chunk[2] == b'=';
        let p3 = chunk[3] == b'=';
        if p2 && !p3 {
            return Err(EncError::InvalidFormat("Base64 填充无效".into()));
        }
        let v2 = if p2 { 0 } else { b64_val(chunk[2])? };
        let v3 = if p3 { 0 } else { b64_val(chunk[3])? };
        let n = ((v0 as u32) << 18) | ((v1 as u32) << 12) | ((v2 as u32) << 6) | (v3 as u32);
        out.push(((n >> 16) & 0xFF) as u8);
        if !p2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !p3 {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn b64_val(b: u8) -> Result<u8, EncError> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(EncError::InvalidFormat("Base64 包含非法字符".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip_and_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_decode("Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(base64_decode("Zg==").unwrap(), b"f");
        assert!(base64_decode("abc").is_err());
        assert!(base64_decode("a=bc").is_err());
    }

    #[test]
    fn encrypt_decrypt_roundtrip_and_tamper_detection() {
        let plain = "# 敏感内容\n\n银行卡与密码占位 123456";
        let block1 = encrypt_block(plain, "strong-passphrase").unwrap();
        let block2 = encrypt_block(plain, "strong-passphrase").unwrap();
        assert_ne!(block1, block2, "fresh salt and nonce per block");
        assert!(is_enc_block(&block1));
        assert!(!block1.contains("敏感内容"));
        assert!(!block1.contains("123456"));

        let (dec, key) = decrypt_block(&block1, "strong-passphrase").unwrap();
        assert_eq!(dec.as_str(), plain);
        let parsed = parse_block(&block1).unwrap();
        assert_eq!(decrypt_parsed(&parsed, &key).unwrap().as_str(), plain);

        // Wrong passphrase fails
        assert!(matches!(
            decrypt_block(&block1, "wrong-pass"),
            Err(EncError::DecryptFailed)
        ));

        // Tampering with AAD parameter (t: 2 -> t: 3) fails
        let tampered_aad = block1.replace("t: 2", "t: 3");
        assert!(decrypt_block(&tampered_aad, "strong-passphrase").is_err());

        // Tampering with ciphertext fails
        let mut lines: Vec<String> = block1.lines().map(String::from).collect();
        for line in &mut lines {
            if let Some(rest) = line.strip_prefix("data: ") {
                let mut raw = base64_decode(rest).unwrap();
                raw[0] ^= 0x01;
                *line = format!("data: {}", base64_encode(&raw));
            }
        }
        let tampered_ct = lines.join("\n");
        assert!(matches!(
            decrypt_block(&tampered_ct, "strong-passphrase"),
            Err(EncError::DecryptFailed)
        ));
    }

    #[test]
    fn empty_plaintext_and_empty_passphrase() {
        let block = encrypt_block("", "pw").unwrap();
        let (dec, _) = decrypt_block(&block, "pw").unwrap();
        assert_eq!(dec.as_str(), "");
        assert!(matches!(
            encrypt_block("hi", "   "),
            Err(EncError::EmptyPassphrase)
        ));
    }

    #[test]
    fn find_and_strip_enc_blocks_respects_fences() {
        let block = encrypt_block("top-secret-token", "pw").unwrap();
        let doc =
            format!("# 标题\n\n公开段落。\n\n{block}\n\n```rust\nfn main() {{}}\n```\n\n结尾。\n");
        let spans = find_enc_blocks(&doc);
        assert_eq!(spans.len(), 1);
        let stripped = strip_enc_blocks(&doc);
        assert!(stripped.contains("公开段落"));
        assert!(stripped.contains("fn main()"));
        assert!(stripped.contains("结尾"));
        assert!(!stripped.contains("jiyue-enc"));
        assert!(!stripped.contains("data:"));

        // Nested code block that mentions ```jiyue-enc inside tilde fence must NOT be stripped.
        let nested = "~~~~markdown\n```jiyue-enc\nfake\n```\n~~~~\n";
        assert!(find_enc_blocks(nested).is_empty());
        assert_eq!(strip_enc_blocks(nested), nested);
    }

    #[test]
    fn lock_verifier_and_encodings() {
        let h = hash_secret("my-lock-pass").unwrap();
        assert!(verify_secret("my-lock-pass", &h));
        assert!(!verify_secret("other-pass", &h));
        assert!(!verify_secret("", &h));
        assert!(!verify_secret("my-lock-pass", "broken"));

        assert!(is_valid_pin("1234"));
        assert!(is_valid_pin("123456"));
        assert!(!is_valid_pin("12345"));
        assert!(!is_valid_pin("12ab"));

        let pat = encode_pattern(&[0, 1, 2, 5, 8]).unwrap();
        assert_eq!(pat, "pattern:0-1-2-5-8");
        assert!(encode_pattern(&[0, 1, 2]).is_err());
        assert!(encode_pattern(&[0, 0, 1, 2]).is_err());

        let arr =
            encode_arrows(&[ArrowDir::Up, ArrowDir::Up, ArrowDir::Down, ArrowDir::Right]).unwrap();
        assert_eq!(arr, "arrows:UUDR");
        assert!(encode_arrows(&[ArrowDir::Up, ArrowDir::Down]).is_err());

        let p_exp = [
            ClickPoint::clamped(0.2, 0.3),
            ClickPoint::clamped(0.7, 0.2),
            ClickPoint::clamped(0.5, 0.8),
        ];
        let p_ok = [
            ClickPoint::clamped(0.22, 0.31),
            ClickPoint::clamped(0.68, 0.22),
            ClickPoint::clamped(0.51, 0.78),
        ];
        let p_bad = [
            ClickPoint::clamped(0.4, 0.3),
            ClickPoint::clamped(0.7, 0.2),
            ClickPoint::clamped(0.5, 0.8),
        ];
        assert!(verify_pic_points(&p_exp, &p_ok, PIC_TOLERANCE));
        assert!(!verify_pic_points(&p_exp, &p_bad, PIC_TOLERANCE));
        let grid = encode_pic_grid(&p_exp).unwrap();
        assert_eq!(grid, encode_pic_grid(&p_ok).unwrap());

        let exp_r = normalize_rhythm(&[200, 200, 600, 200]).unwrap();
        assert!(verify_rhythm_ratios(
            &exp_r,
            &[230, 190, 580, 210],
            RHYTHM_RATIO_TOLERANCE
        ));
        assert!(!verify_rhythm_ratios(
            &exp_r,
            &[600, 200, 200, 200],
            RHYTHM_RATIO_TOLERANCE
        ));
        assert_eq!(
            encode_rhythm_pattern(&[200, 200, 600, 200]).unwrap(),
            "rhythm:SSLS"
        );

        let mut lo = LockoutState::default();
        for _ in 0..4 {
            assert_eq!(lo.record_failure(0), 0);
        }
        assert_eq!(lo.record_failure(0), 10);
        assert_eq!(lo.remaining_secs(5_000), 5);
        assert_eq!(lo.remaining_secs(10_000), 0);
        lo.reset();
        assert_eq!(lo.failures, 0);
    }
}
