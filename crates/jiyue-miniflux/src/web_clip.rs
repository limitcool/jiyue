//! Generic URL web clipper: fetches an HTML page, extracts the main article content,
//! resolves relative URLs, converts it to Markdown via [`crate::html2md`], and renders a
//! YAML-frontmatter Markdown note.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use crate::clip::rewrite_markdown_images;
use crate::html2md::{decode_entities, html_to_markdown};

const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_RESPONSE_BYTES: usize = 5 * 1024 * 1024;
const USER_AGENT: &str = "Mozilla/5.0 (compatible; Jiyue/0.8; +https://github.com/limitcool/jiyue)";

static CLIP_RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();

fn runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    CLIP_RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("jiyue-web-clip")
                .enable_all()
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| format!("Failed to start web clipper runtime: {e}"))
}

/// Extracted web article payload ready for optional image localization and note rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebClipResult {
    pub title: String,
    pub author: Option<String>,
    pub source_url: String,
    pub markdown: String,
    pub image_urls: Vec<String>,
}

/// Validates that `raw` is a syntactically plausible `http://` or `https://` URL with a host.
pub fn validate_clip_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("URL must not contain whitespace or control characters".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = if lower.starts_with("https://") {
        &trimmed["https://".len()..]
    } else if lower.starts_with("http://") {
        &trimmed["http://".len()..]
    } else {
        return Err("Only http:// and https:// URLs are supported".to_string());
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);
    let host = if host_port.starts_with('[') {
        host_port
            .find(']')
            .map(|end| &host_port[..=end])
            .unwrap_or("")
    } else {
        host_port
            .split_once(':')
            .map(|(h, _)| h)
            .unwrap_or(host_port)
    };
    if host.trim().is_empty() {
        return Err("URL is missing host".to_string());
    }
    Ok(trimmed.to_string())
}

/// Pure HTML article extractor: reads title/author metadata, picks `<article>` or `<main>`
/// (falling back to `<body>`), strips boilerplate tags, resolves relative `<img src>` and
/// `<a href>` attributes to absolute URLs, converts to Markdown, and collects image URLs.
pub fn extract_web_article(html: &str, source_url: &str) -> WebClipResult {
    let title = extract_title(html, source_url);
    let author = extract_author(html);

    let main_fragment = extract_largest_element(html, "article")
        .or_else(|| extract_largest_element(html, "main"))
        .or_else(|| extract_first_element(html, "body"))
        .unwrap_or(html);

    let cleaned = strip_noise_elements(main_fragment);
    let absolutized = rewrite_relative_media_urls(&cleaned, source_url);
    let markdown = html_to_markdown(&absolutized, Some(source_url));

    let mut image_urls = Vec::new();
    let _ = rewrite_markdown_images(&markdown, |_alt, url| {
        if !image_urls.iter().any(|existing| existing == url) {
            image_urls.push(url.to_string());
        }
        None
    });

    WebClipResult {
        title,
        author,
        source_url: source_url.trim().to_string(),
        markdown,
        image_urls,
    }
}

/// Fetches a web page over HTTP/HTTPS (15 s timeout, 5 MB limit) and extracts its article.
pub fn fetch_web_article(url: &str) -> Result<WebClipResult, String> {
    let normalized = validate_clip_url(url)?;
    runtime()?.block_on(fetch_web_article_async(normalized))
}

async fn fetch_web_article_async(url: String) -> Result<WebClipResult, String> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(FETCH_TIMEOUT)
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let mut resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP error {}", status.as_u16()));
    }
    if let Some(len) = resp.content_length()
        && len as usize > MAX_RESPONSE_BYTES
    {
        return Err(format!("Response exceeds 5 MB limit ({len} bytes)"));
    }

    let final_url = resp.url().as_str().to_string();
    let mut body = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Failed reading response body: {e}"))?
    {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("Response exceeds 5 MB limit".to_string());
        }
        body.extend_from_slice(&chunk);
    }

    let html = String::from_utf8_lossy(&body).into_owned();
    Ok(extract_web_article(&html, &final_url))
}

