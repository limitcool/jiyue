//! Platform-friendly rich-text HTML export with full inline styles.
//!
//! Designed for pasting directly into WeChat Official Accounts, Zhihu, Feishu, and similar
//! editors that strip `<style>` blocks and class-based stylesheets. Reuses
//! [`super::render::render_markdown`] so Markdown/Jiyue syntax, XSS escaping, safe URL scheme
//! filtering, syntax highlighting, and `jiyue-enc` ciphertext redaction share one SSOT pipeline.

use super::render::{Cx, State, render_markdown};
use super::{ExportCtx, esc};

/// Visual preset for inline-styled rich-text export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RichTextStyle {
    /// Warm rice-paper surface with pine-teal accents matching Jiyue Paper.
    #[default]
    JiyuePaper,
    /// Crisp white surface with neutral slate borders suited for Zhihu and Feishu.
    CleanMinimal,
}

struct Palette {
    section: &'static str,
    h1: &'static str,
    h2: &'static str,
    h3: &'static str,
    h4: &'static str,
    h5: &'static str,
    h6: &'static str,
    p: &'static str,
    blockquote: &'static str,
    pre: &'static str,
    code_inline: &'static str,
    code_in_pre: &'static str,
    table: &'static str,
    thead: &'static str,
    tbody: &'static str,
    tr: &'static str,
    th: &'static str,
    td: &'static str,
    ul: &'static str,
    ol: &'static str,
    li: &'static str,
    a: &'static str,
    a_missing: &'static str,
    hr: &'static str,
    img: &'static str,
    strong: &'static str,
    em: &'static str,
    del: &'static str,
    mark: &'static str,
    tag: &'static str,
    embed: &'static str,
    math_inline: &'static str,
    math_block: &'static str,
    mermaid: &'static str,
    enc_card: &'static str,
    enc_icon: &'static str,
    enc_copy: &'static str,
    enc_title: &'static str,
    enc_sub: &'static str,
    callout_base: &'static str,
    callout_warn: &'static str,
    callout_danger: &'static str,
    callout_ok: &'static str,
    callout_quote: &'static str,
    callout_title: &'static str,
    callout_body: &'static str,
    footnotes: &'static str,
    footnote_ref: &'static str,
    footnote_def: &'static str,
    tok_kw: &'static str,
    tok_str: &'static str,
    tok_com: &'static str,
    tok_num: &'static str,
    tok_fn: &'static str,
}

