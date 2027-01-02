//! Pure indexing, filtering, formatting, and sorting logic for the cross-note YAML frontmatter
//! properties table view. No GPUI dependency.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiyue_core::buffer::Note;
use jiyue_core::vault::Vault;
use jiyue_md::frontmatter::{self, Value};

use crate::ui::folder_key;
use crate::ui::history_ui::pure::local_parts;
use crate::ui::statusbar::compute_doc_stats;

/// Number of highest-frequency custom frontmatter columns enabled by default.
pub const DEFAULT_VISIBLE_PROP_COLS: usize = 4;
/// Maximum rows rendered in one pass to keep large vaults responsive.
pub const MAX_RENDER_ROWS: usize = 200;
/// Maximum folder filter chips displayed in the toolbar before summarizing overflow.
pub const MAX_FOLDER_CHIPS: usize = 12;
/// Maximum tag filter chips displayed in the toolbar before summarizing overflow.
pub const MAX_TAG_CHIPS: usize = 12;
/// Maximum custom property column toggle chips displayed before summarizing overflow.
pub const MAX_PROP_CHIPS: usize = 16;

/// One note row projected into the properties table index.
#[derive(Debug, Clone, PartialEq)]
pub struct PropNoteRow {
    pub note_index: usize,
    pub title: String,
    pub path: String,
    pub folder: String,
    pub words: usize,
    pub modified_ms: Option<i64>,
    pub tags: Vec<String>,
    pub has_frontmatter: bool,
    pub properties: BTreeMap<String, String>,
    /// Numeric value hint for properties parsed from YAML `Value::Number`.
    pub prop_numbers: BTreeMap<String, f64>,
}

impl PropNoteRow {
    /// Returns the formatted display text of `key`, or an empty slice if absent.
    pub fn prop_display(&self, key: &str) -> &str {
        self.properties.get(key).map(String::as_str).unwrap_or("")
    }

    /// Returns true when the note contains at least one decoded frontmatter property.
    pub fn has_properties(&self) -> bool {
        !self.properties.is_empty()
    }
}

/// Column by which table rows can be sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortColumn {
    Title,
    Folder,
    Words,
    Modified,
    Property(String),
}

/// Filter and sort criteria applied to a [`PropsTableIndex`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropsTableQuery {
    pub text: String,
    pub folder: Option<String>,
    pub tag: Option<String>,
    pub property_filter_key: Option<String>,
    pub property_filter_value: String,
    pub only_with_props: bool,
    pub sort_by: SortColumn,
    pub sort_asc: bool,
}

impl Default for PropsTableQuery {
    fn default() -> Self {
        Self {
            text: String::new(),
            folder: None,
            tag: None,
            property_filter_key: None,
            property_filter_value: String::new(),
            only_with_props: false,
            sort_by: SortColumn::Modified,
            sort_asc: false,
        }
    }
}

/// Precomputed vault-wide index of notes, frontmatter properties, folders, and tags.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PropsTableIndex {
    pub rows: Vec<PropNoteRow>,
    /// `(property_key, note_count)` ordered by count descending, then key ascending.
    pub property_columns: Vec<(String, usize)>,
    /// Distinct non-empty folder paths sorted alphabetically.
    pub folders: Vec<String>,
    /// Distinct tags ordered by frequency descending, then tag ascending.
    pub tags: Vec<String>,
    /// Count of notes that contain at least one frontmatter property.
    pub notes_with_props: usize,
}

