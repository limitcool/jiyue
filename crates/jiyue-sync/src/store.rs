//! opendal-backed S3 and WebDAV `RemoteStore` implementations. Owned by W1-D1.
//!
//! The API is blocking. Each [`OpendalStore`] owns a small tokio runtime (2 worker threads) that
//! is created once in the constructor; every call runs its async operation on that runtime and
//! waits for the result. Call these methods from background threads, never from inside an async
//! task (waiting on a runtime from its own worker would block or panic).

use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use opendal::blocking;
use opendal::layers::TimeoutLayer;
use opendal::options::{DeleteOptions, ListOptions, ReadOptions, WriteOptions};
use opendal::services;
use opendal::{
    Buffer, ErrorKind, HttpBody, HttpTransport, HttpTransporter, Metadata, OperationContext,
    Operator,
};
use opendal_http_transport_reqwest::ReqwestTransport;
use serde::{Deserialize, Serialize};

use crate::{PutOptions, RemoteEntry, RemoteStore, StoreError};

const REDACTED: &str = "<redacted>";
const NULL_VERSION: &str = "null";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// Retries for transient failures. Done in this module, not with opendal's RetryLayer, because
/// that layer reports a failed recursive listing as an empty listing.
const RETRY_MAX_TIMES: usize = 3;
const RETRY_FIRST_DELAY: Duration = Duration::from_millis(200);
const RETRY_MAX_DELAY: Duration = Duration::from_secs(5);
const PROBE_PREFIX: &str = ".jiyue-probe-";
const PROBE_BODY: &[u8] = b"jiyue connection probe\n";
/// How many entries the versioning probe inspects before giving up.
const VERSION_PROBE_LIMIT: usize = 32;

/// Connection settings for an S3 bucket (AWS S3, MinIO or another S3-compatible server).
/// `Debug` redacts the credentials.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    #[serde(default)]
    pub session_token: Option<String>,
    /// Prefix inside the bucket that holds the vault, e.g. `vaults/my-notes/`.
    #[serde(default)]
    pub root_prefix: String,
    /// Use `endpoint/bucket/key` addressing. Needed by MinIO and most self-hosted servers.
    #[serde(default)]
    pub force_path_style: bool,
    /// Optional client-side E2EE passphrase. When non-empty, object contents are encrypted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e2ee_passphrase: Option<String>,
}

impl fmt::Debug for S3Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("S3Config")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("access_key_id", &REDACTED)
            .field("secret_access_key", &REDACTED)
            .field(
                "session_token",
                &self.session_token.as_ref().map(|_| REDACTED),
            )
            .field("root_prefix", &self.root_prefix)
            .field("force_path_style", &self.force_path_style)
            .field(
                "e2ee_passphrase",
                &self.e2ee_passphrase.as_ref().map(|_| REDACTED),
            )
            .finish()
    }
}

/// Connection settings for a WebDAV server (Nextcloud, ownCloud, rclone serve webdav, ...).
/// `Debug` redacts the password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebDavConfig {
    pub endpoint: String,
    pub username: String,
    pub password: String,
    /// Folder on the server that holds the vault, e.g. `jiyue/my-notes/`.
    #[serde(default)]
    pub root: String,
    /// Optional client-side E2EE passphrase. When non-empty, object contents are encrypted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e2ee_passphrase: Option<String>,
}

impl fmt::Debug for WebDavConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebDavConfig")
            .field("endpoint", &self.endpoint)
            .field("username", &self.username)
            .field("password", &REDACTED)
            .field("root", &self.root)
            .field(
                "e2ee_passphrase",
                &self.e2ee_passphrase.as_ref().map(|_| REDACTED),
            )
            .finish()
    }
}

/// Which backend to use, as stored in the app settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "backend", rename_all = "lowercase")]
pub enum StoreConfig {
    S3(S3Config),
    WebDav(WebDavConfig),
}

impl StoreConfig {
    /// Returns the non-empty E2EE passphrase configured for this backend, if any.
    pub fn e2ee_passphrase(&self) -> Option<&str> {
        let raw = match self {
            StoreConfig::S3(cfg) => cfg.e2ee_passphrase.as_deref(),
            StoreConfig::WebDav(cfg) => cfg.e2ee_passphrase.as_deref(),
        };
        raw.map(str::trim).filter(|s| !s.is_empty())
    }

    /// Stable, secret-free identifier for the remote destination and encryption mode.
    /// When this changes between runs, local sync bookkeeping must be reset so a new
    /// empty bucket or folder is never mistaken for remote deletions.
    pub fn target_id(&self, extra_prefix: &str) -> String {
        let norm_url = |raw: &str| {
            let trimmed = raw.trim().trim_end_matches('/');
            if let Some((scheme, rest)) = trimmed.split_once("://") {
                let (host, path) = match rest.split_once('/') {
                    Some((h, p)) => (h, format!("/{p}")),
                    None => (rest, String::new()),
                };
                format!(
                    "{}://{}{}",
                    scheme.to_ascii_lowercase(),
                    host.to_ascii_lowercase(),
                    path
                )
            } else {
                trimmed.to_owned()
            }
        };
        let norm_path = |raw: &str| raw.trim().replace('\\', "/").trim_matches('/').to_owned();
        let extra = norm_path(extra_prefix);
        let e2ee = u8::from(self.e2ee_passphrase().is_some());
        match self {
            StoreConfig::S3(cfg) => {
                let prefix = [norm_path(&cfg.root_prefix), extra]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("/");
                format!(
                    "s3|{}|{}|{}|e2ee={e2ee}",
                    norm_url(&cfg.endpoint),
                    cfg.bucket.trim(),
                    prefix
                )
            }
            StoreConfig::WebDav(cfg) => {
                let root = [norm_path(&cfg.root), extra]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("/");
                format!("webdav|{}|{}|e2ee={e2ee}", norm_url(&cfg.endpoint), root)
            }
        }
    }
}

/// One version of a remote object, as returned by [`OpendalStore::list_version_details`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionEntry {
    pub entry: RemoteEntry,
    /// True for an S3 delete marker. Markers have no etag and no content.
    pub is_delete_marker: bool,
    /// True for the version that a plain `get` returns.
    pub is_latest: bool,
}

/// Result of [`OpendalStore::check_connection`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionReport {
    pub reachable: bool,
    pub can_list: bool,
    pub can_write: bool,
    pub can_delete: bool,
    pub supports_versions: bool,
    pub conditional_put_supported: bool,
    pub message: String,
}

/// A runtime store that may wrap [`OpendalStore`] with client-side E2EE.
#[derive(Debug)]
pub enum SyncStore {
    Plain(OpendalStore),
    Encrypted(crate::EncryptedStore<OpendalStore>),
}

impl SyncStore {
    /// Builds a store from `config`, automatically wrapping it with [`crate::EncryptedStore`] when
    /// a non-empty `e2ee_passphrase` is configured.
    pub fn from_config(config: &StoreConfig) -> Result<Self, StoreError> {
        let raw = OpendalStore::from_config(config)?;
        match config.e2ee_passphrase() {
            Some(passphrase) => Ok(Self::Encrypted(crate::EncryptedStore::new(
                raw, passphrase,
            )?)),
            None => Ok(Self::Plain(raw)),
        }
    }

    pub fn is_encrypted(&self) -> bool {
        matches!(self, Self::Encrypted(_))
    }

    pub fn raw(&self) -> &OpendalStore {
        match self {
            Self::Plain(s) => s,
            Self::Encrypted(s) => s.inner(),
        }
    }

    pub fn list_version_details(&self, path: &str) -> Result<Vec<VersionEntry>, StoreError> {
        self.raw().list_version_details(path)
    }

    pub fn check_connection(&self) -> ConnectionReport {
        self.raw().check_connection()
    }
}

impl RemoteStore for SyncStore {
    fn list(&self, prefix: &str) -> Result<Vec<RemoteEntry>, StoreError> {
        match self {
            Self::Plain(s) => s.list(prefix),
            Self::Encrypted(s) => s.list(prefix),
        }
    }

    fn stat(&self, path: &str) -> Result<Option<RemoteEntry>, StoreError> {
        match self {
            Self::Plain(s) => s.stat(path),
            Self::Encrypted(s) => s.stat(path),
        }
    }

    fn get(&self, path: &str, version_id: Option<&str>) -> Result<Vec<u8>, StoreError> {
        match self {
            Self::Plain(s) => s.get(path, version_id),
            Self::Encrypted(s) => s.get(path, version_id),
        }
    }

    fn put(&self, path: &str, data: &[u8], opts: &PutOptions) -> Result<RemoteEntry, StoreError> {
        match self {
            Self::Plain(s) => s.put(path, data, opts),
            Self::Encrypted(s) => s.put(path, data, opts),
        }
    }

    fn delete(&self, path: &str) -> Result<(), StoreError> {
        match self {
            Self::Plain(s) => s.delete(path),
            Self::Encrypted(s) => s.delete(path),
        }
    }

    fn list_versions(&self, path: &str) -> Result<Vec<RemoteEntry>, StoreError> {
        match self {
            Self::Plain(s) => s.list_versions(path),
            Self::Encrypted(s) => s.list_versions(path),
        }
    }

