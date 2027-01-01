//! HTTP client for Miniflux REST API v1.

use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};
use serde::Serialize;
use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;

use crate::model::{
    Category, EntriesResponse, EntryFilter, Feed, FetchContentResponse, MeResponse,
};

static RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();

fn runtime() -> Result<&'static tokio::runtime::Runtime, MinifluxError> {
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("jiyue-miniflux")
                .enable_all()
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| MinifluxError::InvalidUrl(format!("Failed to start Miniflux runtime: {e}")))
}

/// Error type for Miniflux API operations.
#[derive(Debug)]
pub enum MinifluxError {
    Http(reqwest::Error),
    InvalidUrl(String),
    Api { status: u16, message: String },
    Serde(serde_json::Error),
}

impl fmt::Display for MinifluxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(e) => write!(f, "HTTP request error: {e}"),
            Self::InvalidUrl(s) => write!(f, "Invalid base URL: {s}"),
            Self::Api { status, message } => {
                if message.trim().is_empty() {
                    write!(f, "API error (status {status})")
                } else {
                    write!(f, "API error (status {status}): {message}")
                }
            }
            Self::Serde(e) => write!(f, "Serialization error: {e}"),
        }
    }
}

impl std::error::Error for MinifluxError {}

impl From<reqwest::Error> for MinifluxError {
    fn from(e: reqwest::Error) -> Self {
        Self::Http(e)
    }
}

impl From<serde_json::Error> for MinifluxError {
    fn from(e: serde_json::Error) -> Self {
        Self::Serde(e)
    }
}

#[derive(Debug, Serialize)]
struct UpdateEntriesStatusRequest<'a> {
    entry_ids: &'a [i64],
    status: &'a str,
}

/// Normalizes a Miniflux base URL (adds `https://` if missing, strips trailing `/` and `/v1`).
pub fn normalize_base_url(raw: &str) -> Result<String, MinifluxError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if matches!(trimmed, "" | "http:" | "https:") {
        return Err(MinifluxError::InvalidUrl("empty base URL".to_string()));
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let no_v1 = with_scheme
        .trim_end_matches('/')
        .strip_suffix("/v1")
        .unwrap_or(&with_scheme)
        .trim_end_matches('/')
        .to_string();
    let rest = no_v1
        .strip_prefix("https://")
        .or_else(|| no_v1.strip_prefix("http://"))
        .unwrap_or(&no_v1);
    if rest.trim().is_empty() {
        return Err(MinifluxError::InvalidUrl("missing host".to_string()));
    }
    Ok(no_v1)
}

/// RFC 3986 percent-encoding for query parameter values.
fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = b >> 4;
            let lo = b & 0x0f;
            out.push(
                char::from_digit(hi as u32, 16)
                    .unwrap_or('0')
                    .to_ascii_uppercase(),
            );
            out.push(
                char::from_digit(lo as u32, 16)
                    .unwrap_or('0')
                    .to_ascii_uppercase(),
            );
        }
    }
    out
}

/// Lightweight client for the Miniflux v1 REST API.
#[derive(Clone)]
pub struct MinifluxClient {
    base_url: String,
    client: reqwest::Client,
}

impl fmt::Debug for MinifluxClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MinifluxClient")
            .field("base_url", &self.base_url)
            .finish()
    }
}