/// Formats a decoded YAML frontmatter [`Value`] into a compact, readable table string.
pub fn format_value(value: &Value) -> String {
    match value {
        Value::Text(s) => s.trim().to_string(),
        Value::Number(n) => {
            if n.is_nan() {
                String::new()
            } else if n.is_infinite() {
                if n.is_sign_positive() {
                    "inf".to_string()
                } else {
                    "-inf".to_string()
                }
            } else if *n == 0.0 {
                "0".to_string()
            } else if n.fract() == 0.0 && n.abs() < 1e15 {
                format!("{}", *n as i64)
            } else {
                format!("{n}")
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Date(s) | Value::DateTime(s) => s.trim().to_string(),
        Value::List(items) => items
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Null => String::new(),
    }
}

/// Formats a Unix millisecond timestamp as `YYYY-MM-DD HH:MM` in local time, or `"—"`.
pub fn format_modified_ms(ms: Option<i64>) -> String {
    let Some(ms) = ms else {
        return "—".to_string();
    };
    match local_parts(ms) {
        Some((y, mo, d, h, mi)) => format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}"),
        None => "—".to_string(),
    }
}

/// Builds a [`PropsTableIndex`] from all notes currently loaded in `vault`.
pub fn build_index(vault: &Vault) -> PropsTableIndex {
    build_index_from_notes(&vault.notes)
}

/// Builds a [`PropsTableIndex`] directly from a slice of [`Note`] values.
pub fn build_index_from_notes(notes: &[Note]) -> PropsTableIndex {
    let mut rows = Vec::with_capacity(notes.len());
    let mut prop_counts: HashMap<String, usize> = HashMap::new();
    let mut tag_counts: HashMap<String, usize> = HashMap::new();
    let mut folder_set: BTreeSet<String> = BTreeSet::new();
    let mut notes_with_props = 0usize;

    for (note_index, note) in notes.iter().enumerate() {
        let content = note.content();
        let (fm, _) = frontmatter::split(content);
        let has_frontmatter = fm.is_some();

        let mut properties = BTreeMap::new();
        let mut prop_numbers = BTreeMap::new();
        if has_frontmatter {
            for prop in frontmatter::properties(content) {
                let display = format_value(&prop.value);
                if let Value::Number(n) = prop.value
                    && n.is_finite()
                {
                    let normalized = if n == 0.0 { 0.0 } else { n };
                    prop_numbers.insert(prop.key.clone(), normalized);
                }
                properties.insert(prop.key, display);
            }
        }

        if !properties.is_empty() {
            notes_with_props += 1;
            for key in properties.keys() {
                *prop_counts.entry(key.clone()).or_insert(0) += 1;
            }
        }

        let mut tags = Vec::new();
        for raw in note.tags.iter().chain(frontmatter::tags(content).iter()) {
            let clean = raw.trim().trim_start_matches('#').trim();
            if !clean.is_empty() && !tags.iter().any(|t: &String| t == clean) {
                tags.push(clean.to_string());
                *tag_counts.entry(clean.to_string()).or_insert(0) += 1;
            }
        }

        let folder = folder_key(&note.path);
        if !folder.is_empty() {
            folder_set.insert(folder.clone());
        }

        let words = compute_doc_stats(content).words;
        let modified_ms = note
            .disk_stamp
            .and_then(|(_, nanos)| i64::try_from(nanos / 1_000_000).ok());

        rows.push(PropNoteRow {
            note_index,
            title: note.title.clone(),
            path: note.path.clone(),
            folder,
            words,
            modified_ms,
            tags,
            has_frontmatter,
            properties,
            prop_numbers,
        });
    }

    let mut property_columns: Vec<(String, usize)> = prop_counts.into_iter().collect();
    property_columns.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut tag_entries: Vec<(String, usize)> = tag_counts.into_iter().collect();
    tag_entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let tags = tag_entries.into_iter().map(|(t, _)| t).collect();

    let folders = folder_set.into_iter().collect();

    PropsTableIndex {
        rows,
        property_columns,
        folders,
        tags,
        notes_with_props,
    }
}

/// Returns the default visible custom property columns (up to [`DEFAULT_VISIBLE_PROP_COLS`]).
pub fn default_visible_columns(index: &PropsTableIndex) -> Vec<String> {
    index
        .property_columns
        .iter()
        .take(DEFAULT_VISIBLE_PROP_COLS)
        .map(|(k, _)| k.clone())
        .collect()
}

/// Toggles sorting on `col`, flipping direction if already active or applying a sensible default.
pub fn toggle_sort(query: &mut PropsTableQuery, col: SortColumn) {
    if query.sort_by == col {
        query.sort_asc = !query.sort_asc;
    } else {
        query.sort_asc = !matches!(col, SortColumn::Modified | SortColumn::Words);
        query.sort_by = col;
    }
}

/// Counts active filters (excluding sort order).
pub fn active_filter_count(q: &PropsTableQuery) -> usize {
    let mut n = 0usize;
    if !q.text.trim().is_empty() {
        n += 1;
    }
    if q.folder.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        n += 1;
    }
    if q.tag.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        n += 1;
    }
    if q.property_filter_key
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || !q.property_filter_value.trim().is_empty()
    {
        n += 1;
    }
    if q.only_with_props {
        n += 1;
    }
    n
}

