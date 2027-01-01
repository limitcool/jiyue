//! Lightweight pure-Rust HTML-to-Markdown converter for RSS article bodies.
//!
//! Handles headings, paragraphs, emphasis, strikethrough, inline/fenced code blocks
//! (preserving language hints), blockquotes, nested ordered/unordered lists, GFM tables,
//! links, images (resolving relative URLs and skipping tracking pixels), and HTML entities.

use std::collections::HashMap;

/// Converts an HTML fragment into clean Markdown.
pub fn html_to_markdown(html: &str, base_url: Option<&str>) -> String {
    let mut conv = Converter::new(base_url);
    conv.process(html);
    cleanup_markdown(&conv.out)
}

#[derive(Clone, Copy)]
enum ListKind {
    Unordered,
    Ordered(usize),
}

struct LinkCtx {
    href: String,
    text_start: usize,
}

struct Converter<'a> {
    base_url: Option<&'a str>,
    out: String,
    ignore_stack: Vec<String>,
    list_stack: Vec<ListKind>,
    in_pre: bool,
    pre_lang: Option<String>,
    pre_buf: String,
    blockquote_depth: usize,
    link_stack: Vec<LinkCtx>,
    in_table: bool,
    table_rows: Vec<Vec<String>>,
    current_row: Vec<String>,
    current_cell: String,
    in_cell: bool,
}

impl<'a> Converter<'a> {
    fn new(base_url: Option<&'a str>) -> Self {
        Self {
            base_url,
            out: String::with_capacity(html_hint(base_url)),
            ignore_stack: Vec::new(),
            list_stack: Vec::new(),
            in_pre: false,
            pre_lang: None,
            pre_buf: String::new(),
            blockquote_depth: 0,
            link_stack: Vec::new(),
            in_table: false,
            table_rows: Vec::new(),
            current_row: Vec::new(),
            current_cell: String::new(),
            in_cell: false,
        }
    }

    fn process(&mut self, html: &str) {
        let mut i = 0;
        let bytes = html.as_bytes();
        while i < bytes.len() {
            if bytes[i] == b'<' {
                // HTML comment <!-- ... -->
                if html[i..].starts_with("<!--") {
                    if let Some(end) = html[i + 4..].find("-->") {
                        i += 4 + end + 3;
                        continue;
                    } else {
                        break;
                    }
                }
                if let Some(close_rel) = find_tag_end(&html[i..]) {
                    let raw_tag = &html[i + 1..i + close_rel];
                    i += close_rel + 1;
                    self.handle_tag(raw_tag);
                    continue;
                }
            }
            let next_lt = html[i..].find('<').unwrap_or(html.len() - i);
            let text = &html[i..i + next_lt];
            i += next_lt;
            self.handle_text(text);
        }

        // Flush any unclosed pre block gracefully.
        if self.in_pre {
            self.flush_pre();
        }
    }

    fn push_str(&mut self, s: &str) {
        if self.in_cell {
            self.current_cell.push_str(s);
        } else {
            self.out.push_str(s);
        }
    }

    fn push_newline(&mut self) {
        if self.in_cell {
            self.current_cell.push(' ');
            return;
        }
        if !self.out.ends_with('\n') {
            self.out.push('\n');
        }
        if self.blockquote_depth > 0 {
            for _ in 0..self.blockquote_depth {
                self.out.push_str("> ");
            }
        }
    }

    fn ensure_blank_line(&mut self) {
        if self.in_cell {
            return;
        }
        if self.out.is_empty() {
            if self.blockquote_depth > 0 {
                for _ in 0..self.blockquote_depth {
                    self.out.push_str("> ");
                }
            }
            return;
        }
        if self.blockquote_depth > 0 {
            if !self.out.ends_with('\n') {
                self.out.push('\n');
            }
            for _ in 0..self.blockquote_depth {
                self.out.push_str("> ");
            }
            self.out.push('\n');
            for _ in 0..self.blockquote_depth {
                self.out.push_str("> ");
            }
            return;
        }
        if self.out.ends_with("\n\n") {
            return;
        }
        if self.out.ends_with('\n') {
            self.out.push('\n');
        } else {
            self.out.push_str("\n\n");
        }
    }