impl MinifluxClient {
    /// Constructs a new client with `base_url` and `api_key` (sent as `X-Auth-Token`).
    pub fn new(base_url: impl AsRef<str>, api_key: Option<&str>) -> Result<Self, MinifluxError> {
        let base = normalize_base_url(base_url.as_ref())?;
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(key) = api_key {
            let key = key.trim();
            if !key.is_empty() {
                let hv = HeaderValue::from_str(key).map_err(|_| {
                    MinifluxError::InvalidUrl("invalid characters in API token".to_string())
                })?;
                headers.insert("X-Auth-Token", hv);
            }
        }
        let client = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self {
            base_url: base,
            client,
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn entries_query_url(&self, filter: &EntryFilter) -> String {
        let mut params = vec![
            "order=published_at".to_string(),
            "direction=desc".to_string(),
            format!("limit={}", filter.limit.max(1)),
            format!("offset={}", filter.offset),
        ];
        if let Some(status) = filter
            .status
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            params.push(format!("status={}", percent_encode(status)));
        }
        if let Some(starred) = filter.starred {
            params.push(format!("starred={starred}"));
        }
        if let Some(cat_id) = filter.category_id {
            params.push(format!("category_id={cat_id}"));
        }
        if let Some(feed_id) = filter.feed_id {
            params.push(format!("feed_id={feed_id}"));
        }
        if let Some(search) = filter
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            params.push(format!("search={}", percent_encode(search)));
        }
        format!("{}/v1/entries?{}", self.base_url, params.join("&"))
    }

    async fn ensure_ok(res: reqwest::Response) -> Result<reqwest::Response, MinifluxError> {
        let status = res.status();
        if status.is_success() {
            Ok(res)
        } else {
            let text = res.text().await.unwrap_or_default();
            let message = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .and_then(|v| {
                    v.get("error_message")
                        .and_then(|m| m.as_str())
                        .map(str::to_string)
                })
                .unwrap_or(text);
            Err(MinifluxError::Api {
                status: status.as_u16(),
                message,
            })
        }
    }

    /// `GET /v1/me`
    pub async fn me(&self) -> Result<MeResponse, MinifluxError> {
        let url = format!("{}/v1/me", self.base_url);
        let res = Self::ensure_ok(self.client.get(&url).send().await?).await?;
        Ok(res.json().await?)
    }

    /// `GET /v1/categories`
    pub async fn list_categories(&self) -> Result<Vec<Category>, MinifluxError> {
        let url = format!("{}/v1/categories", self.base_url);
        let res = Self::ensure_ok(self.client.get(&url).send().await?).await?;
        Ok(res.json().await?)
    }

    /// `GET /v1/feeds`
    pub async fn list_feeds(&self) -> Result<Vec<Feed>, MinifluxError> {
        let url = format!("{}/v1/feeds", self.base_url);
        let res = Self::ensure_ok(self.client.get(&url).send().await?).await?;
        Ok(res.json().await?)
    }

    /// `GET /v1/entries`
    pub async fn list_entries(
        &self,
        filter: &EntryFilter,
    ) -> Result<EntriesResponse, MinifluxError> {
        let url = self.entries_query_url(filter);
        let res = Self::ensure_ok(self.client.get(&url).send().await?).await?;
        Ok(res.json().await?)
    }

    /// `PUT /v1/entries`
    pub async fn set_entries_status(
        &self,
        entry_ids: &[i64],
        status: &str,
    ) -> Result<(), MinifluxError> {
        if entry_ids.is_empty() {
            return Ok(());
        }
        let url = format!("{}/v1/entries", self.base_url);
        let body = UpdateEntriesStatusRequest { entry_ids, status };
        Self::ensure_ok(self.client.put(&url).json(&body).send().await?).await?;
        Ok(())
    }

    /// `PUT /v1/entries/{id}/bookmark`
    pub async fn toggle_bookmark(&self, entry_id: i64) -> Result<(), MinifluxError> {
        let url = format!("{}/v1/entries/{entry_id}/bookmark", self.base_url);
        Self::ensure_ok(self.client.put(&url).send().await?).await?;
        Ok(())
    }

    /// `GET /v1/entries/{id}/fetch-content`
    pub async fn fetch_entry_content(&self, entry_id: i64) -> Result<String, MinifluxError> {
        let url = format!("{}/v1/entries/{entry_id}/fetch-content", self.base_url);
        let res = Self::ensure_ok(self.client.get(&url).send().await?).await?;
        let resp: FetchContentResponse = res.json().await?;
        Ok(resp.content)
    }

    /// `PUT /v1/feeds/refresh`
    pub async fn refresh_all_feeds(&self) -> Result<(), MinifluxError> {
        let url = format!("{}/v1/feeds/refresh", self.base_url);
        Self::ensure_ok(self.client.put(&url).send().await?).await?;
        Ok(())
    }