/// Filters and sorts rows in `index` according to `q`.
pub fn query_rows<'a>(index: &'a PropsTableIndex, q: &PropsTableQuery) -> Vec<&'a PropNoteRow> {
    let terms: Vec<String> = q
        .text
        .split_whitespace()
        .map(|s| s.to_lowercase())
        .collect();
    let folder_filter = q
        .folder
        .as_deref()
        .map(|s| s.trim().trim_matches('/'))
        .filter(|s| !s.is_empty());
    let tag_filter = q
        .tag
        .as_deref()
        .map(|s| s.trim().trim_start_matches('#').trim())
        .filter(|s| !s.is_empty());
    let prop_key = q
        .property_filter_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let prop_val_needle = q.property_filter_value.trim().to_lowercase();

    let mut out: Vec<&'a PropNoteRow> = index
        .rows
        .iter()
        .filter(|row| {
            if q.only_with_props && row.properties.is_empty() {
                return false;
            }
            if let Some(prefix) = folder_filter
                && !matches_folder_prefix(&row.folder, prefix)
            {
                return false;
            }
            if let Some(tag) = tag_filter
                && !row
                    .tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case(tag) || t == tag)
            {
                return false;
            }
            if !matches_property_filter(row, prop_key, &prop_val_needle) {
                return false;
            }
            if !terms.is_empty() && !matches_text_terms(row, &terms) {
                return false;
            }
            true
        })
        .collect();

    out.sort_by(|a, b| compare_rows(a, b, &q.sort_by, q.sort_asc));
    out
}

fn matches_folder_prefix(row_folder: &str, prefix: &str) -> bool {
    row_folder == prefix
        || row_folder
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn matches_property_filter(row: &PropNoteRow, key: Option<&str>, needle_lower: &str) -> bool {
    match key {
        Some(k) => {
            let Some(val) = row.properties.get(k) else {
                return false;
            };
            needle_lower.is_empty() || val.to_lowercase().contains(needle_lower)
        }
        None => {
            if needle_lower.is_empty() {
                true
            } else {
                row.properties
                    .values()
                    .any(|v| v.to_lowercase().contains(needle_lower))
            }
        }
    }
}

fn matches_text_terms(row: &PropNoteRow, terms: &[String]) -> bool {
    let title_l = row.title.to_lowercase();
    let path_l = row.path.to_lowercase();
    terms.iter().all(|term| {
        title_l.contains(term)
            || path_l.contains(term)
            || row.tags.iter().any(|t| t.to_lowercase().contains(term))
            || row
                .properties
                .iter()
                .any(|(k, v)| k.to_lowercase().contains(term) || v.to_lowercase().contains(term))
    })
}

fn compare_rows(a: &PropNoteRow, b: &PropNoteRow, sort_by: &SortColumn, asc: bool) -> Ordering {
    let primary = match sort_by {
        SortColumn::Title => apply_dir(natural_cmp(&a.title, &b.title), asc),
        SortColumn::Folder => apply_dir(natural_cmp(&a.folder, &b.folder), asc),
        SortColumn::Words => apply_dir(a.words.cmp(&b.words), asc),
        // Missing timestamps always sink to the bottom regardless of direction.
        SortColumn::Modified => match (a.modified_ms, b.modified_ms) {
            (Some(ma), Some(mb)) => apply_dir(ma.cmp(&mb), asc),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        },
        SortColumn::Property(key) => {
            let va = a.properties.get(key).map(String::as_str).unwrap_or("");
            let vb = b.properties.get(key).map(String::as_str).unwrap_or("");
            // Missing or empty values always sink to the bottom regardless of direction.
            match (va.is_empty(), vb.is_empty()) {
                (false, true) => Ordering::Less,
                (true, false) => Ordering::Greater,
                (true, true) => Ordering::Equal,
                (false, false) => apply_dir(
                    cmp_property_values(
                        va,
                        a.prop_numbers.get(key).copied(),
                        vb,
                        b.prop_numbers.get(key).copied(),
                    ),
                    asc,
                ),
            }
        }
    };

    primary
        .then_with(|| natural_cmp(&a.title, &b.title))
        .then_with(|| a.path.cmp(&b.path))
}

#[inline]
fn apply_dir(ord: Ordering, asc: bool) -> Ordering {
    if asc { ord } else { ord.reverse() }
}

fn parse_finite_f64(s: &str) -> Option<f64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let n = trimmed.parse::<f64>().ok()?;
    n.is_finite().then_some(if n == 0.0 { 0.0 } else { n })
}