const PAPER_PALETTE: Palette = Palette {
    section: "background-color:#fbf8f1;color:#1c1917;font-family:-apple-system,BlinkMacSystemFont,\"PingFang SC\",\"Hiragino Sans GB\",\"Microsoft YaHei\",\"Noto Sans CJK SC\",\"Source Han Sans SC\",sans-serif;font-size:15px;line-height:1.82;letter-spacing:0.015em;padding:24px 20px;border-radius:10px;word-wrap:break-word;overflow-wrap:break-word;",
    h1: "font-size:24px;font-weight:700;line-height:1.35;color:#1c1917;margin:24px 0 14px;padding-bottom:8px;border-bottom:2px solid #0f766e;",
    h2: "font-size:20px;font-weight:700;line-height:1.38;color:#0f766e;margin:24px 0 12px;padding-bottom:6px;border-bottom:1px solid rgba(15,118,110,0.28);",
    h3: "font-size:17px;font-weight:650;line-height:1.42;color:#1c1917;margin:20px 0 10px;",
    h4: "font-size:15.5px;font-weight:650;line-height:1.45;color:#292524;margin:16px 0 8px;",
    h5: "font-size:15px;font-weight:600;line-height:1.5;color:#44403c;margin:14px 0 6px;",
    h6: "font-size:14px;font-weight:600;line-height:1.5;color:#57534e;margin:12px 0 6px;",
    p: "margin:0 0 14px;font-size:15px;line-height:1.82;color:#1c1917;",
    blockquote: "margin:16px 0;padding:12px 16px;background-color:#f5efe2;border-left:4px solid #0f766e;border-radius:0 8px 8px 0;color:#57534e;font-size:14.5px;line-height:1.75;",
    pre: "margin:16px 0;padding:14px 16px;background-color:#f3ede0;border:1px solid rgba(28,25,23,0.10);border-radius:8px;overflow-x:auto;font-family:ui-monospace,\"Cascadia Code\",\"JetBrains Mono\",Consolas,\"Sarasa Mono SC\",monospace;font-size:13.5px;line-height:1.62;color:#1c1917;white-space:pre;",
    code_inline: "background-color:#f3ede0;border:1px solid rgba(28,25,23,0.09);border-radius:4px;padding:1px 5px;font-family:ui-monospace,\"Cascadia Code\",\"JetBrains Mono\",Consolas,\"Sarasa Mono SC\",monospace;font-size:0.88em;color:#0f766e;",
    code_in_pre: "background:transparent;border:none;padding:0;font-family:ui-monospace,\"Cascadia Code\",\"JetBrains Mono\",Consolas,\"Sarasa Mono SC\",monospace;font-size:inherit;color:inherit;",
    table: "width:100%;border-collapse:collapse;margin:16px 0;font-size:14px;line-height:1.6;color:#1c1917;",
    thead: "background-color:#f5efe2;",
    tbody: "background-color:#ffffff;",
    tr: "border-bottom:1px solid rgba(28,25,23,0.12);",
    th: "border:1px solid rgba(28,25,23,0.14);background-color:#f5efe2;color:#1c1917;font-weight:600;padding:8px 12px;text-align:left;vertical-align:top;",
    td: "border:1px solid rgba(28,25,23,0.12);padding:8px 12px;color:#292524;vertical-align:top;",
    ul: "margin:12px 0 14px;padding-left:24px;color:#1c1917;list-style-type:disc;",
    ol: "margin:12px 0 14px;padding-left:24px;color:#1c1917;list-style-type:decimal;",
    li: "margin:5px 0;line-height:1.78;color:#1c1917;",
    a: "color:#0f766e;text-decoration:underline;text-underline-offset:3px;word-break:break-word;",
    a_missing: "color:#78716c;border-bottom:1px dashed #78716c;",
    hr: "border:none;border-top:1px solid rgba(28,25,23,0.14);margin:26px 0;",
    img: "max-width:100%;height:auto;display:block;margin:16px auto;border-radius:8px;",
    strong: "font-weight:700;color:#1c1917;",
    em: "font-style:italic;color:#292524;",
    del: "text-decoration:line-through;color:#78716c;",
    mark: "background-color:rgba(245,197,66,0.38);color:#1c1917;padding:1px 4px;border-radius:4px;",
    tag: "display:inline-block;background-color:rgba(15,118,110,0.10);color:#0f766e;border:1px solid rgba(15,118,110,0.28);border-radius:999px;padding:1px 8px;font-size:13px;font-weight:500;",
    embed: "margin:16px 0;padding:12px 16px;background-color:#ffffff;border:1px solid rgba(28,25,23,0.12);border-left:3px solid rgba(15,118,110,0.45);border-radius:8px;",
    math_inline: "font-family:\"Cambria Math\",\"STIX Two Math\",Georgia,serif;color:#1c1917;",
    math_block: "margin:16px 0;text-align:center;font-family:\"Cambria Math\",\"STIX Two Math\",Georgia,serif;overflow-x:auto;",
    mermaid: "margin:16px 0;text-align:center;overflow-x:auto;",
    enc_card: "display:flex;align-items:center;gap:12px;margin:16px 0;padding:12px 16px;background-color:#ffffff;border:1px solid rgba(15,118,110,0.32);border-radius:10px;",
    enc_icon: "display:inline-block;width:32px;height:32px;line-height:32px;text-align:center;background-color:rgba(15,118,110,0.10);border:1px solid rgba(15,118,110,0.28);border-radius:8px;font-size:15px;flex-shrink:0;",
    enc_copy: "flex:1;min-width:0;",
    enc_title: "font-size:14px;font-weight:600;color:#1c1917;line-height:1.4;",
    enc_sub: "font-size:12.5px;color:#78716c;line-height:1.45;margin-top:2px;",
    callout_base: "margin:16px 0;padding:12px 16px;background-color:#f4f1e8;border:1px solid rgba(28,25,23,0.08);border-left:4px solid #0f766e;border-radius:8px;",
    callout_warn: "margin:16px 0;padding:12px 16px;background-color:#fdf6e7;border:1px solid rgba(201,122,22,0.22);border-left:4px solid #c97a16;border-radius:8px;",
    callout_danger: "margin:16px 0;padding:12px 16px;background-color:#fef2f2;border:1px solid rgba(220,38,38,0.20);border-left:4px solid #dc2626;border-radius:8px;",
    callout_ok: "margin:16px 0;padding:12px 16px;background-color:#f0fdf4;border:1px solid rgba(21,128,61,0.20);border-left:4px solid #15803d;border-radius:8px;",
    callout_quote: "margin:16px 0;padding:12px 16px;background-color:#f5efe2;border:1px solid rgba(28,25,23,0.08);border-left:4px solid rgba(15,118,110,0.42);border-radius:8px;",
    callout_title: "font-weight:650;font-size:14.5px;color:#1c1917;margin:0 0 6px;",
    callout_body: "font-size:14.5px;color:#44403c;line-height:1.72;",
    footnotes: "margin-top:28px;padding-top:12px;border-top:1px solid rgba(28,25,23,0.14);font-size:13.5px;color:#57534e;",
    footnote_ref: "font-size:11.5px;vertical-align:super;color:#0f766e;",
    footnote_def: "margin:4px 0;line-height:1.6;color:#57534e;",
    tok_kw: "color:#0f766e;",
    tok_str: "color:#b4531a;",
    tok_com: "color:#78716c;font-style:italic;",
    tok_num: "color:#1d4ed8;",
    tok_fn: "color:#7c3aed;",
};

