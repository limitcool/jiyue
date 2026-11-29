//! Multi-language syntax highlighter for fenced code blocks powered by `syntect`,
//! with stateful multi-line block scanning and a TOML fallback.

use std::ops::Range;
use std::sync::OnceLock;

use gpui::{FontWeight, Hsla, SharedString, StyledText, TextRun, font};
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

use crate::theme::ActiveTheme;
use crate::ui::fonts::{self, Face};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tok {
    Plain,
    Kw,
    Str,
    Func,
    Comment,
    Ty,
}

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();

fn syntax_set() -> &'static SyntaxSet {
    SYNTAX_SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn resolve_syntax<'a>(ss: &'a SyntaxSet, lang: &str) -> Option<&'a SyntaxReference> {
    let raw = lang.trim().to_ascii_lowercase();
    if raw.is_empty() || matches!(raw.as_str(), "text" | "txt" | "plain" | "plaintext") {
        return None;
    }
    if let Some(syn) = ss.find_syntax_by_token(&raw) {
        return Some(syn);
    }
    let mapped = match raw.as_str() {
        "ts" | "tsx" | "typescript" | "mjs" | "cjs" | "jsx" => "js",
        "py3" => "py",
        "golang" => "go",
        "zsh" | "fish" | "shell" | "pwsh" | "ps1" | "powershell" => "bash",
        "jsonc" => "json",
        "sqlite" | "postgres" | "postgresql" | "mysql" => "sql",
        "kt" | "kotlin" | "dart" | "swift" => "java",
        "yml" => "yaml",
        "ini" | "cfg" | "conf" => "ini",
        "cs" | "csharp" => "c#",
        _ => return None,
    };
    ss.find_syntax_by_token(mapped)
}

fn is_toml_fallback(ss: &SyntaxSet, lang: &str) -> bool {
    let raw = lang.trim().to_ascii_lowercase();
    raw == "toml" && ss.find_syntax_by_token("toml").is_none()
}

fn scope_to_tok(stack: &ScopeStack) -> Tok {
    // Check accumulated TextMate scopes from top/most-specific to base so nested tokens
    // (like JSON keys inside strings, or interpolations inside template strings) win accurately.
    let scopes: &[Scope] = stack.as_slice();
    let mut best = Tok::Plain;
    let mut is_key = false;
    for scope in scopes.iter().rev() {
        let s = scope.build_string();
        if s.starts_with("comment") {
            return Tok::Comment;
        }
        if s.starts_with("meta.mapping.key")
            || s.starts_with("meta.structure.dictionary.key")
            || s.starts_with("support.type.property-name")
        {
            is_key = true;
        }
        // Interpolation / embedded variable in strings or shell commands
        if s.starts_with("punctuation.section.embedded")
            || s.starts_with("variable.other.normal")
            || s.starts_with("variable.other.bracket")
            || s.starts_with("variable.parameter.positional")
        {
            return Tok::Ty;
        }
        // Decorators, HTML/XML tags & attributes, function defs/calls
        if s.starts_with("entity.name.tag")
            || s.starts_with("entity.other.attribute-name")
            || s.starts_with("meta.decorator")
            || s.starts_with("punctuation.definition.annotation")
            || s.starts_with("variable.annotation")
            || s.starts_with("entity.name.function")
            || s.starts_with("support.function")
            || s.starts_with("variable.function")
        {
            if best == Tok::Plain {
                best = Tok::Func;
            }
            continue;
        }
        if s.starts_with("string") {
            if best == Tok::Plain {
                best = Tok::Str;
            }
            continue;
        }
        if s.starts_with("keyword")
            || s.starts_with("storage")
            || s.starts_with("constant.language")
        {
            if best == Tok::Plain {
                best = Tok::Kw;
            }
            continue;
        }
        if s.starts_with("constant.numeric")
            || s.starts_with("entity.name.type")
            || s.starts_with("entity.name.class")
            || s.starts_with("entity.name.struct")
            || s.starts_with("entity.name.enum")
            || s.starts_with("entity.name.trait")
            || s.starts_with("entity.name.interface")
            || s.starts_with("support.type")
            || s.starts_with("support.class")
            || s.starts_with("markup.heading")
        {
            if best == Tok::Plain {
                best = Tok::Ty;
            }
            continue;
        }
    }
    if is_key {
        return Tok::Func;
    }
    best
}