/// Renders a clipped web article as a Markdown document with YAML frontmatter.
pub fn render_web_clip_note(
    article: &WebClipResult,
    clipped_date: &str,
    rewritten_body: Option<&str>,
) -> String {
    let body_src = rewritten_body.unwrap_or(&article.markdown);
    let mut out = String::with_capacity(body_src.len() + 384);
    out.push_str("---\n");
    out.push_str(&format!("title: {}\n", yaml_quote(article.title.trim())));
    if !article.source_url.trim().is_empty() {
        out.push_str(&format!(
            "source: {}\n",
            yaml_quote(article.source_url.trim())
        ));
    }
    if let Some(author) = article
        .author
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        out.push_str(&format!("author: {}\n", yaml_quote(author)));
    }
    if !clipped_date.trim().is_empty() {
        out.push_str(&format!("clipped: {}\n", yaml_quote(clipped_date.trim())));
    }
    out.push_str("tags:\n  - \"clipping\"\n---\n\n");

    let body_trimmed = body_src.trim();
    if !body_trimmed.starts_with("# ") && !article.title.trim().is_empty() {
        out.push_str(&format!("# {}\n\n", article.title.trim()));
    }
    if !body_trimmed.is_empty() {
        out.push_str(body_trimmed);
        out.push('\n');
    }
    out
}

fn yaml_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn extract_title(html: &str, source_url: &str) -> String {
    extract_meta_content(html, "property", "og:title")
        .or_else(|| extract_meta_content(html, "name", "og:title"))
        .or_else(|| extract_meta_content(html, "name", "twitter:title"))
        .or_else(|| {
            extract_first_element(html, "title").map(|s| normalize_text(&strip_all_tags(s)))
        })
        .or_else(|| extract_first_element(html, "h1").map(|s| normalize_text(&strip_all_tags(s))))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            extract_origin(source_url)
                .and_then(|o| o.split("://").nth(1))
                .filter(|h| !h.is_empty())
                .unwrap_or("Web Clip")
                .to_string()
        })
}

fn extract_author(html: &str) -> Option<String> {
    extract_meta_content(html, "name", "author")
        .or_else(|| extract_meta_content(html, "property", "article:author"))
        .or_else(|| extract_meta_content(html, "name", "twitter:creator"))
        .filter(|s| !s.is_empty())
}

fn extract_meta_content(html: &str, key_attr: &str, key_value: &str) -> Option<String> {
    let mut i = 0usize;
    let bytes = html.as_bytes();
    while i < bytes.len() {
        let Some(rel) = html[i..].find('<') else {
            break;
        };
        let start = i + rel;
        if html[start..].starts_with("<!--") {
            if let Some(end) = html[start + 4..].find("-->") {
                i = start + 4 + end + 3;
                continue;
            }
            break;
        }
        let Some(close_rel) = find_tag_end(&html[start..]) else {
            break;
        };
        let raw_tag = &html[start + 1..start + close_rel];
        i = start + close_rel + 1;

        let trimmed = raw_tag.trim();
        if trimmed.starts_with('/') || trimmed.starts_with('!') {
            continue;
        }
        let inner = trimmed.strip_suffix('/').unwrap_or(trimmed).trim();
        let name_end = inner
            .find(|c: char| c.is_ascii_whitespace() || c == '/')
            .unwrap_or(inner.len());
        if !inner[..name_end].eq_ignore_ascii_case("meta") {
            continue;
        }
        let attrs = parse_attrs(&inner[name_end..]);
        if let Some(found) = attrs.get(key_attr)
            && found.trim().eq_ignore_ascii_case(key_value)
            && let Some(content) = attrs.get("content")
        {
            let clean = normalize_text(content);
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    None
}

fn extract_largest_element<'a>(html: &'a str, tag: &str) -> Option<&'a str> {
    let mut best: Option<(&'a str, usize)> = None;
    let mut cursor = 0usize;
    while let Some((inner, next_pos)) = find_element_from(html, tag, cursor) {
        let score = visible_text_len(inner);
        if best.is_none_or(|(_, best_score)| score > best_score) {
            best = Some((inner, score));
        }
        cursor = next_pos;
    }
    best.map(|(inner, _)| inner)
}

fn extract_first_element<'a>(html: &'a str, tag: &str) -> Option<&'a str> {
    find_element_from(html, tag, 0).map(|(inner, _)| inner)
}

