//! Status bar (24px) at the bottom of the workspace column.

use std::cell::RefCell;

use crate::session::{SaveStatus, ViewMode};
use crate::theme::{RADIUS_S, STATUSBAR_HEIGHT};
use crate::{AppCommand, RustdianApp};
use gpui::{Context, IntoElement, MouseButton, Rgba, SharedString, div, prelude::*, px};

/// Word count and reading-time statistics of a Markdown body (excluding YAML frontmatter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DocStats {
    pub words: usize,
    pub cjk_chars: usize,
    pub latin_words: usize,
    pub read_minutes: usize,
}

#[derive(Clone)]
struct CachedStats {
    path: String,
    state_id: u64,
    len: usize,
    stats: DocStats,
}

thread_local! {
    static DOC_STATS_CACHE: RefCell<Option<CachedStats>> = const { RefCell::new(None) };
}

fn strip_yaml_frontmatter(text: &str) -> &str {
    let rest = if let Some(r) = text.strip_prefix("---\r\n") {
        r
    } else if let Some(r) = text.strip_prefix("---\n") {
        r
    } else {
        return text;
    };
    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        offset += line.len();
        if trimmed == "---" || trimmed == "..." {
            return &rest[offset..];
        }
    }
    text
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x4E00..=0x9FFF // CJK Unified Ideographs
            | 0x3400..=0x4DBF // CJK Extension A
            | 0x20000..=0x2A6DF // CJK Extension B
            | 0xF900..=0xFAFF // CJK Compatibility Ideographs
            | 0x3040..=0x30FF // Hiragana & Katakana
            | 0xAC00..=0xD7AF // Hangul Syllables
    )
}

/// Computes CJK character count, Latin/digit word count, total count, and reading time in minutes.
/// `read_minutes == 0` represents `< 1 min` when `words > 0`.
pub fn compute_doc_stats(text: &str) -> DocStats {
    let body = strip_yaml_frontmatter(text);
    let mut cjk_chars = 0usize;
    let mut latin_words = 0usize;
    let mut in_word = false;

    for ch in body.chars() {
        if is_cjk_char(ch) {
            cjk_chars += 1;
            if in_word {
                latin_words += 1;
                in_word = false;
            }
        } else if ch.is_ascii_alphanumeric() {
            in_word = true;
        } else if in_word {
            latin_words += 1;
            in_word = false;
        }
    }
    if in_word {
        latin_words += 1;
    }

    let words = cjk_chars + latin_words;
    let read_minutes = if words == 0 {
        0
    } else {
        let mins = (cjk_chars as f32 / 400.0) + (latin_words as f32 / 220.0);
        if mins < 1.0 {
            0
        } else {
            mins.round().max(1.0) as usize
        }
    };

    DocStats {
        words,
        cjk_chars,
        latin_words,
        read_minutes,
    }
}

fn stats_for_active(
    app: &RustdianApp,
    cx: &Context<RustdianApp>,
) -> Option<(DocStats, Option<usize>)> {
    let path = app.active_path()?;
    if let Some(editor) = app.editor_for(path) {
        let ed = editor.read(cx);
        let state_id = ed.state_id();
        let text = ed.text_arc();
        let len = text.len();
        let stats = DOC_STATS_CACHE.with(|cell| {
            let mut cache = cell.borrow_mut();
            if let Some(c) = cache.as_ref()
                && c.path == path
                && c.state_id == state_id
                && c.len == len
            {
                return c.stats;
            }
            let computed = compute_doc_stats(&text);
            *cache = Some(CachedStats {
                path: path.to_string(),
                state_id,
                len,
                stats: computed,
            });
            computed
        });
        let (a, b) = ed.selection_offsets();
        let (lo, hi) = (a.min(b).min(len), a.max(b).min(len));
        let selected_words = if lo < hi && text.is_char_boundary(lo) && text.is_char_boundary(hi) {
            Some(compute_doc_stats(&text[lo..hi]).words)
        } else {
            None
        };
        return Some((stats, selected_words));
    }

    let note = app.vault.active_note()?;
    let body = note.content();
    let stats = compute_doc_stats(body);
    Some((stats, None))
}

fn format_stats_label(stats: DocStats, selected_words: Option<usize>) -> String {
    let read_label = if stats.words == 0 {
        String::new()
    } else if stats.read_minutes == 0 {
        crate::t!("status-read-less-than-min")
    } else {
        crate::t!("status-read-minutes", minutes = stats.read_minutes)
    };
    match selected_words {
        Some(sel) if sel > 0 => {
            let words_part =
                crate::t!("status-selected-words", selected = sel, total = stats.words);
            if read_label.is_empty() {
                words_part
            } else {
                format!("{words_part} · {read_label}")
            }
        }
        _ => {
            let words_part = crate::t!("status-word-count", count = stats.words);
            if read_label.is_empty() {
                words_part
            } else {
                format!("{words_part} · {read_label}")
            }
        }
    }
}