const MINIMAL_PALETTE: Palette = Palette {
    section: "background-color:#ffffff;color:#1f2328;font-family:-apple-system,BlinkMacSystemFont,\"Segoe UI\",\"PingFang SC\",\"Hiragino Sans GB\",\"Microsoft YaHei\",\"Noto Sans CJK SC\",sans-serif;font-size:15px;line-height:1.75;padding:16px 4px;word-wrap:break-word;overflow-wrap:break-word;",
    h1: "font-size:24px;font-weight:700;line-height:1.3;color:#1f2328;margin:22px 0 12px;padding-bottom:6px;border-bottom:1px solid #d8dee4;",
    h2: "font-size:20px;font-weight:650;line-height:1.35;color:#1f2328;margin:20px 0 10px;padding-bottom:5px;border-bottom:1px solid #eaeef2;",
    h3: "font-size:17px;font-weight:600;line-height:1.4;color:#1f2328;margin:18px 0 8px;",
    h4: "font-size:15.5px;font-weight:600;line-height:1.42;color:#1f2328;margin:14px 0 6px;",
    h5: "font-size:14.5px;font-weight:600;line-height:1.45;color:#3d444d;margin:12px 0 6px;",
    h6: "font-size:13.5px;font-weight:600;line-height:1.45;color:#656d76;margin:12px 0 6px;",
    p: "margin:0 0 12px;font-size:15px;line-height:1.75;color:#1f2328;",
    blockquote: "margin:14px 0;padding:8px 14px;background-color:#f6f8fa;border-left:3px solid #d0d7de;color:#59636e;font-size:14.5px;line-height:1.7;",
    pre: "margin:14px 0;padding:12px 14px;background-color:#f6f8fa;border:1px solid #d8dee4;border-radius:6px;overflow-x:auto;font-family:ui-monospace,SFMono-Regular,\"SF Mono\",Menlo,Consolas,monospace;font-size:13px;line-height:1.55;color:#1f2328;white-space:pre;",
    code_inline: "background-color:#eff1f3;border:1px solid #e1e4e8;border-radius:4px;padding:1px 4px;font-family:ui-monospace,SFMono-Regular,\"SF Mono\",Menlo,Consolas,monospace;font-size:0.88em;color:#1f2328;",
    code_in_pre: "background:transparent;border:none;padding:0;font-family:ui-monospace,SFMono-Regular,\"SF Mono\",Menlo,Consolas,monospace;font-size:inherit;color:inherit;",
    table: "width:100%;border-collapse:collapse;margin:14px 0;font-size:14px;line-height:1.55;color:#1f2328;",
    thead: "background-color:#f6f8fa;",
    tbody: "background-color:#ffffff;",
    tr: "border-bottom:1px solid #d8dee4;",
    th: "border:1px solid #d0d7de;background-color:#f6f8fa;color:#1f2328;font-weight:600;padding:7px 12px;text-align:left;vertical-align:top;",
    td: "border:1px solid #d0d7de;padding:7px 12px;color:#1f2328;vertical-align:top;",
    ul: "margin:10px 0 12px;padding-left:22px;color:#1f2328;list-style-type:disc;",
    ol: "margin:10px 0 12px;padding-left:22px;color:#1f2328;list-style-type:decimal;",
    li: "margin:4px 0;line-height:1.72;color:#1f2328;",
    a: "color:#0969da;text-decoration:none;word-break:break-word;",
    a_missing: "color:#656d76;border-bottom:1px dashed #656d76;",
    hr: "border:none;border-top:1px solid #d8dee4;margin:22px 0;",
    img: "max-width:100%;height:auto;display:block;margin:14px auto;border-radius:4px;",
    strong: "font-weight:650;color:#1f2328;",
    em: "font-style:italic;color:#1f2328;",
    del: "text-decoration:line-through;color:#656d76;",
    mark: "background-color:#fff8c5;color:#1f2328;padding:1px 3px;border-radius:3px;",
    tag: "display:inline-block;background-color:#ddf4ff;color:#0969da;border:1px solid #b6e3ff;border-radius:999px;padding:1px 7px;font-size:12.5px;font-weight:500;",
    embed: "margin:14px 0;padding:10px 14px;background-color:#f6f8fa;border:1px solid #d8dee4;border-left:3px solid #0969da;border-radius:6px;",
    math_inline: "font-family:\"Cambria Math\",\"STIX Two Math\",Georgia,serif;color:#1f2328;",
    math_block: "margin:14px 0;text-align:center;font-family:\"Cambria Math\",\"STIX Two Math\",Georgia,serif;overflow-x:auto;",
    mermaid: "margin:14px 0;text-align:center;overflow-x:auto;",
    enc_card: "display:flex;align-items:center;gap:10px;margin:14px 0;padding:10px 14px;background-color:#f6f8fa;border:1px solid #d0d7de;border-radius:6px;",
    enc_icon: "display:inline-block;width:28px;height:28px;line-height:28px;text-align:center;background-color:#eaeef2;border:1px solid #d0d7de;border-radius:6px;font-size:14px;flex-shrink:0;",
    enc_copy: "flex:1;min-width:0;",
    enc_title: "font-size:13.5px;font-weight:600;color:#1f2328;line-height:1.4;",
    enc_sub: "font-size:12px;color:#656d76;line-height:1.45;margin-top:2px;",
    callout_base: "margin:14px 0;padding:10px 14px;background-color:#f6f8fa;border:1px solid #d8dee4;border-left:3px solid #0969da;border-radius:6px;",
    callout_warn: "margin:14px 0;padding:10px 14px;background-color:#fff8c5;border:1px solid #ead892;border-left:3px solid #9a6700;border-radius:6px;",
    callout_danger: "margin:14px 0;padding:10px 14px;background-color:#ffebe9;border:1px solid #ffcecb;border-left:3px solid #cf222e;border-radius:6px;",
    callout_ok: "margin:14px 0;padding:10px 14px;background-color:#dafbe1;border:1px solid #aceebb;border-left:3px solid #1a7f37;border-radius:6px;",
    callout_quote: "margin:14px 0;padding:10px 14px;background-color:#f6f8fa;border:1px solid #d8dee4;border-left:3px solid #8c959f;border-radius:6px;",
    callout_title: "font-weight:600;font-size:14px;color:#1f2328;margin:0 0 4px;",
    callout_body: "font-size:14px;color:#1f2328;line-height:1.68;",
    footnotes: "margin-top:24px;padding-top:10px;border-top:1px solid #d8dee4;font-size:13px;color:#656d76;",
    footnote_ref: "font-size:11px;vertical-align:super;color:#0969da;",
    footnote_def: "margin:4px 0;line-height:1.55;color:#656d76;",
    tok_kw: "color:#cf222e;",
    tok_str: "color:#0a3069;",
    tok_com: "color:#6e7781;font-style:italic;",
    tok_num: "color:#0550ae;",
    tok_fn: "color:#8250df;",
};