fn push_tok(out: &mut Vec<(Range<usize>, Tok)>, r: Range<usize>, tok: Tok) {
    if r.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.1 == tok
        && last.0.end == r.start
    {
        last.0.end = r.end;
        return;
    }
    out.push((r, tok));
}

fn snap_char_boundary(s: &str, idx: usize) -> usize {
    let mut pos = idx.min(s.len());
    while pos > 0 && !s.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

/// Scans a quoted string starting at `start` (UTF-8 char boundary).
fn scan_quoted(line: &str, start: usize, quote: char) -> usize {
    let mut i = start + quote.len_utf8();
    while let Some(ch) = line.get(i..).and_then(|s| s.chars().next()) {
        i += ch.len_utf8();
        if ch == '\\' {
            if let Some(esc) = line.get(i..).and_then(|s| s.chars().next()) {
                i += esc.len_utf8();
            }
            continue;
        }
        if ch == quote {
            break;
        }
    }
    i.min(line.len())
}

/// Lightweight TOML highlighter fallback when `syntect` defaults do not bundle TOML.
fn tokenize_toml_line(line: &str) -> Vec<(Range<usize>, Tok)> {
    if line.is_empty() {
        return Vec::new();
    }
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out: Vec<(Range<usize>, Tok)> = Vec::new();

    let mut indent = 0usize;
    while indent < len && matches!(bytes[indent], b' ' | b'\t') {
        indent += 1;
    }
    let mut i = 0usize;
    if indent < len {
        if bytes[indent] == b'['
            && let Some(close) = line.get(indent..).and_then(|s| s.find(']'))
        {
            let end = indent
                + close
                + if bytes.get(indent + close + 1) == Some(&b']') {
                    2
                } else {
                    1
                };
            push_tok(&mut out, 0..indent, Tok::Plain);
            push_tok(&mut out, indent..end, Tok::Kw);
            i = end;
        } else {
            let mut j = indent;
            while j < len
                && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'_' | b'-' | b'.'))
            {
                j += 1;
            }
            if j > indent {
                let mut k = j;
                while k < len && matches!(bytes[k], b' ' | b'\t') {
                    k += 1;
                }
                if bytes.get(k) == Some(&b'=') {
                    push_tok(&mut out, 0..indent, Tok::Plain);
                    push_tok(&mut out, indent..j, Tok::Func);
                    push_tok(&mut out, j..k + 1, Tok::Plain);
                    i = k + 1;
                }
            }
        }
    }

    while i < len {
        let c = bytes[i];
        if c == b'#' {
            push_tok(&mut out, i..len, Tok::Comment);
            break;
        }
        if c == b'"' || c == b'\'' {
            let end = scan_quoted(line, i, c as char);
            push_tok(&mut out, i..end, Tok::Str);
            i = end;
            continue;
        }
        if c.is_ascii_digit()
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'))
        {
            let mut j = i;
            while j < len
                && (bytes[j].is_ascii_alphanumeric()
                    || matches!(bytes[j], b'_' | b'-' | b':' | b'.'))
            {
                j += 1;
            }
            push_tok(&mut out, i..j, Tok::Ty);
            i = j;
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let mut j = i;
            while j < len && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            let word = &line[i..j];
            let tok = if matches!(word, "true" | "false") {
                Tok::Kw
            } else {
                Tok::Plain
            };
            push_tok(&mut out, i..j, tok);
            i = j;
            continue;
        }
        let width = line[i..].chars().next().map_or(1, char::len_utf8);
        push_tok(&mut out, i..i + width, Tok::Plain);
        i += width;
    }
    out
}