    /// `PUT /v1/feeds/{id}/mark-all-as-read`
    pub async fn mark_feed_entries_read(&self, feed_id: i64) -> Result<(), MinifluxError> {
        let url = format!("{}/v1/feeds/{feed_id}/mark-all-as-read", self.base_url);
        Self::ensure_ok(self.client.put(&url).send().await?).await?;
        Ok(())
    }

    /// `PUT /v1/categories/{id}/mark-all-as-read`
    pub async fn mark_category_entries_read(&self, category_id: i64) -> Result<(), MinifluxError> {
        let url = format!(
            "{}/v1/categories/{category_id}/mark-all-as-read",
            self.base_url
        );
        Self::ensure_ok(self.client.put(&url).send().await?).await?;
        Ok(())
    }

    /// `PUT /v1/users/{id}/mark-all-as-read`
    pub async fn mark_user_entries_read(&self, user_id: i64) -> Result<(), MinifluxError> {
        let url = format!("{}/v1/users/{user_id}/mark-all-as-read", self.base_url);
        Self::ensure_ok(self.client.put(&url).send().await?).await?;
        Ok(())
    }

    // --- Blocking wrappers running on the shared Tokio runtime ---

    pub fn me_blocking(&self) -> Result<MeResponse, MinifluxError> {
        runtime()?.block_on(self.me())
    }

    pub fn list_categories_blocking(&self) -> Result<Vec<Category>, MinifluxError> {
        runtime()?.block_on(self.list_categories())
    }

    pub fn list_feeds_blocking(&self) -> Result<Vec<Feed>, MinifluxError> {
        runtime()?.block_on(self.list_feeds())
    }

    pub fn list_entries_blocking(
        &self,
        filter: &EntryFilter,
    ) -> Result<EntriesResponse, MinifluxError> {
        runtime()?.block_on(self.list_entries(filter))
    }

    pub fn set_entries_status_blocking(
        &self,
        entry_ids: &[i64],
        status: &str,
    ) -> Result<(), MinifluxError> {
        runtime()?.block_on(self.set_entries_status(entry_ids, status))
    }

    pub fn toggle_bookmark_blocking(&self, entry_id: i64) -> Result<(), MinifluxError> {
        runtime()?.block_on(self.toggle_bookmark(entry_id))
    }

    pub fn fetch_entry_content_blocking(&self, entry_id: i64) -> Result<String, MinifluxError> {
        runtime()?.block_on(self.fetch_entry_content(entry_id))
    }

    pub fn refresh_all_feeds_blocking(&self) -> Result<(), MinifluxError> {
        runtime()?.block_on(self.refresh_all_feeds())
    }

    pub fn mark_feed_entries_read_blocking(&self, feed_id: i64) -> Result<(), MinifluxError> {
        runtime()?.block_on(self.mark_feed_entries_read(feed_id))
    }

    pub fn mark_category_entries_read_blocking(
        &self,
        category_id: i64,
    ) -> Result<(), MinifluxError> {
        runtime()?.block_on(self.mark_category_entries_read(category_id))
    }