fn cmp_f64(a: f64, b: f64) -> Ordering {
    let a = if a == 0.0 { 0.0 } else { a };
    let b = if b == 0.0 { 0.0 } else { b };
    a.total_cmp(&b)
}

/// Compares two non-empty property values numerically when both represent finite numbers,
/// otherwise falling back to [`natural_cmp`].
pub fn cmp_property_values(
    a_str: &str,
    a_num: Option<f64>,
    b_str: &str,
    b_num: Option<f64>,
) -> Ordering {
    let na = a_num
        .filter(|n| n.is_finite())
        .or_else(|| parse_finite_f64(a_str));
    let nb = b_num
        .filter(|n| n.is_finite())
        .or_else(|| parse_finite_f64(b_str));
    if let (Some(x), Some(y)) = (na, nb) {
        return cmp_f64(x, y);
    }
    natural_cmp(a_str, b_str)
}

/// Case-insensitive natural sort comparing ASCII digit runs numerically without overflow.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ba = a.as_bytes();
    let bb = b.as_bytes();
    let mut ia = 0usize;
    let mut ib = 0usize;

    while ia < ba.len() && ib < bb.len() {
        let a_digit = ba[ia].is_ascii_digit();
        let b_digit = bb[ib].is_ascii_digit();

        if a_digit && b_digit {
            let start_a = ia;
            while ia < ba.len() && ba[ia].is_ascii_digit() {
                ia += 1;
            }
            let start_b = ib;
            while ib < bb.len() && bb[ib].is_ascii_digit() {
                ib += 1;
            }

            let run_a = &ba[start_a..ia];
            let run_b = &bb[start_b..ib];
            let trim_a = strip_leading_zeros(run_a);
            let trim_b = strip_leading_zeros(run_b);

            let ord = trim_a
                .len()
                .cmp(&trim_b.len())
                .then_with(|| trim_a.cmp(trim_b));
            if ord != Ordering::Equal {
                return ord;
            }
            let len_ord = run_a.len().cmp(&run_b.len());
            if len_ord != Ordering::Equal {
                return len_ord;
            }
            continue;
        }

        let ca = a[ia..].chars().next().expect("valid char boundary");
        let cb = b[ib..].chars().next().expect("valid char boundary");
        let ord = ca.to_lowercase().cmp(cb.to_lowercase());
        if ord != Ordering::Equal {
            return ord;
        }
        ia += ca.len_utf8();
        ib += cb.len_utf8();
    }

    ba.len().cmp(&bb.len()).then_with(|| a.cmp(b))
}

