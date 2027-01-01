//! Non-secret security & app-lock preferences stored in user config dir (`security.toml`).
//!
//! Secrets (Argon2id verifiers) live exclusively in `credentials.toml` under `[lock]`.
//! Optional high-convenience local secrets (default block passphrase, exact picture-click
//! coordinates, normalized tap-rhythm ratios) live exclusively in the OS keychain/credential store.
//! Nothing here is ever written inside a vault's `.jiyue/` directory.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use jiyue_core::config::user_file;
use jiyue_core::fsops;

pub const SECURITY_FILE: &str = "security.toml";

/// Primary unlock method shown first on the lock screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LockMethod {
    #[default]
    Password,
    Pin,
    Pattern,
    Picture,
    Arrows,
    Rhythm,
    Qr,
}

impl LockMethod {
    pub const ALL: [LockMethod; 7] = [
        LockMethod::Pin,
        LockMethod::Password,
        LockMethod::Pattern,
        LockMethod::Picture,
        LockMethod::Arrows,
        LockMethod::Rhythm,
        LockMethod::Qr,
    ];

    pub fn icon_name(self) -> &'static str {
        match self {
            LockMethod::Password => "keyboard",
            LockMethod::Pin => "hash",
            LockMethod::Pattern => "table",
            LockMethod::Picture => "photo",
            LockMethod::Arrows => "arrows-sort",
            LockMethod::Rhythm => "bolt",
            LockMethod::Qr => "qrcode",
        }
    }

    pub fn label(self) -> String {
        let key = match self {
            LockMethod::Password => "sec-method-password",
            LockMethod::Pin => "sec-method-pin",
            LockMethod::Pattern => "sec-method-pattern",
            LockMethod::Picture => "sec-method-picture",
            LockMethod::Arrows => "sec-method-arrows",
            LockMethod::Rhythm => "sec-method-rhythm",
            LockMethod::Qr => "sec-method-qr",
        };
        crate::t!(key)
    }
}

/// Visual style of the full-screen privacy cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CoverStyle {
    /// Clean translucent card over opaque backdrop.
    #[default]
    Card,
    /// Boss-key minimal big-clock privacy screen (hides all app chrome).
    Clock,
}

/// User-level security and lock-screen preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    /// Master switch for the Evernote-style app lock screen.
    pub lock_enabled: bool,
    /// Default unlock tab shown first when locked.
    pub primary_method: LockMethod,
    /// Numeric PIN length (4 or 6) for auto-submit without pressing Enter.
    pub pin_length: usize,
    /// True when the stored `primary_hash` is a numeric PIN; false when it is a general password.
    pub primary_is_pin: bool,
    /// Lock immediately when Jiyue starts.
    pub lock_on_startup: bool,
    /// Idle timeout in minutes (`0` = disabled).
    pub idle_timeout_mins: u32,
    /// Blur/background timeout in seconds after window loses focus (`0` = disabled).
    pub blur_timeout_secs: u32,
    /// Auto-lock when a wall-clock jump suggests the OS woke from sleep/lock.
    pub lock_on_sleep: bool,
    /// Privacy cover appearance (standard card vs. minimal boss-key clock).
    pub cover_style: CoverStyle,
    /// Allow platform biometric shortcut (Windows Hello / macOS Touch ID) when available.
    pub allow_biometric: bool,
    /// Allow one-time LAN QR code confirmation unlock on the lock screen.
    pub allow_remote_qr: bool,
    /// Filename (inside user config dir) of the copied Picture Click image.
    pub picture_file: String,
    /// Minutes to keep unlocked content-block keys in zeroized RAM (`0` = never cache).
    pub enc_cache_mins: u32,
    /// Store the user's default content-block passphrase in OS keychain (requires opt-in).
    pub enc_use_keychain: bool,
    /// Require OS biometric verification before reading the keychain-stored block passphrase.
    pub enc_keychain_require_biometric: bool,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            lock_enabled: false,
            primary_method: LockMethod::Pin,
            pin_length: 4,
            primary_is_pin: true,
            lock_on_startup: false,
            idle_timeout_mins: 0,
            blur_timeout_secs: 0,
            lock_on_sleep: true,
            cover_style: CoverStyle::Card,
            allow_biometric: true,
            allow_remote_qr: true,
            picture_file: String::new(),
            enc_cache_mins: 15,
            enc_use_keychain: false,
            enc_keychain_require_biometric: true,
        }
    }
}

pub fn config_path() -> PathBuf {
    user_file(SECURITY_FILE)
}

pub fn picture_path(filename: &str) -> Option<PathBuf> {
    if filename.trim().is_empty() || filename.contains(['/', '\\']) || filename.contains("..") {
        return None;
    }
    Some(user_file(filename))
}

pub fn load() -> SecurityConfig {
    load_from(&config_path())
}

pub fn load_from(path: &Path) -> SecurityConfig {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return SecurityConfig::default();
    };
    let mut cfg: SecurityConfig = toml::from_str(&raw).unwrap_or_default();
    if cfg.pin_length != 6 {
        cfg.pin_length = 4;
    }
    cfg
}

pub fn save(cfg: &SecurityConfig) -> Result<(), String> {
    save_to(&config_path(), cfg)
}

pub fn save_to(path: &Path, cfg: &SecurityConfig) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create security dir failed: {e}"))?;
    }
    let body = toml::to_string_pretty(cfg)
        .map_err(|e| format!("serialize security config failed: {e}"))?;
    fsops::write_atomic(path, body.as_bytes())
        .map_err(|e| format!("write security config failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_config_roundtrips_and_sanitizes_pin_len() {
        let dir = std::env::temp_dir().join(format!("jiyue-sec-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(SECURITY_FILE);
        let cfg = SecurityConfig {
            lock_enabled: true,
            primary_method: LockMethod::Picture,
            pin_length: 6,
            idle_timeout_mins: 5,
            blur_timeout_secs: 30,
            cover_style: CoverStyle::Clock,
            picture_file: "lock_picture.png".into(),
            enc_cache_mins: 30,
            ..SecurityConfig::default()
        };
        save_to(&path, &cfg).expect("save");
        assert_eq!(load_from(&path), cfg);
        assert!(picture_path("../secret.png").is_none());
        assert!(picture_path("lock_picture.png").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