    fn handle_text(&mut self, raw: &str) {
        if !self.ignore_stack.is_empty() {
            return;
        }
        let decoded = decode_entities(raw);
        if self.in_pre {
            self.pre_buf.push_str(&decoded.replace("\r\n", "\n"));
            return;
        }
        let collapsed = collapse_html_whitespace(&decoded);
        if collapsed.is_empty() {
            return;
        }
        // Avoid leading space right after a newline or opening marker.
        let target = if self.in_cell {
            &self.current_cell
        } else {
            &self.out
        };
        let to_push = if collapsed.starts_with(' ')
            && (target.is_empty()
                || target.ends_with('\n')
                || target.ends_with(' ')
                || target.ends_with("> "))
        {
            collapsed.trim_start_matches(' ')
        } else {
            collapsed.as_str()
        };
        self.push_str(to_push);
    }

    fn handle_tag(&mut self, raw_tag: &str) {
        let trimmed = raw_tag.trim();
        if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('?') {
            return;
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

        if is_ignored_tag(&name) {
            if is_closing {
                if let Some(pos) = self.ignore_stack.iter().rposition(|t| t == &name) {
                    self.ignore_stack.truncate(pos);
                }
            } else if !self_closing {
                self.ignore_stack.push(name);
            }
            return;
        }
        if !self.ignore_stack.is_empty() {
            return;
        }

        let attrs = if is_closing {
            HashMap::new()
        } else {
            parse_attrs(attr_str)
        };

        match name.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name[1..].parse::<usize>().unwrap_or(2);
                if is_closing {
                    self.ensure_blank_line();
                } else {
                    self.ensure_blank_line();
                    self.push_str(&"#".repeat(level));
                    self.push_str(" ");
                }
            }
            "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "figure"
            | "figcaption" => {
                if is_closing {
                    if !self.in_cell {
                        if self.list_stack.is_empty() {
                            self.ensure_blank_line();
                        } else {
                            self.push_newline();
                        }
                    }
                } else if !self.in_cell && self.list_stack.is_empty() && !self.out.is_empty() {
                    self.ensure_blank_line();
                }
            }
            "br" => {
                self.push_newline();
            }
            "hr" => {
                self.ensure_blank_line();
                self.push_str("---");
                self.ensure_blank_line();
            }
            "blockquote" => {
                if is_closing {
                    self.blockquote_depth = self.blockquote_depth.saturating_sub(1);
                    self.ensure_blank_line();
                } else {
                    self.ensure_blank_line();
                    self.blockquote_depth += 1;
                    self.push_str("> ");
                }
            }
            "pre" => {
                if is_closing {
                    self.flush_pre();
                } else if !self_closing {
                    self.ensure_blank_line();
                    self.in_pre = true;
                    self.pre_buf.clear();
                    self.pre_lang = extract_lang_from_attrs(&attrs);
                }
            }
            "code" => {
                if self.in_pre {
                    if !is_closing && self.pre_lang.is_none() {
                        self.pre_lang = extract_lang_from_attrs(&attrs);
                    }
                } else {
                    self.push_str("`");
                }
            }
            "strong" | "b" => self.push_str("**"),
            "em" | "i" => self.push_str("*"),
            "del" | "s" | "strike" => self.push_str("~~"),
            "ul" => {
                if is_closing {
                    self.list_stack.pop();
                    if self.list_stack.is_empty() {
                        self.ensure_blank_line();
                    }
                } else {
                    if self.list_stack.is_empty() {
                        self.ensure_blank_line();
                    } else {
                        self.push_newline();
                    }
                    self.list_stack.push(ListKind::Unordered);
                }
            }
            "ol" => {
                if is_closing {
                    self.list_stack.pop();
                    if self.list_stack.is_empty() {
                        self.ensure_blank_line();
                    }
                } else {
                    if self.list_stack.is_empty() {
                        self.ensure_blank_line();
                    } else {
                        self.push_newline();
                    }
                    let start = attrs
                        .get("start")
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(1);
                    self.list_stack.push(ListKind::Ordered(start));
                }
            }
            "li" => {
                if is_closing {
                    if !self.out.ends_with('\n') {
                        self.out.push('\n');
                    }
                } else {
                    if !self.out.is_empty() && !self.out.ends_with('\n') {
                        self.out.push('\n');
                    }
                    let depth = self.list_stack.len().saturating_sub(1);
                    self.push_str(&"  ".repeat(depth));
                    match self.list_stack.last_mut() {
                        Some(ListKind::Ordered(n)) => {
                            let idx = *n;
                            *n += 1;
                            self.push_str(&format!("{idx}. "));
                        }
                        _ => {
                            self.push_str("- ");
                        }
                    }
                }
            }
            "a" => {
                if is_closing {
                    if let Some(ctx) = self.link_stack.pop() {
                        let text = self.out[ctx.text_start..].trim().to_string();
                        self.out.truncate(ctx.text_start);
                        if ctx.href.is_empty() {
                            self.out.push_str(&text);
                        } else if text.is_empty() {
                            self.out.push_str(&format!("[{}]({})", ctx.href, ctx.href));
                        } else if text == ctx.href {
                            self.out.push_str(&format!("<{}>", ctx.href));
                        } else {
                            self.out.push_str(&format!("[{text}]({})", ctx.href));
                        }
                    }
                } else if !self_closing {
                    let raw_href = attrs
                        .get("href")
                        .map(|h| decode_entities(h.trim()))
                        .unwrap_or_default();
                    let href_clean = if is_safe_href(&raw_href) {
                        resolve_url(&raw_href, self.base_url)
                    } else {
                        String::new()
                    };
                    if !self.in_cell {
                        self.link_stack.push(LinkCtx {
                            href: href_clean,
                            text_start: self.out.len(),
                        });
                    }
                }
            }
            "img" => {
                if !is_closing {
                    let width = attrs.get("width").and_then(|v| v.parse::<u32>().ok());
                    let height = attrs.get("height").and_then(|v| v.parse::<u32>().ok());
                    if matches!((width, height), (Some(0..=1), Some(0..=1))) {
                        return;
                    }
                    let src = attrs
                        .get("src")
                        .or_else(|| attrs.get("data-src"))
                        .map(|s| s.trim())
                        .unwrap_or("");
                    if src.is_empty() || src.to_ascii_lowercase().starts_with("data:") {
                        return;
                    }
                    let resolved = resolve_url(src, self.base_url);
                    let alt = attrs
                        .get("alt")
                        .map(|a| decode_entities(a).replace('\n', " ").trim().to_string())
                        .unwrap_or_default();
                    if !self.in_cell && !self.out.is_empty() && !self.out.ends_with('\n') {
                        self.push_str("\n\n");
                    }
                    self.push_str(&format!("![{alt}]({resolved})"));
                    if !self.in_cell {
                        self.ensure_blank_line();
                    }
                }
            }
            "table" => {
                if is_closing {
                    self.flush_table();
                } else {
                    self.ensure_blank_line();
                    self.in_table = true;
                    self.table_rows.clear();
                    self.current_row.clear();
                }
            }
            "tr" => {
                if is_closing {
                    if !self.current_row.is_empty() {
                        self.table_rows.push(std::mem::take(&mut self.current_row));
                    }
                } else {
                    self.current_row.clear();
                }
            }
            "th" | "td" => {
                if is_closing {
                    let cell = self.current_cell.trim().replace('|', "\\|");
                    self.current_row.push(cell);
                    self.current_cell.clear();
                    self.in_cell = false;
                } else {
                    self.current_cell.clear();
                    self.in_cell = true;
                }
            }
            _ => {}
        }
    }

    fn flush_pre(&mut self) {
        self.in_pre = false;
        let lang = self.pre_lang.take().unwrap_or_default();
        let body = self.pre_buf.trim_matches('\n');
        let fence = if body.contains("```") { "````" } else { "```" };
        let prefix = "> ".repeat(self.blockquote_depth);
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
        self.out.push_str(&format!("{prefix}{fence}{lang}\n"));
        for line in body.lines() {
            self.out.push_str(&prefix);
            self.out.push_str(line);
            self.out.push('\n');
        }
        self.out.push_str(&format!("{prefix}{fence}\n"));
        self.pre_buf.clear();
        self.ensure_blank_line();
    }

    fn flush_table(&mut self) {
        self.in_table = false;
        self.in_cell = false;
        if !self.current_row.is_empty() {
            self.table_rows.push(std::mem::take(&mut self.current_row));
        }
        let rows = std::mem::take(&mut self.table_rows);
        if rows.is_empty() {
            return;
        }
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        for (idx, row) in rows.iter().enumerate() {
            self.out.push('|');
            for c in 0..cols {
                let cell = row.get(c).map(String::as_str).unwrap_or("");
                self.out.push_str(&format!(" {cell} |"));
            }
            self.out.push('\n');
            if idx == 0 {
                self.out.push('|');
                for _ in 0..cols {
                    self.out.push_str(" --- |");
                }
                self.out.push('\n');
            }
        }
        self.ensure_blank_line();
    }
}