fn strip_leading_zeros(bytes: &[u8]) -> &[u8] {
    let first_nonzero = bytes.iter().position(|&b| b != b'0').unwrap_or(bytes.len());
    if first_nonzero == bytes.len() {
        b"0"
    } else {
        &bytes[first_nonzero..]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_note(title: &str, path: &str, content: &str, modified_ms: Option<i64>) -> Note {
        let stamp = modified_ms.map(|ms| (content.len() as u64, (ms as u128) * 1_000_000));
        Note::new_with_stamp(title, path, content, stamp)
    }

    fn sample_notes() -> Vec<Note> {
        vec![
            make_note(
                "Note 10",
                "Projects/2026/Note 10.md",
                "---\nstatus: done\npriority: 2\nrating: 4.5\ndone: true\ndate: 2026-01-12\ntags: [rust, gpui]\nnote: null\n---\nBody ten #extra\n",
                Some(1_700_000_200_000),
            ),
            make_note(
                "Note 2",
                "Projects/Note 2.md",
                "---\nstatus: doing\npriority: 10\nrating: 3\ndone: false\nupdated: 2026-01-05 14:20\ntags:\n  - rust\n  - ui\n---\nBody two\n",
                Some(1_700_000_100_000),
            ),
            make_note(
                "Archive Spec",
                "ProjectsArchive/Spec.md",
                "---\nstatus: archived\npriority: 1\n---\nNot under Projects prefix\n",
                Some(1_700_000_300_000),
            ),
            make_note(
                "Plain Memo",
                "Plain Memo.md",
                "No frontmatter here #quick\n",
                None,
            ),
        ]
    }

    #[test]
    fn format_value_covers_all_yaml_variants() {
        assert_eq!(format_value(&Value::Text("  hello  ".into())), "hello");
        assert_eq!(format_value(&Value::Number(42.0)), "42");
        assert_eq!(format_value(&Value::Number(-0.0)), "0");
        assert_eq!(format_value(&Value::Number(3.25)), "3.25");
        assert_eq!(format_value(&Value::Number(f64::NAN)), "");
        assert_eq!(format_value(&Value::Number(f64::INFINITY)), "inf");
        assert_eq!(format_value(&Value::Number(f64::NEG_INFINITY)), "-inf");
        assert_eq!(format_value(&Value::Bool(true)), "true");
        assert_eq!(format_value(&Value::Bool(false)), "false");
        assert_eq!(
            format_value(&Value::Date("2026-05-01".into())),
            "2026-05-01"
        );
        assert_eq!(
            format_value(&Value::DateTime("2026-05-01 09:30".into())),
            "2026-05-01 09:30"
        );
        assert_eq!(
            format_value(&Value::List(vec![
                "alpha".into(),
                " ".into(),
                "beta".into()
            ])),
            "alpha, beta"
        );
        assert_eq!(format_value(&Value::Null), "");
    }

    #[test]
    fn build_index_discovers_columns_folders_and_tags_by_frequency() {
        let index = build_index_from_notes(&sample_notes());
        assert_eq!(index.rows.len(), 4);
        assert_eq!(index.notes_with_props, 3);

        // `priority` and `status` appear in 3 notes; alphabetical tie-break puts `priority` first.
        assert_eq!(index.property_columns[0], ("priority".to_string(), 3));
        assert_eq!(index.property_columns[1], ("status".to_string(), 3));

        let top4 = default_visible_columns(&index);
        assert_eq!(top4.len(), 4);
        assert_eq!(top4[0], "priority");
        assert_eq!(top4[1], "status");

        assert_eq!(
            index.folders,
            vec!["Projects", "Projects/2026", "ProjectsArchive"]
        );
        // `rust` appears in 2 notes, so it leads the tag list.
        assert_eq!(index.tags.first().map(String::as_str), Some("rust"));
        assert!(index.tags.contains(&"extra".to_string()));
        assert!(index.tags.contains(&"gpui".to_string()));
        assert!(index.tags.contains(&"quick".to_string()));

        // Formatted values for Note 10
        let n10 = &index.rows[0];
        assert!(n10.has_frontmatter);
        assert_eq!(n10.prop_display("done"), "true");
        assert_eq!(n10.prop_display("rating"), "4.5");
        assert_eq!(n10.prop_display("date"), "2026-01-12");
        assert_eq!(n10.prop_display("tags"), "rust, gpui");
        assert_eq!(n10.prop_display("note"), "");
        assert_eq!(n10.prop_numbers.get("priority"), Some(&2.0));
        assert_eq!(n10.prop_numbers.get("rating"), Some(&4.5));
    }

    #[test]
    fn query_combines_folder_prefix_tag_property_text_and_only_with_props() {
        let index = build_index_from_notes(&sample_notes());

        // Folder prefix must respect `/` boundary (`Projects` matches `Projects` & `Projects/2026`, not `ProjectsArchive`).
        let q = PropsTableQuery {
            folder: Some("Projects".into()),
            ..Default::default()
        };
        let rows = query_rows(&index, &q);
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, vec!["Note 10", "Note 2"]);

        // Combined: tag + property key/value substring + full-text match.
        let q = PropsTableQuery {
            folder: Some("Projects".into()),
            tag: Some("#rust".into()),
            property_filter_key: Some("status".into()),
            property_filter_value: "DO".into(),
            text: "2026 4.5".into(),
            only_with_props: true,
            sort_by: SortColumn::Title,
            sort_asc: true,
        };
        let rows = query_rows(&index, &q);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Note 10");

        // Only-with-props excludes Plain Memo.
        let q = PropsTableQuery {
            only_with_props: true,
            ..Default::default()
        };
        let rows = query_rows(&index, &q);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.title != "Plain Memo"));
    }

    #[test]
    fn natural_and_numeric_sorting_handle_asc_desc_and_missing_values() {
        let index = build_index_from_notes(&sample_notes());

        // Natural title sort: "Note 2" comes before "Note 10".
        let q = PropsTableQuery {
            sort_by: SortColumn::Title,
            sort_asc: true,
            ..Default::default()
        };
        let titles: Vec<&str> = query_rows(&index, &q)
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(
            titles,
            vec!["Archive Spec", "Note 2", "Note 10", "Plain Memo"]
        );

        // Numeric property sort ascending: 1, 2, 10, then missing at bottom.
        let q = PropsTableQuery {
            sort_by: SortColumn::Property("priority".into()),
            sort_asc: true,
            ..Default::default()
        };
        let titles: Vec<&str> = query_rows(&index, &q)
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(
            titles,
            vec!["Archive Spec", "Note 10", "Note 2", "Plain Memo"]
        );

        // Numeric property sort descending: 10, 2, 1, missing still at bottom.
        let q = PropsTableQuery {
            sort_by: SortColumn::Property("priority".into()),
            sort_asc: false,
            ..Default::default()
        };
        let titles: Vec<&str> = query_rows(&index, &q)
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(
            titles,
            vec!["Note 2", "Note 10", "Archive Spec", "Plain Memo"]
        );

        // Modified timestamp descending sinks missing `Plain Memo` to the bottom.
        let q = PropsTableQuery::default();
        let titles: Vec<&str> = query_rows(&index, &q)
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(
            titles,
            vec!["Archive Spec", "Note 10", "Note 2", "Plain Memo"]
        );

        // Direct natural_cmp checks including huge integers and case folding.
        assert_eq!(natural_cmp("v2", "v10"), Ordering::Less);
        assert_eq!(natural_cmp("alpha", "Beta"), Ordering::Less);
        assert_eq!(
            natural_cmp("item-99999999999999999999", "item-100000000000000000000"),
            Ordering::Less
        );
    }

    #[test]
    fn toggle_sort_flips_direction_and_sets_sensible_defaults() {
        let mut q = PropsTableQuery::default();
        assert_eq!(q.sort_by, SortColumn::Modified);
        assert!(!q.sort_asc);

        toggle_sort(&mut q, SortColumn::Modified);
        assert!(q.sort_asc);

        toggle_sort(&mut q, SortColumn::Title);
        assert_eq!(q.sort_by, SortColumn::Title);
        assert!(q.sort_asc);

        toggle_sort(&mut q, SortColumn::Words);
        assert_eq!(q.sort_by, SortColumn::Words);
        assert!(!q.sort_asc);
    }
}
