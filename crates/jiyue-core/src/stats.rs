//! Pure vault writing statistics, activity heatmap, health diagnostics,
//! on-this-day memories, and random note picker (zero GPUI dependency).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::buffer::Note;
use crate::daily::{self, Date};
use crate::enc;
use crate::inbox;
use crate::links::{self, LinkKind, NoteRef};
use crate::vault::Vault;

const HEATMAP_WEEKS: i64 = 53;
const HEATMAP_DAYS: i64 = HEATMAP_WEEKS * 7;
const TOP_TAGS_LIMIT: usize = 20;
const TOP_NOTES_LIMIT: usize = 10;
const BROKEN_LINKS_LIMIT: usize = 200;
const UNTAGGED_NOTES_LIMIT: usize = 50;
const EXCERPT_MAX_CHARS: usize = 120;

const COMMON_DATE_FORMATS: &[&str] = &["YYYY-MM-DD", "YYYY年M月D日", "YYYY年MM月DD日"];

/// Common non-Markdown attachment extensions skipped when diagnosing broken note links.
const ATTACHMENT_EXTS: &[&str] = &[
    "png",
    "jpg",
    "jpeg",
    "gif",
    "webp",
    "svg",
    "bmp",
    "ico",
    "tif",
    "tiff",
    "avif",
    "pdf",
    "mp3",
    "wav",
    "m4a",
    "ogg",
    "flac",
    "aac",
    "mp4",
    "webm",
    "mov",
    "mkv",
    "avi",
    "zip",
    "tar",
    "gz",
    "bz2",
    "xz",
    "7z",
    "rar",
    "csv",
    "tsv",
    "json",
    "toml",
    "yaml",
    "yml",
    "xml",
    "txt",
    "html",
    "htm",
    "css",
    "js",
    "mjs",
    "ts",
    "tsx",
    "jsx",
    "rs",
    "py",
    "go",
    "java",
    "c",
    "h",
    "cpp",
    "doc",
    "docx",
    "xls",
    "xlsx",
    "ppt",
    "pptx",
    "epub",
    "excalidraw",
    "canvas",
];

/// Summary row for a single note inside statistics and health lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteStatRow {
    pub path: String,
    pub title: String,
    pub words: usize,
    pub modified_ms: u64,
}

/// One cell in the Monday-aligned 53x7 (371-day) writing activity heatmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeatmapDay {
    pub date: Date,
    pub notes: usize,
    pub words: usize,
    /// Intensity bucket in `0..=4`.
    pub level: u8,
}

/// Deduplicated unresolved note link discovered during vault health checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenLink {
    pub source_path: String,
    pub source_title: String,
    pub target: String,
}

/// Historical note sharing the same month and day as `today` in an earlier year.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnThisDayEntry {
    pub date: Date,
    pub path: String,
    pub title: String,
    pub excerpt: String,
}

/// Full immutable snapshot of vault writing stats and health diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultStatsSnapshot {
    pub note_count: usize,
    pub total_words: usize,
    pub total_cjk: usize,
    pub total_latin: usize,
    pub todo_total: usize,
    pub todo_done: usize,
    pub todo_open: usize,
    pub tag_counts: Vec<(String, usize)>,
    pub longest_notes: Vec<NoteStatRow>,
    pub recent_notes: Vec<NoteStatRow>,
    pub heatmap: Vec<HeatmapDay>,
    pub current_streak: usize,
    pub longest_streak: usize,
    pub today_words: usize,
    pub today_notes: usize,
    pub week_words: usize,
    pub week_active_days: usize,
    pub month_words: usize,
    pub month_active_days: usize,
    pub broken_links: Vec<BrokenLink>,
    pub orphan_notes: Vec<NoteStatRow>,
    pub empty_notes: Vec<NoteStatRow>,
    pub untagged_count: usize,
    pub untagged_notes: Vec<NoteStatRow>,
    pub on_this_day: Vec<OnThisDayEntry>,
}

/// Strips a leading closed YAML frontmatter block (`--- ... ---` or `...`).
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
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0x20000..=0x2A6DF
            | 0xF900..=0xFAFF
            | 0x3040..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

