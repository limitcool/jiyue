//! Data models for Miniflux REST API v1.

use serde::{Deserialize, Serialize};

/// Authenticated user info returned by `GET /v1/me`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MeResponse {
    pub id: i64,
    pub username: String,
}

/// Subscription category returned by `GET /v1/categories`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Category {
    pub id: i64,
    pub title: String,
}

/// Subscribed feed returned by `GET /v1/feeds` or nested inside an [`Entry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Feed {
    pub id: i64,
    pub title: String,
    pub site_url: String,
    pub feed_url: String,
    pub category: Option<Category>,
}

/// Entry read status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryStatus {
    Unread,
    Read,
    Removed,
}

impl EntryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unread => "unread",
            Self::Read => "read",
            Self::Removed => "removed",
        }
    }
}

/// A single article/entry returned by `GET /v1/entries`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Entry {
    pub id: i64,
    pub feed_id: i64,
    pub title: String,
    pub url: String,
    pub author: String,
    pub content: String,
    pub published_at: String,
    pub status: String,
    pub starred: bool,
    pub reading_time: u32,
    pub tags: Vec<String>,
    pub feed: Option<Feed>,
}

impl Entry {
    /// Returns true if the entry is currently unread.
    pub fn is_unread(&self) -> bool {
        self.status.eq_ignore_ascii_case("unread")
    }

    /// Returns the feed display title, or empty string if absent.
    pub fn feed_title(&self) -> &str {
        self.feed.as_ref().map(|f| f.title.as_str()).unwrap_or("")
    }

    /// Returns the category display title, or empty string if absent.
    pub fn category_title(&self) -> &str {
        self.feed
            .as_ref()
            .and_then(|f| f.category.as_ref())
            .map(|c| c.title.as_str())
            .unwrap_or("")
    }
}

/// Paginated response wrapper returned by `GET /v1/entries`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EntriesResponse {
    pub total: usize,
    pub entries: Vec<Entry>,
}

/// Response returned by `GET /v1/entries/{id}/fetch-content`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FetchContentResponse {
    pub content: String,
}

/// Query filter for `GET /v1/entries`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryFilter {
    pub status: Option<String>,
    pub starred: Option<bool>,
    pub category_id: Option<i64>,
    pub feed_id: Option<i64>,
    pub search: Option<String>,
    pub limit: usize,
    pub offset: usize,
}

impl Default for EntryFilter {
    fn default() -> Self {
        Self {
            status: Some("unread".to_string()),
            starred: None,
            category_id: None,
            feed_id: None,
            search: None,
            limit: 50,
            offset: 0,
        }
    }
}
