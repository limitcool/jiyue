//! Dedicated calm-reader Markdown renderer for Miniflux RSS entries.
//!
//! Features:
//! - Clickable external links (`[label](url)`, `<https://...>`, bare URLs) via `cx.open_url`.
//! - Inline bold, italic, strikethrough, and inline code runs.
//! - Fenced code blocks powered by `highlight::code_block_lines_lang` with one-click copy.
//! - Blockquotes, nested lists, GFM tables, horizontal rules, and sized headings.
//! - Asynchronous remote image fetching with bounded disk cache under `cache_dir/miniflux-img`.

use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    AnyElement, ClickEvent, ClipboardItem, Context, ElementId, FontStyle, FontWeight, Hsla,
    IntoElement, MouseButton, MouseDownEvent, ObjectFit, Pixels, Point, Rgba, SharedString,
    StrikethroughStyle, StyledText, TextLayout, TextRun, UnderlineStyle, div, font, img,
    prelude::*, px, relative,
};
use sha2::{Digest, Sha256};

use crate::RustdianApp;
use crate::theme::{ActiveTheme, RADIUS_M};
use crate::ui::ext::ToastKind;
use crate::ui::fonts::{self, Face};
use crate::ui::highlight;
use crate::ui::icons::icon;
use crate::ui::inline::is_openable_url;
use crate::ui::widgets::controls::{ButtonKind, ButtonSize, button_sized, spinner_colored};

const MAX_REMOTE_IMAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_IMAGE_CACHE_ENTRIES: usize = 128;
const READER_IMG_MAX_W: f32 = 660.0;
const READER_IMG_MAX_H: f32 = 480.0;

/// Lifecycle of a cached remote article image.
#[derive(Debug, Clone)]
pub enum RemoteImageState {
    Loading,
    Ready {
        path: PathBuf,
        width: u32,
        height: u32,
    },
    Failed,
}

fn image_cache_dir() -> PathBuf {
    jiyue_core::platform::cache_dir().join("miniflux-img")
}

fn url_hash_stem(url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for byte in &digest[..16] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

fn find_cached_disk_image(url: &str) -> Option<(PathBuf, u32, u32)> {
    let dir = image_cache_dir();
    let stem = url_hash_stem(url);
    for ext in ["png", "jpg", "webp", "gif", "bmp"] {
        let candidate = dir.join(format!("{stem}.{ext}"));
        if candidate.is_file()
            && let Ok((w, h)) = image::image_dimensions(&candidate)
            && w > 0
            && h > 0
        {
            return Some((candidate, w, h));
        }
    }
    None
}

fn ext_for_format(fmt: image::ImageFormat) -> &'static str {
    match fmt {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::WebP => "webp",
        image::ImageFormat::Gif => "gif",
        image::ImageFormat::Bmp => "bmp",
        _ => "png",
    }
}

/// Extracts standalone image URLs (`![alt](url)`) from cleaned Markdown.
pub fn extract_image_urls(markdown: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut in_fence = false;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some((_, url)) = parse_standalone_image(trimmed)
            && is_fetchable_image_url(url)
            && !urls.iter().any(|u| u == url)
        {
            urls.push(url.to_string());
        }
    }
    urls
}

fn is_fetchable_image_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")) && is_openable_url(url)
}

/// Starts background image downloads for all standalone images in `markdown`.
pub fn prefetch_entry_images(app: &mut RustdianApp, markdown: &str, cx: &mut Context<RustdianApp>) {
    for url in extract_image_urls(markdown) {
        ensure_remote_image(app, url, cx);
    }
}

/// Ensures a remote image URL is cached on disk and tracked inside `app.ext.miniflux.image_cache`.
pub fn ensure_remote_image(app: &mut RustdianApp, url: String, cx: &mut Context<RustdianApp>) {
    if !is_fetchable_image_url(&url) {
        return;
    }
    if app.ext.miniflux.image_cache.contains_key(&url) {
        return;
    }
    if app.ext.miniflux.image_cache.len() >= MAX_IMAGE_CACHE_ENTRIES {
        app.ext.miniflux.image_cache.clear();
    }
    if let Some((path, width, height)) = find_cached_disk_image(&url) {
        app.ext.miniflux.image_cache.insert(
            url,
            RemoteImageState::Ready {
                path,
                width,
                height,
            },
        );
        return;
    }

    app.ext
        .miniflux
        .image_cache
        .insert(url.clone(), RemoteImageState::Loading);

    let url_for_bg = url.clone();
    cx.spawn(async move |this, cx| {
        let fetched = cx
            .background_executor()
            .spawn(async move { download_and_cache_image(&url_for_bg) })
            .await;
        let _ = this.update(cx, |app, cx| {
            let next = match fetched {
                Some((path, width, height)) => RemoteImageState::Ready {
                    path,
                    width,
                    height,
                },
                None => RemoteImageState::Failed,
            };
            app.ext.miniflux.image_cache.insert(url, next);
            cx.notify();
        });
    })
    .detach();
}