/// Exports a Markdown note (with optional YAML frontmatter) as a self-contained HTML `<section>`
/// fragment where every semantic element uses inline `style="..."` declarations and zero `<style>`
/// tags.
///
/// YAML frontmatter is always stripped, and `jiyue-enc` fenced blocks are replaced by a
/// no-ciphertext placeholder card matching `jiyue-export`'s HTML renderer.
pub fn export_note_richtext(markdown: &str, ctx: &ExportCtx<'_>, style: RichTextStyle) -> String {
    let (_frontmatter, body_start) = jiyue_md::frontmatter::split(markdown);
    let body_src = markdown.get(body_start..).unwrap_or(markdown);

    let cx = Cx { ctx, depth: 0 };
    let mut state = State::default();
    let rendered = render_markdown(body_src, &cx, &mut state);

    let palette = match style {
        RichTextStyle::JiyuePaper => &PAPER_PALETTE,
        RichTextStyle::CleanMinimal => &MINIMAL_PALETTE,
    };
    let styled_body = inject_inline_styles(&rendered, palette);
    format!(
        "<section style=\"{}\">\n{}</section>",
        palette.section, styled_body
    )
}

fn inject_inline_styles(html: &str, p: &Palette) -> String {
    let mut out = String::with_capacity(html.len() + html.len() / 2);
    let bytes = html.as_bytes();
    let mut i = 0usize;
    let mut pre_depth = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if html[i..].starts_with("<!--") {
                if let Some(end) = html[i + 4..].find("-->") {
                    let stop = i + 4 + end + 3;
                    out.push_str(&html[i..stop]);
                    i = stop;
                    continue;
                }
                out.push_str(&html[i..]);
                break;
            }
            if let Some(close_rel) = find_tag_end(&html[i..]) {
                let raw_tag = &html[i + 1..i + close_rel];
                let next_i = i + close_rel + 1;
                if let Some(replacement) = rewrite_tag(raw_tag, p, &mut pre_depth, &html[next_i..])
                {
                    out.push_str(&replacement.html);
                    i = next_i + replacement.skip_bytes;
                } else {
                    out.push_str(&html[i..next_i]);
                    i = next_i;
                }
                continue;
            }
        }
        let next_lt = html[i..].find('<').unwrap_or(html.len() - i);
        out.push_str(&html[i..i + next_lt]);
        i += next_lt;
    }

    out
}