fn find_element_from<'a>(html: &'a str, tag: &str, from: usize) -> Option<(&'a str, usize)> {
    let mut i = from;
    let bytes = html.as_bytes();
    while i < bytes.len() {
        let rel = html[i..].find('<')?;
        let start = i + rel;
        if html[start..].starts_with("<!--") {
            let end = html[start + 4..].find("-->")?;
            i = start + 4 + end + 3;
            continue;
        }
        let close_rel = find_tag_end(&html[start..])?;
        let raw_tag = &html[start + 1..start + close_rel];
        let after_open = start + close_rel + 1;

        let (name, is_closing, self_closing, _) = parse_tag_head(raw_tag);
        if !is_closing && name == tag {
            if self_closing {
                return Some(("", after_open));
            }
            let mut depth = 1usize;
            let mut scan = after_open;
            while scan < bytes.len() {
                let Some(next_rel) = html[scan..].find('<') else {
                    return Some((&html[after_open..], html.len()));
                };
                let t_start = scan + next_rel;
                if html[t_start..].starts_with("<!--") {
                    if let Some(end) = html[t_start + 4..].find("-->") {
                        scan = t_start + 4 + end + 3;
                        continue;
                    }
                    return Some((&html[after_open..], html.len()));
                }
                let Some(t_close) = find_tag_end(&html[t_start..]) else {
                    return Some((&html[after_open..], html.len()));
                };
                let inner_tag = &html[t_start + 1..t_start + t_close];
                let t_after = t_start + t_close + 1;
                let (inner_name, inner_close, inner_self, _) = parse_tag_head(inner_tag);
                if inner_name == tag {
                    if inner_close {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return Some((&html[after_open..t_start], t_after));
                        }
                    } else if !inner_self {
                        depth += 1;
                    }
                }
                scan = t_after;
            }
            return Some((&html[after_open..], html.len()));
        }
        i = after_open;
    }
    None
}

fn is_noise_tag(name: &str) -> bool {
    matches!(
        name,
        "script"
            | "style"
            | "noscript"
            | "nav"
            | "footer"
            | "aside"
            | "svg"
            | "form"
            | "iframe"
            | "template"
    )
}

fn strip_noise_elements(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut stack: Vec<String> = Vec::new();
    let bytes = html.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if html[i..].starts_with("<!--") {
                if let Some(end) = html[i + 4..].find("-->") {
                    i += 4 + end + 3;
                    continue;
                }
                break;
            }
            if let Some(close_rel) = find_tag_end(&html[i..]) {
                let raw_tag = &html[i + 1..i + close_rel];
                let next_i = i + close_rel + 1;
                let (name, is_closing, self_closing, _) = parse_tag_head(raw_tag);

                if is_noise_tag(&name) {
                    if is_closing {
                        if let Some(pos) = stack.iter().rposition(|t| t == &name) {
                            stack.truncate(pos);
                        }
                    } else if !self_closing {
                        stack.push(name);
                    }
                    i = next_i;
                    continue;
                }

                if stack.is_empty() {
                    out.push_str(&html[i..next_i]);
                }
                i = next_i;
                continue;
            }
        }
        let next_lt = html[i..].find('<').unwrap_or(html.len() - i);
        if stack.is_empty() {
            out.push_str(&html[i..i + next_lt]);
        }
        i += next_lt;
    }

    out
}

fn rewrite_relative_media_urls(html: &str, base_url: &str) -> String {
    let mut out = String::with_capacity(html.len() + 64);
    let bytes = html.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if html[i..].starts_with("<!--") {
                if let Some(end) = html[i + 4..].find("-->") {
                    let stop = i + 4 + end + 3;
                    out.push_str(&html[i..stop]);
                    i = stop;
                    continue;
                }
                break;
            }
            if let Some(close_rel) = find_tag_end(&html[i..]) {
                let raw_tag = &html[i + 1..i + close_rel];
                let next_i = i + close_rel + 1;
                let (name, is_closing, self_closing, attr_str) = parse_tag_head(raw_tag);
                if !is_closing && (name == "img" || name == "a") {
                    let mut attrs = parse_attrs(attr_str);
                    if name == "img" {
                        // Promote lazy-loading `data-src` when `src` is absent or a `data:` stub.
                        let src_is_stub = attrs.get("src").is_none_or(|s| {
                            let t = s.trim().to_ascii_lowercase();
                            t.is_empty() || t.starts_with("data:")
                        });
                        if src_is_stub
                            && let Some(data_src) = attrs.get("data-src").cloned()
                            && !data_src.trim().is_empty()
                        {
                            attrs.insert("src".to_string(), data_src);
                        }
                        if let Some(src) = attrs.get("src").cloned() {
                            attrs.insert("src".to_string(), resolve_abs_url(&src, base_url));
                        }
                    } else if let Some(href) = attrs.get("href").cloned() {
                        attrs.insert("href".to_string(), resolve_abs_url(&href, base_url));
                    }
                    out.push('<');
                    out.push_str(&name);
                    let mut keys: Vec<&String> = attrs.keys().collect();
                    keys.sort();
                    for k in keys {
                        if let Some(v) = attrs.get(k) {
                            out.push(' ');
                            out.push_str(k);
                            out.push_str("=\"");
                            out.push_str(&escape_attr(v));
                            out.push('"');
                        }
                    }
                    if self_closing {
                        out.push_str(" /");
                    }
                    out.push('>');
                } else {
                    out.push_str(&html[i..next_i]);
                }
                i = next_i;
                continue;
            }
        }
        let next_lt = html[i..].find('<').unwrap_or(html.len() - i);
        out.push_str(&html[i..i + next_lt]);
        i += next_lt;
    }

    out
}