/// Returns validated image bytes and extension for a remote URL, reusing the disk cache when
/// available and persisting freshly downloaded images atomically into `miniflux-img`.
pub fn load_or_fetch_image_bytes(url: &str) -> Option<(Vec<u8>, &'static str)> {
    if !is_fetchable_image_url(url) {
        return None;
    }
    if let Some((path, _, _)) = find_cached_disk_image(url)
        && let Ok(bytes) = std::fs::read(&path)
        && !bytes.is_empty()
    {
        let ext = match path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("jpg" | "jpeg") => "jpg",
            Some("webp") => "webp",
            Some("gif") => "gif",
            Some("bmp") => "bmp",
            _ => "png",
        };
        return Some((bytes, ext));
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("Jiyue/0.6")
        .build()
        .ok()?;
    let resp = client.get(url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    if let Some(len) = resp.content_length()
        && len as usize > MAX_REMOTE_IMAGE_BYTES
    {
        return None;
    }
    let bytes = resp.bytes().ok()?;
    if bytes.is_empty() || bytes.len() > MAX_REMOTE_IMAGE_BYTES {
        return None;
    }
    let fmt = image::guess_format(&bytes).ok()?;
    let decoded = image::load_from_memory_with_format(&bytes, fmt).ok()?;
    if decoded.width() == 0 || decoded.height() == 0 {
        return None;
    }
    let ext = ext_for_format(fmt);
    let dir = image_cache_dir();
    if std::fs::create_dir_all(&dir).is_ok() {
        let path = dir.join(format!("{}.{ext}", url_hash_stem(url)));
        let _ = jiyue_core::fsops::write_atomic(&path, &bytes);
    }
    Some((bytes.to_vec(), ext))
}

fn download_and_cache_image(url: &str) -> Option<(PathBuf, u32, u32)> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("Jiyue/0.6")
        .build()
        .ok()?;
    let resp = client.get(url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    if let Some(len) = resp.content_length()
        && len as usize > MAX_REMOTE_IMAGE_BYTES
    {
        return None;
    }
    let bytes = resp.bytes().ok()?;
    if bytes.is_empty() || bytes.len() > MAX_REMOTE_IMAGE_BYTES {
        return None;
    }
    let fmt = image::guess_format(&bytes).ok()?;
    let decoded = image::load_from_memory_with_format(&bytes, fmt).ok()?;
    let width = decoded.width();
    let height = decoded.height();
    if width == 0 || height == 0 {
        return None;
    }
    let dir = image_cache_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let ext = ext_for_format(fmt);
    let path = dir.join(format!("{}.{ext}", url_hash_stem(url)));
    // Write atomically so concurrent readers never observe partial image bytes.
    jiyue_core::fsops::write_atomic(&path, &bytes).ok()?;
    Some((path, width, height))
}

/// Parses a standalone Markdown image line `![alt](url)`.
fn parse_standalone_image(trimmed: &str) -> Option<(&str, &str)> {
    let rest = trimmed.strip_prefix("![")?;
    let mid = rest.find("](")?;
    let alt = &rest[..mid];
    let after = &rest[mid + 2..];
    let url = after.strip_suffix(')')?.trim();
    if url.is_empty() || url.chars().any(char::is_whitespace) {
        return None;
    }
    Some((alt, url))
}

/// Computes fitted `(width, height)` inside `max_w × max_h` without upscaling tiny images.
fn fit_image_size(natural_w: u32, natural_h: u32, max_w: f32, max_h: f32) -> (f32, f32) {
    let w = natural_w.max(1) as f32;
    let h = natural_h.max(1) as f32;
    let scale = (max_w / w).min(max_h / h).min(1.0);
    ((w * scale).max(24.0), (h * scale).max(24.0))
}

// ---------------------------------------------------------------------------
// Inline rich text parser & clickable external link renderer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SpanStyle {
    Plain,
    Bold,
    Italic,
    Strike,
    Code,
    Link,
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Span {
    text: String,
    style: SpanStyle,
    url: Option<String>,
}

fn parse_inline_spans(src: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = src;

    while !rest.is_empty() {
        let next = next_inline_marker(rest);
        let Some((pos, kind)) = next else {
            plain.push_str(rest);
            break;
        };
        if pos > 0 {
            plain.push_str(&rest[..pos]);
        }
        let after = &rest[pos..];

        let parsed: Option<(usize, Span)> = match kind {
            MarkerKind::MdLink => parse_md_link(after),
            MarkerKind::AutoLink => parse_angle_link(after),
            MarkerKind::BareUrl => parse_bare_url(after),
            MarkerKind::Bold => parse_delimited(after, "**", SpanStyle::Bold),
            MarkerKind::Strike => parse_delimited(after, "~~", SpanStyle::Strike),
            MarkerKind::Code => parse_delimited(after, "`", SpanStyle::Code),
            MarkerKind::Italic => parse_single_italic(after),
        };

        match parsed {
            Some((consumed, span)) => {
                if !plain.is_empty() {
                    out.push(Span {
                        text: std::mem::take(&mut plain),
                        style: SpanStyle::Plain,
                        url: None,
                    });
                }
                out.push(span);
                rest = &after[consumed..];
            }
            None => {
                let ch = after.chars().next().unwrap();
                plain.push(ch);
                rest = &after[ch.len_utf8()..];
            }
        }
    }

    if !plain.is_empty() {
        out.push(Span {
            text: plain,
            style: SpanStyle::Plain,
            url: None,
        });
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkerKind {
    MdLink,
    AutoLink,
    BareUrl,
    Bold,
    Strike,
    Code,
    Italic,
}

fn next_inline_marker(s: &str) -> Option<(usize, MarkerKind)> {
    let mut best: Option<(usize, MarkerKind)> = None;
    let mut consider = |pos: usize, kind: MarkerKind| {
        if best.is_none_or(|(bp, _)| pos < bp) {
            best = Some((pos, kind));
        }
    };

    if let Some(p) = s.find('[') {
        consider(p, MarkerKind::MdLink);
    }
    if let Some(p) = s.find("<http://") {
        consider(p, MarkerKind::AutoLink);
    }
    if let Some(p) = s.find("<https://") {
        consider(p, MarkerKind::AutoLink);
    }
    if let Some(p) = s.find("https://") {
        consider(p, MarkerKind::BareUrl);
    }
    if let Some(p) = s.find("http://") {
        consider(p, MarkerKind::BareUrl);
    }
    if let Some(p) = s.find("**") {
        consider(p, MarkerKind::Bold);
    }
    if let Some(p) = s.find("~~") {
        consider(p, MarkerKind::Strike);
    }
    if let Some(p) = s.find('`') {
        consider(p, MarkerKind::Code);
    }
    if let Some(p) = s.find('*')
        && !s[p..].starts_with("**")
    {
        consider(p, MarkerKind::Italic);
    }
    best
}

fn parse_md_link(s: &str) -> Option<(usize, Span)> {
    let rest = s.strip_prefix('[')?;
    let mid = rest.find("](")?;
    let label = &rest[..mid];
    if label.contains('\n') {
        return None;
    }
    let after = &rest[mid + 2..];
    let mut depth = 0usize;
    let mut end_idx = None;
    for (i, ch) in after.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    end_idx = Some(i);
                    break;
                }
                depth -= 1;
            }
            c if c.is_whitespace() => return None,
            _ => {}
        }
    }
    let end = end_idx?;
    let url = after[..end].trim();
    if !is_openable_url(url) {
        return None;
    }
    let display = if label.trim().is_empty() { url } else { label };
    let consumed = 1 + mid + 2 + end + 1;
    Some((
        consumed,
        Span {
            text: display.to_string(),
            style: SpanStyle::Link,
            url: Some(url.to_string()),
        },
    ))
}

