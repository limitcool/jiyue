//! Pure heading and indented-list folding logic (in-memory only, never modifies source `.md`).

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use crate::ui::md_style;

/// Kind of foldable Markdown structure at `header_line`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldKind {
    Heading(u8),
    List,
}

/// One foldable line range (`(header_line + 1)..=end_line` are hidden when folded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoldRegion {
    pub header_line: usize,
    pub header_start: usize,
    pub end_line: usize,
    pub kind: FoldKind,
}

fn leading_indent_cols(line: &str) -> (usize, usize) {
    let mut cols = 0usize;
    let mut bytes = 0usize;
    for b in line.bytes() {
        match b {
            b' ' => {
                cols += 1;
                bytes += 1;
            }
            b'\t' => {
                cols += 4;
                bytes += 1;
            }
            _ => break,
        }
    }
    (cols, bytes)
}

fn parse_fence_open(line: &str) -> Option<(char, usize, usize)> {
    let (cols, bytes) = leading_indent_cols(line);
    if cols > 3 {
        return None;
    }
    let rest = &line[bytes..];
    let first = rest.as_bytes().first().copied()?;
    if first != b'`' && first != b'~' {
        return None;
    }
    let run = rest.bytes().take_while(|&b| b == first).count();
    if run < 3 {
        return None;
    }
    let ch = first as char;
    // Backtick info string cannot contain another backtick per CommonMark.
    if ch == '`' && rest[run..].contains('`') {
        return None;
    }
    Some((ch, run, cols))
}

fn is_fence_close(line: &str, ch: char, min_len: usize) -> bool {
    let (cols, bytes) = leading_indent_cols(line);
    if cols > 3 {
        return false;
    }
    let trimmed = line[bytes..].trim_end_matches([' ', '\t', '\r']);
    trimmed.len() >= min_len && trimmed.bytes().all(|b| b == ch as u8)
}

/// Parses an ATX heading line (`#`..`######`), returning its level (1..=6).
fn parse_atx_heading(line: &str) -> Option<u8> {
    let (cols, bytes) = leading_indent_cols(line);
    if cols > 3 {
        return None;
    }
    let rest = line[bytes..].trim_end_matches('\r');
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let after = &rest[hashes..];
    if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
        Some(hashes as u8)
    } else {
        None
    }
}