fn resolve_abs_url(raw: &str, base_url: &str) -> String {
    let trimmed = decode_entities(raw.trim());
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty()
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || lower.starts_with("tel:")
        || lower.starts_with("data:")
        || lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || trimmed.starts_with('#')
    {
        return trimmed;
    }
    let base = base_url.trim();
    let Some(origin) = extract_origin(base) else {
        return trimmed;
    };
    if trimmed.starts_with("//") {
        let scheme = base.split("://").next().unwrap_or("https");
        return format!("{scheme}:{trimmed}");
    }
    if trimmed.starts_with('/') {
        return format!("{origin}{trimmed}");
    }

    // Resolve relative path segments against the base path (ignoring query and fragment).
    let path_and_rest = &base[origin.len()..];
    let path_only = path_and_rest.split(['?', '#']).next().unwrap_or("/");
    let base_dir = match path_only.rfind('/') {
        Some(idx) => &path_only[..=idx],
        None => "/",
    };
    let (rel_path, suffix) = match trimmed.find(['?', '#']) {
        Some(idx) => (&trimmed[..idx], &trimmed[idx..]),
        None => (trimmed.as_str(), ""),
    };
    let combined = format!("{base_dir}{rel_path}");
    let normalized = normalize_url_path(&combined);
    format!("{origin}{normalized}{suffix}")
}

fn normalize_url_path(path: &str) -> String {
    let mut segs: Vec<&str> = Vec::new();
    let trailing_slash = path.ends_with('/');
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            other => segs.push(other),
        }
    }
    let mut out = String::from("/");
    out.push_str(&segs.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn extract_origin(url: &str) -> Option<&str> {
    let scheme_end = url.find("://")? + 3;
    let rest = &url[scheme_end..];
    let path_start = rest
        .find(['/', '?', '#'])
        .map(|p| scheme_end + p)
        .unwrap_or(url.len());
    Some(&url[..path_start])
}

fn parse_tag_head(raw_tag: &str) -> (String, bool, bool, &str) {
    let trimmed = raw_tag.trim();
    if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('?') {
        return (String::new(), false, true, "");
    }
    let is_closing = trimmed.starts_with('/');
    let inner = if is_closing {
        trimmed[1..].trim()
    } else {
        trimmed
    };
    let self_closing = inner.ends_with('/');
    let inner = if self_closing {
        inner[..inner.len() - 1].trim()
    } else {
        inner
    };
    let name_end = inner
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(inner.len());
    let name = inner[..name_end].to_ascii_lowercase();
    let attr_str = if is_closing { "" } else { &inner[name_end..] };
    (name, is_closing, self_closing, attr_str)
}

fn find_tag_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    for (idx, &b) in bytes.iter().enumerate().skip(1) {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None => match b {
                b'"' | b'\'' => quote = Some(b),
                b'>' => return Some(idx),
                _ => {}
            },
        }
    }
    None
}

fn parse_attrs(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let k_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let key = raw[k_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let v = &raw[v_start..i];
                if i < bytes.len() {
                    i += 1;
                }
                v.to_string()
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                raw[v_start..i].to_string()
            }
        } else {
            String::new()
        };
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

fn strip_all_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<'
            && let Some(end) = find_tag_end(&s[i..])
        {
            i += end + 1;
            continue;
        }
        let next = s[i..].find('<').unwrap_or(s.len() - i);
        out.push_str(&s[i..i + next]);
        i += next;
    }
    out
}

fn visible_text_len(html: &str) -> usize {
    let cleaned = strip_noise_elements(html);
    strip_all_tags(&cleaned)
        .chars()
        .filter(|c| !c.is_whitespace())
        .count()
}