    fn supports_versions(&self) -> bool {
        match self {
            Self::Plain(s) => s.supports_versions(),
            Self::Encrypted(s) => s.supports_versions(),
        }
    }
}

/// A `RemoteStore` on top of an opendal blocking operator.
pub struct OpendalStore {
    label: &'static str,
    // Field order matters: the operator must drop before the runtime it was created on.
    op: blocking::Operator,
    _runtime: tokio::runtime::Runtime,
    /// Credentials that must never appear in messages. Redacted from every error text.
    secrets: Vec<String>,
    /// Cached answer of the versioning probe. `None` means "not known yet".
    versions: Mutex<Option<bool>>,
    /// Serializes WebDAV `MKCOL` calls and caches directories already ensured on this store,
    /// avoiding concurrent `423 Locked` errors when uploading many files into a new folder.
    created_dirs: Mutex<std::collections::HashSet<String>>,
}

impl fmt::Debug for OpendalStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpendalStore")
            .field("backend", &self.label)
            .finish_non_exhaustive()
    }
}

impl OpendalStore {
    /// Builds a store for the given configuration. Does not contact the server.
    pub fn from_config(config: &StoreConfig) -> Result<Self, StoreError> {
        match config {
            StoreConfig::S3(cfg) => Self::s3(cfg),
            StoreConfig::WebDav(cfg) => Self::webdav(cfg),
        }
    }

    /// Builds an S3 store. Does not contact the server.
    pub fn s3(cfg: &S3Config) -> Result<Self, StoreError> {
        let secrets = secrets_of([
            Some(cfg.access_key_id.as_str()),
            Some(cfg.secret_access_key.as_str()),
            cfg.session_token.as_deref(),
            cfg.e2ee_passphrase.as_deref(),
        ]);
        let root = clean_root(&cfg.root_prefix)?;

        let mut builder = services::S3::default()
            .bucket(&cfg.bucket)
            .endpoint(&cfg.endpoint)
            .access_key_id(&cfg.access_key_id)
            .secret_access_key(&cfg.secret_access_key)
            // Never pick up AWS_* environment variables or ~/.aws profiles behind the user's back.
            .disable_config_load();
        if !cfg.region.is_empty() {
            builder = builder.region(&cfg.region);
        }
        if let Some(token) = cfg.session_token.as_deref().filter(|t| !t.is_empty()) {
            builder = builder.session_token(token);
        }
        if !cfg.force_path_style {
            builder = builder.enable_virtual_host_style();
        }
        if !root.is_empty() {
            builder = builder.root(&absolute_root(&root));
        }

        let op = Operator::new(builder).map_err(|e| map_error(e, false, &secrets))?;
        Self::assemble("s3", op, secrets)
    }

    /// Builds a WebDAV store. Does not contact the server.
    pub fn webdav(cfg: &WebDavConfig) -> Result<Self, StoreError> {
        let secrets = secrets_of([Some(cfg.password.as_str()), cfg.e2ee_passphrase.as_deref()]);
        let root = clean_root(&cfg.root)?;

        let mut builder = services::Webdav::default().endpoint(&cfg.endpoint);
        if !cfg.username.is_empty() {
            builder = builder.username(&cfg.username);
        }
        if !cfg.password.is_empty() {
            builder = builder.password(&cfg.password);
        }
        if !root.is_empty() {
            builder = builder.root(&absolute_root(&root));
        }

        let op = Operator::new(builder).map_err(|e| map_error(e, false, &secrets))?;
        Self::assemble("webdav", op, secrets)
    }

    /// In-memory store for tests. Supports `if_not_exists` writes; has no etags and no versions.
    pub fn memory() -> Result<Self, StoreError> {
        let op =
            Operator::new(services::Memory::default()).map_err(|e| map_error(e, false, &[]))?;
        Self::assemble("memory", op, Vec::new())
    }

    fn assemble(
        label: &'static str,
        op: Operator,
        secrets: Vec<String>,
    ) -> Result<Self, StoreError> {
        let op = op
            .layer(
                TimeoutLayer::new()
                    .with_timeout(REQUEST_TIMEOUT)
                    .with_io_timeout(REQUEST_TIMEOUT),
            )
            .with_context(http_context()?);

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("jiyue-opendal")
            .enable_all()
            .build()
            .map_err(|e| StoreError::Other(format!("cannot start runtime: {e}")))?;
        // The blocking operator captures the handle of the runtime that is current here.
        let op = {
            let _guard = runtime.enter();
            blocking::Operator::new(op).map_err(|e| map_error(e, false, &secrets))?
        };

        Ok(Self {
            label,
            op,
            _runtime: runtime,
            secrets,
            versions: Mutex::new(None),
            created_dirs: Mutex::new(std::collections::HashSet::new()),
        })
    }

    /// Lists every version of one object, newest first, including S3 delete markers.
    /// Unlike the trait method this does not check [`RemoteStore::supports_versions`]; it is also
    /// used for cleanup of probe objects.
    pub fn list_version_details(&self, path: &str) -> Result<Vec<VersionEntry>, StoreError> {
        let object = clean_object(path)?;
        let options = ListOptions {
            recursive: true,
            versions: true,
            deleted: true,
            ..Default::default()
        };
        let entries = with_retries(true, || self.op.list_options(&object, options.clone()))
            .map_err(|e| self.map(e, false))?;

        let mut out = Vec::new();
        for entry in &entries {
            let meta = entry.metadata();
            if meta.is_dir() || entry.path().trim_end_matches('/') != object {
                continue;
            }
            out.push(VersionEntry {
                entry: entry_from(&object, meta),
                is_delete_marker: meta.is_deleted(),
                is_latest: meta.is_current() == Some(true),
            });
        }
        Ok(out)
    }

    /// Writes and deletes a probe object, checks conditional creates and reports what works.
    /// Probe objects (including S3 versions and delete markers) are removed before returning.
    pub fn check_connection(&self) -> ConnectionReport {
        let mut notes: Vec<String> = Vec::new();

        let listed = self.list("");
        let can_list = listed.is_ok();
        let reachable = !matches!(listed, Err(StoreError::Network(_)));
        if let Err(err) = &listed {
            notes.push(format!("list failed: {err}"));
        }
        if !reachable {
            return ConnectionReport {
                reachable,
                can_list,
                can_write: false,
                can_delete: false,
                supports_versions: false,
                conditional_put_supported: false,
                message: format!("cannot reach the server: {}", notes.join("; ")),
            };
        }

        let token = random_token();
        let probe = format!("{PROBE_PREFIX}{token}");
        let cond_probe = format!("{PROBE_PREFIX}{token}-cond");
        let mut created: Vec<String> = Vec::new();

        // Plain write: also tells us whether the backend returns version ids.
        let written = self.put(&probe, PROBE_BODY, &PutOptions::default());
        let can_write = written.is_ok();
        let mut supports_versions = false;
        match &written {
            Ok(entry) => {
                created.push(probe.clone());
                supports_versions = entry.version_id.is_some();
                *self.versions_cache() = Some(supports_versions);
            }
            Err(err) => notes.push(format!("write failed: {err}")),
        }
        if !can_write {
            supports_versions = self.supports_versions();
        }

        // Conditional create: the second create of the same key must be refused.
        let mut conditional_put_supported = false;
        if can_write {
            let create = PutOptions {
                if_match: None,
                if_none_match_star: true,
            };
            match self.put(&cond_probe, PROBE_BODY, &create) {
                Ok(_) => {
                    created.push(cond_probe.clone());
                    match self.put(&cond_probe, PROBE_BODY, &create) {
                        Err(StoreError::PreconditionFailed) => conditional_put_supported = true,
                        Ok(_) => notes.push(
                            "conditional create does not refuse existing objects".to_string(),
                        ),
                        Err(err) => notes.push(format!("second conditional create: {err}")),
                    }
                }
                Err(err) => notes.push(format!("conditional create unsupported: {err}")),
            }
        }

        // Delete everything we created, including versions and delete markers.
        let mut can_delete = true;
        let mut cleanup_notes: Vec<String> = Vec::new();
        for path in &created {
            match self.delete_probe(path, supports_versions) {
                Ok(Some(note)) => {
                    if !cleanup_notes.contains(&note) {
                        cleanup_notes.push(note);
                    }
                }
                Ok(None) => {}
                Err(err) => {
                    can_delete = false;
                    notes.push(format!("cleanup of {path} failed: {err}"));
                }
            }
        }
        notes.extend(cleanup_notes);

        let mut parts = vec![
            format!("list {}", ok_word(can_list)),
            format!("write {}", ok_word(can_write)),
            format!("delete {}", ok_word(can_delete)),
            format!(
                "versioning {}",
                if supports_versions { "on" } else { "off" }
            ),
            format!(
                "conditional create {}",
                if conditional_put_supported {
                    "ok"
                } else {
                    "not available"
                }
            ),
        ];
        parts.extend(notes);

        ConnectionReport {
            reachable,
            can_list,
            can_write,
            can_delete,
            supports_versions,
            conditional_put_supported,
            message: parts.join("; "),
        }
    }

    fn versions_cache(&self) -> MutexGuard<'_, Option<bool>> {
        self.versions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Converts an opendal error, redacting secrets from its text.
    fn map(&self, err: opendal::Error, conditional: bool) -> StoreError {
        map_error(err, conditional, &self.secrets)
    }

