//! Typewriter scrolling math, daily writing word-count goal progress, and status bar pill.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use gpui::{AnyElement, Context, MouseButton, SharedString, div, prelude::*, px, relative};
use jiyue_core::buffer::Note;
use jiyue_core::daily::{Date, parse_date};
use jiyue_core::vault::Vault;

use crate::theme::{ActiveTheme, RADIUS_PILL};
use crate::ui::icons::icon;
use crate::ui::statusbar::compute_doc_stats;
use crate::{AppCommand, RustdianApp};

/// Target vertical anchor of the active cursor line within the viewport (42% from top).
const TYPEWRITER_ANCHOR: f32 = 0.42;

/// Progress snapshot for the user's daily writing word-count goal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DailyGoalProgress {
    pub today_words: usize,
    pub goal: u32,
    pub ratio: f32,
    pub reached: bool,
}

#[derive(Clone)]
struct CachedTodayWords {
    root_dir: PathBuf,
    vault_revision: u64,
    today: Date,
    active_path: Option<String>,
    active_state_id: Option<u64>,
    active_len: Option<usize>,
    words: usize,
}

thread_local! {
    static TODAY_WORDS_CACHE: RefCell<Option<CachedTodayWords>> = const { RefCell::new(None) };
}

/// Computes the vertical scroll offset that aligns the midpoint of `[top, bottom]`
/// with 42% of the viewport height, clamped to `0.0..=max_scroll.max(0.0)`.
/// Returns `0.0` when `view_h <= 0.0` or inputs are non-finite.
pub fn scroll_to_typewriter(top: f32, bottom: f32, view_h: f32, max_scroll: f32) -> f32 {
    if !view_h.is_finite() || view_h <= 0.0 {
        return 0.0;
    }
    let max_s = if max_scroll.is_finite() {
        max_scroll.max(0.0)
    } else {
        0.0
    };
    let mid = (top + bottom) * 0.5;
    let target = mid - TYPEWRITER_ANCHOR * view_h;
    if !target.is_finite() {
        return 0.0;
    }
    target.clamp(0.0, max_s)
}

/// Computes today's total word count across notes belonging to `today`:
/// - Daily notes are attributed strictly by their parsed filename date (`date == today`).
/// - Non-daily notes are attributed when their modification timestamp falls on `today` (local time).
///
/// When `active_override` is `Some((path, live_text))`, the matching note uses `live_text`
/// instead of its saved buffer contents so the count updates while typing.
pub fn compute_today_words(
    vault: &Vault,
    active_override: Option<(&str, &str)>,
    today: Date,
) -> usize {
    let offset_secs = crate::ui::files_ui::local_offset_secs();
    compute_today_words_with_offset(vault, active_override, today, offset_secs)
}

fn compute_today_words_with_offset(
    vault: &Vault,
    active_override: Option<(&str, &str)>,
    today: Date,
    offset_secs: i64,
) -> usize {
    let daily_settings = vault.daily_settings();
    let override_norm = active_override.map(|(path, text)| (norm_path(path), text));
    let mut total = 0usize;

    for note in &vault.notes {
        let belongs_today = if vault.is_daily_note(note) {
            Path::new(&note.path)
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|stem| parse_date(stem, &daily_settings.date_format))
                == Some(today)
        } else {
            note_modified_ms(vault, note)
                .is_some_and(|ms| date_from_unix_ms(ms, offset_secs) == today)
        };

        if !belongs_today {
            continue;
        }

        let note_norm = norm_path(&note.path);
        let text = match &override_norm {
            Some((ov_path, live_text)) if note_norm.eq_ignore_ascii_case(ov_path) => *live_text,
            _ => note.content(),
        };
        total = total.saturating_add(compute_doc_stats(text).words);
    }

    total
}

/// Computes normalized progress toward `goal` (`goal == 0` yields `ratio = 0.0`, `reached = false`).
pub fn compute_progress(today_words: usize, goal: u32) -> DailyGoalProgress {
    if goal == 0 {
        return DailyGoalProgress {
            today_words,
            goal,
            ratio: 0.0,
            reached: false,
        };
    }
    let ratio = (today_words as f32 / goal as f32).clamp(0.0, 1.0);
    let reached = today_words >= goal as usize;
    DailyGoalProgress {
        today_words,
        goal,
        ratio,
        reached,
    }
}

type ActiveEditorInfo = (String, Option<(u64, Arc<str>)>);