fn parse_angle_link(s: &str) -> Option<(usize, Span)> {
    let rest = s.strip_prefix('<')?;
    let end = rest.find('>')?;
    let url = rest[..end].trim();
    if !is_openable_url(url) {
        return None;
    }
    Some((
        end + 2,
        Span {
            text: shorten_display_url(url, 64),
            style: SpanStyle::Link,
            url: Some(url.to_string()),
        },
    ))
}

fn parse_bare_url(s: &str) -> Option<(usize, Span)> {
    let stop = s
        .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '[' | ']'))
        .unwrap_or(s.len());
    let mut raw = &s[..stop];
    while let Some(last) = raw.chars().last() {
        if matches!(last, '.' | ',' | ';' | ':' | '!' | '?') {
            raw = &raw[..raw.len() - last.len_utf8()];
        } else if last == ')' && raw.matches('(').count() < raw.matches(')').count() {
            raw = &raw[..raw.len() - 1];
        } else {
            break;
        }
    }
    if !is_openable_url(raw) {
        return None;
    }
    Some((
        raw.len(),
        Span {
            text: shorten_display_url(raw, 64),
            style: SpanStyle::Link,
            url: Some(raw.to_string()),
        },
    ))
}

fn parse_delimited(s: &str, delim: &str, style: SpanStyle) -> Option<(usize, Span)> {
    let rest = s.strip_prefix(delim)?;
    let end = rest.find(delim)?;
    if end == 0 {
        return None;
    }
    Some((
        delim.len() * 2 + end,
        Span {
            text: rest[..end].to_string(),
            style,
            url: None,
        },
    ))
}

fn parse_single_italic(s: &str) -> Option<(usize, Span)> {
    let rest = s.strip_prefix('*')?;
    if rest.starts_with('*') || rest.starts_with(' ') {
        return None;
    }
    let end = rest.find('*')?;
    if end == 0 {
        return None;
    }
    Some((
        end + 2,
        Span {
            text: rest[..end].to_string(),
            style: SpanStyle::Italic,
            url: None,
        },
    ))
}