    /// Creates missing parent directories on WebDAV (`MKCOL`) before writing an object.
    /// Serialized and deduplicated per store so parallel uploads never send concurrent `MKCOL`
    /// requests for the same folder (which triggers `423 Locked` on rclone).
    fn ensure_webdav_parent_dirs(&self, object: &str) -> Result<(), StoreError> {
        let mut created = self.created_dirs.lock().unwrap_or_else(|p| p.into_inner());
        // Always ensure the configured root directory exists first (opendal's webdav write calls
        // PROPFIND/MKCOL on it internally, which races under parallel uploads).
        let root_key = "/";
        if !created.contains(root_key) {
            if let Err(err) = self.op.create_dir(root_key)
                && err.kind() != ErrorKind::AlreadyExists
            {
                return Err(self.map(err, false));
            }
            created.insert(root_key.to_owned());
        }
        let parts: Vec<&str> = object.split('/').collect();
        if parts.len() <= 1 {
            return Ok(());
        }
        let mut prefix = String::new();
        for dir in &parts[..parts.len() - 1] {
            if dir.is_empty() {
                continue;
            }
            prefix.push_str(dir);
            prefix.push('/');
            if created.contains(&prefix) {
                continue;
            }
            if let Err(err) = self.op.create_dir(&prefix)
                && err.kind() != ErrorKind::AlreadyExists
            {
                return Err(self.map(err, false));
            }
            created.insert(prefix.clone());
        }
        Ok(())
    }

    /// Best-effort conditional write fallback for WebDAV servers that reject conditional headers.
    fn webdav_conditional_put(
        &self,
        path: &str,
        object: &str,
        body: Buffer,
        opts: &PutOptions,
    ) -> Result<Metadata, StoreError> {
        let existing = self.stat(path)?;
        if opts.if_none_match_star && existing.is_some() {
            return Err(StoreError::PreconditionFailed);
        }
        if let Some(expected) = opts.if_match.as_deref() {
            match existing.as_ref().and_then(|e| e.etag.as_deref()) {
                Some(cur) if cur == expected => {}
                Some(_) | None => return Err(StoreError::PreconditionFailed),
            }
        }
        self.op
            .write_options(object, body, WriteOptions::default())
            .map_err(|e| self.map(e, false))
    }

    /// Plain delete that treats a missing object as success.
    fn delete_plain(&self, object: &str) -> Result<(), StoreError> {
        match with_retries(true, || self.op.delete(object)) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
            Err(err) => Err(self.map(err, false)),
        }
    }

    /// Removes a probe object: plain delete, then (when versioning is on) every version and delete
    /// marker it left. Plain deletion succeeding proves `s3:DeleteObject` works; version-cleanup
    /// failures become non-fatal notes instead of misreporting `can_delete` as false.
    fn delete_probe(
        &self,
        object: &str,
        supports_versions: bool,
    ) -> Result<Option<String>, StoreError> {
        let plain_res = self.delete_plain(object);
        let note = run_probe_delete(
            plain_res,
            supports_versions,
            || self.list_version_details(object),
            |id| {
                let options = DeleteOptions {
                    version: Some(id.to_string()),
                    ..Default::default()
                };
                with_retries(true, || self.op.delete_options(object, options.clone()))
                    .map_err(|e| self.map(e, false))
            },
            || self.stat(object).map(|entry| entry.is_some()),
        )?;
        Ok(note)
    }

    /// Asks the server whether versions exist. Returns `None` when the listing is empty or
    /// fails, because then nothing is known.
    fn probe_versions(&self) -> Option<bool> {
        let options = ListOptions {
            recursive: true,
            versions: true,
            deleted: true,
            limit: Some(VERSION_PROBE_LIMIT),
            ..Default::default()
        };
        let lister = self.op.lister_options("", options).ok()?;
        let mut seen = 0usize;
        for item in lister.take(VERSION_PROBE_LIMIT) {
            let entry = item.ok()?;
            seen += 1;
            let meta = entry.metadata();
            if let Some(id) = meta.version()
                && id != NULL_VERSION
            {
                return Some(true);
            }
        }
        if seen == 0 { None } else { Some(false) }
    }
}

impl RemoteStore for OpendalStore {
    fn list(&self, prefix: &str) -> Result<Vec<RemoteEntry>, StoreError> {
        let dir = clean_dir(prefix)?;
        let options = ListOptions {
            recursive: true,
            ..Default::default()
        };
        let entries = match with_retries(true, || self.op.list_options(&dir, options.clone())) {
            Ok(entries) => entries,
            Err(err) if self.label == "webdav" && err.kind() == ErrorKind::NotFound => {
                return Ok(Vec::new());
            }
            Err(err) => return Err(self.map(err, false)),
        };

        let own = dir.trim_end_matches('/');
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            let path = entry.path().trim_end_matches('/');
            if path.is_empty() || path == own {
                continue;
            }
            out.push(entry_from(path, entry.metadata()));
        }
        Ok(out)
    }

    fn stat(&self, path: &str) -> Result<Option<RemoteEntry>, StoreError> {
        let object = clean_object(path)?;
        match with_retries(true, || self.op.stat(&object)) {
            Ok(meta) => Ok(Some(entry_from(&object, &meta))),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
            Err(err) => Err(self.map(err, false)),
        }
    }

    fn get(&self, path: &str, version_id: Option<&str>) -> Result<Vec<u8>, StoreError> {
        let object = clean_object(path)?;
        let version = version_id.filter(|v| !v.is_empty());
        let result = with_retries(true, || match version {
            Some(version) => {
                let options = ReadOptions {
                    version: Some(version.to_string()),
                    ..Default::default()
                };
                self.op.read_options(&object, options)
            }
            None => self.op.read(&object),
        });
        result
            .map(|buffer| buffer.to_vec())
            .map_err(|e| self.map(e, false))
    }

    fn put(&self, path: &str, data: &[u8], opts: &PutOptions) -> Result<RemoteEntry, StoreError> {
        let object = clean_object(path)?;
        let conditional = opts.if_match.is_some() || opts.if_none_match_star;
        if self.label == "webdav" {
            self.ensure_webdav_parent_dirs(&object)?;
        }
        let options = WriteOptions {
            if_match: opts.if_match.clone(),
            if_not_exists: opts.if_none_match_star,
            ..Default::default()
        };
        let body = Buffer::from(data.to_vec());
        // Unconditional writes are idempotent and may be retried. A conditional write that
        // reached the server but lost its response must not be replayed: the replay would fail
        // with a false PreconditionFailed.
        let write_result = with_retries(!conditional, || {
            self.op
                .write_options(&object, body.clone(), options.clone())
        });
        let meta = match write_result {
            Ok(meta) => meta,
            Err(err) if self.label == "webdav" && err.kind() == ErrorKind::NotFound => {
                // Some WebDAV servers (e.g. Nutstore / Nextcloud / Synology) require MKCOL on parent
                // directories before PUT. Create parents and retry once.
                self.ensure_webdav_parent_dirs(&object)?;
                if conditional {
                    self.webdav_conditional_put(path, &object, body.clone(), opts)?
                } else {
                    with_retries(true, || {
                        self.op
                            .write_options(&object, body.clone(), options.clone())
                    })
                    .map_err(|e| self.map(e, false))?
                }
            }
            Err(err)
                if self.label == "webdav"
                    && conditional
                    && err.kind() == ErrorKind::Unsupported =>
            {
                self.webdav_conditional_put(path, &object, body.clone(), opts)?
            }
            Err(err) => return Err(self.map(err, conditional)),
        };

        let mut entry = if meta.etag().is_some() {
            entry_from(&object, &meta)
        } else {
            // The backend did not return an etag: read the object back for the real metadata.
            let stat =
                with_retries(true, || self.op.stat(&object)).map_err(|e| self.map(e, false))?;
            entry_from(&object, &stat)
        };
        entry.size = data.len() as u64;
        Ok(entry)
    }

    fn delete(&self, path: &str) -> Result<(), StoreError> {
        let object = clean_object(path)?;
        self.delete_plain(&object)
    }

    fn list_versions(&self, path: &str) -> Result<Vec<RemoteEntry>, StoreError> {
        if !self.supports_versions() {
            return Ok(Vec::new());
        }
        Ok(self
            .list_version_details(path)?
            .into_iter()
            .map(|version| version.entry)
            .collect())
    }

    fn supports_versions(&self) -> bool {
        let cached = *self.versions_cache();
        if let Some(known) = cached {
            return known;
        }
        match self.probe_versions() {
            Some(found) => {
                *self.versions_cache() = Some(found);
                found
            }
            None => false,
        }
    }
}