/// Counts Markdown words after stripping leading YAML frontmatter and `jiyue-enc` ciphertext.
///
/// Returns `(total, cjk, latin)` where `total == cjk + latin`, matching the status bar convention:
/// each CJK ideograph/kana/hangul counts as 1, and each contiguous ASCII alphanumeric run counts as 1.
pub fn count_markdown_words(text: &str) -> (usize, usize, usize) {
    let without_fm = strip_yaml_frontmatter(text);
    let body = enc::strip_enc_blocks(without_fm);
    let mut cjk = 0usize;
    let mut latin = 0usize;
    let mut in_word = false;

    for ch in body.chars() {
        if is_cjk_char(ch) {
            cjk += 1;
            if in_word {
                latin += 1;
                in_word = false;
            }
        } else if ch.is_ascii_alphanumeric() {
            in_word = true;
        } else if in_word {
            latin += 1;
            in_word = false;
        }
    }
    if in_word {
        latin += 1;
    }

    (cjk + latin, cjk, latin)
}

/// Maps daily writing activity to a heatmap intensity level in `0..=4`.
pub fn heatmap_level(words: usize, notes: usize, max_words: usize) -> u8 {
    if notes == 0 && words == 0 {
        return 0;
    }
    if words == 0 || max_words == 0 {
        return 1;
    }
    if words.saturating_mul(4) <= max_words {
        1
    } else if words.saturating_mul(2) <= max_words {
        2
    } else if words.saturating_mul(4) <= max_words.saturating_mul(3) {
        3
    } else {
        4
    }
}

/// Converts a Unix timestamp in milliseconds to a local calendar [`Date`].
/// On non-Windows targets this follows UTC, matching [`crate::daily::Date::today`].
pub fn unix_ms_to_local_date(ms: u64) -> Date {
    unix_ms_to_date_with_offset(ms, local_utc_offset_secs())
}

fn unix_ms_to_date_with_offset(ms: u64, offset_secs: i64) -> Date {
    let secs = (ms / 1000) as i64;
    let local_secs = secs.saturating_add(offset_secs);
    Date::from_days(local_secs.div_euclid(86_400))
}