/// Renders the status bar: cursor position, encoding, clickable mode and word stats on the left,
/// feature items and save state on the right.
pub fn render_statusbar(
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
) -> impl IntoElement + use<> {
    let t = app.theme;
    let m = app.ui_style.metrics();
    let welcome = app.is_welcome_view();
    let editor_active = !welcome && app.viewport_mode == crate::ViewportMode::Editor;
    // Feature modules' items sit before the save indicator, 12px apart.
    let items = crate::ui::ext::statusbar_items(app, cx);

    let bg = if m.soft_dividers { t.canvas } else { t.panel };
    let mut bar = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(STATUSBAR_HEIGHT))
        .flex_none()
        .px(px(14.0))
        .bg(bg)
        .when(!m.soft_dividers, |d| {
            d.border_t_1().border_color(t.border_subtle)
        })
        .font_family(crate::ui::fonts::ui_name())
        .text_size(px(11.0))
        .text_color(t.tx3);

    if editor_active {
        let mode = match app.view_mode {
            ViewMode::Source => crate::t!("status-source"),
            ViewMode::Live => crate::t!("status-live-preview"),
            ViewMode::Read => crate::t!("status-reading"),
        };
        let mode_chip = div()
            .id("status_mode_cycle")
            .flex_none()
            .px(px(7.0))
            .h(px(19.0))
            .flex()
            .items_center()
            .rounded(px(RADIUS_S))
            .bg(t.input_bg)
            .border_1()
            .border_color(t.border_subtle)
            .text_color(t.tx2)
            .cursor_pointer()
            .hover(|s| s.bg(t.hover).text_color(t.tx))
            .child(mode)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.run_command(AppCommand::CycleViewMode);
                    cx.notify();
                }),
            );

        let dot_sep = || div().flex_none().text_color(t.fg_disabled).child("·");

        bar = bar
            .child(
                div()
                    .flex_none()
                    .pr(px(2.0))
                    .child(SharedString::from(crate::t!(
                        "status-cursor",
                        line = app.cursor_row,
                        col = app.cursor_col
                    ))),
            )
            .child(dot_sep())
            .child(div().flex_none().child("UTF-8"))
            .child(dot_sep())
            .child(mode_chip);

        if let Some((stats, sel)) = stats_for_active(app, cx) {
            bar = bar.child(dot_sep()).child(
                div()
                    .flex_none()
                    .child(SharedString::from(format_stats_label(stats, sel))),
            );
        }
        if let Some(goal_pill) = crate::ui::writing_goal::render_statusbar_goal_pill(app, cx) {
            bar = bar.child(dot_sep()).child(goal_pill);
        }
    }

    let mut right = div()
        .ml_auto()
        .flex()
        .items_center()
        .gap(px(12.0))
        .children(items);
    if editor_active {
        let status = app.active_save_status(cx);
        let (label, dot_col, pill_bg, label_color): (String, Rgba, Option<Rgba>, Rgba) =
            match status {
                SaveStatus::Saved => (crate::t!("status-saved"), t.ok, None, t.tx3),
                SaveStatus::Unsaved => (
                    crate::t!("status-unsaved"),
                    t.warn,
                    Some(t.warn_soft),
                    t.warn,
                ),
                SaveStatus::Saving => (
                    crate::t!("status-saving"),
                    t.warn,
                    Some(t.warn_soft),
                    t.warn,
                ),
                SaveStatus::Failed => (
                    crate::t!("status-save-failed"),
                    t.danger,
                    Some(t.danger_soft),
                    t.danger,
                ),
            };
        let mut pill = div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .h(px(19.0))
            .px(px(6.0))
            .rounded(px(RADIUS_S))
            .text_color(label_color)
            .child(div().size(px(6.0)).rounded_full().bg(dot_col))
            .child(label);
        if let Some(bg) = pill_bg {
            pill = pill.bg(bg);
        }
        right = right.child(pill);
    }

    bar.child(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_skip_frontmatter_and_count_mixed_cjk_latin() {
        let doc =
            "---\ntitle: 测试笔记\ntags: [rust, gpui]\n---\n你好 world，这是 Rust 笔记 2026。";
        let s = compute_doc_stats(doc);
        // CJK chars: 你好这是笔记 -> 6; Latin/digit words: world, Rust, 2026 -> 3
        assert_eq!(s.cjk_chars, 6);
        assert_eq!(s.latin_words, 3);
        assert_eq!(s.words, 9);
        assert_eq!(s.read_minutes, 0);
    }

    #[test]
    fn stats_handle_empty_and_unclosed_frontmatter() {
        assert_eq!(compute_doc_stats(""), DocStats::default());
        let unclosed = "---\nhello world";
        let s = compute_doc_stats(unclosed);
        assert_eq!(s.latin_words, 2);
        assert_eq!(s.words, 2);
    }

    #[test]
    fn stats_compute_minutes_for_longer_text() {
        let cjk = "字".repeat(800);
        let s = compute_doc_stats(&cjk);
        assert_eq!(s.cjk_chars, 800);
        assert_eq!(s.read_minutes, 2);
    }
}