fn run_probe_delete(
    plain_result: Result<(), StoreError>,
    supports_versions: bool,
    list_versions: impl FnOnce() -> Result<Vec<VersionEntry>, StoreError>,
    mut delete_version: impl FnMut(&str) -> Result<(), StoreError>,
    stat_present: impl FnOnce() -> Result<bool, StoreError>,
) -> Result<Option<String>, StoreError> {
    plain_result?;
    if stat_present()? {
        return Err(StoreError::Other("probe object still present".into()));
    }
    if !supports_versions {
        return Ok(None);
    }
    let note = match list_versions() {
        Ok(versions) => {
            let mut note = None;
            for version in versions {
                let Some(id) = version.entry.version_id else {
                    continue;
                };
                if let Err(err) = delete_version(&id) {
                    note = Some(match err {
                        StoreError::Unauthorized => {
                            "version cleanup unauthorized (missing s3:DeleteObjectVersion)"
                                .to_string()
                        }
                        other => format!("version cleanup note: {other}"),
                    });
                    break;
                }
            }
            note
        }
        Err(StoreError::Unauthorized) => Some(
            "version listing unauthorized (missing s3:ListBucketVersions on bucket)".to_string(),
        ),
        Err(other) => Some(format!("version cleanup note: {other}")),
    };
    Ok(note)
}

/// Runs `attempt`, retrying transient failures with exponential backoff when `retry` is true.
fn with_retries<T>(
    retry: bool,
    mut attempt: impl FnMut() -> opendal::Result<T>,
) -> opendal::Result<T> {
    let mut delay = RETRY_FIRST_DELAY;
    let mut retries = 0usize;
    loop {
        match attempt() {
            Err(err) if retry && retries < RETRY_MAX_TIMES && is_transient(&err) => {
                retries += 1;
                std::thread::sleep(delay);
                delay = (delay * 2).min(RETRY_MAX_DELAY);
            }
            other => return other,
        }
    }
}

/// Failures worth retrying: opendal's temporary errors and connection-level failures.
fn is_transient(err: &opendal::Error) -> bool {
    err.is_temporary() || is_network_failure(err)
}

/// Maps an opendal error to a [`StoreError`]. `conditional` is true when the request carried a
/// condition, which lets a 409 conflict mean "precondition failed".
fn map_error(err: opendal::Error, conditional: bool, secrets: &[String]) -> StoreError {
    let kind = err.kind();
    let network = is_transient(&err);
    let text = redact(&err.to_string(), secrets);
    match kind {
        ErrorKind::NotFound => StoreError::NotFound,
        ErrorKind::ConditionNotMatch => StoreError::PreconditionFailed,
        ErrorKind::Conflict if conditional => StoreError::PreconditionFailed,
        ErrorKind::PermissionDenied => StoreError::Unauthorized,
        _ if network => StoreError::Network(text),
        _ => StoreError::Other(text),
    }
}

/// opendal marks some connection failures as persistent, so look at the underlying reqwest
/// error: refused connections, DNS failures and timeouts count as network failures.
fn is_network_failure(err: &opendal::Error) -> bool {
    use std::error::Error as _;
    let mut current: Option<&(dyn std::error::Error + 'static)> = err.source();
    while let Some(cause) = current {
        if let Some(http) = cause.downcast_ref::<reqwest::Error>() {
            return http.is_connect() || http.is_timeout();
        }
        current = cause.source();
    }
    false
}

#[cfg(target_os = "android")]
fn android_tls_config() -> Result<rustls::ClientConfig, StoreError> {
    let provider = std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let root_store = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let builder = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| StoreError::Other(format!("cannot configure Android TLS versions: {e}")))?;
    Ok(builder
        .with_root_certificates(root_store)
        .with_no_client_auth())
}

/// Drops `content-disposition` response headers containing non-ASCII / invalid UTF-8 bytes
/// (some WebDAV servers send raw CJK or GBK filenames without RFC 5987 encoding).
fn strip_invalid_content_disposition(headers: &mut http::HeaderMap) {
    let has_invalid = headers
        .get_all(http::header::CONTENT_DISPOSITION)
        .iter()
        .any(|v| v.to_str().is_err());
    if has_invalid {
        headers.remove(http::header::CONTENT_DISPOSITION);
    }
}

struct SanitizingTransport<T> {
    inner: T,
}

impl<T: HttpTransport> HttpTransport for SanitizingTransport<T> {
    async fn fetch(&self, req: http::Request<Buffer>) -> opendal::Result<http::Response<HttpBody>> {
        let mut resp = self.inner.fetch(req).await?;
        strip_invalid_content_disposition(resp.headers_mut());
        Ok(resp)
    }
}

fn http_context() -> Result<OperationContext, StoreError> {
    let builder = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        // Per read, not total: large files keep going as long as bytes keep arriving.
        .read_timeout(REQUEST_TIMEOUT);
    #[cfg(target_os = "android")]
    let builder = builder.tls_backend_preconfigured(android_tls_config()?);
    let client = builder
        .build()
        .map_err(|e| StoreError::Other(format!("cannot build HTTP client: {e}")))?;
    let transport = SanitizingTransport {
        inner: ReqwestTransport::new(client),
    };
    Ok(OperationContext::new().with_http_transport(HttpTransporter::new(transport)))
}

fn secrets_of<'a>(values: impl IntoIterator<Item = Option<&'a str>>) -> Vec<String> {
    values
        .into_iter()
        .flatten()
        .filter(|s| s.len() >= 3)
        .map(str::to_owned)
        .collect()
}

fn redact(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    for secret in secrets {
        out = out.replace(secret.as_str(), REDACTED);
    }
    out
}

fn ok_word(ok: bool) -> &'static str {
    if ok { "ok" } else { "failed" }
}

fn random_token() -> String {
    let mut hasher = RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    hasher.write(&nanos.to_le_bytes());
    hasher.write_u32(std::process::id());
    format!("{:016x}", hasher.finish())
}

fn invalid_path() -> StoreError {
    StoreError::Other("invalid path".into())
}

/// Cleans a relative remote path: `\` becomes `/`, empty and `.` segments are dropped, and
/// absolute paths, Windows drive paths, `..` segments and NUL bytes are rejected. Unicode names
/// are kept as they are. The result has no leading or trailing slash (empty for the root).
fn clean_path(raw: &str) -> Result<String, StoreError> {
    let unified = raw.replace('\\', "/");
    if unified.starts_with('/') || has_drive_prefix(&unified) || unified.contains('\0') {
        return Err(invalid_path());
    }
    let mut parts: Vec<&str> = Vec::new();
    for segment in unified.split('/') {
        match segment {
            "" | "." => {}
            ".." => return Err(invalid_path()),
            other => parts.push(other),
        }
    }
    Ok(parts.join("/"))
}

/// True for `C:` or `C:/...`, but not for names such as `a:b.md`.
fn has_drive_prefix(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b.len() == 2 || b[2] == b'/')
}

/// Cleans an object path. Rejects the empty path, which names no object.
fn clean_object(raw: &str) -> Result<String, StoreError> {
    let cleaned = clean_path(raw)?;
    if cleaned.is_empty() {
        return Err(invalid_path());
    }
    Ok(cleaned)
}

/// Cleans a folder prefix. Returns `""` for the root, otherwise `a/b/` with a trailing slash.
fn clean_dir(raw: &str) -> Result<String, StoreError> {
    let cleaned = clean_path(raw)?;
    if cleaned.is_empty() {
        Ok(String::new())
    } else {
        Ok(format!("{cleaned}/"))
    }
}

/// Cleans a configured root. A leading slash is tolerated here (`/vaults/x/` means
/// `vaults/x/` inside the bucket or server); `..` and drive paths are still rejected.
fn clean_root(raw: &str) -> Result<String, StoreError> {
    clean_dir(raw.trim_start_matches(['/', '\\']))
}

/// opendal wants roots with a leading and a trailing slash.
fn absolute_root(dir: &str) -> String {
    format!("/{dir}")
}