#[cfg(windows)]
fn local_utc_offset_secs() -> i64 {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct WinSystemTime {
        wYear: u16,
        wMonth: u16,
        wDayOfWeek: u16,
        wDay: u16,
        wHour: u16,
        wMinute: u16,
        wSecond: u16,
        wMilliseconds: u16,
    }

    unsafe extern "system" {
        fn GetLocalTime(lp_system_time: *mut WinSystemTime);
    }

    let utc_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let mut st = WinSystemTime {
        wYear: 1970,
        wMonth: 1,
        wDayOfWeek: 0,
        wDay: 1,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: WinSystemTime matches Windows SYSTEMTIME (eight u16 fields) and `st` is valid.
    unsafe {
        GetLocalTime(&mut st as *mut WinSystemTime);
    }
    let Some(local_date) = Date::new(st.wYear as i32, st.wMonth as u32, st.wDay as u32) else {
        return 0;
    };
    let local_secs = local_date.to_days() * 86_400
        + st.wHour as i64 * 3_600
        + st.wMinute as i64 * 60
        + st.wSecond as i64;
    // Round to nearest 15-minute timezone step to absorb clock read jitter.
    let raw_diff = local_secs - utc_secs;
    let rounded = ((raw_diff + if raw_diff >= 0 { 450 } else { -450 }) / 900) * 900;
    rounded.clamp(-43_200, 50_400)
}

#[cfg(not(windows))]
fn local_utc_offset_secs() -> i64 {
    0
}

fn note_modified_ms(vault_root: &Path, note: &Note) -> u64 {
    if let Some((_, nanos)) = note.disk_stamp {
        return (nanos / 1_000_000).min(u64::MAX as u128) as u64;
    }
    fs::metadata(vault_root.join(&note.path))
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

fn parse_note_stem_date(stem: &str, preferred_fmt: &str) -> Option<Date> {
    if !preferred_fmt.is_empty()
        && let Some(d) = daily::parse_date(stem, preferred_fmt)
    {
        return Some(d);
    }
    for fmt in COMMON_DATE_FORMATS {
        if *fmt != preferred_fmt
            && let Some(d) = daily::parse_date(stem, fmt)
        {
            return Some(d);
        }
    }
    None
}

fn note_stem(note: &Note) -> &str {
    Path::new(&note.path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&note.title)
}

fn looks_like_attachment(target: &str) -> bool {
    let base = target
        .split('#')
        .next()
        .unwrap_or(target)
        .trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("");
    let Some((_, ext)) = base.rsplit_once('.') else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    if lower == "md" || lower == "markdown" {
        return false;
    }
    ATTACHMENT_EXTS.contains(&lower.as_str())
}

fn is_fence_toggle(line: &str, open_fence: &mut Option<(char, usize)>) -> bool {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return false;
    }
    let Some(ch) = trimmed.chars().next() else {
        return false;
    };
    if ch != '`' && ch != '~' {
        return false;
    }
    let count = trimmed.chars().take_while(|&c| c == ch).count();
    if count < 3 {
        return false;
    }
    match *open_fence {
        None => {
            *open_fence = Some((ch, count));
            true
        }
        Some((c, min_len)) if c == ch && count >= min_len && trimmed[count..].trim().is_empty() => {
            *open_fence = None;
            true
        }
        _ => false,
    }
}

fn count_todos(body_without_fm_and_enc: &str) -> (usize, usize) {
    let mut done = 0usize;
    let mut open = 0usize;
    let mut fence: Option<(char, usize)> = None;
    for line in body_without_fm_and_enc.lines() {
        if is_fence_toggle(line, &mut fence) || fence.is_some() {
            continue;
        }
        if let Some((is_done, task_text)) = inbox::parse_todo_line(line)
            && !task_text.is_empty()
        {
            if is_done {
                done += 1;
            } else {
                open += 1;
            }
        }
    }
    (done, open)
}

fn build_excerpt(body_without_fm_and_enc: &str) -> String {
    let first_body_line = body_without_fm_and_enc
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'));
    let fallback_line = body_without_fm_and_enc
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty());
    let chosen = first_body_line
        .or(fallback_line)
        .unwrap_or("")
        .trim_start_matches('#')
        .trim();
    if chosen.chars().count() <= EXCERPT_MAX_CHARS {
        return chosen.to_string();
    }
    let mut out: String = chosen.chars().take(EXCERPT_MAX_CHARS).collect();
    out.push('…');
    out
}

fn compute_streaks(active_dates: &BTreeSet<Date>, today: Date) -> (usize, usize) {
    let current_start = if active_dates.contains(&today) {
        Some(today)
    } else {
        let yesterday = today.add_days(-1);
        active_dates.contains(&yesterday).then_some(yesterday)
    };
    let mut current_streak = 0usize;
    if let Some(mut d) = current_start {
        while active_dates.contains(&d) {
            current_streak += 1;
            d = d.add_days(-1);
        }
    }

    let mut longest_streak = 0usize;
    let mut run = 0usize;
    let mut prev_day: Option<i64> = None;
    for d in active_dates {
        let cur = d.to_days();
        if prev_day == Some(cur - 1) {
            run += 1;
        } else {
            run = 1;
        }
        prev_day = Some(cur);
        if run > longest_streak {
            longest_streak = run;
        }
    }

    (current_streak, longest_streak)
}