struct TagRewrite {
    html: String,
    skip_bytes: usize,
}

fn rewrite_tag(
    raw_tag: &str,
    p: &Palette,
    pre_depth: &mut usize,
    after: &str,
) -> Option<TagRewrite> {
    let trimmed = raw_tag.trim();
    if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('?') {
        return None;
    }
    if let Some(close_rest) = trimmed.strip_prefix('/') {
        let name = close_rest
            .split(|c: char| c.is_ascii_whitespace())
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if name == "pre" {
            *pre_depth = pre_depth.saturating_sub(1);
        }
        return None;
    }

    let self_closing = trimmed.ends_with('/');
    let inner = if self_closing {
        trimmed[..trimmed.len() - 1].trim()
    } else {
        trimmed
    };
    let name_end = inner
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(inner.len());
    let name = inner[..name_end].to_ascii_lowercase();
    let attr_str = &inner[name_end..];

    let ParsedAttrs {
        classes,
        existing_style,
        others: other_attrs,
    } = split_style_and_attrs(attr_str);

    // Replace the inline SVG icon inside the encrypted-block placeholder with a Unicode lock
    // glyph so platforms that strip `<svg>` (e.g. WeChat Official Accounts) still show an icon.
    if name == "span"
        && has_class(&classes, "jiyue-enc-icon")
        && let Some(end_span) = after.find("</span>")
    {
        return Some(TagRewrite {
            html: format!("<span style=\"{}\">&#128274;</span>", p.enc_icon),
            skip_bytes: end_span + "</span>".len(),
        });
    }

    let base_style = resolve_tag_style(&name, &classes, *pre_depth > 0, p);
    if name == "pre" && !self_closing {
        *pre_depth += 1;
    }
    let base = base_style?;

    let merged_style = match existing_style {
        Some(existing) if !existing.trim().is_empty() => {
            let left = base.trim_end_matches(';');
            let right = existing.trim().trim_start_matches(';');
            format!("{left};{right}")
        }
        _ => base.to_string(),
    };

    let mut out = String::with_capacity(raw_tag.len() + merged_style.len() + 16);
    out.push('<');
    out.push_str(&name);
    for (k, v) in other_attrs {
        out.push(' ');
        out.push_str(&k);
        if let Some(val) = v {
            out.push_str("=\"");
            out.push_str(&esc(&val));
            out.push('"');
        }
    }
    out.push_str(" style=\"");
    out.push_str(&esc(&merged_style));
    out.push('"');
    if self_closing {
        out.push_str(" /");
    }
    out.push('>');
    Some(TagRewrite {
        html: out,
        skip_bytes: 0,
    })
}