fn entry_from(path: &str, meta: &Metadata) -> RemoteEntry {
    RemoteEntry {
        path: path.trim_end_matches('/').to_string(),
        size: meta.content_length(),
        etag: meta.etag().map(str::to_owned),
        modified_ms: meta
            .last_modified()
            .map(|ts| ts.into_inner().as_millisecond()),
        version_id: meta
            .version()
            .filter(|v| *v != NULL_VERSION)
            .map(str::to_owned),
        is_dir: meta.is_dir(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> OpendalStore {
        OpendalStore::memory().expect("memory store")
    }

    fn put_plain(store: &OpendalStore, path: &str, body: &[u8]) -> RemoteEntry {
        store
            .put(path, body, &PutOptions::default())
            .expect("plain put")
    }

    #[test]
    fn clean_path_normalises_separators_and_keeps_unicode() {
        assert_eq!(clean_path("a\\b\\c.md").unwrap(), "a/b/c.md");
        assert_eq!(clean_path("a//./b/").unwrap(), "a/b");
        assert_eq!(
            clean_path("笔记/中文 名 (1).md").unwrap(),
            "笔记/中文 名 (1).md"
        );
        assert_eq!(clean_path("a:b.md").unwrap(), "a:b.md");
        assert_eq!(clean_path("").unwrap(), "");
    }

    #[test]
    fn clean_path_rejects_escapes_and_absolute_paths() {
        for bad in [
            "../x",
            "a/../../x",
            "a\\..\\x",
            "/etc/passwd",
            "\\\\server\\share",
            "C:/x",
            "C:\\x",
            "a\0b",
        ] {
            assert_eq!(
                clean_path(bad),
                Err(invalid_path()),
                "{bad:?} must be rejected"
            );
        }
    }

    #[test]
    fn object_and_dir_cleaning() {
        assert_eq!(clean_object("notes/a.md").unwrap(), "notes/a.md");
        assert_eq!(clean_object(""), Err(invalid_path()));
        assert_eq!(clean_object("./"), Err(invalid_path()));
        assert_eq!(clean_dir("").unwrap(), "");
        assert_eq!(clean_dir("vaults\\my notes").unwrap(), "vaults/my notes/");
        assert_eq!(absolute_root("vaults/x/"), "/vaults/x/");
        assert_eq!(clean_root("/vaults/x").unwrap(), "vaults/x/");
        assert_eq!(clean_root("\\vaults\\x\\").unwrap(), "vaults/x/");
        assert_eq!(clean_root("/../x"), Err(invalid_path()));
    }

    #[test]
    fn transient_failures_are_retried_only_when_allowed() {
        let transient = || opendal::Error::new(ErrorKind::Unexpected, "busy").set_temporary();

        let mut calls = 0;
        let recovered = with_retries(true, || {
            calls += 1;
            if calls < 3 {
                Err(transient())
            } else {
                Ok(calls)
            }
        });
        assert_eq!(recovered.unwrap(), 3);

        let mut calls = 0;
        let refused: opendal::Result<()> = with_retries(false, || {
            calls += 1;
            Err(transient())
        });
        assert!(refused.is_err());
        assert_eq!(calls, 1, "conditional writes must not be replayed");

        let mut calls = 0;
        let exhausted: opendal::Result<()> = with_retries(true, || {
            calls += 1;
            Err(transient())
        });
        assert!(exhausted.is_err());
        assert_eq!(calls, RETRY_MAX_TIMES + 1);

        let mut calls = 0;
        let permanent: opendal::Result<()> = with_retries(true, || {
            calls += 1;
            Err(opendal::Error::new(ErrorKind::NotFound, "gone"))
        });
        assert!(permanent.is_err());
        assert_eq!(calls, 1, "permanent errors are not retried");
    }

    #[test]
    fn error_mapping_covers_each_category() {
        let plain = |kind| opendal::Error::new(kind, "boom");
        assert_eq!(
            map_error(plain(ErrorKind::NotFound), false, &[]),
            StoreError::NotFound
        );
        assert_eq!(
            map_error(plain(ErrorKind::ConditionNotMatch), true, &[]),
            StoreError::PreconditionFailed
        );
        assert_eq!(
            map_error(plain(ErrorKind::Conflict), true, &[]),
            StoreError::PreconditionFailed
        );
        assert!(matches!(
            map_error(plain(ErrorKind::Conflict), false, &[]),
            StoreError::Other(_)
        ));
        assert_eq!(
            map_error(plain(ErrorKind::PermissionDenied), false, &[]),
            StoreError::Unauthorized
        );
        let transient =
            opendal::Error::new(ErrorKind::Unexpected, "connect timeout").set_temporary();
        assert!(
            matches!(map_error(transient, false, &[]), StoreError::Network(m) if m.contains("connect timeout"))
        );
        assert!(matches!(
            map_error(plain(ErrorKind::Unexpected), false, &[]),
            StoreError::Other(_)
        ));
        assert!(matches!(
            map_error(plain(ErrorKind::Unsupported), false, &[]),
            StoreError::Other(_)
        ));
    }

    #[test]
    fn error_text_never_contains_secrets() {
        let secret = "hunter2-secret";
        let err = opendal::Error::new(ErrorKind::Unexpected, format!("auth with {secret} failed"));
        let mapped = map_error(err, false, &[secret.to_string()]);
        let text = match mapped {
            StoreError::Other(text) | StoreError::Network(text) => text,
            other => panic!("unexpected {other:?}"),
        };
        assert!(!text.contains(secret));
        assert!(text.contains(REDACTED));
    }

    #[test]
    fn debug_output_redacts_credentials() {
        let s3 = S3Config {
            endpoint: "http://127.0.0.1:9000".into(),
            region: "us-east-1".into(),
            bucket: "notes".into(),
            access_key_id: "AKIAVISIBLEKEYID".into(),
            secret_access_key: "very-secret-value".into(),
            session_token: Some("token-value-123".into()),
            root_prefix: "vaults/a/".into(),
            force_path_style: true,
            e2ee_passphrase: Some("e2ee-secret".into()),
        };
        let text = format!("{s3:?}");
        assert!(!text.contains("very-secret-value"));
        assert!(!text.contains("token-value-123"));
        assert!(!text.contains("AKIAVISIBLEKEYID"));
        assert!(!text.contains("e2ee-secret"));
        assert!(text.contains("127.0.0.1"));

        let dav = WebDavConfig {
            endpoint: "https://dav.example".into(),
            username: "me".into(),
            password: "pw-very-secret".into(),
            root: String::new(),
            e2ee_passphrase: None,
        };
        let text = format!("{:?}", StoreConfig::WebDav(dav));
        assert!(!text.contains("pw-very-secret"));
        assert!(text.contains("me"));
    }

    #[test]
    fn store_config_round_trips_through_json() {
        let config = StoreConfig::S3(S3Config {
            endpoint: "http://127.0.0.1:9000".into(),
            region: "us-east-1".into(),
            bucket: "notes".into(),
            access_key_id: "k".into(),
            secret_access_key: "s".into(),
            session_token: None,
            root_prefix: "vaults/x/".into(),
            force_path_style: true,
            e2ee_passphrase: None,
        });
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("\"backend\":\"s3\""));
        let back: StoreConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, config);

        let dav: StoreConfig = serde_json::from_str(
            r#"{"backend":"webdav","endpoint":"https://d","username":"u","password":"p"}"#,
        )
        .unwrap();
        assert!(matches!(dav, StoreConfig::WebDav(ref c) if c.root.is_empty()));
    }

    #[test]
    fn constructors_build_without_network() {
        let s3 = S3Config {
            endpoint: "http://127.0.0.1:9".into(),
            region: "us-east-1".into(),
            bucket: "notes".into(),
            access_key_id: "k".into(),
            secret_access_key: "secret-key".into(),
            session_token: Some("tok".into()),
            root_prefix: "/vaults/x/".into(),
            force_path_style: false,
            e2ee_passphrase: None,
        };
        if let Err(err) = OpendalStore::s3(&s3) {
            panic!("s3 constructor failed: {err}");
        }
        let dav = WebDavConfig {
            endpoint: "http://127.0.0.1:9".into(),
            username: "u".into(),
            password: "p".into(),
            root: "jiyue/中文 库/".into(),
            e2ee_passphrase: None,
        };
        assert!(OpendalStore::from_config(&StoreConfig::WebDav(dav)).is_ok());
        let bad_root = WebDavConfig {
            endpoint: "http://127.0.0.1:9".into(),
            username: String::new(),
            password: String::new(),
            root: "../escape".into(),
            e2ee_passphrase: None,
        };
        assert_eq!(OpendalStore::webdav(&bad_root).unwrap_err(), invalid_path());
    }

    #[test]
    fn memory_put_get_stat_list_delete() {
        let store = memory();
        let written = put_plain(&store, "notes/a.md", b"hello");
        assert_eq!(written.path, "notes/a.md");
        assert_eq!(written.size, 5);
        assert!(!written.is_dir);

        assert_eq!(store.get("notes/a.md", None).unwrap(), b"hello");
        let stat = store.stat("notes/a.md").unwrap().expect("exists");
        assert_eq!(stat.size, 5);

        put_plain(&store, "notes/sub/b.md", b"bb");
        put_plain(&store, "top.md", b"t");
        let mut paths: Vec<String> = store
            .list("")
            .unwrap()
            .into_iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.path)
            .collect();
        paths.sort();
        assert_eq!(paths, vec!["notes/a.md", "notes/sub/b.md", "top.md"]);

        let under_notes: Vec<String> = store
            .list("notes")
            .unwrap()
            .into_iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.path)
            .collect();
        assert_eq!(under_notes.len(), 2);
        assert!(under_notes.iter().all(|p| p.starts_with("notes/")));
        assert!(under_notes.iter().all(|p| !p.starts_with('/')));

        store.delete("notes/a.md").unwrap();
        assert_eq!(store.stat("notes/a.md").unwrap(), None);
        assert_eq!(store.get("notes/a.md", None), Err(StoreError::NotFound));
        // Deleting a missing object is not an error.
        store.delete("notes/a.md").unwrap();
    }

    #[test]
    fn memory_directories_are_flagged() {
        let store = memory();
        put_plain(&store, "dir/inner.md", b"x");
        // Recursive listings report files; directories are only flagged when the backend has them.
        let entries = store.list("").unwrap();
        assert!(
            entries
                .iter()
                .any(|e| e.path == "dir/inner.md" && !e.is_dir)
        );
        assert!(entries.iter().all(|e| !e.path.ends_with('/')));
        assert!(entries.iter().all(|e| e.path != "dir" || e.is_dir));
    }

    #[test]
    fn memory_path_edge_cases_and_unicode() {
        let store = memory();
        let name = "笔记/中文 名 (1)+#%.md";
        put_plain(&store, name, "内容".as_bytes());
        assert_eq!(store.get(name, None).unwrap(), "内容".as_bytes());
        // Backslashes and redundant separators address the same object.
        assert_eq!(
            store.get("笔记\\中文 名 (1)+#%.md", None).unwrap(),
            "内容".as_bytes()
        );
        assert_eq!(
            store.get("笔记//中文 名 (1)+#%.md", None).unwrap(),
            "内容".as_bytes()
        );

        assert_eq!(store.get("../secret", None), Err(invalid_path()));
        assert_eq!(store.stat("/abs.md"), Err(invalid_path()));
        assert_eq!(
            store.put("a/../b", b"x", &PutOptions::default()),
            Err(invalid_path())
        );
        assert_eq!(store.delete("C:\\x"), Err(invalid_path()));
        assert_eq!(store.list("../up"), Err(invalid_path()));
    }

    #[test]
    fn memory_if_none_match_star_refuses_second_create() {
        let store = memory();
        let create = PutOptions {
            if_match: None,
            if_none_match_star: true,
        };
        store.put("lock.md", b"one", &create).unwrap();
        assert_eq!(
            store.put("lock.md", b"two", &create),
            Err(StoreError::PreconditionFailed)
        );
        assert_eq!(store.get("lock.md", None).unwrap(), b"one");
    }

    #[test]
    fn memory_if_match_is_reported_as_unsupported() {
        // The memory service has no etags, so an etag condition cannot be honoured. The store
        // reports that instead of silently overwriting. Real etag semantics are covered by the
        // ignored S3 integration test.
        let store = memory();
        put_plain(&store, "a.md", b"x");
        let conditional = PutOptions {
            if_match: Some("\"etag\"".into()),
            if_none_match_star: false,
        };
        assert!(matches!(
            store.put("a.md", b"y", &conditional),
            Err(StoreError::Other(_))
        ));
        assert_eq!(store.get("a.md", None).unwrap(), b"x");
    }

    #[test]
    fn memory_has_no_versions() {
        let store = memory();
        put_plain(&store, "a.md", b"1");
        put_plain(&store, "a.md", b"2");
        assert!(!store.supports_versions());
        assert_eq!(store.list_versions("a.md").unwrap(), Vec::new());
        // Asking for a version the backend does not know is an error, not silent latest.
        assert!(store.get("a.md", Some("v1")).is_err());
    }

    #[test]
    fn memory_check_connection_reports_and_cleans_up() {
        let store = memory();
        put_plain(&store, "keep.md", b"k");
        let report = store.check_connection();
        assert!(report.reachable);
        assert!(report.can_list);
        assert!(report.can_write);
        assert!(report.can_delete);
        assert!(!report.supports_versions);
        assert!(report.conditional_put_supported, "{}", report.message);
        assert!(report.message.contains("versioning off"));

        let names: Vec<String> = store
            .list("")
            .unwrap()
            .into_iter()
            .map(|e| e.path)
            .collect();
        assert_eq!(
            names,
            vec!["keep.md".to_string()],
            "probe objects must be removed"
        );
    }

    #[test]
    fn probe_delete_keeps_delete_ok_when_version_listing_is_unauthorized() {
        let res = run_probe_delete(
            Ok(()),
            true,
            || Err(StoreError::Unauthorized),
            |_| unreachable!("no versions to delete"),
            || Ok(false),
        );
        let note = res
            .expect("plain delete succeeded so probe delete must not fail")
            .expect("expected missing s3:ListBucketVersions note");
        assert!(note.contains("s3:ListBucketVersions"), "{note}");

        let ver_del = run_probe_delete(
            Ok(()),
            true,
            || {
                Ok(vec![VersionEntry {
                    entry: RemoteEntry {
                        path: ".jiyue-probe-x".into(),
                        size: 0,
                        etag: None,
                        version_id: Some("v1".into()),
                        modified_ms: None,
                        is_dir: false,
                    },
                    is_delete_marker: false,
                    is_latest: false,
                }])
            },
            |_| Err(StoreError::Unauthorized),
            || Ok(false),
        );
        let del_note = ver_del
            .expect("plain delete succeeded")
            .expect("expected missing s3:DeleteObjectVersion note");
        assert!(del_note.contains("s3:DeleteObjectVersion"), "{del_note}");

        let plain_err = run_probe_delete(
            Err(StoreError::Unauthorized),
            true,
            || unreachable!(),
            |_| unreachable!(),
            || unreachable!(),
        );
        assert_eq!(plain_err, Err(StoreError::Unauthorized));
    }

    #[test]
    fn unreachable_endpoint_is_reported_without_panicking() {
        let dav = WebDavConfig {
            endpoint: "http://127.0.0.1:1".into(),
            username: String::new(),
            password: String::new(),
            root: String::new(),
            e2ee_passphrase: None,
        };
        let store = OpendalStore::webdav(&dav).unwrap();
        // Recursive listing used to come back as Ok([]) here (opendal RetryLayer). It must now fail
        // with a network error, and quickly: connection refused is immediate, retries add ~1.4 s.
        let started = std::time::Instant::now();
        let listed = store.list("");
        assert!(
            matches!(listed, Err(StoreError::Network(_))),
            "listing a dead endpoint must return Network, got {listed:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(30));
        let report = store.check_connection();
        assert!(!report.reachable, "{}", report.message);
        assert!(!report.can_write);
        assert!(!report.supports_versions);
        assert!(!report.conditional_put_supported);
        assert!(!report.message.is_empty());
    }

    /// Versioned S3 test scope: a random prefix in the configured bucket. Dropping it removes every
    /// version and delete marker below the prefix, so a failing test does not leave data behind.
    struct S3TestScope {
        store: OpendalStore,
    }

    impl S3TestScope {
        fn open() -> Self {
            let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
            let (Some(endpoint), Some(bucket), Some(key), Some(secret)) = (
                env("JIYUE_TEST_S3_ENDPOINT"),
                env("JIYUE_TEST_S3_BUCKET"),
                env("JIYUE_TEST_S3_KEY"),
                env("JIYUE_TEST_S3_SECRET"),
            ) else {
                panic!("set JIYUE_TEST_S3_ENDPOINT, _BUCKET, _KEY and _SECRET to run this test");
            };
            let region = env("JIYUE_TEST_S3_REGION").unwrap_or_else(|| "us-east-1".into());
            let store = OpendalStore::s3(&S3Config {
                endpoint,
                region,
                bucket,
                access_key_id: key,
                secret_access_key: secret,
                session_token: None,
                root_prefix: format!("jiyue-it-{}/", random_token()),
                force_path_style: true,
                e2ee_passphrase: None,
            })
            .expect("store");
            Self { store }
        }

        /// Every version and delete marker below the scope prefix.
        fn all_versions(&self) -> Result<Vec<VersionEntry>, String> {
            let options = ListOptions {
                recursive: true,
                versions: true,
                deleted: true,
                ..Default::default()
            };
            let entries = self
                .store
                .op
                .list_options("", options)
                .map_err(|e| e.to_string())?;
            Ok(entries
                .iter()
                .filter(|e| !e.metadata().is_dir())
                .map(|e| VersionEntry {
                    entry: entry_from(e.path(), e.metadata()),
                    is_delete_marker: e.metadata().is_deleted(),
                    is_latest: e.metadata().is_current() == Some(true),
                })
                .collect())
        }

        /// Removes everything below the scope prefix; returns how many versions were deleted.
        fn purge(&self) -> Result<usize, String> {
            let versions = self.all_versions()?;
            for version in &versions {
                let Some(id) = version.entry.version_id.clone() else {
                    continue;
                };
                self.store
                    .op
                    .delete_options(
                        &version.entry.path,
                        DeleteOptions {
                            version: Some(id),
                            ..Default::default()
                        },
                    )
                    .map_err(|e| e.to_string())?;
            }
            Ok(versions.len())
        }
    }

    impl Drop for S3TestScope {
        fn drop(&mut self) {
            if let Err(err) = self.purge() {
                eprintln!("S3 test cleanup failed: {err}");
            }
        }
    }

    /// Probe objects from check_connection must leave nothing behind, not even versions.
    #[test]
    #[ignore = "needs JIYUE_TEST_S3_* environment variables (see README.md)"]
    fn s3_check_connection_reports_versions_and_conditional_writes() {
        let scope = S3TestScope::open();
        let report = scope.store.check_connection();
        assert!(
            report.reachable && report.can_list && report.can_write && report.can_delete,
            "{}",
            report.message
        );
        assert!(report.supports_versions, "{}", report.message);
        assert!(report.conditional_put_supported, "{}", report.message);
        let leftovers = scope.all_versions().unwrap();
        assert!(
            leftovers.is_empty(),
            "probe objects left behind: {leftovers:?}"
        );
    }

    /// Three writes give three versions; old versions stay readable; delete adds a marker.
    #[test]
    #[ignore = "needs JIYUE_TEST_S3_* environment variables (see README.md)"]
    fn s3_versions_and_delete_markers() {
        let scope = S3TestScope::open();
        let s = &scope.store;
        let first = put_plain(s, "history.md", b"version one");
        put_plain(s, "history.md", b"version two");
        let third = put_plain(s, "history.md", b"version three");
        let first_id = first.version_id.clone().expect("S3 returns a version id");
        let third_id = third.version_id.clone().expect("S3 returns a version id");
        assert_ne!(first_id, third_id);

        let versions = s.list_versions("history.md").unwrap();
        assert_eq!(versions.len(), 3, "expected 3 versions: {versions:?}");
        assert!(
            versions
                .iter()
                .any(|v| v.version_id.as_deref() == Some(first_id.as_str()))
        );
        assert!(versions.iter().all(|v| v.etag.is_some()));

        assert_eq!(
            s.get("history.md", Some(&first_id)).unwrap(),
            b"version one"
        );
        assert_eq!(s.get("history.md", None).unwrap(), b"version three");
        assert_eq!(
            s.get("history.md", Some(&third_id)).unwrap(),
            b"version three"
        );

        s.delete("history.md").unwrap();
        assert_eq!(s.stat("history.md").unwrap(), None);
        assert_eq!(s.get("history.md", None), Err(StoreError::NotFound));

        let after = s.list_version_details("history.md").unwrap();
        assert_eq!(after.len(), 4, "history must survive delete: {after:?}");
        let markers: Vec<_> = after.iter().filter(|v| v.is_delete_marker).collect();
        assert_eq!(markers.len(), 1);
        assert!(markers[0].is_latest);
        assert!(
            markers[0].entry.etag.is_none(),
            "delete markers carry no etag"
        );
        assert_eq!(
            s.get("history.md", Some(&first_id)).unwrap(),
            b"version one"
        );

        // The deleted key is not in a normal listing, but versions still show the path.
        assert!(s.list("").unwrap().iter().all(|e| e.path != "history.md"));
    }

    /// If-None-Match: * refuses an existing key; If-Match only writes over the current etag.
    #[test]
    #[ignore = "needs JIYUE_TEST_S3_* environment variables (see README.md)"]
    fn s3_conditional_put_semantics() {
        let scope = S3TestScope::open();
        let s = &scope.store;
        let create = PutOptions {
            if_none_match_star: true,
            ..Default::default()
        };
        let first = s.put("lock.md", b"owner-a", &create).unwrap();
        assert_eq!(
            s.put("lock.md", b"owner-b", &create),
            Err(StoreError::PreconditionFailed)
        );

        let wrong = PutOptions {
            if_match: Some("\"00000000000000000000000000000000\"".into()),
            ..Default::default()
        };
        assert_eq!(
            s.put("lock.md", b"x", &wrong),
            Err(StoreError::PreconditionFailed)
        );
        assert_eq!(s.get("lock.md", None).unwrap(), b"owner-a");

        let etag = first.etag.clone().expect("S3 returns an etag");
        let matching = PutOptions {
            if_match: Some(etag.clone()),
            ..Default::default()
        };
        let second = s.put("lock.md", b"owner-a2", &matching).unwrap();
        assert_ne!(second.etag, Some(etag.clone()));
        assert_eq!(s.get("lock.md", None).unwrap(), b"owner-a2");

        // The first etag is now stale.
        assert_eq!(
            s.put("lock.md", b"stale", &matching),
            Err(StoreError::PreconditionFailed)
        );
        assert_eq!(s.get("lock.md", None).unwrap(), b"owner-a2");
    }

    /// Non-ASCII and punctuation keys round-trip, and a recursive list under a prefix returns
    /// only that subtree, with relative paths and no trailing slashes.
    #[test]
    #[ignore = "needs JIYUE_TEST_S3_* environment variables (see README.md)"]
    fn s3_unicode_keys_and_recursive_listing() {
        let scope = S3TestScope::open();
        let s = &scope.store;
        let names = [
            "笔记/中文 名 (1)+#%.md",
            "笔记/子目录/深 层.md",
            "top 文件.md",
        ];
        for name in names {
            put_plain(s, name, name.as_bytes());
        }
        for name in names {
            assert_eq!(s.get(name, None).unwrap(), name.as_bytes(), "{name}");
            assert!(s.stat(name).unwrap().is_some(), "{name}");
        }

        let mut all: Vec<String> = s
            .list("")
            .unwrap()
            .into_iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.path)
            .collect();
        all.sort();
        let mut expected: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        expected.sort();
        assert_eq!(all, expected);
        assert!(all.iter().all(|p| !p.starts_with('/') && !p.ends_with('/')));

        let mut under: Vec<String> = s
            .list("笔记")
            .unwrap()
            .into_iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.path)
            .collect();
        under.sort();
        assert_eq!(
            under,
            vec![
                "笔记/中文 名 (1)+#%.md".to_string(),
                "笔记/子目录/深 层.md".to_string(),
            ],
            "recursive listing under a folder must include nested files"
        );
    }

    /// A 5 MiB object round-trips byte for byte, with the right size from stat and list.
    #[test]
    #[ignore = "needs JIYUE_TEST_S3_* environment variables (see README.md)"]
    fn s3_five_megabyte_object_round_trip() {
        let scope = S3TestScope::open();
        let s = &scope.store;
        let body: Vec<u8> = (0..5 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
        let written = put_plain(s, "big/blob.bin", &body);
        assert_eq!(written.size, body.len() as u64);
        assert_eq!(
            s.stat("big/blob.bin").unwrap().expect("exists").size,
            body.len() as u64
        );
        let listed = s.list("big").unwrap();
        assert!(
            listed
                .iter()
                .any(|e| e.path == "big/blob.bin" && e.size == body.len() as u64)
        );
        let back = s.get("big/blob.bin", None).unwrap();
        assert_eq!(back.len(), body.len());
        assert!(back == body, "object content differs after round trip");
    }

    /// WebDAV against a real server. Not run by default and skipped when the environment is not
    /// set. Real WebDAV is unverified until the user runs it with:
    /// `JIYUE_TEST_DAV_ENDPOINT`, `JIYUE_TEST_DAV_USER`, `JIYUE_TEST_DAV_PASSWORD`.
    /// Uses a random folder; the folder itself is left empty on the server.
    #[test]
    #[ignore = "needs JIYUE_TEST_DAV_* environment variables and a WebDAV server"]
    fn webdav_integration_round_trip_with_unicode_names() {
        let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let Some(endpoint) = env("JIYUE_TEST_DAV_ENDPOINT") else {
            eprintln!(
                "SKIPPED webdav_integration: set JIYUE_TEST_DAV_ENDPOINT (and _USER, _PASSWORD)"
            );
            return;
        };
        let store = OpendalStore::webdav(&WebDavConfig {
            endpoint,
            username: env("JIYUE_TEST_DAV_USER").unwrap_or_default(),
            password: env("JIYUE_TEST_DAV_PASSWORD").unwrap_or_default(),
            root: format!("jiyue-it-{}/", random_token()),
            e2ee_passphrase: None,
        })
        .expect("store");

        let report = store.check_connection();
        assert!(
            report.reachable && report.can_write && report.can_delete,
            "{}",
            report.message
        );
        assert!(!report.supports_versions);

        let name = "笔记 库/中文 名 (1).md";
        put_plain(&store, name, "内容 with spaces".as_bytes());
        assert_eq!(
            store.get(name, None).unwrap(),
            "内容 with spaces".as_bytes()
        );
        assert!(store.stat(name).unwrap().is_some());
        store.delete(name).unwrap();
        assert_eq!(store.stat(name).unwrap(), None);
    }

    #[test]
    fn strip_invalid_content_disposition_removes_non_ascii_only() {
        let mut headers = http::HeaderMap::new();
        headers.insert(http::header::ETAG, "\"abc\"".parse().unwrap());
        headers.insert(
            http::header::CONTENT_DISPOSITION,
            http::HeaderValue::from_bytes(b"attachment; filename=\"\xd6\xd0\xce\xc4.md\"").unwrap(),
        );
        strip_invalid_content_disposition(&mut headers);
        assert!(!headers.contains_key(http::header::CONTENT_DISPOSITION));
        assert_eq!(
            headers.get(http::header::ETAG).unwrap().to_str().unwrap(),
            "\"abc\""
        );

        // Raw UTF-8 CJK bytes are also rejected by HeaderValue::to_str() in opendal.
        headers.insert(
            http::header::CONTENT_DISPOSITION,
            http::HeaderValue::from_bytes("attachment; filename=\"中文.md\"".as_bytes()).unwrap(),
        );
        strip_invalid_content_disposition(&mut headers);
        assert!(!headers.contains_key(http::header::CONTENT_DISPOSITION));

        // Valid ASCII header values stay untouched.
        headers.insert(
            http::header::CONTENT_DISPOSITION,
            http::HeaderValue::from_static("attachment; filename*=UTF-8''%E4%B8%AD%E6%96%87.md"),
        );
        strip_invalid_content_disposition(&mut headers);
        assert!(headers.contains_key(http::header::CONTENT_DISPOSITION));
    }

    #[test]
    fn webdav_read_ignores_non_utf8_content_disposition_header() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().unwrap();
        let body = b"# Android Fragment";

        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut req_buf = [0u8; 4096];
                let n = stream.read(&mut req_buf).unwrap_or(0);
                if n == 0 {
                    continue;
                }
                let mut resp = Vec::new();
                resp.extend_from_slice(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: text/markdown; charset=utf-8\r\nETag: \"v1\"\r\nContent-Disposition: attachment; filename=\"",
                        body.len()
                    )
                    .as_bytes(),
                );
                // Non-UTF-8 GBK bytes ("中文.md") reproducing issue #5.
                resp.extend_from_slice(b"\xd6\xd0\xce\xc4.md\"\r\nConnection: close\r\n\r\n");
                resp.extend_from_slice(body);
                let _ = stream.write_all(&resp);
                let _ = stream.flush();
                break;
            }
        });

        let store = OpendalStore::webdav(&WebDavConfig {
            endpoint: format!("http://{addr}/dav/"),
            username: String::new(),
            password: String::new(),
            root: String::new(),
            e2ee_passphrase: None,
        })
        .expect("webdav store");

        let data = store
            .get("Android/Android Fragment生命周期解析.md", None)
            .expect("read must ignore invalid content-disposition");
        assert_eq!(data, body);
        let _ = server.join();
    }

    #[test]
    fn target_id_normalizes_and_redacts_secrets() {
        let s3_a = StoreConfig::S3(S3Config {
            endpoint: "HTTPS://R2.EXAMPLE.COM/".into(),
            region: "auto".into(),
            bucket: "notes".into(),
            access_key_id: "SECRET_AK".into(),
            secret_access_key: "SECRET_SK".into(),
            session_token: Some("SECRET_TOK".into()),
            root_prefix: "/vault/a/".into(),
            force_path_style: true,
            e2ee_passphrase: Some("SUPER_SECRET_PASS".into()),
        });
        let s3_b = StoreConfig::S3(S3Config {
            endpoint: "https://r2.example.com".into(),
            region: "auto".into(),
            bucket: "notes".into(),
            access_key_id: "OTHER_AK".into(),
            secret_access_key: "OTHER_SK".into(),
            session_token: None,
            root_prefix: "vault/a".into(),
            force_path_style: true,
            e2ee_passphrase: Some("OTHER_PASS".into()),
        });
        let id_a = s3_a.target_id("");
        let id_b = s3_b.target_id("");
        assert_eq!(id_a, id_b);
        assert!(!id_a.contains("SECRET_AK"));
        assert!(!id_a.contains("SECRET_SK"));
        assert!(!id_a.contains("SECRET_TOK"));
        assert!(!id_a.contains("SUPER_SECRET_PASS"));

        let s3_plain = StoreConfig::S3(S3Config {
            e2ee_passphrase: None,
            ..match s3_a.clone() {
                StoreConfig::S3(c) => c,
                StoreConfig::WebDav(_) => unreachable!(),
            }
        });
        assert_ne!(id_a, s3_plain.target_id(""));

        let s3_other_prefix = StoreConfig::S3(S3Config {
            root_prefix: "vault/b".into(),
            ..match s3_a {
                StoreConfig::S3(c) => c,
                StoreConfig::WebDav(_) => unreachable!(),
            }
        });
        assert_ne!(id_a, s3_other_prefix.target_id(""));

        let dav_a = StoreConfig::WebDav(WebDavConfig {
            endpoint: "https://dav.example.com/dav/".into(),
            username: "alice".into(),
            password: "SECRET_PASSWORD".into(),
            root: "/jiyue/a/".into(),
            e2ee_passphrase: None,
        });
        let dav_b = StoreConfig::WebDav(WebDavConfig {
            endpoint: "https://dav.example.com/dav".into(),
            username: "alice".into(),
            password: "SECRET_PASSWORD".into(),
            root: "jiyue/b".into(),
            e2ee_passphrase: None,
        });
        assert_ne!(dav_a.target_id(""), dav_b.target_id(""));
        assert!(!dav_a.target_id("").contains("SECRET_PASSWORD"));
        assert_ne!(dav_a.target_id(""), s3_plain.target_id(""));
    }

    #[test]
    fn webdav_concurrent_uploads_serialize_and_dedupe_mkcol() {
        use std::collections::HashMap;
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock webdav");
        let addr = listener.local_addr().expect("addr");

        let dirs: Arc<Mutex<std::collections::HashSet<String>>> = Default::default();
        let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Default::default();
        let mkcol_inflight = Arc::new(AtomicUsize::new(0));
        let mkcol_counts: Arc<Mutex<HashMap<String, usize>>> = Default::default();
        let lock_conflicts = Arc::new(AtomicUsize::new(0));

        let d_srv = Arc::clone(&dirs);
        let f_srv = Arc::clone(&files);
        let inflight_srv = Arc::clone(&mkcol_inflight);
        let counts_srv = Arc::clone(&mkcol_counts);
        let conflicts_srv = Arc::clone(&lock_conflicts);

        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let done_srv = Arc::clone(&done);
        let server = std::thread::spawn(move || {
            listener.set_nonblocking(true).ok();
            let mut workers = Vec::new();
            while !done_srv.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_nonblocking(false).ok();
                        let d = Arc::clone(&d_srv);
                        let f = Arc::clone(&f_srv);
                        let inf = Arc::clone(&inflight_srv);
                        let cnt = Arc::clone(&counts_srv);
                        let cnf = Arc::clone(&conflicts_srv);
                        workers.push(std::thread::spawn(move || {
                            let mut buf = Vec::new();
                            let mut chunk = [0u8; 4096];
                            let header_end = loop {
                                let n = match stream.read(&mut chunk) {
                                    Ok(0) | Err(_) => return,
                                    Ok(n) => n,
                                };
                                buf.extend_from_slice(&chunk[..n]);
                                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                    break pos;
                                }
                            };
                            let headers = String::from_utf8_lossy(&buf[..header_end]).to_string();
                            let first = headers.lines().next().unwrap_or("");
                            let mut parts = first.split_whitespace();
                            let method = parts.next().unwrap_or("");
                            let path = parts.next().unwrap_or("/").to_string();
                            let clen: usize = headers
                                .lines()
                                .find_map(|l| {
                                    let (k, v) = l.split_once(':')?;
                                    k.trim()
                                        .eq_ignore_ascii_case("content-length")
                                        .then(|| v.trim().parse().ok())
                                        .flatten()
                                })
                                .unwrap_or(0);
                            let mut body = buf[header_end + 4..].to_vec();
                            while body.len() < clen {
                                let n = match stream.read(&mut chunk) {
                                    Ok(0) | Err(_) => break,
                                    Ok(n) => n,
                                };
                                body.extend_from_slice(&chunk[..n]);
                            }
                            body.truncate(clen);

                            let resp = match method {
                                "PROPFIND" => {
                                    let norm = path.replace("//", "/");
                                    if d.lock().unwrap().contains(&norm) {
                                        let body = format!(
                                            "<?xml version=\"1.0\" encoding=\"utf-8\"?><D:multistatus xmlns:D=\"DAV:\"><D:response><D:href>{norm}</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype><D:getlastmodified>Wed, 30 Dec 2026 15:00:00 GMT</D:getlastmodified><D:getcontentlength>0</D:getcontentlength></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>"
                                        );
                                        format!(
                                            "HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                            body.len()
                                        )
                                    } else {
                                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                                    }
                                }
                                "MKCOL" => {
                                    let norm = path.replace("//", "/");
                                    let prev = inf.fetch_add(1, Ordering::SeqCst);
                                    std::thread::sleep(std::time::Duration::from_millis(20));
                                    let status = if prev > 0 {
                                        cnf.fetch_add(1, Ordering::SeqCst);
                                        "423 Locked"
                                    } else {
                                        *cnt.lock().unwrap().entry(norm.clone()).or_default() += 1;
                                        d.lock().unwrap().insert(norm);
                                        "201 Created"
                                    };
                                    inf.fetch_sub(1, Ordering::SeqCst);
                                    format!(
                                        "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                                    )
                                }
                                "PUT" => {
                                    let norm = path.replace("//", "/");
                                    let parent = norm
                                        .rsplit_once('/')
                                        .map(|(p, _)| format!("{p}/"))
                                        .unwrap_or_else(|| "/".into());
                                    if parent != "/dav/" && !d.lock().unwrap().contains(&parent) {
                                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                                    } else {
                                        f.lock().unwrap().insert(norm, body);
                                        "HTTP/1.1 201 Created\r\nETag: \"e1\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                                    }
                                }
                                "HEAD" => {
                                    let norm = path.replace("//", "/");
                                    if f.lock().unwrap().contains_key(&norm) {
                                        "HTTP/1.1 200 OK\r\nETag: \"e1\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                                    } else {
                                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                                    }
                                }
                                _ => "HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
                            };
                            let _ = stream.write_all(resp.as_bytes());
                            let _ = stream.flush();
                        }));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
            for w in workers {
                let _ = w.join();
            }
        });

        let store = OpendalStore::webdav(&WebDavConfig {
            endpoint: format!("http://{addr}/dav/"),
            username: String::new(),
            password: String::new(),
            root: "vault/".into(),
            e2ee_passphrase: None,
        })
        .expect("webdav store");

        std::thread::scope(|s| {
            let handles: Vec<_> = (0..6)
                .map(|i| {
                    let store = &store;
                    s.spawn(move || {
                        store
                            .put(&format!("f{i}.md"), b"hello", &PutOptions::default())
                            .expect("concurrent put must succeed")
                    })
                })
                .collect();
            for h in handles {
                h.join().expect("thread join");
            }
        });

        done.store(true, Ordering::SeqCst);
        let _ = server.join();
        assert_eq!(lock_conflicts.load(Ordering::SeqCst), 0);
        assert_eq!(
            mkcol_counts.lock().unwrap().get("/dav/vault/").copied(),
            Some(1)
        );
        assert_eq!(files.lock().unwrap().len(), 6);
    }
}