fn is_note_non_empty(note: &Note) -> bool {
    let without_fm = strip_yaml_frontmatter(note.content());
    !without_fm.trim().is_empty()
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Picks a random note path from `vault`, preferring non-empty notes other than `exclude_path`.
/// Returns `None` when the vault has no note other than `exclude_path` (or is empty).
pub fn pick_random_note(vault: &Vault, exclude_path: Option<&str>, seed: u64) -> Option<String> {
    let matches_exclude = |path: &str| {
        exclude_path.is_some_and(|ex| ex.replace('\\', "/").eq_ignore_ascii_case(path))
    };

    let preferred: Vec<&str> = vault
        .notes
        .iter()
        .filter(|n| !matches_exclude(&n.path) && is_note_non_empty(n))
        .map(|n| n.path.as_str())
        .collect();

    let candidates: Vec<&str> = if !preferred.is_empty() {
        preferred
    } else {
        vault
            .notes
            .iter()
            .filter(|n| !matches_exclude(&n.path))
            .map(|n| n.path.as_str())
            .collect()
    };

    if candidates.is_empty() {
        return None;
    }
    let idx = (splitmix64(seed) as usize) % candidates.len();
    Some(candidates[idx].to_string())
}

impl VaultStatsSnapshot {
    /// Computes a full writing statistics and health snapshot for `vault` anchored at `today`.
    pub fn compute(vault: &Vault, today: Date) -> Self {
        let offset_secs = local_utc_offset_secs();
        Self::compute_with_offset(vault, today, offset_secs)
    }

    fn compute_with_offset(vault: &Vault, today: Date, offset_secs: i64) -> Self {
        let daily_fmt = vault.daily_settings().date_format;
        let note_count = vault.notes.len();

        let note_refs: Vec<NoteRef> = vault
            .notes
            .iter()
            .map(|n| NoteRef {
                path: n.path.replace('\\', "/"),
                aliases: n.aliases.clone(),
            })
            .collect();

        let mut total_words = 0usize;
        let mut total_cjk = 0usize;
        let mut total_latin = 0usize;
        let mut todo_done = 0usize;
        let mut todo_open = 0usize;
        let mut tag_map: BTreeMap<String, usize> = BTreeMap::new();
        let mut rows: Vec<NoteStatRow> = Vec::with_capacity(note_count);
        let mut daily_activity: BTreeMap<Date, (usize, usize)> = BTreeMap::new();
        let mut active_dates: BTreeSet<Date> = BTreeSet::new();
        let mut has_inlink = vec![false; note_count];
        let mut has_outlink = vec![false; note_count];
        let mut broken_seen: HashSet<(String, String)> = HashSet::new();
        let mut broken_links: Vec<BrokenLink> = Vec::new();
        let mut empty_notes: Vec<NoteStatRow> = Vec::new();
        let mut untagged_all: Vec<NoteStatRow> = Vec::new();
        let mut on_this_day: Vec<OnThisDayEntry> = Vec::new();

        for (i, note) in vault.notes.iter().enumerate() {
            let content = note.content();
            let without_fm = strip_yaml_frontmatter(content);
            let stripped = enc::strip_enc_blocks(without_fm);
            let (words, cjk, latin) = count_markdown_words(content);
            total_words += words;
            total_cjk += cjk;
            total_latin += latin;

            let (done, open) = count_todos(&stripped);
            todo_done += done;
            todo_open += open;

            for tag in &note.tags {
                *tag_map.entry(tag.clone()).or_insert(0) += 1;
            }

            let modified_ms = note_modified_ms(&vault.root_dir, note);
            let row = NoteStatRow {
                path: note.path.clone(),
                title: note.title.clone(),
                words,
                modified_ms,
            };

            if without_fm.trim().is_empty() {
                empty_notes.push(row.clone());
            }
            if note.tags.is_empty() {
                untagged_all.push(row.clone());
            }

            let stem_date = parse_note_stem_date(note_stem(note), &daily_fmt);
            let activity_date = stem_date.or_else(|| {
                (modified_ms > 0).then(|| unix_ms_to_date_with_offset(modified_ms, offset_secs))
            });
            if let Some(d) = activity_date
                && d <= today
            {
                let entry = daily_activity.entry(d).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += words;
                active_dates.insert(d);
            }

            if let Some(d) = stem_date
                && d.month == today.month
                && d.day == today.day
                && d.year < today.year
            {
                on_this_day.push(OnThisDayEntry {
                    date: d,
                    path: note.path.clone(),
                    title: note.title.clone(),
                    excerpt: build_excerpt(&stripped),
                });
            }

            // Scan links in ciphertext-stripped note body to avoid false positives.
            let scan_text = enc::strip_enc_blocks(content);
            for occ in links::extract_links(&scan_text) {
                if occ.target.is_empty() {
                    continue;
                }
                if occ.kind != LinkKind::Wiki && looks_like_attachment(&occ.target) {
                    continue;
                }
                match links::resolve_occurrence(&note_refs, &occ, &note.path) {
                    Some(target_idx) => {
                        if target_idx != i {
                            has_outlink[i] = true;
                            has_inlink[target_idx] = true;
                        }
                    }
                    None => {
                        if occ.kind == LinkKind::MdLink
                            && vault.root_dir.join(&occ.target).is_file()
                        {
                            continue;
                        }
                        if looks_like_attachment(&occ.target)
                            && vault.root_dir.join(&occ.target).is_file()
                        {
                            continue;
                        }
                        if broken_links.len() < BROKEN_LINKS_LIMIT {
                            let dedup_key = (note.path.clone(), occ.target.to_lowercase());
                            if broken_seen.insert(dedup_key) {
                                broken_links.push(BrokenLink {
                                    source_path: note.path.clone(),
                                    source_title: note.title.clone(),
                                    target: occ.target,
                                });
                            }
                        }
                    }
                }
            }

            rows.push(row);
        }

        let mut orphan_notes: Vec<NoteStatRow> = rows
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                !has_inlink[*i] && !has_outlink[*i] && !vault.is_daily_note(&vault.notes[*i])
            })
            .map(|(_, row)| row.clone())
            .collect();
        orphan_notes.sort_by(|a, b| a.title.cmp(&b.title).then_with(|| a.path.cmp(&b.path)));
        empty_notes.sort_by(|a, b| a.title.cmp(&b.title).then_with(|| a.path.cmp(&b.path)));

        let untagged_count = untagged_all.len();
        untagged_all.sort_by(|a, b| a.title.cmp(&b.title).then_with(|| a.path.cmp(&b.path)));
        untagged_all.truncate(UNTAGGED_NOTES_LIMIT);

        let mut tag_counts: Vec<(String, usize)> = tag_map.into_iter().collect();
        tag_counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        tag_counts.truncate(TOP_TAGS_LIMIT);

        let mut longest_notes = rows.clone();
        longest_notes.sort_by(|a, b| b.words.cmp(&a.words).then_with(|| a.path.cmp(&b.path)));
        longest_notes.truncate(TOP_NOTES_LIMIT);

        let mut recent_notes = rows;
        recent_notes.sort_by(|a, b| {
            b.modified_ms
                .cmp(&a.modified_ms)
                .then_with(|| a.path.cmp(&b.path))
        });
        recent_notes.truncate(TOP_NOTES_LIMIT);

        on_this_day.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.path.cmp(&b.path)));

        // Monday-aligned 53-week (371-day) heatmap ending on the Sunday of `today`'s week.
        let this_monday = today.add_days(-(today.weekday() as i64));
        let start_date = this_monday.add_days(-((HEATMAP_WEEKS - 1) * 7));
        let max_words = (0..HEATMAP_DAYS)
            .map(|offset| start_date.add_days(offset))
            .filter(|d| *d <= today)
            .filter_map(|d| daily_activity.get(&d).map(|(_, w)| *w))
            .max()
            .unwrap_or(0);

        let mut heatmap = Vec::with_capacity(HEATMAP_DAYS as usize);
        for offset in 0..HEATMAP_DAYS {
            let date = start_date.add_days(offset);
            let (notes, words) = if date <= today {
                daily_activity.get(&date).copied().unwrap_or((0, 0))
            } else {
                (0, 0)
            };
            let level = heatmap_level(words, notes, max_words);
            heatmap.push(HeatmapDay {
                date,
                notes,
                words,
                level,
            });
        }

        let (today_notes, today_words) = daily_activity.get(&today).copied().unwrap_or((0, 0));

        let mut week_words = 0usize;
        let mut week_active_days = 0usize;
        for delta in 0..7i64 {
            let d = today.add_days(-delta);
            if let Some(&(n, w)) = daily_activity.get(&d)
                && n > 0
            {
                week_active_days += 1;
                week_words += w;
            }
        }

        let mut month_words = 0usize;
        let mut month_active_days = 0usize;
        for delta in 0..30i64 {
            let d = today.add_days(-delta);
            if let Some(&(n, w)) = daily_activity.get(&d)
                && n > 0
            {
                month_active_days += 1;
                month_words += w;
            }
        }

        let (current_streak, longest_streak) = compute_streaks(&active_dates, today);

        Self {
            note_count,
            total_words,
            total_cjk,
            total_latin,
            todo_total: todo_done + todo_open,
            todo_done,
            todo_open,
            tag_counts,
            longest_notes,
            recent_notes,
            heatmap,
            current_streak,
            longest_streak,
            today_words,
            today_notes,
            week_words,
            week_active_days,
            month_words,
            month_active_days,
            broken_links,
            orphan_notes,
            empty_notes,
            untagged_count,
            untagged_notes: untagged_all,
            on_this_day,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn d(y: i32, m: u32, day: u32) -> Date {
        Date::new(y, m, day).expect("valid date")
    }

    fn temp_vault(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("jiyue-stats-test-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    fn day_stamp(date: Date) -> Option<(u64, u128)> {
        let secs = (date.to_days() * 86_400 + 43_200) as u128;
        Some((10, secs * 1_000_000_000))
    }

    #[test]
    fn word_count_strips_frontmatter_and_enc_blocks() {
        let doc = concat!(
            "---\n",
            "title: Secret\n",
            "tags: [hidden, meta]\n",
            "---\n",
            "你好 Rust 2026。\n",
            "```jiyue-enc\n",
            "v: 1\n",
            "kdf: argon2id\n",
            "data: ABCDEF1234567890supersecretciphertext\n",
            "```\n",
            "世界 world\n",
        );
        let (total, cjk, latin) = count_markdown_words(doc);
        assert_eq!(cjk, 4); // 你好世界
        assert_eq!(latin, 3); // Rust, 2026, world
        assert_eq!(total, 7);
    }

    #[test]
    fn heatmap_levels_cover_zero_to_four() {
        assert_eq!(heatmap_level(0, 0, 1000), 0);
        assert_eq!(heatmap_level(0, 1, 0), 1);
        assert_eq!(heatmap_level(100, 1, 1000), 1);
        assert_eq!(heatmap_level(250, 1, 1000), 1);
        assert_eq!(heatmap_level(400, 1, 1000), 2);
        assert_eq!(heatmap_level(650, 1, 1000), 3);
        assert_eq!(heatmap_level(900, 1, 1000), 4);
        assert_eq!(heatmap_level(1000, 1, 1000), 4);
    }

    #[test]
    fn streaks_continue_from_yesterday_and_reset_when_broken() {
        let today = d(2026, 6, 15);
        let mut active = BTreeSet::new();
        // Earlier longest streak: 4 days
        for day in 1..=4 {
            active.insert(d(2026, 6, day));
        }
        // Current streak ending yesterday: 3 days (12, 13, 14)
        for day in 12..=14 {
            active.insert(d(2026, 6, day));
        }
        let (cur, longest) = compute_streaks(&active, today);
        assert_eq!(cur, 3);
        assert_eq!(longest, 4);

        // Gap on both today and yesterday resets current streak to 0.
        active.remove(&d(2026, 6, 14));
        let (cur2, longest2) = compute_streaks(&active, today);
        assert_eq!(cur2, 0);
        assert_eq!(longest2, 4);

        // Writing today starts a fresh 1-day streak.
        active.insert(today);
        let (cur3, _) = compute_streaks(&active, today);
        assert_eq!(cur3, 1);
    }

    #[test]
    fn snapshot_detects_health_issues_todos_tags_and_on_this_day() {
        let dir = temp_vault("snapshot");
        fs::create_dir_all(dir.join("Daily")).unwrap();
        fs::write(
            dir.join("Daily/2025-05-10.md"),
            "# 2025-05-10\n\n去年的回忆内容 #journal\n- [x] Done task\n",
        )
        .unwrap();
        fs::write(
            dir.join("Daily/2024-05-10.md"),
            "# 2024-05-10\n\n前年的笔记 #journal #rust\n",
        )
        .unwrap();
        fs::write(
            dir.join("Daily/2026-05-10.md"),
            "# 2026-05-10\n\n今天写了 [[Hub]] 和 [[Missing]] 以及 [[Missing]]\n![[photo.png]]\n- [ ] Open task\n- [ ] \n#today\n",
        )
        .unwrap();
        fs::write(dir.join("Hub.md"), "# Hub\n\nConnected hub note #rust\n").unwrap();
        fs::write(dir.join("Orphan.md"), "# Orphan\n\nStanding alone\n").unwrap();
        fs::write(dir.join("Empty.md"), "---\ntitle: Empty\n---\n   \n").unwrap();
        fs::write(
            dir.join("SecretOnly.md"),
            "```jiyue-enc\nv: 1\ndata: XYZ\n```\n",
        )
        .unwrap();

        let mut vault = Vault::open_or_create(&dir);
        let today = d(2026, 5, 10);
        // Pin non-daily disk stamps deterministically.
        for note in &mut vault.notes {
            note.disk_stamp = day_stamp(d(2026, 5, 9));
        }

        let snap = VaultStatsSnapshot::compute_with_offset(&vault, today, 0);
        assert_eq!(snap.note_count, 7);
        assert_eq!(snap.heatmap.len(), 371);
        assert_eq!(snap.heatmap[0].date.weekday(), 0); // Monday-aligned
        assert_eq!(snap.todo_total, 2);
        assert_eq!(snap.todo_done, 1);
        assert_eq!(snap.todo_open, 1);
        assert_eq!(snap.today_notes, 1);
        assert!(snap.today_words > 0);
        assert_eq!(snap.current_streak, 2); // 2026-05-09 (non-daily) + 2026-05-10 (daily)

        // Broken links deduplicated and image embed ignored.
        assert_eq!(snap.broken_links.len(), 1);
        assert_eq!(snap.broken_links[0].target, "Missing");

        // Daily notes are excluded from orphan diagnostics even without links.
        let orphan_paths: Vec<&str> = snap.orphan_notes.iter().map(|r| r.path.as_str()).collect();
        assert!(!orphan_paths.contains(&"Hub.md"));
        assert!(!orphan_paths.contains(&"Daily/2026-05-10.md"));
        assert!(!orphan_paths.contains(&"Daily/2025-05-10.md"));
        assert!(!orphan_paths.contains(&"Daily/2024-05-10.md"));
        assert!(orphan_paths.contains(&"Orphan.md"));

        // Empty note excludes frontmatter-only, while ciphertext-only note is not treated as empty.
        let empty_paths: Vec<&str> = snap.empty_notes.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(empty_paths, vec!["Empty.md"]);

        // Untagged count includes Orphan, Empty, SecretOnly.
        assert_eq!(snap.untagged_count, 3);

        // Top tag is `journal` or `rust` with count 2.
        assert!(
            snap.tag_counts
                .iter()
                .any(|(t, c)| t == "journal" && *c == 2)
        );
        assert!(snap.tag_counts.iter().any(|(t, c)| t == "rust" && *c == 2));

        // On this day returns 2025 then 2024 (newest first).
        let otd_years: Vec<i32> = snap.on_this_day.iter().map(|e| e.date.year).collect();
        assert_eq!(otd_years, vec![2025, 2024]);
        assert_eq!(snap.on_this_day[0].excerpt, "去年的回忆内容 #journal");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn random_note_prefers_non_empty_and_excludes_current() {
        let dir = temp_vault("random");
        fs::write(dir.join("Empty.md"), "").unwrap();
        fs::write(dir.join("Current.md"), "# Current\n\nBody").unwrap();
        fs::write(dir.join("Target.md"), "# Target\n\nMeaningful text").unwrap();

        let vault = Vault::open_or_create(&dir);
        for seed in 0..16u64 {
            assert_eq!(
                pick_random_note(&vault, Some("Current.md"), seed),
                Some("Target.md".to_string())
            );
        }

        // Single non-matching note returns None when excluded.
        let dir_one = temp_vault("random-one");
        fs::write(dir_one.join("Only.md"), "hi").unwrap();
        let vault_one = Vault::open_or_create(&dir_one);
        assert_eq!(pick_random_note(&vault_one, Some("Only.md"), 42), None);
        assert_eq!(
            pick_random_note(&vault_one, None, 42),
            Some("Only.md".to_string())
        );

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir_one);
    }
}