fn resolve_tag_style(
    name: &str,
    classes: &[String],
    in_pre: bool,
    p: &Palette,
) -> Option<&'static str> {
    match name {
        "h1" => Some(p.h1),
        "h2" => Some(p.h2),
        "h3" => Some(p.h3),
        "h4" => Some(p.h4),
        "h5" => Some(p.h5),
        "h6" => Some(p.h6),
        "p" => Some(p.p),
        "blockquote" => Some(p.blockquote),
        "pre" => Some(p.pre),
        "code" => Some(if in_pre { p.code_in_pre } else { p.code_inline }),
        "table" => Some(p.table),
        "thead" => Some(p.thead),
        "tbody" => Some(p.tbody),
        "tr" => Some(p.tr),
        "th" => Some(p.th),
        "td" => Some(p.td),
        "ul" => Some(p.ul),
        "ol" => Some(p.ol),
        "li" => {
            if has_class(classes, "footnote-definition") {
                Some(p.footnote_def)
            } else {
                Some(p.li)
            }
        }
        "a" => Some(p.a),
        "hr" => Some(p.hr),
        "img" => Some(p.img),
        "strong" | "b" => Some(p.strong),
        "em" | "i" => Some(p.em),
        "del" | "s" => Some(p.del),
        "mark" => Some(p.mark),
        "sup" => has_class(classes, "footnote-reference").then_some(p.footnote_ref),
        "section" => has_class(classes, "footnotes").then_some(p.footnotes),
        "span" => {
            if has_class(classes, "jiyue-tag") {
                Some(p.tag)
            } else if has_class(classes, "jiyue-missing") {
                Some(p.a_missing)
            } else if has_class(classes, "jiyue-math") {
                Some(p.math_inline)
            } else if has_class(classes, "tok-kw") {
                Some(p.tok_kw)
            } else if has_class(classes, "tok-str") {
                Some(p.tok_str)
            } else if has_class(classes, "tok-com") {
                Some(p.tok_com)
            } else if has_class(classes, "tok-num") {
                Some(p.tok_num)
            } else if has_class(classes, "tok-fn") {
                Some(p.tok_fn)
            } else {
                None
            }
        }
        "div" => {
            if has_class(classes, "jiyue-enc-placeholder") {
                Some(p.enc_card)
            } else if has_class(classes, "jiyue-enc-copy") {
                Some(p.enc_copy)
            } else if has_class(classes, "jiyue-enc-title") {
                Some(p.enc_title)
            } else if has_class(classes, "jiyue-enc-sub") {
                Some(p.enc_sub)
            } else if has_class(classes, "jiyue-embed") {
                Some(p.embed)
            } else if has_class(classes, "jiyue-math-block") {
                Some(p.math_block)
            } else if has_class(classes, "jiyue-mermaid") {
                Some(p.mermaid)
            } else if has_class(classes, "callout-title") {
                Some(p.callout_title)
            } else if has_class(classes, "callout-body") {
                Some(p.callout_body)
            } else if has_class(classes, "callout") {
                if has_class(classes, "callout-warning") {
                    Some(p.callout_warn)
                } else if has_class(classes, "callout-danger") {
                    Some(p.callout_danger)
                } else if has_class(classes, "callout-success") || has_class(classes, "callout-tip")
                {
                    Some(p.callout_ok)
                } else if has_class(classes, "callout-quote") {
                    Some(p.callout_quote)
                } else {
                    Some(p.callout_base)
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

fn has_class(classes: &[String], needle: &str) -> bool {
    classes.iter().any(|c| c == needle)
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

struct ParsedAttrs {
    classes: Vec<String>,
    existing_style: Option<String>,
    others: Vec<(String, Option<String>)>,
}

/// Parses raw HTML attributes, extracting `class` tokens and any existing `style` value.
/// Already-escaped attribute entities (e.g. `&quot;`, `&amp;`) are unescaped only for
/// the minimal XML/HTML entities so re-escaping with `esc()` preserves exact text without
/// double-escaping.
fn split_style_and_attrs(raw: &str) -> ParsedAttrs {
    let mut classes = Vec::new();
    let mut existing_style = None;
    let mut others = Vec::new();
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
                Some(unescape_basic_attr(v))
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                Some(unescape_basic_attr(&raw[v_start..i]))
            }
        } else {
            None
        };

        if key.is_empty() {
            continue;
        }
        if key == "style" {
            existing_style = val;
        } else {
            if key == "class"
                && let Some(ref c) = val
            {
                classes.extend(c.split_whitespace().map(str::to_string));
            }
            others.push((key, val));
        }
    }

    ParsedAttrs {
        classes,
        existing_style,
        others,
    }
}

fn unescape_basic_attr(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_links(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn injects_inline_styles_without_style_tag_and_strips_frontmatter() {
        let md = "---\ntitle: 隐藏属性\ntags: [a]\n---\n\n\
# 主标题\n\n\
## 次标题\n\n\
正文段落包含 **加粗**、[链接](https://example.com) 与 `inline()`。\n\n\
> 引用文字\n\n\
- 列表一\n- 列表二\n\n\
1. 步骤一\n2. 步骤二\n\n\
| 列A | 列B |\n|---|:-:|\n| 1 | 2 |\n\n\
```rust\nfn main() { let s = \"hi\"; }\n```\n\n\
---\n\n\
![配图](https://example.com/pic.png)\n";

        let ctx = ExportCtx::new("演示", &no_links);
        let html = export_note_richtext(md, &ctx, RichTextStyle::JiyuePaper);

        assert!(html.starts_with("<section style=\""));
        assert!(html.ends_with("</section>"));
        assert!(!html.contains("<style"), "must not emit <style> tags");
        assert!(!html.contains("隐藏属性"), "frontmatter must be stripped");

        for tag in [
            "<h1 ",
            "<h2 ",
            "<p ",
            "<blockquote ",
            "<pre ",
            "<code ",
            "<table ",
            "<th ",
            "<td ",
            "<ul ",
            "<ol ",
            "<li ",
            "<a ",
            "<hr ",
            "<img ",
        ] {
            assert!(html.contains(tag), "missing tag {tag} in:\n{html}");
        }
        assert!(html.contains("style=\""));
        assert!(
            html.contains("text-align: center"),
            "preserve GFM alignment"
        );
        assert!(
            html.contains("background:transparent"),
            "code inside pre must not look like inline pill"
        );
        assert!(
            html.contains("color:#0f766e"),
            "paper accent should appear inline"
        );
    }

    #[test]
    fn escapes_xss_payloads_and_neutralises_dangerous_links() {
        let md = "<script>alert(1)</script>\n\n\
<img src=x onerror=alert(1)>\n\n\
[恶意](javascript:alert(1))\n\n\
[正常](https://example.com/a?x=1&y=2)\n";
        let ctx = ExportCtx::new("安全", &no_links);
        let html = export_note_richtext(md, &ctx, RichTextStyle::CleanMinimal);

        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<img "));
        assert!(!html.to_ascii_lowercase().contains("javascript:alert"));
        assert!(html.contains("href=\"#\""));
        assert!(html.contains("href=\"https://example.com/a?x=1&amp;y=2\""));
    }

    #[test]
    fn redacts_encrypted_block_without_leaking_ciphertext() {
        let block = jiyue_core::enc::encrypt_block("绝密富文本明文-7749", "pw").unwrap();
        let md = format!("普通开头\n\n{block}\n\n普通结尾\n");
        let ctx = ExportCtx::new("密文测试", &no_links);
        let html = export_note_richtext(&md, &ctx, RichTextStyle::JiyuePaper);

        assert!(html.contains("普通开头"));
        assert!(html.contains("普通结尾"));
        assert!(html.contains("jiyue-enc-placeholder"));
        assert!(html.contains("&#128274;"));
        assert!(
            !html.contains("<svg"),
            "enc icon svg replaced for WeChat compatibility"
        );
        assert!(!html.contains("绝密富文本明文-7749"));
        assert!(!html.contains("salt:"));
        assert!(!html.contains("nonce:"));
        assert!(!html.contains("data:"));
    }

    #[test]
    fn styles_produce_distinct_inline_output() {
        let md = "# 标题\n\n> 引用\n\n[链接](https://example.com)\n";
        let ctx = ExportCtx::new("对比", &no_links);
        let paper = export_note_richtext(md, &ctx, RichTextStyle::JiyuePaper);
        let minimal = export_note_richtext(md, &ctx, RichTextStyle::CleanMinimal);

        assert_ne!(paper, minimal);
        assert!(paper.contains("#fbf8f1"));
        assert!(paper.contains("#0f766e"));
        assert!(minimal.contains("#ffffff"));
        assert!(minimal.contains("#0969da"));
    }
}