/// Renders the compact daily writing goal pill for the status bar when `app.daily_word_goal > 0`.
/// Clicking the pill dispatches `AppCommand::OpenStats`.
pub fn render_statusbar_goal_pill(
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
) -> Option<AnyElement> {
    if app.daily_word_goal == 0 {
        return None;
    }

    let today = Date::today();
    let active_info: Option<ActiveEditorInfo> = app.active_path().map(|path| {
        let live = app.editor_for(path).map(|editor| {
            let ed = editor.read(cx);
            (ed.state_id(), ed.text_arc())
        });
        (path.to_string(), live)
    });

    let today_words = cached_today_words(&app.vault, active_info.as_ref(), today);
    let progress = compute_progress(today_words, app.daily_word_goal);
    let t = app.theme;

    let (fg, bg, border, hover_bg, bar_fill, icon_name, label) = if progress.reached {
        (
            t.ok,
            ActiveTheme::with_alpha(t.ok, 0.12),
            ActiveTheme::with_alpha(t.ok, 0.28),
            ActiveTheme::with_alpha(t.ok, 0.18),
            t.ok,
            "check",
            crate::t!(
                "goal-pill-reached",
                count = progress.today_words,
                goal = progress.goal
            ),
        )
    } else {
        (
            t.tx2,
            t.input_bg,
            t.border_subtle,
            t.hover,
            t.ac,
            "pencil",
            crate::t!(
                "goal-pill-label",
                count = progress.today_words,
                goal = progress.goal
            ),
        )
    };

    let track_bg = ActiveTheme::with_alpha(t.border_default, 0.5);

    let pill = div()
        .id("status_goal_pill")
        .flex_none()
        .flex()
        .items_center()
        .gap(px(5.0))
        .h(px(19.0))
        .px(px(7.0))
        .rounded(px(RADIUS_PILL))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| {
            s.bg(hover_bg)
                .text_color(if progress.reached { fg } else { t.tx })
        })
        .child(icon(icon_name, 11.0, fg))
        .child(SharedString::from(label))
        .child(
            div()
                .w(px(28.0))
                .h(px(3.0))
                .rounded(px(RADIUS_PILL))
                .bg(track_bg)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(progress.ratio))
                        .rounded(px(RADIUS_PILL))
                        .bg(bar_fill),
                ),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.run_command(AppCommand::OpenStats);
                cx.notify();
            }),
        );

    Some(pill.into_any_element())
}

fn cached_today_words(vault: &Vault, active_info: Option<&ActiveEditorInfo>, today: Date) -> usize {
    let active_path = active_info.map(|(p, _)| p.as_str());
    let active_state_id = active_info.and_then(|(_, live)| live.as_ref().map(|(id, _)| *id));
    let active_len = active_info.and_then(|(_, live)| live.as_ref().map(|(_, text)| text.len()));

    TODAY_WORDS_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some(entry) = cache.as_ref()
            && entry.root_dir == vault.root_dir
            && entry.vault_revision == vault.revision
            && entry.today == today
            && entry.active_path.as_deref() == active_path
            && entry.active_state_id == active_state_id
            && entry.active_len == active_len
        {
            return entry.words;
        }

        let override_ref = active_info
            .and_then(|(p, live)| live.as_ref().map(|(_, text)| (p.as_str(), text.as_ref())));
        let words = compute_today_words(vault, override_ref, today);
        *cache = Some(CachedTodayWords {
            root_dir: vault.root_dir.clone(),
            vault_revision: vault.revision,
            today,
            active_path: active_path.map(str::to_string),
            active_state_id,
            active_len,
            words,
        });
        words
    })
}

fn norm_path(path: &str) -> String {
    path.replace('\\', "/")
}

fn note_modified_ms(vault: &Vault, note: &Note) -> Option<i64> {
    if let Some((_, nanos)) = note.disk_stamp {
        let ms = nanos / 1_000_000;
        return i64::try_from(ms).ok();
    }
    let meta = std::fs::metadata(vault.root_dir.join(&note.path)).ok()?;
    let ms = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis();
    i64::try_from(ms).ok()
}

