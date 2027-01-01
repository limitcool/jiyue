# Jiyue Encrypted Content Block Format (`jiyue-enc` v1)

Jiyue keeps notes as plain Markdown files. Sensitive paragraphs are encrypted in place inside a
standard fenced code block whose info string is `jiyue-enc`. Other Markdown editors (Obsidian,
Typora, VS Code) and sync backends (S3, WebDAV, Git) handle these blocks safely without binary
corruption.

## Block Layout

````markdown
```jiyue-enc
v: 1
kdf: argon2id
m: 19456
t: 2
p: 1
cipher: xchacha20-poly1305
salt: <standard base64 of 16 random bytes>
nonce: <standard base64 of 24 random bytes>
data: <standard base64 of ciphertext + 16-byte Poly1305 tag>
```
````

- Opening/closing fence: 3 or more `` ` `` or `~` characters matching CommonMark fence rules.
- Info string: first whitespace-separated token matches `jiyue-enc` (case-insensitive).
- All fields are ASCII `key: value` lines (empty lines ignored).
- Encoding: RFC 4648 standard Base64 with `=` padding.

## Key Derivation & Encryption

1. Trim leading/trailing whitespace from the UTF-8 passphrase (empty passphrases are rejected).
2. Generate 16 random bytes for `salt` and 24 random bytes for `nonce` using an OS CSPRNG.
3. Derive a 32-byte key using **Argon2id v0x13** with parameters:
   - `m_cost`: `19456` KiB (accepted range during decode: `8192..=262144`)
   - `t_cost`: `2` iterations (accepted range: `1..=10`)
   - `p_cost`: `1` lane (accepted range: `1..=8`)
   - `output_len`: `32` bytes
4. Build the canonical AAD (Associated Authenticated Data) UTF-8 string:
   ```text
   jiyue-enc:v={v};kdf=argon2id;m={m};t={t};p={p};cipher=xchacha20-poly1305;salt={salt_b64};nonce={nonce_b64}
   ```
5. Encrypt the UTF-8 plaintext using **XChaCha20-Poly1305** with the derived 32-byte key,
   24-byte `nonce`, and the AAD string above. Store `ciphertext || tag` as Base64 in `data`.

## Decryption

Parse every field, enforce `v == 1`, `kdf == argon2id`, `cipher == xchacha20-poly1305`, and safe
KDF bounds, decode `salt` (16 bytes), `nonce` (24 bytes), and `data` (>= 16 bytes), re-derive the
key and canonical AAD, then decrypt and verify the Poly1305 tag. Any mismatch in passphrase,
ciphertext, or header metadata fails authentication.

## Plaintext Isolation Guarantees

- **Search (`jiyue-search`)**: `jiyue-enc` blocks are stripped before indexing; neither ciphertext
  nor decrypted plaintext is written to `.jiyue/index/`.
- **AI (`jiyue-ai`)**: `jiyue-enc` blocks are stripped from embedding chunks, RAG context, note
  summaries, and selections before any request leaves the device.
- **History & Recovery**: decrypted plaintext lives only in zeroized memory and is never written
  into `TextEditor` buffers, `vault.notes`, disk `.md` files, `.jiyue/history/`, or `recovery/`.
- **HTML Export (`jiyue-export`)**: `jiyue-enc` blocks render as a locked placeholder notice
  without ciphertext noise or plaintext.
- **App Lock**: separate from per-block passphrases; verifiers live in user-level
  `credentials.toml` under `[lock]` (Argon2id hashes only). Locking the app immediately clears
  every decrypted block and cached session key from memory.
