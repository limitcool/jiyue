//! Clipped Markdown note generation and path sanitization for Miniflux entries.

use crate::model::Entry;

/// Options controlling how a clipped Markdown note is formatted.
#[derive(Debug, Clone, Default)]
pub struct ClipOptions {
    pub folder: String,
    pub clipped_date: String,
    pub ai_summary: Option<String>,
}

/// Normalizes a vault-relative clip folder into forward-slash segments without leading/trailing `/`.
/// Rejects traversal segments (`..`, `.`) and backslashes by falling back to `fallback`.
pub fn normalize_folder(raw: &str, fallback: &str) -> String {
    let cleaned = raw.trim().replace('\\', "/");
    let parts: Vec<&str> = cleaned
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty()
        || parts.iter().any(|p| {
            *p == "." || *p == ".." || p.chars().any(|c| c.is_control() || "<>:\"|?*".contains(c))
        })
    {
        return fallback
            .trim()
            .replace('\\', "/")
            .trim_matches('/')
            .to_string();
    }
    parts.join("/")
}

/// Sanitizes an entry title into a safe cross-platform Markdown filename stem (without `.md`).
pub fn sanitize_filename_stem(title: &str, entry_id: i64) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control()
                || matches!(
                    c,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '#' | '[' | ']'
                )
            {
                ' '
            } else {
                c
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches(['.', ' ']);

    // Keep comfortably below jiyue_core::fsops::MAX_NAME_BYTES (200 bytes) with room for suffixes.
    let mut stem = String::new();
    for ch in trimmed.chars() {
        if stem.len() + ch.len_utf8() > 120 {
            break;
        }
        stem.push(ch);
    }
    let stem = stem.trim_end_matches(['.', ' ']).to_string();
    if stem.is_empty() {
        return format!("miniflux-{entry_id}");
    }
    if is_reserved_windows_name(&stem) {
        return format!("{stem}-{entry_id}");
    }
    stem
}

fn is_reserved_windows_name(name: &str) -> bool {
    let first = name.split('.').next().unwrap_or(name);
    let upper = first.trim_end_matches(' ').to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = upper.as_bytes();
    bytes.len() == 4
        && (upper.starts_with("COM") || upper.starts_with("LPT"))
        && (b'1'..=b'9').contains(&bytes[3])
}

/// Escapes a string as a double-quoted YAML scalar.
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

/// Normalizes a tag label for YAML frontmatter lists.
fn clean_tag(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('#')
        .replace(char::is_whitespace, "-")
        .replace(['"', '\'', ',', '[', ']', ':'], "")
}