/// Tokenizes a multi-line code block while preserving parser state across lines
/// (e.g. multi-line `/* ... */` comments, triple-quoted strings, heredocs).
/// Each returned inner vector strictly covers `0..line.len()` on valid UTF-8 boundaries.
pub fn tokenize_block(lines: &[&str], lang: &str) -> Vec<Vec<(Range<usize>, Tok)>> {
    let ss = syntax_set();
    if is_toml_fallback(ss, lang) {
        return lines.iter().map(|l| tokenize_toml_line(l)).collect();
    }
    let Some(syntax) = resolve_syntax(ss, lang) else {
        return lines
            .iter()
            .map(|l| {
                if l.is_empty() {
                    Vec::new()
                } else {
                    vec![(0..l.len(), Tok::Plain)]
                }
            })
            .collect();
    };

    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut result = Vec::with_capacity(lines.len());
    let mut buf = String::new();

    for &line in lines {
        if line.is_empty() {
            // Advance state across empty lines as well (`\n`).
            if let Ok(ops) = state.parse_line("\n", ss) {
                for (_, op) in ops {
                    let _ = stack.apply(&op);
                }
            }
            result.push(Vec::new());
            continue;
        }

        buf.clear();
        buf.reserve(line.len() + 1);
        buf.push_str(line);
        buf.push('\n');

        let line_len = line.len();
        let mut out: Vec<(Range<usize>, Tok)> = Vec::new();
        let mut cursor = 0usize;
        let mut cur_tok = scope_to_tok(&stack);

        match state.parse_line(&buf, ss) {
            Ok(ops) => {
                for (raw_pos, op) in ops {
                    let pos = snap_char_boundary(line, raw_pos);
                    if pos > cursor {
                        push_tok(&mut out, cursor..pos, cur_tok);
                        cursor = pos;
                    }
                    let _ = stack.apply(&op);
                    cur_tok = scope_to_tok(&stack);
                }
                if cursor < line_len {
                    push_tok(&mut out, cursor..line_len, cur_tok);
                }
            }
            Err(_) => {
                out.push((0..line_len, Tok::Plain));
            }
        }
        result.push(out);
    }

    result
}