/// Shortens long display URLs (e.g. `https://example.com/very/long/path`) for tidy prose.
pub fn shorten_display_url(url: &str, max_chars: usize) -> String {
    let stripped = url
        .trim()
        .strip_prefix("https://")
        .or_else(|| url.trim().strip_prefix("http://"))
        .unwrap_or(url.trim());
    let chars: Vec<char> = stripped.chars().collect();
    if chars.len() <= max_chars {
        stripped.to_string()
    } else {
        let mut s: String = chars
            .into_iter()
            .take(max_chars.saturating_sub(1))
            .collect();
        s.push('…');
        s
    }
}

fn hsla(c: Rgba) -> Hsla {
    c.into()
}

struct RichRuns {
    text: String,
    runs: Vec<TextRun>,
    links: Vec<(Range<usize>, String)>,
}

fn build_rich_runs(src: &str, t: &ActiveTheme, base_color: Rgba, family: &str) -> RichRuns {
    let spans = parse_inline_spans(src);
    let mut text = String::new();
    let mut runs = Vec::new();
    let mut links = Vec::new();
    let code_family = fonts::face_name(Face::Code, t.kind);

    for span in spans {
        let start = text.len();
        let len = span.text.len();
        if len == 0 {
            continue;
        }
        text.push_str(&span.text);
        let run = match span.style {
            SpanStyle::Plain => TextRun {
                len,
                font: font(family.to_string()),
                color: hsla(base_color),
                background_color: None,
                underline: None,
                strikethrough: None,
            },
            SpanStyle::Bold => {
                let mut f = font(family.to_string());
                f.weight = FontWeight::SEMIBOLD;
                TextRun {
                    len,
                    font: f,
                    color: hsla(t.tx),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }
            }
            SpanStyle::Italic => {
                let mut f = font(family.to_string());
                f.style = FontStyle::Italic;
                TextRun {
                    len,
                    font: f,
                    color: hsla(base_color),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }
            }
            SpanStyle::Strike => TextRun {
                len,
                font: font(family.to_string()),
                color: hsla(t.tx3),
                background_color: None,
                underline: None,
                strikethrough: Some(StrikethroughStyle {
                    thickness: px(1.0),
                    color: Some(hsla(t.tx3)),
                }),
            },
            SpanStyle::Code => TextRun {
                len,
                font: font(code_family.to_string()),
                color: hsla(t.ac),
                background_color: Some(hsla(t.ac_soft)),
                underline: None,
                strikethrough: None,
            },
            SpanStyle::Link => {
                if let Some(url) = span.url {
                    links.push((start..start + len, url));
                }
                let mut f = font(family.to_string());
                f.weight = FontWeight::MEDIUM;
                TextRun {
                    len,
                    font: f,
                    color: hsla(t.ac),
                    background_color: None,
                    underline: Some(UnderlineStyle {
                        thickness: px(1.0),
                        color: Some(hsla(t.ac_line)),
                        wavy: false,
                    }),
                    strikethrough: None,
                }
            }
        };
        runs.push(run);
    }

    RichRuns { text, runs, links }
}

fn link_index(
    layout: &TextLayout,
    ranges: &[Range<usize>],
    position: Point<Pixels>,
) -> Option<usize> {
    match layout.index_for_position(position) {
        Ok(ix) => ranges.iter().position(|r| r.contains(&ix)),
        Err(_) => None,
    }
}

fn render_inline(src: &str, t: &ActiveTheme, color: Rgba, family: &str, key: u64) -> AnyElement {
    let RichRuns { text, runs, links } = build_rich_runs(src, t, color, family);
    let styled = StyledText::new(SharedString::from(text)).with_runs(runs);
    if links.is_empty() {
        return styled.into_any_element();
    }
    let layout = styled.layout().clone();
    let ranges: Vec<Range<usize>> = links.iter().map(|(r, _)| r.clone()).collect();
    let urls: Vec<String> = links.into_iter().map(|(_, u)| u).collect();
    let press_ranges = ranges.clone();
    let press_layout = layout.clone();
    let click_layout = layout;

    div()
        .id(ElementId::NamedInteger(SharedString::from("mf_rich"), key))
        .child(styled)
        .on_mouse_down(
            MouseButton::Left,
            move |ev: &MouseDownEvent, _window, cx| {
                if link_index(&press_layout, &press_ranges, ev.position).is_some() {
                    cx.stop_propagation();
                }
            },
        )
        .on_click(move |ev: &ClickEvent, _window, cx| {
            let ClickEvent::Mouse(click) = ev else {
                return;
            };
            let down = link_index(&click_layout, &ranges, click.down.position);
            let up = link_index(&click_layout, &ranges, click.up.position);
            if let (Some(a), Some(b)) = (down, up)
                && a == b
            {
                let url = &urls[a];
                if is_openable_url(url) {
                    cx.open_url(url);
                }
            }
        })
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Block-level RSS article renderer
// ---------------------------------------------------------------------------

fn heading_level(trimmed: &str) -> Option<usize> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
        Some(hashes)
    } else {
        None
    }
}