fn normalize_text(raw: &str) -> String {
    decode_entities(raw)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn escape_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_clip_url_accepts_http_and_https_only() {
        assert_eq!(
            validate_clip_url("  https://example.com/posts/1?a=b  ").unwrap(),
            "https://example.com/posts/1?a=b"
        );
        assert_eq!(
            validate_clip_url("HTTP://127.0.0.1:8080/a").unwrap(),
            "HTTP://127.0.0.1:8080/a"
        );
        assert!(validate_clip_url("").is_err());
        assert!(validate_clip_url("javascript:alert(1)").is_err());
        assert!(validate_clip_url("file:///etc/passwd").is_err());
        assert!(validate_clip_url("ftp://example.com/a").is_err());
        assert!(validate_clip_url("example.com").is_err());
        assert!(validate_clip_url("https://").is_err());
        assert!(validate_clip_url("https://exa mple.com").is_err());
    }

    #[test]
    fn extract_web_article_prefers_article_cleans_noise_and_resolves_urls() {
        let html = r#"
<!doctype html>
<html>
<head>
  <title>Fallback Title</title>
  <meta content="霁月网页剪藏指南 &amp; 实践" property="og:title">
  <meta name="author" content="林汐">
</head>
<body>
  <nav><a href="/home">导航垃圾</a></nav>
  <aside>侧边栏广告</aside>
  <main>
    <article>
      <h1>正文标题</h1>
      <p>第一段，查看 <a href="../docs/intro.html">文档</a> 和 <a href="/about">关于</a>。</p>
      <img src="/static/hero.png" alt="封面">
      <img src="data:image/svg+xml;base64,AAAA" data-src="//cdn.example.org/pic.jpg" alt="懒加载">
      <img src="images/diagram.webp" alt="相对路径">
      <script>alert("xss")</script>
      <style>.hidden{display:none}</style>
      <noscript>no js</noscript>
      <svg><path d="M0 0"></path></svg>
      <form><input name="q"><button>Submit</button></form>
      <footer>文章底部版权垃圾</footer>
    </article>
  </main>
  <footer>全站页脚垃圾</footer>
</body>
</html>
"#;

        let res = extract_web_article(html, "https://example.com/blog/2027/post.html?ref=1/2");
        assert_eq!(res.title, "霁月网页剪藏指南 & 实践");
        assert_eq!(res.author.as_deref(), Some("林汐"));
        assert_eq!(
            res.source_url,
            "https://example.com/blog/2027/post.html?ref=1/2"
        );

        assert!(res.markdown.contains("第一段"), "{}", res.markdown);
        assert!(
            res.markdown
                .contains("https://example.com/blog/docs/intro.html"),
            "{}",
            res.markdown
        );
        assert!(
            res.markdown.contains("https://example.com/about"),
            "{}",
            res.markdown
        );
        for noise in [
            "导航垃圾",
            "侧边栏广告",
            "alert(",
            "display:none",
            "no js",
            "版权垃圾",
            "全站页脚垃圾",
            "Submit",
        ] {
            assert!(!res.markdown.contains(noise), "noise leaked: {noise}");
        }

        assert_eq!(
            res.image_urls,
            vec![
                "https://example.com/static/hero.png",
                "https://cdn.example.org/pic.jpg",
                "https://example.com/blog/2027/images/diagram.webp",
            ]
        );
    }

    #[test]
    fn extract_web_article_falls_back_to_main_and_title_tag() {
        let html = "<html><head><title>Simple Page</title></head><body><main><p>Hello world</p></main></body></html>";
        let res = extract_web_article(html, "https://example.org/hello");
        assert_eq!(res.title, "Simple Page");
        assert_eq!(res.author, None);
        assert!(res.markdown.contains("Hello world"));
        assert!(res.image_urls.is_empty());
    }

    #[test]
    fn render_web_clip_note_emits_valid_yaml_frontmatter() {
        let article = WebClipResult {
            title: "Hello \"World\"".into(),
            author: Some("Alice".into()),
            source_url: "https://example.com/a".into(),
            markdown: "Body paragraph with ![img](https://example.com/1.png).".into(),
            image_urls: vec!["https://example.com/1.png".into()],
        };
        let note = render_web_clip_note(
            &article,
            "2027-01-02",
            Some("Body paragraph with ![[assets/1.png]]."),
        );
        assert!(note.starts_with("---\n"));
        assert!(note.contains("title: \"Hello \\\"World\\\"\"\n"));
        assert!(note.contains("source: \"https://example.com/a\"\n"));
        assert!(note.contains("author: \"Alice\"\n"));
        assert!(note.contains("clipped: \"2027-01-02\"\n"));
        assert!(note.contains("- \"clipping\"\n"));
        assert!(note.contains("# Hello \"World\"\n\nBody paragraph with ![[assets/1.png]].\n"));
    }
}