/// Parses a Markdown list item (`- `, `* `, `+ `, `1. `, `1) `), returning indent columns.
fn parse_list_item(line: &str) -> Option<usize> {
    let (cols, bytes) = leading_indent_cols(line);
    let rest = &line[bytes..];
    let mut b = rest.bytes();
    match b.next()? {
        b'-' | b'*' | b'+' => {
            if matches!(b.next(), Some(b' ' | b'\t')) {
                Some(cols)
            } else {
                None
            }
        }
        c if c.is_ascii_digit() => {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 || digits > 9 {
                return None;
            }
            let after_num = &rest.as_bytes()[digits..];
            if matches!(after_num.first(), Some(b'.' | b')'))
                && matches!(after_num.get(1), Some(b' ' | b'\t'))
            {
                Some(cols)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Computes all foldable heading and indented-list regions in `text`, ordered by `header_line`.
/// Frontmatter and fenced code block internals are never misclassified as headings or lists.
pub fn compute_fold_regions(text: &str) -> Vec<FoldRegion> {
    if text.is_empty() {
        return Vec::new();
    }
    let fm_end = md_style::frontmatter_end(text);
    let mut lines: Vec<(usize, &str, bool)> = Vec::new();
    let mut off = 0usize;
    for raw in text.split('\n') {
        let is_fm = fm_end.is_some_and(|end| off < end);
        lines.push((off, raw, is_fm));
        off += raw.len() + 1;
    }

    let n = lines.len();
    let mut in_code = vec![false; n];
    let mut fence: Option<(char, usize)> = None;
    for (i, &(_, raw, is_fm)) in lines.iter().enumerate() {
        if is_fm {
            continue;
        }
        if let Some((ch, min_len)) = fence {
            in_code[i] = true;
            if is_fence_close(raw, ch, min_len) {
                fence = None;
            }
        } else if let Some((ch, run, _)) = parse_fence_open(raw) {
            in_code[i] = true;
            fence = Some((ch, run));
        }
    }

    let heading_levels: Vec<Option<u8>> = (0..n)
        .map(|i| {
            if lines[i].2 || in_code[i] {
                None
            } else {
                parse_atx_heading(lines[i].1)
            }
        })
        .collect();

    let mut regions = Vec::new();
    for i in 0..n {
        if lines[i].2 || in_code[i] {
            continue;
        }
        if let Some(level) = heading_levels[i] {
            let mut end = i;
            for (j, &next_lvl) in heading_levels.iter().enumerate().skip(i + 1) {
                if next_lvl.is_some_and(|lvl| lvl <= level) {
                    break;
                }
                end = j;
            }
            while end > i && lines[end].1.trim().is_empty() {
                end -= 1;
            }
            if end > i {
                regions.push(FoldRegion {
                    header_line: i,
                    header_start: lines[i].0,
                    end_line: end,
                    kind: FoldKind::Heading(level),
                });
            }
            continue;
        }

        if let Some(base_indent) = parse_list_item(lines[i].1) {
            let mut last_child = i;
            let mut list_fence_indent: Option<usize> = None;
            for j in (i + 1)..n {
                let raw = lines[j].1;
                if lines[j].2 || heading_levels[j].is_some() {
                    break;
                }
                if in_code[j] {
                    if let Some(fi) = list_fence_indent {
                        last_child = j;
                        if leading_indent_cols(raw).0 <= fi
                            && raw.trim_start().starts_with(['`', '~'])
                        {
                            // Keep list_fence_indent until in_code[j+1] turns false.
                        }
                        continue;
                    }
                    let ind = leading_indent_cols(raw).0;
                    if ind > base_indent {
                        list_fence_indent = Some(ind);
                        last_child = j;
                        continue;
                    }
                    break;
                } else {
                    list_fence_indent = None;
                }

                if raw.trim().is_empty() {
                    continue;
                }
                let (ind, _) = leading_indent_cols(raw);
                if ind > base_indent {
                    last_child = j;
                } else {
                    break;
                }
            }
            if last_child > i {
                regions.push(FoldRegion {
                    header_line: i,
                    header_start: lines[i].0,
                    end_line: last_child,
                    kind: FoldKind::List,
                });
            }
        }
    }

    regions
}

/// Returns a per-line boolean mask where `true` indicates the line is hidden by an active fold.
pub fn hidden_lines(
    regions: &[FoldRegion],
    folded: &BTreeSet<usize>,
    line_count: usize,
) -> Vec<bool> {
    let mut hidden = vec![false; line_count];
    if folded.is_empty() || regions.is_empty() {
        return hidden;
    }
    for region in regions {
        if folded.contains(&region.header_line) {
            let start = (region.header_line + 1).min(line_count);
            let end = region.end_line.min(line_count.saturating_sub(1));
            for slot in hidden.iter_mut().take(end + 1).skip(start) {
                *slot = true;
            }
        }
    }
    hidden
}

/// Finds a foldable region starting on `header_line` via binary search.
pub fn find_region(regions: &[FoldRegion], header_line: usize) -> Option<FoldRegion> {
    regions
        .binary_search_by_key(&header_line, |r| r.header_line)
        .ok()
        .map(|idx| regions[idx])
}

/// Returns the number of hidden lines if `header_line` is currently folded and valid.
pub fn folded_hidden_count(
    regions: &[FoldRegion],
    folded: &BTreeSet<usize>,
    header_line: usize,
) -> Option<usize> {
    if !folded.contains(&header_line) {
        return None;
    }
    find_region(regions, header_line).map(|r| r.end_line.saturating_sub(r.header_line))
}

/// Finds the best foldable `header_line` for a cursor on `line`:
/// prefers a foldable region starting on `line`, else the innermost region containing `line`.
pub fn foldable_header_for_line(regions: &[FoldRegion], line: usize) -> Option<usize> {
    if let Some(r) = find_region(regions, line) {
        return Some(r.header_line);
    }
    regions
        .iter()
        .rfind(|r| r.header_line < line && line <= r.end_line)
        .map(|r| r.header_line)
}

/// Unfolds every region whose hidden body covers `line`, returning `true` if any fold changed.
pub fn unfold_containing(
    folded: &mut BTreeSet<usize>,
    regions: &[FoldRegion],
    line: usize,
) -> bool {
    if folded.is_empty() {
        return false;
    }
    let to_open: Vec<usize> = regions
        .iter()
        .filter(|r| r.header_line < line && line <= r.end_line && folded.contains(&r.header_line))
        .map(|r| r.header_line)
        .collect();
    if to_open.is_empty() {
        return false;
    }
    for h in to_open {
        folded.remove(&h);
    }
    true
}

/// Shifts folded `header_line` indices across a document edit so unaffected sections stay folded.
pub fn adjust_folded_lines(folded: &mut BTreeSet<usize>, old_text: &str, new_text: &str) {
    if folded.is_empty() || old_text == new_text {
        return;
    }
    let old_lines: Vec<&str> = old_text.split('\n').collect();
    let new_lines: Vec<&str> = new_text.split('\n').collect();
    let min_len = old_lines.len().min(new_lines.len());

    let mut pref = 0usize;
    while pref < min_len && old_lines[pref] == new_lines[pref] {
        pref += 1;
    }
    let mut suff = 0usize;
    let max_suff = min_len - pref;
    while suff < max_suff
        && old_lines[old_lines.len() - 1 - suff] == new_lines[new_lines.len() - 1 - suff]
    {
        suff += 1;
    }

    let old_edit_end = old_lines.len() - suff;
    let new_edit_end = new_lines.len() - suff;
    let delta = new_lines.len() as isize - old_lines.len() as isize;
    let single_line_edit = old_edit_end == pref + 1 && new_edit_end == pref + 1;

    let mut next = BTreeSet::new();
    for &h in folded.iter() {
        if h < pref {
            next.insert(h);
        } else if h >= old_edit_end {
            let shifted = h as isize + delta;
            if shifted >= 0 {
                next.insert(shifted as usize);
            }
        } else if single_line_edit && h == pref {
            next.insert(pref);
        }
    }
    *folded = next;
}

/// Stable hash of the active folded header set for frame reuse keys.
pub fn hash_section_folds(folded: &BTreeSet<usize>) -> u64 {
    if folded.is_empty() {
        return 0;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    folded.len().hash(&mut h);
    for &line in folded {
        line.hash(&mut h);
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_hierarchy_and_trailing_blank_trimming() {
        let doc = "\
# H1 Title
intro
## H2 Section
body 1

### H3 Sub
sub body

# Next H1
after";
        let regions = compute_fold_regions(doc);
        assert_eq!(
            regions,
            vec![
                FoldRegion {
                    header_line: 0,
                    header_start: 0,
                    end_line: 6,
                    kind: FoldKind::Heading(1),
                },
                FoldRegion {
                    header_line: 2,
                    header_start: 17,
                    end_line: 6,
                    kind: FoldKind::Heading(2),
                },
                FoldRegion {
                    header_line: 5,
                    header_start: 39,
                    end_line: 6,
                    kind: FoldKind::Heading(3),
                },
                FoldRegion {
                    header_line: 8,
                    header_start: 60,
                    end_line: 9,
                    kind: FoldKind::Heading(1),
                },
            ]
        );
    }

    #[test]
    fn ignores_headings_inside_frontmatter_and_fenced_code() {
        let doc = "\
---
title: test
# comment in frontmatter
---
# Real Heading
```bash
# shell comment inside fence
echo hi
```
tail";
        let regions = compute_fold_regions(doc);
        assert_eq!(
            regions,
            vec![FoldRegion {
                header_line: 4,
                header_start: 45,
                end_line: 9,
                kind: FoldKind::Heading(1),
            }]
        );
    }

    #[test]
    fn indented_lists_including_tabs_tasks_and_ordered() {
        let doc = "\
- [ ] Parent
  - Child A
    - Grandchild A
  - Child B
1. Ordered
\t2) Nested tab
- Top sibling";
        let regions = compute_fold_regions(doc);
        assert_eq!(
            regions,
            vec![
                FoldRegion {
                    header_line: 0,
                    header_start: 0,
                    end_line: 3,
                    kind: FoldKind::List,
                },
                FoldRegion {
                    header_line: 1,
                    header_start: 13,
                    end_line: 2,
                    kind: FoldKind::List,
                },
                FoldRegion {
                    header_line: 4,
                    header_start: 56,
                    end_line: 5,
                    kind: FoldKind::List,
                },
            ]
        );
    }

    #[test]
    fn hidden_mask_innermost_lookup_and_unfold_containing() {
        let doc = "# H1\n## H2\ntext\n# End\nx";
        let regions = compute_fold_regions(doc);
        let mut folded = BTreeSet::from([1]);
        assert_eq!(
            hidden_lines(&regions, &folded, 5),
            vec![false, false, true, false, false]
        );
        assert_eq!(folded_hidden_count(&regions, &folded, 1), Some(1));
        assert_eq!(foldable_header_for_line(&regions, 2), Some(1));
        assert!(unfold_containing(&mut folded, &regions, 2));
        assert!(folded.is_empty());
    }

    #[test]
    fn adjust_folded_lines_shifts_below_edits() {
        let old = "# Top\nline\n# Mid\nsub\n# Bot\nend";
        let new = "# Top\nline\nextra1\nextra2\n# Mid\nsub\n# Bot\nend";
        let mut folded = BTreeSet::from([0, 2, 4]);
        adjust_folded_lines(&mut folded, old, new);
        assert_eq!(folded, BTreeSet::from([0, 4, 6]));
    }
}