/// Splits one line of code into coloured byte ranges using the language hint `lang`.
/// Guaranteed to cover `0..line.len()` contiguously on valid UTF-8 boundaries.
pub fn tokenize_lang(line: &str, lang: &str) -> Vec<(Range<usize>, Tok)> {
    tokenize_block(&[line], lang)
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// Splits one line of Rust code into coloured byte ranges. Ranges cover the whole line.
pub fn tokenize(line: &str) -> Vec<(Range<usize>, Tok)> {
    tokenize_lang(line, "rust")
}

/// Builds `StyledText` lines for a multi-line code block using theme colors and multi-line state.
pub fn code_block_lines_lang(lines: &[&str], lang: &str, t: &ActiveTheme) -> Vec<StyledText> {
    tokenize_block(lines, lang)
        .into_iter()
        .zip(lines.iter().copied())
        .map(|(toks, line)| {
            if line.is_empty() {
                return StyledText::new(SharedString::from(" ")).with_runs(vec![run(
                    1,
                    t.tx,
                    Tok::Plain,
                    t,
                )]);
            }
            let runs = toks
                .into_iter()
                .map(|(range, tok)| run(range.len(), t.tx, tok, t))
                .collect();
            StyledText::new(SharedString::from(line.to_string())).with_runs(runs)
        })
        .collect()
}

/// Builds `TextRun` vectors for each line of a multi-line code block (empty vector for empty lines).
pub fn block_runs_lang(lines: &[&str], lang: &str, t: &ActiveTheme) -> Vec<Vec<TextRun>> {
    tokenize_block(lines, lang)
        .into_iter()
        .map(|toks| {
            toks.into_iter()
                .map(|(range, tok)| run(range.len(), t.tx, tok, t))
                .collect()
        })
        .collect()
}

/// Builds a StyledText for one line of code using the theme's syntax colours and language hint.
pub fn code_line_lang(line: &str, lang: &str, t: &ActiveTheme) -> StyledText {
    code_block_lines_lang(&[line], lang, t)
        .into_iter()
        .next()
        .unwrap_or_else(|| StyledText::new(SharedString::from(" ")))
}

/// Builds a StyledText for one line of code using the theme's syntax colours.
pub fn code_line(line: &str, t: &ActiveTheme) -> StyledText {
    code_line_lang(line, "rust", t)
}

/// Text runs for one line of code with language hint `lang`. Empty for an empty line.
pub fn line_runs_lang(line: &str, lang: &str, t: &ActiveTheme) -> Vec<TextRun> {
    tokenize_lang(line, lang)
        .into_iter()
        .map(|(range, tok)| run(range.len(), t.tx, tok, t))
        .collect()
}

/// Text runs for one line of code (they cover the line exactly). Empty for an empty line.
pub fn line_runs(line: &str, t: &ActiveTheme) -> Vec<TextRun> {
    line_runs_lang(line, "rust", t)
}

fn run(len: usize, base: gpui::Rgba, tok: Tok, t: &ActiveTheme) -> TextRun {
    let color = match tok {
        Tok::Plain => base,
        Tok::Kw => t.kw,
        Tok::Str => t.st,
        Tok::Func => t.func,
        Tok::Comment => t.cm,
        Tok::Ty => t.ty,
    };
    let mut f = font(fonts::face_name(Face::Code, t.kind));
    f.weight = FontWeight::NORMAL;
    if tok == Tok::Comment {
        f.style = gpui::FontStyle::Italic;
    }
    let color: Hsla = color.into();
    TextRun {
        len,
        font: f,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ActiveTheme, ThemeKind};

    fn assert_byte_invariant_toks(line: &str, toks: &[(Range<usize>, Tok)], lang: &str) {
        let mut cursor = 0usize;
        for (r, _) in toks {
            assert!(!r.is_empty(), "empty token in {lang:?} for {line:?}");
            assert_eq!(r.start, cursor, "gap or overlap in {lang:?} for {line:?}");
            assert!(line.is_char_boundary(r.start));
            assert!(line.is_char_boundary(r.end));
            cursor = r.end;
        }
        assert_eq!(cursor, line.len(), "total bytes mismatch in {lang:?}");
    }

    fn assert_byte_invariant(line: &str, lang: &str) {
        let toks = tokenize_lang(line, lang);
        assert_byte_invariant_toks(line, &toks, lang);

        let t = ActiveTheme::from_kind(ThemeKind::Ink);
        let runs = line_runs_lang(line, lang, &t);
        let total_run_len: usize = runs.iter().map(|r| r.len).sum();
        assert_eq!(total_run_len, line.len());
    }

    #[test]
    fn multi_language_tokens_and_utf8_invariants_hold() {
        let cases = [
            ("rust", "fn main() { let x = 0x2a; // 中文注释 🎉 }"),
            (
                "python",
                "@dataclass\ndef greet(name: str = '世界'): # 注释",
            ),
            ("ts", "const ok: boolean = true; /* 行内注释 */ `模板${x}`"),
            ("go", "func Run(cfg Config) error { return nil // 注释 }"),
            ("bash", "export PATH=\"$HOME/.cargo/bin:${EXTRA}\" # 路径"),
            ("toml", "version = \"0.3.8\" # 版本\n"),
            ("yaml", "  - status: true # 状态"),
            ("json", "  \"name\": \"霁月 🚀\", \"count\": 42"),
            (
                "sql",
                "select count(*) from notes where title = '测试' -- 统计",
            ),
            ("cpp", "int32_t sum = 10 + 20; // \"未闭合"),
            ("txt", "普通文本 中文与 Emoji 🚀 保持不变"),
        ];
        for (lang, sample) in cases {
            for line in sample.split('\n') {
                assert_byte_invariant(line, lang);
            }
        }
    }

    #[test]
    fn highlights_key_constructs_per_language() {
        let py_lines = ["@route", "def index(): return 'ok' # 注释"];
        let py = tokenize_block(&py_lines, "python");
        assert!(
            py[0]
                .iter()
                .any(|(r, t)| *t == Tok::Func && &py_lines[0][r.clone()] == "@route"),
            "got py line 0 toks: {:?}",
            py[0]
                .iter()
                .map(|(r, t)| (&py_lines[0][r.clone()], t))
                .collect::<Vec<_>>()
        );
        assert!(
            py[1]
                .iter()
                .any(|(r, t)| *t == Tok::Kw && &py_lines[1][r.clone()] == "def")
        );
        assert!(
            py[1]
                .iter()
                .any(|(r, t)| *t == Tok::Str && &py_lines[1][r.clone()] == "'ok'")
        );
        assert!(py[1].iter().any(|(_, t)| *t == Tok::Comment));

        let sql_line = "SELECT id FROM users WHERE active = true -- ok";
        let sql = tokenize_lang(sql_line, "sql");
        assert_eq!(sql[0].1, Tok::Kw);
        assert!(
            sql.iter()
                .any(|(r, t)| *t == Tok::Kw && &sql_line[r.clone()] == "FROM")
        );
        assert!(sql.iter().any(|(_, t)| *t == Tok::Comment));

        let json_line = "{\"port\": 8080}";
        let json = tokenize_lang(json_line, "json");
        assert!(
            json.iter()
                .any(|(r, t)| *t == Tok::Func && &json_line[r.clone()] == "\"port\"")
        );
        assert!(
            json.iter()
                .any(|(r, t)| *t == Tok::Ty && &json_line[r.clone()] == "8080")
        );
    }

    #[test]
    fn multiline_block_comment_and_docstring_keep_state() {
        let rust_lines = [
            "/* first comment line",
            "   second comment line */",
            "let x = 1;",
        ];
        let rust_toks = tokenize_block(&rust_lines, "rust");
        for (line, toks) in rust_lines.iter().zip(rust_toks.iter()) {
            assert_byte_invariant_toks(line, toks, "rust");
        }
        assert!(
            rust_toks[1].iter().all(|(_, tok)| *tok == Tok::Comment),
            "second line inside block comment should be Comment: {:?}",
            rust_toks[1]
        );
        assert!(rust_toks[2].iter().any(|(_, tok)| *tok == Tok::Kw));

        let py_lines = ["s = \"\"\"", "multiline string", "\"\"\""];
        let py_toks = tokenize_block(&py_lines, "python");
        assert!(
            py_toks[1].iter().all(|(_, tok)| *tok == Tok::Str),
            "middle line inside multiline string should be Str: {:?}",
            py_toks[1]
        );
    }

    #[test]
    fn additional_languages_html_css_markdown_diff_supported() {
        let samples = [
            ("html", "<div class=\"card\"><!-- 注释 -->Hello</div>"),
            ("css", ".card { color: #ff0000; /* 注释 */ }"),
            ("markdown", "# 标题\n- `code` **bold**"),
            ("diff", "--- a/foo\n+++ b/foo\n+added\n-removed"),
            ("java", "public class App { int n = 42; // hi }"),
            ("csharp", "public record Note(string Title);"),
        ];
        for (lang, block) in samples {
            let lines: Vec<&str> = block.split('\n').collect();
            let toks = tokenize_block(&lines, lang);
            for (line, row) in lines.iter().zip(toks.iter()) {
                assert_byte_invariant_toks(line, row, lang);
            }
        }
    }
}