fn date_from_unix_ms(ms: i64, offset_secs: i64) -> Date {
    let secs = ms.div_euclid(1_000).saturating_add(offset_secs);
    Date::from_days(secs.div_euclid(86_400))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, SystemTime};

    fn temp_vault(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("jiyue-writing-goal-{}-{}", std::process::id(), tag));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp vault");
        dir
    }

    fn unix_ms_for(date: Date, hour: i64, offset_secs: i64) -> i64 {
        let local_secs = date.to_days() * 86_400 + hour * 3_600;
        (local_secs - offset_secs) * 1_000
    }

    #[test]
    fn typewriter_scroll_handles_top_middle_bottom_short_and_zero() {
        // First line stays pinned at top.
        assert_eq!(scroll_to_typewriter(0.0, 24.0, 600.0, 1200.0), 0.0);
        // Middle line aligns midpoint (612) to 0.42 * 600 = 252 -> scroll 360.
        assert!((scroll_to_typewriter(600.0, 624.0, 600.0, 1200.0) - 360.0).abs() < 1e-4);
        // Bottom line clamps to max_scroll.
        assert_eq!(scroll_to_typewriter(1750.0, 1774.0, 600.0, 1200.0), 1200.0);
        // Short document with zero scrollable height always returns 0.
        assert_eq!(scroll_to_typewriter(300.0, 324.0, 600.0, 0.0), 0.0);
        assert_eq!(scroll_to_typewriter(300.0, 324.0, 600.0, -50.0), 0.0);
        // Zero / negative / non-finite viewport height returns 0.
        assert_eq!(scroll_to_typewriter(100.0, 124.0, 0.0, 800.0), 0.0);
        assert_eq!(scroll_to_typewriter(100.0, 124.0, -10.0, 800.0), 0.0);
        assert_eq!(scroll_to_typewriter(f32::NAN, 124.0, 600.0, 800.0), 0.0);
    }

    #[test]
    fn compute_progress_clamps_ratio_and_handles_zero_goal() {
        assert_eq!(
            compute_progress(150, 0),
            DailyGoalProgress {
                today_words: 150,
                goal: 0,
                ratio: 0.0,
                reached: false,
            }
        );
        let half = compute_progress(250, 500);
        assert_eq!(half.today_words, 250);
        assert_eq!(half.goal, 500);
        assert!((half.ratio - 0.5).abs() < 1e-6);
        assert!(!half.reached);

        let done = compute_progress(1200, 1000);
        assert_eq!(done.today_words, 1200);
        assert_eq!(done.goal, 1000);
        assert_eq!(done.ratio, 1.0);
        assert!(done.reached);
    }

    #[test]
    fn compute_today_words_counts_daily_and_modified_notes_with_override() {
        let dir = temp_vault("count");
        let daily_dir = dir.join("Daily");
        fs::create_dir_all(&daily_dir).expect("mkdir daily");

        let today = Date::new(2026, 11, 16).unwrap();
        let yesterday = today.add_days(-1);
        let offset = 8 * 3_600; // UTC+8

        fs::write(daily_dir.join("2026-11-16.md"), "你好世界").expect("write today daily"); // 4 words
        fs::write(daily_dir.join("2026-11-15.md"), "昨天日记内容").expect("write yesterday daily"); // excluded
        fs::write(dir.join("today_note.md"), "hello rust").expect("write today note"); // 2 words
        fs::write(dir.join("old_note.md"), "legacy archive words").expect("write old note"); // excluded

        let mut vault = Vault::open_or_create(&dir);
        let today_ms = unix_ms_for(today, 1, offset); // 01:00 local (previous day in UTC)
        let yesterday_ms = unix_ms_for(yesterday, 23, offset);

        for note in &mut vault.notes {
            let stamp_ms = match note.path.as_str() {
                "Daily/2026-11-15.md" => today_ms, // even if edited today, daily date wins
                "old_note.md" => yesterday_ms,
                _ => today_ms,
            };
            note.disk_stamp = Some((note.content().len() as u64, (stamp_ms as u128) * 1_000_000));
        }

        assert_eq!(
            compute_today_words_with_offset(&vault, None, today, offset),
            6
        );
        // Active editor override replaces unsaved text for today's note (backslash normalized).
        assert_eq!(
            compute_today_words_with_offset(
                &vault,
                Some(("Daily\\2026-11-16.md", "你好世界 再加两个词")),
                today,
                offset
            ),
            11
        );
        // Editing yesterday's daily note does not count toward today.
        assert_eq!(
            compute_today_words_with_offset(
                &vault,
                Some(("Daily/2026-11-15.md", "很长很长的内容")),
                today,
                offset
            ),
            6
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn note_modified_ms_falls_back_to_disk_metadata_when_stamp_missing() {
        let dir = temp_vault("fallback");
        let file = dir.join("fresh.md");
        fs::write(&file, "abc def").expect("write");
        let mut vault = Vault::open_or_create(&dir);
        vault
            .notes
            .iter_mut()
            .find(|n| n.path == "fresh.md")
            .expect("fresh note")
            .disk_stamp = None;
        let note = vault
            .notes
            .iter()
            .find(|n| n.path == "fresh.md")
            .expect("fresh note");
        let ms = note_modified_ms(&vault, note).expect("disk mtime ms");
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as i64;
        assert!((now_ms - ms).abs() < 60_000);
        let _ = fs::remove_dir_all(&dir);
    }
}