fn unordered_item(line: &str) -> Option<(usize, &str)> {
    let indent = line.bytes().take_while(|&b| b == b' ').count() / 2;
    let trimmed = &line[line.len() - line.trim_start().len()..];
    trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .map(|rest| (indent, rest))
}

fn ordered_item(line: &str) -> Option<(usize, &str, &str)> {
    let indent = line.bytes().take_while(|&b| b == b' ').count() / 2;
    let trimmed = &line[line.len() - line.trim_start().len()..];
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = trimmed[digits..].strip_prefix(". ")?;
    Some((indent, &trimmed[..digits], rest))
}

struct ParsedTableBlock {
    next_line: usize,
    aligns: Vec<crate::ui::text_input::table::Align>,
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn extract_table_block(lines: &[&str], start: usize) -> Option<ParsedTableBlock> {
    let first = lines.get(start)?.trim();
    let second = lines.get(start + 1)?.trim();
    if !first.contains('|') {
        return None;
    }
    let probe = format!("{first}\n{second}");
    crate::ui::text_input::table::parse(&probe, 0..probe.len())?;

    let mut tbl_lines = vec![first, second];
    let mut j = start + 2;
    while j < lines.len() {
        let row = lines[j].trim();
        if row.is_empty() || !row.contains('|') {
            break;
        }
        tbl_lines.push(row);
        j += 1;
    }
    let joined = tbl_lines.join("\n");
    let parsed = crate::ui::text_input::table::parse(&joined, 0..joined.len())?;
    let cell_text = |r: &Range<usize>| joined.get(r.clone()).unwrap_or("").replace("\\|", "|");
    let headers: Vec<String> = parsed.rows[0].iter().map(cell_text).collect();
    let rows: Vec<Vec<String>> = parsed.rows[1..]
        .iter()
        .map(|row| row.iter().map(cell_text).collect())
        .collect();
    Some(ParsedTableBlock {
        next_line: j,
        aligns: parsed.aligns,
        headers,
        rows,
    })
}

/// Renders cleaned RSS Markdown into calm, clickable, image-capable GPUI elements.
pub fn render_article_blocks(
    app: &RustdianApp,
    markdown: &str,
    cx: &mut Context<RustdianApp>,
) -> Vec<AnyElement> {
    let t = app.theme;
    let fs = fonts::current();
    let body_sz = fs.editor_size.clamp(13.0, 22.0);
    let code_sz = fs.code_size.clamp(11.5, 18.0);
    let lh = fs.line_height.clamp(1.35, 2.2);
    let body_family = fonts::face_name(Face::Editor, t.kind);
    let heading_family = fonts::face_name(Face::Heading, t.kind);
    let code_family = fonts::face_name(Face::Code, t.kind);

    let lines: Vec<&str> = markdown.lines().collect();
    let mut out: Vec<AnyElement> = Vec::new();
    let mut i = 0usize;
    let mut key_seq = 1u64;

    while i < lines.len() {
        let line = lines[i].trim_end();
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block (with syntax highlighting & copy button).
        if trimmed.starts_with("```") {
            let fence_len = trimmed.bytes().take_while(|&b| b == b'`').count();
            let lang = trimmed[fence_len..].trim().to_string();
            let mut code_lines: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() {
                let l = lines[i].trim_start();
                if l.bytes().take_while(|&b| b == b'`').count() >= fence_len {
                    i += 1;
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            let raw_code = code_lines.join("\n");
            let styled_lines = highlight::code_block_lines_lang(&code_lines, &lang, &t);
            let copy_payload = raw_code.clone();
            let lang_label = if lang.is_empty() {
                "text".to_string()
            } else {
                lang.clone()
            };
            let code_card = div()
                .flex()
                .flex_col()
                .w_full()
                .my(px(10.0))
                .rounded(px(RADIUS_M))
                .bg(t.input_bg)
                .border_1()
                .border_color(t.border_subtle)
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(6.0))
                        .border_b_1()
                        .border_color(t.border_subtle)
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_family(code_family.clone())
                                .text_color(t.tx3)
                                .child(SharedString::from(lang_label)),
                        )
                        .child(button_sized(
                            &t,
                            &crate::t!("miniflux-copy-code"),
                            ButtonKind::Ghost,
                            ButtonSize::Xs,
                            Some("copy"),
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    copy_payload.clone(),
                                ));
                                this.toast(ToastKind::Success, crate::t!("miniflux-code-copied"));
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .px(px(14.0))
                        .py(px(12.0))
                        .gap(px(2.0))
                        .font_family(code_family.clone())
                        .text_size(px(code_sz))
                        .line_height(relative(1.55))
                        .children(styled_lines),
                );
            out.push(code_card.into_any_element());
            continue;
        }

        // Horizontal rule
        if matches!(trimmed, "---" | "***" | "___") {
            out.push(
                div()
                    .w_full()
                    .h(px(1.0))
                    .my(px(14.0))
                    .bg(t.border_subtle)
                    .into_any_element(),
            );
            i += 1;
            continue;
        }

        // Headings
        if let Some(level) = heading_level(trimmed) {
            let text = trimmed[level + 1..].trim();
            let size_px = match level {
                1 => body_sz * 1.55,
                2 => body_sz * 1.32,
                3 => body_sz * 1.18,
                _ => body_sz * 1.05,
            };
            key_seq += 1;
            out.push(
                div()
                    .w_full()
                    .mt(px(if level <= 2 { 18.0 } else { 12.0 }))
                    .mb(px(6.0))
                    .font_family(heading_family.clone())
                    .text_size(px(size_px))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(relative(1.3))
                    .text_color(t.tx)
                    .child(render_inline(text, &t, t.tx, &heading_family, key_seq))
                    .into_any_element(),
            );
            i += 1;
            continue;
        }

        // Standalone remote image `![alt](url)`
        if let Some((alt, url)) = parse_standalone_image(trimmed) {
            let url_owned = url.to_string();
            let alt_owned = alt.trim().to_string();
            let img_block = render_remote_image(app, &t, &url_owned, &alt_owned, key_seq);
            key_seq += 1;
            out.push(img_block);
            i += 1;
            continue;
        }

        // GFM Table (SSOT: reuse `text_input::table` parser, width allocation, and alignment).
        if let Some(table) = extract_table_block(&lines, i) {
            let ParsedTableBlock {
                next_line,
                aligns,
                headers: header,
                rows: data_rows,
            } = table;
            i = next_line;
            let col_count = header
                .len()
                .max(data_rows.iter().map(Vec::len).max().unwrap_or(0))
                .max(1);
            let mut natural = vec![64.0f32; col_count];
            for (c, cell) in header.iter().enumerate().take(col_count) {
                natural[c] =
                    natural[c].max(crate::ui::text_input::table::text_units(cell) * 8.5 + 24.0);
            }
            for row in &data_rows {
                for (c, cell) in row.iter().enumerate().take(col_count) {
                    natural[c] =
                        natural[c].max(crate::ui::text_input::table::text_units(cell) * 8.5 + 24.0);
                }
            }
            let widths = crate::ui::text_input::table::allocate_widths(&natural, 640.0, 64.0);
            let total_w: f32 = widths.iter().sum::<f32>().max(1.0);
            let align_cell = |d: gpui::Div, c: usize| match aligns
                .get(c)
                .copied()
                .unwrap_or(crate::ui::text_input::table::Align::Left)
            {
                crate::ui::text_input::table::Align::Left => d.text_left(),
                crate::ui::text_input::table::Align::Center => d.text_center(),
                crate::ui::text_input::table::Align::Right => d.text_right(),
            };
            let zebra = t.table_zebra_bg();

            let mut tbl = div()
                .flex()
                .flex_col()
                .w_full()
                .my(px(10.0))
                .rounded(px(RADIUS_M))
                .border_1()
                .border_color(t.border_subtle)
                .bg(t.surface)
                .overflow_hidden();
            let mut hdr_row = div()
                .flex()
                .items_stretch()
                .w_full()
                .bg(t.table_header_bg())
                .border_b_1()
                .border_color(t.border_default);
            for (c, &col_w) in widths.iter().enumerate().take(col_count) {
                let cell = header.get(c).map(String::as_str).unwrap_or("");
                let frac = col_w / total_w;
                key_seq += 1;
                hdr_row = hdr_row.child(align_cell(
                    div()
                        .w(relative(frac))
                        .min_w_0()
                        .px(px(10.0))
                        .py(px(7.0))
                        .text_size(px((body_sz - 1.5).max(12.0)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.tx)
                        .when(c > 0, |d| d.border_l_1().border_color(t.border_subtle))
                        .child(render_inline(cell, &t, t.tx, &body_family, key_seq)),
                    c,
                ));
            }
            tbl = tbl.child(hdr_row);
            for (r_idx, row_cells) in data_rows.iter().enumerate() {
                let mut r_el = div()
                    .flex()
                    .items_stretch()
                    .w_full()
                    .when(r_idx > 0, |d| d.border_t_1().border_color(t.border_subtle))
                    .when(r_idx % 2 == 1, |d| d.bg(zebra));
                for (c, &col_w) in widths.iter().enumerate().take(col_count) {
                    let cell = row_cells.get(c).map(String::as_str).unwrap_or("");
                    let frac = col_w / total_w;
                    key_seq += 1;
                    r_el = r_el.child(align_cell(
                        div()
                            .w(relative(frac))
                            .min_w_0()
                            .px(px(10.0))
                            .py(px(7.0))
                            .text_size(px((body_sz - 1.5).max(12.0)))
                            .text_color(t.tx2)
                            .when(c > 0, |d| d.border_l_1().border_color(t.border_subtle))
                            .child(render_inline(cell, &t, t.tx2, &body_family, key_seq)),
                        c,
                    ));
                }
                tbl = tbl.child(r_el);
            }
            out.push(tbl.into_any_element());
            continue;
        }

        // Blockquote
        if trimmed.starts_with('>') {
            let mut q_lines: Vec<&str> = Vec::new();
            while i < lines.len() {
                let l = lines[i].trim_start();
                if let Some(rest) = l.strip_prefix("> ").or_else(|| l.strip_prefix('>')) {
                    q_lines.push(rest);
                    i += 1;
                } else {
                    break;
                }
            }
            let mut q_box = div()
                .flex()
                .flex_col()
                .w_full()
                .gap(px(4.0))
                .my(px(10.0))
                .pl(px(14.0))
                .pr(px(12.0))
                .py(px(10.0))
                .rounded_r(px(RADIUS_M))
                .bg(t.input_bg)
                .border_l_2()
                .border_color(t.ac_line);
            for ql in q_lines {
                if ql.trim().is_empty() {
                    q_box = q_box.child(div().h(px(4.0)));
                } else {
                    key_seq += 1;
                    q_box = q_box.child(
                        div()
                            .text_size(px(body_sz))
                            .line_height(relative(lh))
                            .text_color(t.tx2)
                            .child(render_inline(ql, &t, t.tx2, &body_family, key_seq)),
                    );
                }
            }
            out.push(q_box.into_any_element());
            continue;
        }

        // Unordered list item
        if let Some((indent, rest)) = unordered_item(line) {
            key_seq += 1;
            out.push(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.0))
                    .w_full()
                    .pl(px(8.0 + indent as f32 * 18.0))
                    .my(px(2.5))
                    .child(
                        div()
                            .mt(px(body_sz * 0.56))
                            .size(px(5.0))
                            .flex_none()
                            .rounded_full()
                            .bg(t.ac_line),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(body_sz))
                            .line_height(relative(lh))
                            .text_color(t.tx)
                            .child(render_inline(rest, &t, t.tx, &body_family, key_seq)),
                    )
                    .into_any_element(),
            );
            i += 1;
            continue;
        }

        // Ordered list item
        if let Some((indent, num, rest)) = ordered_item(line) {
            key_seq += 1;
            out.push(
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.0))
                    .w_full()
                    .pl(px(8.0 + indent as f32 * 18.0))
                    .my(px(2.5))
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(18.0))
                            .text_size(px(body_sz))
                            .line_height(relative(lh))
                            .text_color(t.tx3)
                            .child(SharedString::from(format!("{num}."))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(body_sz))
                            .line_height(relative(lh))
                            .text_color(t.tx)
                            .child(render_inline(rest, &t, t.tx, &body_family, key_seq)),
                    )
                    .into_any_element(),
            );
            i += 1;
            continue;
        }

        // Regular paragraph (merge consecutive plain lines into one clean block).
        let mut para = String::from(trimmed);
        i += 1;
        while i < lines.len() {
            let nl = lines[i].trim_end();
            let nt = nl.trim_start();
            if nt.is_empty()
                || nt.starts_with("```")
                || nt.starts_with('>')
                || heading_level(nt).is_some()
                || parse_standalone_image(nt).is_some()
                || unordered_item(nl).is_some()
                || ordered_item(nl).is_some()
                || matches!(nt, "---" | "***" | "___")
                || (nt.starts_with('|') && nt.ends_with('|'))
            {
                break;
            }
            para.push(' ');
            para.push_str(nt);
            i += 1;
        }
        key_seq += 1;
        out.push(
            div()
                .w_full()
                .mb(px(12.0))
                .text_size(px(body_sz))
                .line_height(relative(lh))
                .text_color(t.tx)
                .child(render_inline(&para, &t, t.tx, &body_family, key_seq))
                .into_any_element(),
        );
    }

    out
}