fn html_hint(base: Option<&str>) -> usize {
    if base.is_some() { 512 } else { 256 }
}

fn is_ignored_tag(name: &str) -> bool {
    matches!(
        name,
        "script" | "style" | "noscript" | "iframe" | "svg" | "template"
    )
}

fn is_safe_href(href: &str) -> bool {
    let lower = href.trim().to_ascii_lowercase();
    !lower.is_empty()
        && !lower.starts_with("javascript:")
        && !lower.starts_with("vbscript:")
        && !lower.starts_with("data:")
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
    let mut i = 0;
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
                let v = raw[v_start..i].to_string();
                if i < bytes.len() {
                    i += 1;
                }
                v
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

fn extract_lang_from_attrs(attrs: &HashMap<String, String>) -> Option<String> {
    let class = attrs.get("class")?;
    for token in class.split_whitespace() {
        if let Some(lang) = token
            .strip_prefix("language-")
            .or_else(|| token.strip_prefix("lang-"))
        {
            let clean = lang.trim();
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    None
}

fn resolve_url(href: &str, base_url: Option<&str>) -> String {
    let href = decode_entities(href.trim());
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || lower.starts_with('#')
    {
        return href;
    }
    let Some(base) = base_url.map(str::trim).filter(|b| !b.is_empty()) else {
        return href;
    };
    if href.starts_with("//") {
        let scheme = base.split("://").next().unwrap_or("https");
        return format!("{scheme}:{href}");
    }
    let origin = extract_origin(base);
    if href.starts_with('/') {
        if let Some(orig) = origin {
            return format!("{orig}{href}");
        }
        return href;
    }
    if let Some(slash) = base.rfind('/')
        && slash > base.find("://").map(|p| p + 2).unwrap_or(0)
    {
        return format!("{}/{href}", &base[..slash]);
    }
    format!("{}/{href}", base.trim_end_matches('/'))
}

fn extract_origin(url: &str) -> Option<&str> {
    let scheme_end = url.find("://")? + 3;
    let rest = &url[scheme_end..];
    let path_start = rest.find('/').map(|p| scheme_end + p).unwrap_or(url.len());
    Some(&url[..path_start])
}

fn collapse_html_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_space = false;
    for ch in text.chars() {
        if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' || ch == '\u{00A0}' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out
}

/// Decodes common named and numeric HTML entities.
pub fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(semi_rel) = input[i + 1..].find(';')
            && semi_rel <= 12
        {
            let entity = &input[i + 1..i + 1 + semi_rel];
            if let Some(decoded) = decode_single_entity(entity) {
                out.push_str(&decoded);
                i += semi_rel + 2;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn decode_single_entity(entity: &str) -> Option<String> {
    let s = match entity {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "mdash" => "—",
        "ndash" => "–",
        "hellip" => "…",
        "copy" => "©",
        "laquo" => "«",
        "raquo" => "»",
        "ldquo" => "“",
        "rdquo" => "”",
        "lsquo" => "‘",
        "rsquo" => "’",
        _ => {
            if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                let code = u32::from_str_radix(hex, 16).ok()?;
                return char::from_u32(code).map(|c| c.to_string());
            }
            if let Some(dec) = entity.strip_prefix('#') {
                let code = dec.parse::<u32>().ok()?;
                return char::from_u32(code).map(|c| c.to_string());
            }
            return None;
        }
    };
    Some(s.to_string())
}

fn cleanup_markdown(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut out_lines: Vec<&str> = Vec::new();
    let mut blank_run = 0usize;
    for line in normalized.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !out_lines.is_empty() {
                out_lines.push("");
            }
        } else {
            blank_run = 0;
            out_lines.push(trimmed);
        }
    }
    while out_lines.last() == Some(&"") {
        out_lines.pop();
    }
    if out_lines.is_empty() {
        String::new()
    } else {
        let mut res = out_lines.join("\n");
        res.push('\n');
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_headings_paragraphs_and_formatting() {
        let html = r#"
            <h2>Intro &amp; Overview</h2>
            <p>Hello <strong>world</strong>, this is <em>clean</em> <del>old</del> <code>code()</code>.</p>
            <script>alert("bad")</script>
            <style>.x { color: red; }</style>
        "#;
        let md = html_to_markdown(html, None);
        assert!(md.contains("## Intro & Overview"), "{md}");
        assert!(
            md.contains("Hello **world**, this is *clean* ~~old~~ `code()`."),
            "{md}"
        );
        assert!(!md.contains("alert"), "{md}");
        assert!(!md.contains("color: red"), "{md}");
    }

    #[test]
    fn converts_code_blocks_with_language_and_entities() {
        let html = r#"<pre><code class="language-rust">fn main() {
    println!("&lt;ok&gt;");
}</code></pre>"#;
        let md = html_to_markdown(html, None);
        assert!(
            md.contains("```rust\nfn main() {\n    println!(\"<ok>\");\n}\n```"),
            "{md}"
        );
    }

    #[test]
    fn converts_nested_lists_and_blockquotes() {
        let html = r#"
            <ul>
                <li>First<ul><li>Nested</li></ul></li>
                <li>Second</li>
            </ul>
            <ol start="3"><li>Three</li><li>Four</li></ol>
            <blockquote><p>Quoted text</p></blockquote>
        "#;
        let md = html_to_markdown(html, None);
        assert!(md.contains("- First\n  - Nested\n- Second"), "{md}");
        assert!(md.contains("3. Three\n4. Four"), "{md}");
        assert!(md.contains("> Quoted text"), "{md}");
    }

    #[test]
    fn converts_links_images_and_skips_tracking_pixels() {
        let html = r#"
            <p>See <a href="/docs/guide">the guide</a> and <a href="javascript:alert(1)">bad</a>.</p>
            <img src="//cdn.example.com/a.png" alt="Cover" />
            <img src="img/b.png" alt="Rel" />
            <img src="https://tracker.example.com/pixel.gif" width="1" height="1" />
        "#;
        let md = html_to_markdown(html, Some("https://blog.example.com/posts/hello.html"));
        assert!(
            md.contains("[the guide](https://blog.example.com/docs/guide)"),
            "{md}"
        );
        assert!(!md.contains("javascript:"), "{md}");
        assert!(
            md.contains("![Cover](https://cdn.example.com/a.png)"),
            "{md}"
        );
        assert!(
            md.contains("![Rel](https://blog.example.com/posts/img/b.png)"),
            "{md}"
        );
        assert!(!md.contains("pixel.gif"), "{md}");
    }

    #[test]
    fn converts_tables_and_numeric_entities() {
        let html = r#"
            <table>
                <tr><th>Name</th><th>Note</th></tr>
                <tr><td>A</td><td>&#x4E2D;&#25991;</td></tr>
            </table>
        "#;
        let md = html_to_markdown(html, None);
        assert!(
            md.contains("| Name | Note |\n| --- | --- |\n| A | 中文 |"),
            "{md}"
        );
    }
}