    pub fn mark_user_entries_read_blocking(&self, user_id: i64) -> Result<(), MinifluxError> {
        runtime()?.block_on(self.mark_user_entries_read(user_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    #[derive(Debug, Clone)]
    struct RecordedRequest {
        method: String,
        target: String,
        token: Option<String>,
        body: String,
    }

    fn spawn_mock(
        responses: Vec<(u16, &'static str, String)>,
    ) -> (
        String,
        Arc<Mutex<Vec<RecordedRequest>>>,
        thread::JoinHandle<()>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock");
        let addr = listener.local_addr().expect("local_addr");
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let rec_clone = Arc::clone(&recorded);

        let handle = thread::spawn(move || {
            for (status, reason, resp_body) in responses {
                let (mut stream, _) = listener.accept().expect("accept");
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .expect("timeout");
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let header_end;
                loop {
                    let n = stream.read(&mut tmp).expect("read");
                    if n == 0 {
                        header_end = buf.len();
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = pos + 4;
                        break;
                    }
                }
                let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
                let mut lines = head.split("\r\n");
                let first = lines.next().unwrap_or("");
                let mut parts = first.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let target = parts.next().unwrap_or("").to_string();

                let mut token = None;
                let mut content_len = 0usize;
                for line in lines {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.eq_ignore_ascii_case("x-auth-token") {
                            token = Some(v.trim().to_string());
                        } else if k.eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
                while buf.len() - header_end < content_len {
                    let n = stream.read(&mut tmp).expect("read body");
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                }
                let body = String::from_utf8_lossy(
                    &buf[header_end..header_end + content_len.min(buf.len() - header_end)],
                )
                .to_string();

                rec_clone.lock().unwrap().push(RecordedRequest {
                    method,
                    target,
                    token,
                    body,
                });

                let reply = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_body.len(),
                    resp_body
                );
                stream.write_all(reply.as_bytes()).expect("write");
                stream.flush().expect("flush");
            }
        });

        (format!("http://{addr}"), recorded, handle)
    }

    #[test]
    fn normalize_base_url_handles_variants() {
        assert_eq!(
            normalize_base_url("rss.example.com").unwrap(),
            "https://rss.example.com"
        );
        assert_eq!(
            normalize_base_url("https://rss.example.com/").unwrap(),
            "https://rss.example.com"
        );
        assert_eq!(
            normalize_base_url("https://rss.example.com/v1/").unwrap(),
            "https://rss.example.com"
        );
        assert_eq!(
            normalize_base_url("http://127.0.0.1:8080/miniflux/v1").unwrap(),
            "http://127.0.0.1:8080/miniflux"
        );
        assert!(normalize_base_url("   ").is_err());
        assert!(normalize_base_url("https://").is_err());
    }

    #[test]
    fn mock_http_covers_all_endpoints_and_headers() {
        let (url, recorded, handle) = spawn_mock(vec![
            (200, "OK", r#"{"id":1,"username":"alice"}"#.to_string()),
            (200, "OK", r#"[{"id":10,"title":"Tech"}]"#.to_string()),
            (
                200,
                "OK",
                r#"[{"id":20,"title":"Rust Blog","site_url":"https://blog.rust-lang.org","feed_url":"https://blog.rust-lang.org/feed.xml","category":{"id":10,"title":"Tech"}}]"#.to_string(),
            ),
            (
                200,
                "OK",
                r#"{"total":1,"entries":[{"id":99,"feed_id":20,"title":"Hello Rust","url":"https://blog.rust-lang.org/hello","author":"Team","content":"<p>Hi</p>","published_at":"2026-12-20T08:00:00Z","status":"unread","starred":false,"reading_time":2}]}"#.to_string(),
            ),
            (204, "No Content", String::new()),
            (204, "No Content", String::new()),
            (200, "OK", r#"{"content":"<article><p>Full text</p></article>"}"#.to_string()),
            (204, "No Content", String::new()),
        ]);

        // Pass `/v1` suffix to verify client strips it cleanly.
        let client = MinifluxClient::new(format!("{url}/v1"), Some("secret-token-123")).unwrap();

        let me = client.me_blocking().unwrap();
        assert_eq!(me.username, "alice");

        let cats = client.list_categories_blocking().unwrap();
        assert_eq!(cats.len(), 1);
        assert_eq!(cats[0].title, "Tech");

        let feeds = client.list_feeds_blocking().unwrap();
        assert_eq!(feeds[0].id, 20);

        let filter = EntryFilter {
            status: Some("unread".into()),
            starred: Some(true),
            category_id: Some(10),
            feed_id: Some(20),
            search: Some("rust lang".into()),
            limit: 25,
            offset: 5,
        };
        let entries = client.list_entries_blocking(&filter).unwrap();
        assert_eq!(entries.total, 1);
        assert_eq!(entries.entries[0].id, 99);

        client
            .set_entries_status_blocking(&[99, 100], "read")
            .unwrap();
        client.toggle_bookmark_blocking(99).unwrap();
        let full = client.fetch_entry_content_blocking(99).unwrap();
        assert!(full.contains("Full text"));
        client.refresh_all_feeds_blocking().unwrap();

        handle.join().unwrap();
        let reqs = recorded.lock().unwrap();
        assert_eq!(reqs.len(), 8);
        for req in reqs.iter() {
            assert_eq!(req.token.as_deref(), Some("secret-token-123"));
        }
        assert_eq!(reqs[0].target, "/v1/me");
        assert_eq!(reqs[1].target, "/v1/categories");
        assert_eq!(reqs[2].target, "/v1/feeds");
        assert!(reqs[3].target.starts_with("/v1/entries?"));
        assert!(reqs[3].target.contains("status=unread"));
        assert!(reqs[3].target.contains("starred=true"));
        assert!(reqs[3].target.contains("category_id=10"));
        assert!(reqs[3].target.contains("feed_id=20"));
        assert!(reqs[3].target.contains("search=rust%20lang"));
        assert!(reqs[3].target.contains("limit=25"));
        assert!(reqs[3].target.contains("offset=5"));
        assert_eq!(reqs[4].method, "PUT");
        assert_eq!(reqs[4].target, "/v1/entries");
        let put_body: serde_json::Value = serde_json::from_str(&reqs[4].body).unwrap();
        assert_eq!(put_body["entry_ids"], serde_json::json!([99, 100]));
        assert_eq!(put_body["status"], "read");
        assert_eq!(reqs[5].method, "PUT");
        assert_eq!(reqs[5].target, "/v1/entries/99/bookmark");
        assert_eq!(reqs[6].method, "GET");
        assert_eq!(reqs[6].target, "/v1/entries/99/fetch-content");
        assert_eq!(reqs[7].method, "PUT");
        assert_eq!(reqs[7].target, "/v1/feeds/refresh");
    }

    #[test]
    fn mock_http_marks_all_as_read_per_scope() {
        let (url, recorded, handle) = spawn_mock(vec![
            (204, "No Content", String::new()),
            (204, "No Content", String::new()),
            (204, "No Content", String::new()),
        ]);
        let client = MinifluxClient::new(&url, Some("tok")).unwrap();
        client.mark_feed_entries_read_blocking(20).unwrap();
        client.mark_category_entries_read_blocking(10).unwrap();
        client.mark_user_entries_read_blocking(1).unwrap();
        handle.join().unwrap();

        let reqs = recorded.lock().unwrap();
        assert_eq!(reqs.len(), 3);
        assert_eq!(reqs[0].method, "PUT");
        assert_eq!(reqs[0].target, "/v1/feeds/20/mark-all-as-read");
        assert_eq!(reqs[1].method, "PUT");
        assert_eq!(reqs[1].target, "/v1/categories/10/mark-all-as-read");
        assert_eq!(reqs[2].method, "PUT");
        assert_eq!(reqs[2].target, "/v1/users/1/mark-all-as-read");
    }

    #[test]
    fn mock_http_reports_api_errors() {
        let (url, _, handle) = spawn_mock(vec![
            (
                401,
                "Unauthorized",
                r#"{"error_message":"Access unauthorized"}"#.to_string(),
            ),
            (500, "Internal Server Error", "boom".to_string()),
        ]);
        let client = MinifluxClient::new(&url, Some("bad")).unwrap();

        match client.me_blocking().unwrap_err() {
            MinifluxError::Api { status, message } => {
                assert_eq!(status, 401);
                assert_eq!(message, "Access unauthorized");
            }
            other => panic!("expected Api error, got {other:?}"),
        }
        match client.list_feeds_blocking().unwrap_err() {
            MinifluxError::Api { status, message } => {
                assert_eq!(status, 500);
                assert_eq!(message, "boom");
            }
            other => panic!("expected Api error, got {other:?}"),
        }
        handle.join().unwrap();
    }
}