fn render_remote_image(
    app: &RustdianApp,
    t: &ActiveTheme,
    url: &str,
    alt: &str,
    key: u64,
) -> AnyElement {
    let url_open = url.to_string();
    match app.ext.miniflux.image_cache.get(url) {
        Some(RemoteImageState::Ready {
            path,
            width,
            height,
        }) => {
            let (fit_w, fit_h) =
                fit_image_size(*width, *height, READER_IMG_MAX_W, READER_IMG_MAX_H);
            let mut col = div()
                .flex()
                .flex_col()
                .items_center()
                .w_full()
                .my(px(12.0))
                .gap(px(6.0))
                .child(
                    div()
                        .id(ElementId::NamedInteger(SharedString::from("mf_img"), key))
                        .cursor_pointer()
                        .rounded(px(RADIUS_M))
                        .overflow_hidden()
                        .border_1()
                        .border_color(t.border_subtle)
                        .bg(t.input_bg)
                        .on_click(move |_, _, cx| {
                            if is_openable_url(&url_open) {
                                cx.open_url(&url_open);
                            }
                        })
                        .child(
                            img(path.clone())
                                .w(px(fit_w))
                                .h(px(fit_h))
                                .object_fit(ObjectFit::Contain),
                        ),
                );
            if !alt.is_empty() {
                col = col.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.tx3)
                        .child(SharedString::from(alt.to_string())),
                );
            }
            col.into_any_element()
        }
        Some(RemoteImageState::Loading) => div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .w_full()
            .h(px(96.0))
            .my(px(12.0))
            .rounded(px(RADIUS_M))
            .bg(t.input_bg)
            .border_1()
            .border_color(t.border_subtle)
            .child(spinner_colored(format!("mf-img-spin-{key}"), 15.0, t.ac))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(t.tx3)
                    .child(SharedString::from(crate::t!("miniflux-img-loading"))),
            )
            .into_any_element(),
        _ => div()
            .id(ElementId::NamedInteger(
                SharedString::from("mf_img_fail"),
                key,
            ))
            .flex()
            .items_center()
            .gap(px(10.0))
            .w_full()
            .px(px(14.0))
            .py(px(12.0))
            .my(px(12.0))
            .rounded(px(RADIUS_M))
            .bg(t.input_bg)
            .border_1()
            .border_color(t.border_subtle)
            .cursor_pointer()
            .hover(|s| s.border_color(t.ac_line))
            .on_click(move |_, _, cx| {
                if is_openable_url(&url_open) {
                    cx.open_url(&url_open);
                }
            })
            .child(icon("photo", 18.0, t.tx3))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.tx2)
                            .child(SharedString::from(crate::t!("miniflux-img-failed"))),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(t.ac)
                            .truncate()
                            .child(SharedString::from(shorten_display_url(url, 72))),
                    ),
            )
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_links_and_inline_styles() {
        let spans = parse_inline_spans(
            "See [Docs](https://example.com/docs), <https://rust-lang.org>, **bold**, *em*, ~~old~~, `code`, and https://a.co/x.",
        );
        assert!(spans.iter().any(|s| s.style == SpanStyle::Link
            && s.text == "Docs"
            && s.url.as_deref() == Some("https://example.com/docs")));
        assert!(spans.iter().any(
            |s| s.style == SpanStyle::Link && s.url.as_deref() == Some("https://rust-lang.org")
        ));
        assert!(
            spans
                .iter()
                .any(|s| s.style == SpanStyle::Link && s.url.as_deref() == Some("https://a.co/x"))
        );
        assert!(
            spans
                .iter()
                .any(|s| s.style == SpanStyle::Bold && s.text == "bold")
        );
        assert!(
            spans
                .iter()
                .any(|s| s.style == SpanStyle::Italic && s.text == "em")
        );
        assert!(
            spans
                .iter()
                .any(|s| s.style == SpanStyle::Strike && s.text == "old")
        );
        assert!(
            spans
                .iter()
                .any(|s| s.style == SpanStyle::Code && s.text == "code")
        );
    }

    #[test]
    fn extracts_standalone_images_and_skips_code_fences() {
        let md = "Intro\n\n![Cover](https://cdn.example.com/a.jpg)\n\n```md\n![Fake](https://example.com/fake.png)\n```\n";
        let urls = extract_image_urls(md);
        assert_eq!(urls, vec!["https://cdn.example.com/a.jpg"]);
    }

    #[test]
    fn fit_image_size_preserves_ratio_without_upscaling() {
        assert_eq!(fit_image_size(200, 100, 660.0, 480.0), (200.0, 100.0));
        let (w, h) = fit_image_size(1320, 660, 660.0, 480.0);
        assert!((w - 660.0).abs() < 0.1);
        assert!((h - 330.0).abs() < 0.1);
    }

    #[test]
    fn extract_table_block_supports_outer_pipeless_align_and_escaped_pipe() {
        let lines = vec![
            "功能 | 数量 | 说明",
            "--- | :---: | ---: ",
            "导出 | 2 | 支持 a\\|b",
            "同步 | 3 | WebDAV",
            "",
            "后文",
        ];
        let table = extract_table_block(&lines, 0).expect("should parse outer-pipe-less table");
        assert_eq!(table.next_line, 4);
        assert_eq!(
            table.aligns,
            vec![
                crate::ui::text_input::table::Align::Left,
                crate::ui::text_input::table::Align::Center,
                crate::ui::text_input::table::Align::Right,
            ]
        );
        assert_eq!(table.headers, vec!["功能", "数量", "说明"]);
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[0][2], "支持 a|b");
    }
}
