//! Configuration definitions for Miniflux integration.

use serde::{Deserialize, Serialize};

/// Default vault-relative folder for clipped RSS articles.
pub const DEFAULT_CLIP_FOLDER: &str = "Inbox/RSS";

fn default_true() -> bool {
    true
}

/// Miniflux integration configuration stored in vault's `.jiyue/config.toml` under `[miniflux]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MinifluxConfig {
    /// Whether Miniflux integration is enabled (off by default).
    pub enabled: bool,
    /// The base URL of the Miniflux instance (e.g. `https://rss.example.com`).
    pub base_url: String,
    /// Vault-relative folder where clipped Markdown notes are written.
    pub clip_folder: String,
    /// Download remote images into the vault attachment folder when clipping.
    #[serde(default = "default_true")]
    pub clip_download_images: bool,
    /// Automatically mark an entry as read after clipping it to a note.
    pub mark_read_on_clip: bool,
    /// Automatically open the newly clipped note in the editor.
    pub open_after_clip: bool,
    /// Background auto-refresh interval in seconds (0 = manual refresh only).
    pub auto_refresh_secs: u64,
}

impl Default for MinifluxConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: String::new(),
            clip_folder: DEFAULT_CLIP_FOLDER.to_string(),
            clip_download_images: true,
            mark_read_on_clip: true,
            open_after_clip: false,
            auto_refresh_secs: 300,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_disabled() {
        let cfg = MinifluxConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.base_url.is_empty());
        assert_eq!(cfg.clip_folder, "Inbox/RSS");
        assert!(cfg.clip_download_images);
        assert!(cfg.mark_read_on_clip);
        assert!(!cfg.open_after_clip);
        assert_eq!(cfg.auto_refresh_secs, 300);
    }

    #[test]
    fn partial_toml_fills_defaults() {
        let cfg: MinifluxConfig = toml::from_str("enabled = true\n").expect("parse");
        assert!(cfg.enabled);
        assert_eq!(cfg.clip_folder, "Inbox/RSS");
        assert!(cfg.clip_download_images);
        assert_eq!(cfg.auto_refresh_secs, 300);
    }
}