/// Renders the final Markdown document with YAML frontmatter, optional AI summary callout, and body.
pub fn render_clipped_markdown(entry: &Entry, body_markdown: &str, opts: &ClipOptions) -> String {
    let mut out = String::with_capacity(body_markdown.len() + 512);
    out.push_str("---\n");
    out.push_str(&format!("title: {}\n", yaml_quote(entry.title.trim())));
    if !entry.url.trim().is_empty() {
        out.push_str(&format!("source: {}\n", yaml_quote(entry.url.trim())));
    }
    let feed_title = entry.feed_title().trim();
    if !feed_title.is_empty() {
        out.push_str(&format!("feed: {}\n", yaml_quote(feed_title)));
    }
    let category_title = entry.category_title().trim();
    if !category_title.is_empty() {
        out.push_str(&format!("category: {}\n", yaml_quote(category_title)));
    }
    if !entry.author.trim().is_empty() {
        out.push_str(&format!("author: {}\n", yaml_quote(entry.author.trim())));
    }
    if !entry.published_at.trim().is_empty() {
        let pub_date = entry
            .published_at
            .trim()
            .get(..10)
            .filter(|d| d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-')
            .unwrap_or(entry.published_at.trim());
        out.push_str(&format!("published: {}\n", yaml_quote(pub_date)));
    }
    if !opts.clipped_date.trim().is_empty() {
        out.push_str(&format!(
            "clipped: {}\n",
            yaml_quote(opts.clipped_date.trim())
        ));
    }
    out.push_str(&format!("miniflux_id: {}\n", entry.id));

    let mut tags: Vec<String> = vec!["rss".to_string()];
    let cat_tag = clean_tag(category_title);
    if !cat_tag.is_empty() && !tags.iter().any(|t| t.eq_ignore_ascii_case(&cat_tag)) {
        tags.push(cat_tag);
    }
    for raw_tag in &entry.tags {
        let t = clean_tag(raw_tag);
        if !t.is_empty() && !tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
            tags.push(t);
        }
    }
    out.push_str("tags:\n");
    for tag in tags {
        out.push_str(&format!("  - {}\n", yaml_quote(&tag)));
    }
    out.push_str("---\n\n");

    let body_trimmed = body_markdown.trim();
    if !body_trimmed.starts_with("# ") && !entry.title.trim().is_empty() {
        out.push_str(&format!("# {}\n\n", entry.title.trim()));
    }

    if let Some(summary) = opts
        .ai_summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // i18n-allow-cjk: Obsidian-style callout written into the vault note, matching ai_ui::notes::callout
        out.push_str("> [!note] 摘要\n");
        for line in summary.lines() {
            let line = line.trim_end();
            if line.is_empty() {
                out.push_str(">\n");
            } else {
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push('\n');
    }

    if !body_trimmed.is_empty() {
        out.push_str(body_trimmed);
        out.push('\n');
    }
    out
}

/// Rewrites remote `http://` / `https://` Markdown image occurrences (`![alt](url)`) outside
/// fenced code blocks using `map_image(alt, url)`. Returns `(rewritten_markdown, replaced_count)`.
///
/// When `map_image` returns `None`, the original Markdown image snippet is preserved verbatim.
pub fn rewrite_markdown_images<F>(markdown: &str, mut map_image: F) -> (String, usize)
where
    F: FnMut(&str, &str) -> Option<String>,
{
    let mut out = String::with_capacity(markdown.len());
    let mut replaced = 0usize;
    let mut fence: Option<char> = None;

    for segment in markdown.split_inclusive('\n') {
        let trimmed = segment.trim_start();
        if let Some(ch) = fence {
            out.push_str(segment);
            let marker: String = std::iter::repeat_n(ch, 3).collect();
            if trimmed.starts_with(&marker) {
                fence = None;
            }
            continue;
        }
        if trimmed.starts_with("```") {
            fence = Some('`');
            out.push_str(segment);
            continue;
        }
        if trimmed.starts_with("~~~") {
            fence = Some('~');
            out.push_str(segment);
            continue;
        }

        let mut cursor = 0usize;
        let bytes = segment.as_bytes();
        while cursor < segment.len() {
            let Some(rel_bang) = segment[cursor..].find("![") else {
                out.push_str(&segment[cursor..]);
                break;
            };
            let start = cursor + rel_bang;
            out.push_str(&segment[cursor..start]);

            let alt_start = start + 2;
            let Some(rel_mid) = segment[alt_start..].find("](") else {
                out.push_str("![");
                cursor = alt_start;
                continue;
            };
            let alt_end = alt_start + rel_mid;
            let dest_start = alt_end + 2;

            // Find the matching closing `)` (respecting simple balanced parens in URLs).
            let mut depth = 1usize;
            let mut idx = dest_start;
            let mut in_angle = false;
            let mut closed = None;
            while idx < bytes.len() {
                match bytes[idx] {
                    b'<' if idx == dest_start => in_angle = true,
                    b'>' if in_angle => in_angle = false,
                    b'(' if !in_angle => depth += 1,
                    b')' if !in_angle => {
                        depth -= 1;
                        if depth == 0 {
                            closed = Some(idx);
                            break;
                        }
                    }
                    b'\n' | b'\r' => break,
                    _ => {}
                }
                idx += 1;
            }
            let Some(dest_end) = closed else {
                out.push_str("![");
                cursor = alt_start;
                continue;
            };

            let alt = &segment[alt_start..alt_end];
            let raw_dest = segment[dest_start..dest_end].trim();
            let clean_url = extract_image_dest_url(raw_dest);
            let is_remote = clean_url.is_some_and(|u| {
                let lower = u.to_ascii_lowercase();
                lower.starts_with("http://") || lower.starts_with("https://")
            });

            if let Some(url) = clean_url
                && is_remote
                && let Some(replacement) = map_image(alt, url)
            {
                out.push_str(&replacement);
                replaced += 1;
            } else {
                out.push_str(&segment[start..=dest_end]);
            }
            cursor = dest_end + 1;
        }
    }

    (out, replaced)
}

fn extract_image_dest_url(raw_dest: &str) -> Option<&str> {
    if let Some(rest) = raw_dest.strip_prefix('<') {
        let end = rest.find('>')?;
        let url = rest[..end].trim();
        return (!url.is_empty()).then_some(url);
    }
    let url = raw_dest.split_whitespace().next()?.trim();
    (!url.is_empty()).then_some(url)
}

/// Checks whether a note's YAML frontmatter already records `miniflux_id: <id>`.
pub fn note_has_miniflux_id(content: &str, entry_id: i64) -> bool {
    let Some(rest) = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
    else {
        return false;
    };
    let needle = entry_id.to_string();
    for line in rest.lines() {
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            break;
        }
        if let Some(val) = trimmed.strip_prefix("miniflux_id:") {
            let v = val.trim().trim_matches('"').trim_matches('\'');
            if v == needle {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, Feed};

    #[test]
    fn sanitize_filename_handles_illegal_reserved_and_cjk() {
        assert_eq!(
            sanitize_filename_stem("  Rust: Async/Await? #1  ", 7),
            "Rust Async Await 1"
        );
        assert_eq!(sanitize_filename_stem("CON", 42), "CON-42");
        assert_eq!(sanitize_filename_stem("...", 99), "miniflux-99");
        let long_cjk = "测试标题".repeat(30);
        let stem = sanitize_filename_stem(&long_cjk, 1);
        assert!(stem.len() <= 120);
        assert!(stem.is_char_boundary(stem.len()));
    }

    #[test]
    fn normalize_folder_rejects_traversal() {
        assert_eq!(normalize_folder("/Inbox/RSS/", "Inbox/RSS"), "Inbox/RSS");
        assert_eq!(
            normalize_folder("Reading\\Feeds", "Inbox/RSS"),
            "Reading/Feeds"
        );
        assert_eq!(normalize_folder("../secret", "Inbox/RSS"), "Inbox/RSS");
        assert_eq!(normalize_folder("", "Inbox/RSS"), "Inbox/RSS");
    }

    #[test]
    fn render_clipped_markdown_writes_frontmatter_and_summary() {
        let entry = Entry {
            id: 1234,
            feed_id: 5,
            title: "Rust \"2024\": What's New".into(),
            url: "https://blog.rust-lang.org/2024".into(),
            author: "Rust Team".into(),
            published_at: "2026-12-20T09:30:00Z".into(),
            tags: vec!["Release".into()],
            feed: Some(Feed {
                id: 5,
                title: "Rust Blog".into(),
                category: Some(Category {
                    id: 1,
                    title: "Tech".into(),
                }),
                ..Feed::default()
            }),
            ..Entry::default()
        };
        let opts = ClipOptions {
            folder: "Inbox/RSS".into(),
            clipped_date: "2027-01-01".into(),
            ai_summary: Some("Point 1\nPoint 2".into()),
        };
        let md = render_clipped_markdown(&entry, "Hello world.", &opts);
        assert!(
            md.contains("title: \"Rust \\\"2024\\\": What's New\""),
            "{md}"
        );
        assert!(
            md.contains("source: \"https://blog.rust-lang.org/2024\""),
            "{md}"
        );
        assert!(md.contains("feed: \"Rust Blog\""), "{md}");
        assert!(md.contains("category: \"Tech\""), "{md}");
        assert!(md.contains("author: \"Rust Team\""), "{md}");
        assert!(md.contains("published: \"2026-12-20\""), "{md}");
        assert!(md.contains("clipped: \"2027-01-01\""), "{md}");
        assert!(md.contains("miniflux_id: 1234"), "{md}");
        assert!(md.contains("> [!note] 摘要\n> Point 1\n> Point 2"), "{md}");
        assert!(note_has_miniflux_id(&md, 1234));
        assert!(!note_has_miniflux_id(&md, 12345));
    }

    #[test]
    fn rewrite_markdown_images_handles_multiple_fences_and_failures() {
        let md = "\
Intro ![a](https://example.com/1.png \"cap\") and ![b](<https://example.com/2.jpg>)
```md
![ignored](https://example.com/code.png)
```
Fail ![c](https://example.com/fail.png) and local ![d](assets/local.png)
";
        let (out, count) = rewrite_markdown_images(md, |_alt, url| match url {
            "https://example.com/1.png" => Some("![[assets/1.png]]".to_string()),
            "https://example.com/2.jpg" => Some("![[assets/2.jpg]]".to_string()),
            _ => None,
        });
        assert_eq!(count, 2);
        assert!(out.contains("Intro ![[assets/1.png]] and ![[assets/2.jpg]]"));
        assert!(out.contains("![ignored](https://example.com/code.png)"));
        assert!(out.contains("![c](https://example.com/fail.png)"));
        assert!(out.contains("![d](assets/local.png)"));
    }
}
