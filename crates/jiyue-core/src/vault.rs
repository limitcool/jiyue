use crate::buffer::{Note, file_disk_stamp};
use crate::fsops;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

struct ScannedMd {
    title: String,
    rel_path: String,
    full_path: PathBuf,
    disk_stamp: Option<(u64, u128)>,
}

#[cfg(test)]
mod title_tests {
    use super::*;

    #[test]
    fn plain_and_cjk_titles_are_accepted() {
        assert_eq!(safe_note_title("  全新笔记 "), Some("全新笔记".to_string()));
        assert_eq!(
            safe_note_title("v1.2 notes"),
            Some("v1.2 notes".to_string())
        );
        assert_eq!(safe_note_title("com10"), Some("com10".to_string()));
    }

    #[test]
    fn unsafe_titles_are_rejected() {
        for bad in [
            "",
            "   ",
            "a/b",
            "a\\b",
            "..",
            "../x",
            "x..y",
            ".hidden",
            "trailing.",
            "a:b",
            "a*b",
            "a?b",
            "a|b",
            "a#b",
            "a[b]",
            "tab\tname",
            "CON",
            "nul",
            "Com1",
            "LPT9.txt",
        ] {
            assert_eq!(safe_note_title(bad), None, "{:?} should be rejected", bad);
        }
        let long = "a".repeat(121);
        assert_eq!(safe_note_title(&long), None);
    }

    #[test]
    fn new_blank_note_has_an_empty_body() {
        let dir = std::env::temp_dir().join(format!("jiyue-blank-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut vault = Vault::open_or_create(&dir);
        vault.create_new_note("未命名 1");
        let idx = vault
            .notes
            .iter()
            .position(|n| n.path == "未命名 1.md")
            .expect("new note");
        assert_eq!(vault.notes[idx].title, "未命名 1");
        assert_eq!(vault.notes[idx].content(), "");
        assert_eq!(
            fs::read_to_string(dir.join("未命名 1.md")).unwrap_or_default(),
            ""
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_link_note_writes_file_and_reuses_existing_title() {
        let dir = std::env::temp_dir().join(format!("jiyue-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut vault = Vault::open_or_create(&dir);
        let before = vault.notes.len();

        let idx = vault.create_link_note("全新笔记").expect("create");
        assert_eq!(vault.notes.len(), before + 1);
        assert_eq!(vault.notes[idx].title, "全新笔记");
        assert!(dir.join("全新笔记.md").exists());
        let on_disk = fs::read_to_string(dir.join("全新笔记.md")).unwrap_or_default();
        assert_eq!(on_disk, "# 全新笔记\n\n");

        // Same title (any case) opens the existing note instead of creating another one.
        assert_eq!(vault.create_link_note("全新笔记"), Ok(idx));
        assert!(vault.create_link_note("../escape").is_err());
        assert_eq!(vault.notes.len(), before + 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_link_note_at_supports_subfolders_and_rejects_traversal() {
        let dir = std::env::temp_dir().join(format!("jiyue-link-at-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut vault = Vault::open_or_create(&dir);

        let idx = vault
            .create_link_note_at("_indexes/💻 后端与数据库.MD")
            .expect("create nested note");
        assert_eq!(vault.notes[idx].path, "_indexes/💻 后端与数据库.md");
        assert_eq!(vault.notes[idx].title, "💻 后端与数据库");
        assert!(dir.join("_indexes").join("💻 后端与数据库.md").is_file());
        assert!(vault.folders.contains(&"_indexes".to_string()));
        assert_eq!(
            vault.create_link_note_at("_indexes\\💻 后端与数据库"),
            Ok(idx)
        );

        assert!(vault.create_link_note_at("../escape").is_err());
        assert!(vault.create_link_note_at("a//b").is_err());
        assert!(vault.create_link_note_at("/abs").is_err());
        assert!(vault.create_link_note_at("").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_daily_note_uses_cached_settings_until_refreshed() {
        let dir = std::env::temp_dir().join(format!("jiyue-daily-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("Daily")).expect("mkdir");
        fs::create_dir_all(dir.join("Journal")).expect("mkdir");
        fs::write(dir.join("Daily").join("2026-11-16.md"), "# daily\n").expect("write");
        fs::write(dir.join("Journal").join("2026-11-16.md"), "# journal\n").expect("write");

        let mut vault = Vault::open_or_create(&dir);
        let d_idx = vault
            .notes
            .iter()
            .position(|n| n.path == "Daily/2026-11-16.md")
            .unwrap();
        let j_idx = vault
            .notes
            .iter()
            .position(|n| n.path == "Journal/2026-11-16.md")
            .unwrap();
        assert!(vault.is_daily_note(&vault.notes[d_idx]));
        assert!(!vault.is_daily_note(&vault.notes[j_idx]));

        // Writing config on disk does not affect cached check until refresh_daily_settings() runs.
        let cfg = crate::daily::DailySettings {
            folder: "Journal".to_string(),
            date_format: "YYYY-MM-DD".to_string(),
            template_path: String::new(),
        };
        cfg.save(&dir).unwrap();
        assert!(vault.is_daily_note(&vault.notes[d_idx]));
        assert!(!vault.is_daily_note(&vault.notes[j_idx]));

        let rev_before = vault.revision;
        vault.refresh_daily_settings();
        assert_eq!(vault.revision, rev_before + 1);
        assert!(!vault.is_daily_note(&vault.notes[d_idx]));
        assert!(vault.is_daily_note(&vault.notes[j_idx]));

        let _ = fs::remove_dir_all(&dir);
    }
}

/// A note title that is safe to use as the file name `<title>.md` in the vault root, or `None`.
/// The title is trimmed. Empty or over-long titles, path separators, `..`, control characters,
/// characters Windows forbids in file names, `#`, `|`, `[`, `]` and the reserved Windows device
/// names (CON, PRN, AUX, NUL, COM1-9, LPT1-9) are rejected.
pub fn safe_note_title(raw: &str) -> Option<String> {
    let title = raw.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return None;
    }
    if title
        .chars()
        .any(|c| c.is_control() || "/\\:*?\"<>|#[]".contains(c))
    {
        return None;
    }
    if title.contains("..") || title.starts_with('.') || title.ends_with('.') {
        return None;
    }
    let base = title
        .split('.')
        .next()
        .unwrap_or(title)
        .trim_end()
        .to_ascii_uppercase();
    if is_reserved_device_name(&base) {
        return None;
    }
    Some(title.to_string())
}

#[cfg(test)]
mod reload_tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn tabs_follow_their_notes_by_path() {
        // Note `b` moved to index 0 and note `c` was dropped.
        let paths = s(&["b.md", "a.md"]);
        let (tabs, tab, note) =
            remap_tab_state(&s(&["a.md", "c.md", "b.md"]), Some("b.md"), 2, &paths);
        assert_eq!(tabs, vec![1, 0]);
        assert_eq!(tab, 1);
        assert_eq!(note, 0);
    }

    #[test]
    fn active_note_removed_falls_back_to_same_tab_position() {
        let paths = s(&["a.md", "c.md"]);
        let (tabs, tab, note) =
            remap_tab_state(&s(&["a.md", "b.md", "c.md"]), Some("b.md"), 1, &paths);
        assert_eq!(tabs, vec![0, 1]);
        assert_eq!(tab, 1);
        assert_eq!(note, 1);
    }

    #[test]
    fn all_tabs_gone_opens_first_note_and_empty_vault_has_none() {
        let paths = s(&["x.md"]);
        assert_eq!(
            remap_tab_state(&s(&["gone.md"]), Some("gone.md"), 0, &paths),
            (vec![0], 0, 0)
        );
        assert_eq!(
            remap_tab_state(&s(&["gone.md"]), None, 3, &[]),
            (vec![], 0, 0)
        );
    }

    #[test]
    fn reload_keeps_tabs_and_content_and_skips_trash() {
        let dir = std::env::temp_dir().join(format!("jiyue-reload-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).expect("mkdir");
        fs::create_dir_all(dir.join(".trash")).expect("mkdir");
        fs::write(dir.join("a.md"), "# A\n").expect("write");
        fs::write(dir.join("sub").join("b.md"), "# B\n").expect("write");
        fs::write(dir.join(".trash").join("hidden.md"), "# H\n").expect("write");
        fs::create_dir_all(dir.join("empty")).expect("mkdir");

        let mut vault = Vault::open_or_create(&dir);
        assert_eq!(vault.notes.len(), 2);
        assert!(vault.notes.iter().any(|n| n.path == "sub/b.md"));
        assert_eq!(vault.folders, vec!["empty".to_string(), "sub".to_string()]);

        let a = vault.note_index_by_title("A").expect("a");
        vault.open_tabs = vec![a];
        vault.active_tab_index = 0;
        vault.active_note_index = a;
        vault.notes[a].set_content("# A unsaved\n");

        // Rename b.md into a.md's folder-less name, and keep a's unsaved text.
        fs::rename(dir.join("sub").join("b.md"), dir.join("c.md")).expect("rename");
        vault.reload_from_disk(
            &["a.md".to_string()],
            &[("sub/b.md".to_string(), "c.md".to_string())],
        );
        assert_eq!(vault.notes.len(), 2);
        assert_eq!(vault.active_note().map(|n| n.path.as_str()), Some("a.md"));
        assert_eq!(
            vault.active_note().map(|n| n.content()),
            Some("# A unsaved\n")
        );
        assert_eq!(vault.open_tabs.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }
}

/// Works out the tab state after the note list changed. `open_paths` are the paths of the open
/// tabs in tab order, `active_path` the active note (if any), `active_tab` the active tab
/// position before the change, and `paths` the note list after it.
///
/// Returns `(open_tabs, active_tab_index, active_note_index)` as indices into `paths`. Tabs whose
/// note is gone are dropped. When the active note is gone, the tab at the old active position (or
/// the last one) becomes active. When every tab is gone but notes remain, the first note is opened,
/// like a fresh vault. An empty list gives no tabs and index 0.
pub fn remap_tab_state(
    open_paths: &[String],
    active_path: Option<&str>,
    active_tab: usize,
    paths: &[String],
) -> (Vec<usize>, usize, usize) {
    let mut tabs: Vec<usize> = Vec::new();
    for path in open_paths {
        if let Some(idx) = paths.iter().position(|p| p == path)
            && !tabs.contains(&idx)
        {
            tabs.push(idx);
        }
    }
    if tabs.is_empty() {
        if paths.is_empty() {
            return (Vec::new(), 0, 0);
        }
        tabs.push(0);
    }
    let active_idx = active_path.and_then(|a| paths.iter().position(|p| p == a));
    let pos = match active_idx.and_then(|idx| tabs.iter().position(|&t| t == idx)) {
        Some(pos) => pos,
        None => active_tab.min(tabs.len() - 1),
    };
    let note = tabs[pos];
    (tabs, pos, note)
}

/// True for CON, PRN, AUX, NUL and COM1-COM9, LPT1-LPT9 (upper case, without extension).
fn is_reserved_device_name(base: &str) -> bool {
    if matches!(base, "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = base.as_bytes();
    bytes.len() == 4
        && (base.starts_with("COM") || base.starts_with("LPT"))
        && (b'1'..=b'9').contains(&bytes[3])
}

/// 2D Point on graph canvas
#[derive(Debug, Clone, Copy)]
pub struct GraphPoint {
    pub x: f32,
    pub y: f32,
}

/// What the graph needs of one note. The text is copied so the graph can be built off the UI
/// thread (see `build_graph`).
#[derive(Clone, Debug)]
pub struct GraphSource {
    pub id: String,
    pub title: String,
    pub content: String,
}

impl GraphSource {
    /// The graph input of a note.
    pub fn of(note: &Note) -> Self {
        Self {
            id: note.id.clone(),
            title: note.title.clone(),
            content: note.content().to_string(),
        }
    }
}

/// Lightweight graph input carrying only cached wikilink targets (no note body clone).
#[derive(Clone, Debug)]
pub struct GraphLinkSource {
    pub id: String,
    pub title: String,
    pub links: Vec<String>,
}

impl GraphLinkSource {
    /// Graph input derived from a note's pre-extracted wikilinks.
    pub fn of(note: &Note) -> Self {
        Self {
            id: note.id.clone(),
            title: note.title.clone(),
            links: note.wikilinks.clone(),
        }
    }
}

/// Builds the graph from the notes: an edge for each wikilink to another note's title (case
/// insensitive; the first note with that title is the target), and a circular initial layout.
/// Pure (no vault access), so it can run on a background thread.
pub fn build_graph(sources: &[GraphSource]) -> KnowledgeGraph {
    build_graph_impl(
        sources,
        |s| &s.id,
        |s| &s.title,
        |s, visit| {
            for target_title in crate::buffer::wikilink_targets(&s.content) {
                visit(&target_title);
            }
        },
    )
}

/// Builds the graph from pre-extracted [`GraphLinkSource`] items without cloning note bodies.
pub fn build_graph_from_links(sources: &[GraphLinkSource]) -> KnowledgeGraph {
    build_graph_impl(
        sources,
        |s| &s.id,
        |s| &s.title,
        |s, visit| {
            for target_title in &s.links {
                visit(target_title);
            }
        },
    )
}

fn build_graph_impl<S>(
    sources: &[S],
    id_of: impl Fn(&S) -> &str,
    title_of: impl Fn(&S) -> &str,
    for_each_link: impl Fn(&S, &mut dyn FnMut(&str)),
) -> KnowledgeGraph {
    let count = sources.len();
    if count == 0 {
        return KnowledgeGraph::default();
    }
    // Title (lower case) to the first note with it: the same match as a case-insensitive scan.
    let mut by_title: std::collections::HashMap<String, usize> =
        std::collections::HashMap::with_capacity(count);
    for (i, s) in sources.iter().enumerate() {
        by_title
            .entry(title_of(s).to_ascii_lowercase())
            .or_insert(i);
    }
    let mut edges = Vec::new();
    let mut link_counts = vec![0usize; count];
    for (from_idx, s) in sources.iter().enumerate() {
        for_each_link(s, &mut |target_title| {
            if let Some(&to_idx) = by_title.get(&target_title.to_ascii_lowercase())
                && from_idx != to_idx
            {
                edges.push(GraphEdge {
                    from_index: from_idx,
                    to_index: to_idx,
                });
                link_counts[from_idx] += 1;
                link_counts[to_idx] += 1;
            }
        });
    }

    // Circular force-directed initial distribution
    let center_x = 360.0f32;
    let center_y = 280.0f32;
    let radius_base = 180.0f32;

    let mut nodes = Vec::with_capacity(count);
    for (i, s) in sources.iter().enumerate() {
        let angle = (i as f32 / count as f32) * std::f32::consts::TAU;
        let dist = radius_base + ((i * 37) % 50) as f32 - 25.0;
        let x = center_x + angle.cos() * dist;
        let y = center_y + angle.sin() * dist;
        let links = link_counts[i];
        let radius = (8.0 + (links as f32 * 3.0)).min(24.0);

        nodes.push(GraphNode {
            id: id_of(s).to_string(),
            title: title_of(s).to_string(),
            note_index: i,
            x,
            y,
            radius,
            link_count: links,
        });
    }
    KnowledgeGraph { nodes, edges }
}

/// A node in the Obsidian knowledge graph
#[derive(Debug, Clone)]
pub struct GraphNode {
    pub id: String,
    pub title: String,
    pub note_index: usize,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub link_count: usize,
}

/// An edge connecting two notes in the knowledge graph
#[derive(Debug, Clone)]
pub struct GraphEdge {
    pub from_index: usize,
    pub to_index: usize,
}

/// Full knowledge graph model computed from Vault wikilinks
#[derive(Debug, Clone, Default)]
pub struct KnowledgeGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

/// Vault tree item: either a folder or a note
#[derive(Debug, Clone)]
pub enum VaultNode {
    Folder {
        name: String,
        children: Vec<VaultNode>,
        expanded: bool,
    },
    File {
        name: String,
        path: String,
        note_index: usize,
    },
}

/// The document vault managing all markdown files, disk persistence, and linkages
pub struct Vault {
    pub name: String,
    pub root_dir: PathBuf,
    pub notes: Vec<Note>,
    pub active_note_index: usize,
    pub open_tabs: Vec<usize>, // indices into notes
    pub active_tab_index: usize,
    pub graph: KnowledgeGraph,
    /// Folders under the root (vault-relative, forward slashes), empty ones included, sorted.
    /// Filled by every disk scan; internal folders (`.trash`, hidden ones) are left out.
    pub folders: Vec<String>,
    /// Monotonically incremented whenever notes, note contents, or folders change.
    pub revision: u64,
    /// Incremented when vault structure (paths, titles, folders, aliases, or full reload) changes.
    pub structure_revision: u64,
    /// Incremented when `#tags` across notes change or vault structure reloads.
    pub tags_revision: u64,
    /// Incremented when `[[wikilinks]]` across notes change or vault structure reloads.
    pub links_revision: u64,
    pub(crate) daily_settings_cache: crate::daily::DailySettings,
}

impl Vault {
    /// Open a vault from local directory, creating sample files if empty
    pub fn open_or_create(dir: &Path) -> Self {
        let _ = fs::create_dir_all(dir);
        let name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("我的笔记库")
            .to_string();

        let mut vault = Self {
            name,
            root_dir: dir.to_path_buf(),
            notes: Vec::new(),
            active_note_index: 0,
            open_tabs: Vec::new(),
            active_tab_index: 0,
            graph: KnowledgeGraph::default(),
            folders: Vec::new(),
            revision: 1,
            structure_revision: 1,
            tags_revision: 1,
            links_revision: 1,
            daily_settings_cache: crate::daily::DailySettings::default(),
        };

        // Scan directory for .md files
        vault.load_from_disk();
        vault.rebuild_graph();
        vault
    }

    /// Refreshes the in-memory `[daily]` settings cache from disk and bumps the vault revision.
    pub fn refresh_daily_settings(&mut self) {
        self.daily_settings_cache = crate::daily::DailySettings::load(&self.root_dir);
        self.bump_revision();
    }

    /// Bumps all vault revisions after structural, batch, or full-reload mutations.
    pub fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.structure_revision = self.structure_revision.wrapping_add(1);
        self.tags_revision = self.tags_revision.wrapping_add(1);
        self.links_revision = self.links_revision.wrapping_add(1);
    }

    /// Bumps fine-grained revisions after a single note's content changes in memory.
    pub fn bump_note_edit(
        &mut self,
        tags_changed: bool,
        links_changed: bool,
        aliases_changed: bool,
    ) {
        self.revision = self.revision.wrapping_add(1);
        if aliases_changed {
            self.structure_revision = self.structure_revision.wrapping_add(1);
        }
        if tags_changed {
            self.tags_revision = self.tags_revision.wrapping_add(1);
        }
        if links_changed {
            self.links_revision = self.links_revision.wrapping_add(1);
        }
    }

    /// Recursively load .md files from root_dir
    pub fn load_from_disk(&mut self) {
        let (md_files, folders) = Self::scan_entries_sorted(&self.root_dir);
        self.notes = Self::load_notes_parallel(&md_files);
        self.folders = folders;
        self.daily_settings_cache = crate::daily::DailySettings::load(&self.root_dir);
        self.bump_revision();
    }

    /// Walks the vault root and returns sorted markdown file descriptors and folders.
    fn scan_entries_sorted(root: &Path) -> (Vec<ScannedMd>, Vec<String>) {
        let mut md_files = Vec::new();
        let mut folders = Vec::new();
        Self::collect_entries(root, root, &mut md_files, &mut folders);
        folders.sort();
        md_files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
        (md_files, folders)
    }

    /// Walks `current` and collects `.md` file metadata and folders below `root`.
    /// Paths use forward slashes, and internal/hidden entries (`.trash`, dot-files, `*.tmp`) are skipped.
    fn collect_entries(
        root: &Path,
        current: &Path,
        files: &mut Vec<ScannedMd>,
        folders: &mut Vec<String>,
    ) {
        if let Ok(entries) = fs::read_dir(current) {
            for entry in entries.flatten() {
                let path = entry.path();
                let rel_path = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                if fsops::is_ignored(&rel_path) {
                    continue;
                }
                let is_dir = entry
                    .file_type()
                    .map(|ft| ft.is_dir())
                    .unwrap_or_else(|_| path.is_dir());
                if is_dir {
                    folders.push(rel_path);
                    Self::collect_entries(root, &path, files, folders);
                } else if path.extension().and_then(|e| e.to_str()) == Some("md") {
                    let title = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Untitled")
                        .to_string();
                    let disk_stamp = entry.metadata().ok().and_then(|m| file_disk_stamp(&m));
                    files.push(ScannedMd {
                        title,
                        rel_path,
                        full_path: path,
                        disk_stamp,
                    });
                }
            }
        }
    }

    fn read_scanned_note(item: &ScannedMd) -> Option<Note> {
        let bytes = fs::read(&item.full_path).ok()?;
        let (content, non_utf8) = match String::from_utf8(bytes) {
            Ok(s) => (s, false),
            Err(err) => (String::from_utf8_lossy(err.as_bytes()).into_owned(), true),
        };
        let disk_stamp = item.disk_stamp.or_else(|| {
            fs::metadata(&item.full_path)
                .ok()
                .and_then(|m| file_disk_stamp(&m))
        });
        let mut note = Note::new_with_stamp(&item.title, &item.rel_path, &content, disk_stamp);
        note.non_utf8 = non_utf8;
        Some(note)
    }

    fn load_notes_parallel(files: &[ScannedMd]) -> Vec<Note> {
        if files.len() < 32 {
            return files.iter().filter_map(Self::read_scanned_note).collect();
        }
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .clamp(2, 8);
        let chunk_size = files.len().div_ceil(threads);
        let mut out = Vec::with_capacity(files.len());
        std::thread::scope(|s| {
            let handles: Vec<_> = files
                .chunks(chunk_size)
                .map(|chunk| {
                    s.spawn(move || {
                        chunk
                            .iter()
                            .filter_map(Self::read_scanned_note)
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            for handle in handles {
                if let Ok(part) = handle.join() {
                    out.extend(part);
                }
            }
        });
        out
    }

    /// Re-reads the note list and folders from disk incrementally: notes in `keep_text` and
    /// untouched notes whose `(byte_len, modified_nanos)` disk fingerprint matches keep their
    /// existing `Note` (buffer + cached tags/wikilinks/aliases) without re-reading disk.
    pub fn reload_from_disk(&mut self, keep_text: &[String], renames: &[(String, String)]) {
        let renamed = |path: &str| -> String {
            renames
                .iter()
                .find(|(old, _)| old == path)
                .map(|(_, new)| new.clone())
                .unwrap_or_else(|| path.to_string())
        };
        let open_paths: Vec<String> = self
            .open_tabs
            .iter()
            .filter_map(|&i| self.notes.get(i))
            .map(|n| renamed(&n.path))
            .collect();
        let active_path = self.active_note().map(|n| renamed(&n.path));
        let active_tab = self.active_tab_index;

        let mut old_by_path: HashMap<String, Note> = HashMap::with_capacity(self.notes.len());
        for note in std::mem::take(&mut self.notes) {
            old_by_path.insert(renamed(&note.path), note);
        }

        let (scanned, folders) = Self::scan_entries_sorted(&self.root_dir);
        let mut slots: Vec<Option<Note>> = vec![None; scanned.len()];
        let mut to_read: Vec<(usize, &ScannedMd)> = Vec::new();

        for (idx, item) in scanned.iter().enumerate() {
            if let Some(mut old) = old_by_path.remove(&item.rel_path) {
                if keep_text.iter().any(|p| p == &item.rel_path) {
                    old.rename_in_place(&item.title, &item.rel_path);
                    old.disk_stamp = None;
                    slots[idx] = Some(old);
                    continue;
                }
                if item.disk_stamp.is_some() && old.disk_stamp == item.disk_stamp {
                    old.rename_in_place(&item.title, &item.rel_path);
                    slots[idx] = Some(old);
                    continue;
                }
            }
            to_read.push((idx, item));
        }

        if to_read.len() < 32 {
            for (idx, item) in to_read {
                slots[idx] = Self::read_scanned_note(item);
            }
        } else {
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .clamp(2, 8);
            let chunk_size = to_read.len().div_ceil(threads);
            let loaded_parts: Vec<(usize, Option<Note>)> = std::thread::scope(|s| {
                let handles: Vec<_> = to_read
                    .chunks(chunk_size)
                    .map(|chunk| {
                        s.spawn(move || {
                            chunk
                                .iter()
                                .map(|&(idx, item)| (idx, Self::read_scanned_note(item)))
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                let mut merged = Vec::with_capacity(to_read.len());
                for handle in handles {
                    if let Ok(part) = handle.join() {
                        merged.extend(part);
                    }
                }
                merged
            });
            for (idx, note) in loaded_parts {
                slots[idx] = note;
            }
        }

        let loaded: Vec<Note> = slots.into_iter().flatten().collect();
        let paths: Vec<String> = loaded.iter().map(|n| n.path.clone()).collect();
        self.notes = loaded;
        self.folders = folders;
        self.daily_settings_cache = crate::daily::DailySettings::load(&self.root_dir);
        self.bump_revision();

        let (tabs, tab, note) =
            remap_tab_state(&open_paths, active_path.as_deref(), active_tab, &paths);
        self.open_tabs = tabs;
        self.active_tab_index = tab;
        self.active_note_index = note;
        self.rebuild_graph();
    }

    /// Write all notes back to disk
    pub fn save_all(&self) {
        for (i, _) in self.notes.iter().enumerate() {
            let _ = self.save_note_to_disk(i);
        }
    }

    /// Save a specific note to disk
    pub fn save_note_to_disk(&self, index: usize) -> std::io::Result<()> {
        if let Some(note) = self.notes.get(index) {
            if note.non_utf8 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "refusing to overwrite non-UTF-8 note",
                ));
            }
            let file_path = self.root_dir.join(&note.path);
            // Temp file, fsync, then replace: a failed or interrupted save leaves the old file intact.
            crate::fsops::write_atomic(&file_path, note.content().as_bytes())
                .map_err(|err| std::io::Error::other(err.to_string()))?;
        }
        Ok(())
    }

    /// Save active note
    pub fn save_active_note(&self) -> std::io::Result<()> {
        self.save_note_to_disk(self.active_note_index)
    }

    /// Create a new note on disk and open it. The body starts empty: the title is the file name,
    /// so a heading is not written here (the first `# Heading` names the file later, see
    /// `files_ui::autoname`).
    pub fn create_new_note(&mut self, title: &str) {
        let filename = format!("{}.md", title);
        let note = Note::new(title, &filename, "");
        self.notes.push(note);
        let new_idx = self.notes.len() - 1;
        let _ = self.save_note_to_disk(new_idx);

        self.open_tabs.push(new_idx);
        self.active_tab_index = self.open_tabs.len() - 1;
        self.active_note_index = new_idx;
        self.bump_revision();
        self.rebuild_graph();
    }

    /// Delete currently active note
    pub fn delete_active_note(&mut self) -> bool {
        if self.notes.len() <= 1 {
            return false;
        }
        let del_idx = self.active_note_index;
        let file_path = self.root_dir.join(&self.notes[del_idx].path);
        let _ = fs::remove_file(file_path);

        self.notes.remove(del_idx);

        // Adjust open tabs
        self.open_tabs.retain(|&idx| idx != del_idx);
        for tab in &mut self.open_tabs {
            if *tab > del_idx {
                *tab -= 1;
            }
        }
        if self.open_tabs.is_empty() {
            self.open_tabs.push(0);
        }
        self.active_tab_index = 0;
        self.active_note_index = self.open_tabs[0];
        self.bump_revision();
        self.rebuild_graph();
        true
    }

    /// Recompute Graph View layout positions and topological links without cloning note bodies.
    pub fn rebuild_graph(&mut self) {
        self.graph = build_graph_from_links(&self.graph_link_sources());
    }

    /// The inputs of the graph: id, title and text of every note, in note order.
    pub fn graph_sources(&self) -> Vec<GraphSource> {
        self.notes.iter().map(GraphSource::of).collect()
    }

    /// Lightweight graph inputs containing only cached wikilink targets.
    pub fn graph_link_sources(&self) -> Vec<GraphLinkSource> {
        self.notes.iter().map(GraphLinkSource::of).collect()
    }

    /// Get currently active note
    pub fn active_note(&self) -> Option<&Note> {
        if self.open_tabs.is_empty() {
            return None;
        }
        self.notes.get(self.active_note_index)
    }

    /// Get mutable active note
    pub fn active_note_mut(&mut self) -> Option<&mut Note> {
        if self.open_tabs.is_empty() {
            return None;
        }
        self.notes.get_mut(self.active_note_index)
    }

    /// Collect all unique tags across the vault
    pub fn all_tags(&self) -> Vec<String> {
        let mut tags = Vec::new();
        for note in &self.notes {
            for tag in &note.tags {
                if !tags.contains(tag) {
                    tags.push(tag.clone());
                }
            }
        }
        tags
    }

    /// Build backlinks map: Target Note Title -> List of (Source Note Title, preview)
    pub fn get_backlinks(&self, target_title: &str) -> Vec<(String, String)> {
        if target_title.is_empty() {
            return Vec::new();
        }
        let mut backlinks = Vec::new();
        let mut target_lower: Option<String> = None;

        for note in &self.notes {
            if note.title == target_title {
                continue;
            }
            if !note
                .wikilinks
                .iter()
                .any(|link| link.eq_ignore_ascii_case(target_title))
            {
                continue;
            }
            let snippet = note
                .content()
                .lines()
                .find(|line| {
                    line.contains(target_title)
                        || contains_ignore_case(line, target_title, &mut target_lower)
                })
                .unwrap_or("Linked reference")
                .trim()
                .to_string();
            backlinks.push((note.title.clone(), snippet));
        }
        backlinks
    }

    /// Select or open a note by title (e.g. from wikilink click)
    pub fn open_note_by_title(&mut self, title: &str) -> bool {
        let clean_title = title.trim_matches(|c| c == '[' || c == ']');
        if let Some((idx, _)) = self.notes.iter().enumerate().find(|(_, n)| {
            n.title.eq_ignore_ascii_case(clean_title)
                || n.path.eq_ignore_ascii_case(clean_title)
                || n.path
                    .trim_end_matches(".md")
                    .eq_ignore_ascii_case(clean_title)
        }) {
            self.active_note_index = idx;
            if let Some(tab_pos) = self.open_tabs.iter().position(|&t| t == idx) {
                self.active_tab_index = tab_pos;
            } else {
                self.open_tabs.push(idx);
                self.active_tab_index = self.open_tabs.len() - 1;
            }
            true
        } else {
            false
        }
    }

    /// Index of the note titled `title` (case-insensitive).
    pub fn note_index_by_title(&self, title: &str) -> Option<usize> {
        self.notes
            .iter()
            .position(|n| n.title.eq_ignore_ascii_case(title))
    }

    /// Creates the note `title` in the vault root (an empty note with a `# title` heading) and
    /// saves it. Used when a wikilink points at a missing note. Returns the note's index; the
    /// caller opens it. An existing note with the same title is returned unchanged.
    pub fn create_link_note(&mut self, title: &str) -> Result<usize, String> {
        let title = safe_note_title(title).ok_or_else(|| "invalid note title".to_string())?;
        if let Some(idx) = self.note_index_by_title(&title) {
            return Ok(idx);
        }
        let filename = format!("{}.md", title);
        if self.root_dir.join(&filename).exists() {
            return Err(format!("{} already exists", filename));
        }
        let content = format!("# {}\n\n", title);
        self.notes.push(Note::new(&title, &filename, &content));
        let idx = self.notes.len() - 1;
        if let Err(err) = self.save_note_to_disk(idx) {
            self.notes.pop();
            return Err(err.to_string());
        }
        self.bump_revision();
        self.rebuild_graph();
        Ok(idx)
    }

    /// Creates a note at a safe vault-relative target path (e.g. `_indexes/Backend` or `Sub/Note.md`),
    /// creating any missing parent folders and adding them to `self.folders`.
    /// Returns the existing note index if a matching path already exists.
    pub fn create_link_note_at(&mut self, raw_target: &str) -> Result<usize, String> {
        let trimmed = raw_target.trim();
        if trimmed.is_empty() {
            return Err("invalid note path".to_string());
        }
        let segments: Vec<&str> = trimmed.split(['/', '\\']).collect();
        if segments
            .iter()
            .any(|s| s.is_empty() || *s == "." || *s == "..")
        {
            return Err("invalid note path".to_string());
        }
        let (dir_segs, last_seg) = segments.split_at(segments.len() - 1);
        let mut folder_accum = String::new();
        let mut parent_folders = Vec::new();
        for seg in dir_segs {
            let clean_dir =
                safe_note_title(seg).ok_or_else(|| "invalid folder name".to_string())?;
            if !folder_accum.is_empty() {
                folder_accum.push('/');
            }
            folder_accum.push_str(&clean_dir);
            parent_folders.push(folder_accum.clone());
        }
        let raw_leaf = last_seg[0];
        let leaf_stem = if fsops::ends_with_ignore_case(raw_leaf, ".md") {
            &raw_leaf[..raw_leaf.len() - 3]
        } else {
            raw_leaf
        };
        let title = safe_note_title(leaf_stem).ok_or_else(|| "invalid note title".to_string())?;
        let rel_path = if folder_accum.is_empty() {
            format!("{title}.md")
        } else {
            format!("{folder_accum}/{title}.md")
        };
        if let Some(idx) = self
            .notes
            .iter()
            .position(|n| n.path.eq_ignore_ascii_case(&rel_path))
        {
            return Ok(idx);
        }
        let abs = self.root_dir.join(&rel_path);
        if abs.exists() {
            return Err(format!("{rel_path} already exists"));
        }
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        for folder in parent_folders {
            if !self.folders.iter().any(|existing| existing == &folder) {
                self.folders.push(folder);
            }
        }
        self.folders.sort();
        let content = format!("# {title}\n\n");
        self.notes.push(Note::new(&title, &rel_path, &content));
        let idx = self.notes.len() - 1;
        if let Err(err) = self.save_note_to_disk(idx) {
            self.notes.pop();
            return Err(err.to_string());
        }
        self.bump_revision();
        self.rebuild_graph();
        Ok(idx)
    }

    /// Close a tab
    pub fn close_tab(&mut self, tab_pos: usize) {
        if tab_pos < self.open_tabs.len() {
            self.open_tabs.remove(tab_pos);
            if self.open_tabs.is_empty() {
                self.active_tab_index = 0;
                self.active_note_index = 0;
            } else if self.active_tab_index >= self.open_tabs.len() {
                self.active_tab_index = self.open_tabs.len() - 1;
                self.active_note_index = self.open_tabs[self.active_tab_index];
            } else {
                self.active_note_index = self.open_tabs[self.active_tab_index];
            }
        }
    }
}

fn contains_ignore_case(line: &str, target: &str, target_lower: &mut Option<String>) -> bool {
    if target.is_ascii() && line.is_ascii() {
        let needle = target.as_bytes();
        return line
            .as_bytes()
            .windows(needle.len())
            .any(|w| w.eq_ignore_ascii_case(needle));
    }
    let lower = target_lower.get_or_insert_with(|| target.to_lowercase());
    line.to_lowercase().contains(lower.as_str())
}

#[cfg(test)]
mod perf_tests {
    use super::*;

    #[test]
    fn parallel_load_is_deterministic_and_bumps_revision() {
        let dir = std::env::temp_dir().join(format!("jiyue-parload-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).expect("mkdir");
        for i in 0..48 {
            let name = format!("note_{:03}.md", 47 - i);
            let path = if i % 3 == 0 {
                dir.join("sub").join(name)
            } else {
                dir.join(name)
            };
            fs::write(path, format!("# Title {i}\nLinks [[Target]] #tag{i}")).expect("write");
        }

        let mut vault = Vault::open_or_create(&dir);
        assert_eq!(vault.notes.len(), 48);
        assert!(vault.revision >= 2);
        for w in vault.notes.windows(2) {
            assert!(w[0].path < w[1].path, "expected sorted paths");
        }

        let rev_before = vault.revision;
        vault.load_from_disk();
        assert_eq!(vault.revision, rev_before + 1);
        assert_eq!(vault.notes.len(), 48);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backlinks_use_cached_wikilinks_case_insensitively() {
        let dir = std::env::temp_dir().join(format!("jiyue-backlink-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("Alpha.md"), "# Alpha").expect("write");
        fs::write(dir.join("Ref1.md"), "See [[alpha|Alias]] here").expect("write");
        fs::write(dir.join("Ref2.md"), "Mentions Alpha without brackets").expect("write");

        let vault = Vault::open_or_create(&dir);
        let bl = vault.get_backlinks("Alpha");
        assert_eq!(bl.len(), 1);
        assert_eq!(bl[0].0, "Ref1");
        assert!(bl[0].1.contains("[[alpha|Alias]]"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn incremental_reload_reuses_untouched_arc_and_keeps_edited_note() {
        use std::sync::Arc;

        let dir = std::env::temp_dir().join(format!("jiyue-increload-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        for i in 0..40 {
            fs::write(
                dir.join(format!("n_{i:02}.md")),
                format!("# Note {i}\nBody {i}"),
            )
            .unwrap();
        }

        let mut vault = Vault::open_or_create(&dir);
        let unchanged_idx = vault
            .notes
            .iter()
            .position(|n| n.path == "n_05.md")
            .unwrap();
        let edited_idx = vault
            .notes
            .iter()
            .position(|n| n.path == "n_10.md")
            .unwrap();
        let kept_arc = vault.notes[unchanged_idx].content_arc();
        vault.notes[edited_idx].set_content("# Unsaved edit\n");

        // Modify n_15 on disk and delete n_20
        fs::write(dir.join("n_15.md"), "# Changed on disk\nNew text").unwrap();
        fs::remove_file(dir.join("n_20.md")).unwrap();

        vault.reload_from_disk(&["n_10.md".to_string()], &[]);
        assert_eq!(vault.notes.len(), 39);

        let n05 = vault.notes.iter().find(|n| n.path == "n_05.md").unwrap();
        assert!(
            Arc::ptr_eq(&kept_arc, &n05.content_arc()),
            "untouched note buffer must be reused with O(1) Arc identity"
        );
        let n10 = vault.notes.iter().find(|n| n.path == "n_10.md").unwrap();
        assert_eq!(n10.content(), "# Unsaved edit\n");
        let n15 = vault.notes.iter().find(|n| n.path == "n_15.md").unwrap();
        assert_eq!(n15.content(), "# Changed on disk\nNew text");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bump_note_edit_isolates_structure_tags_and_links_revisions() {
        let dir = std::env::temp_dir().join(format!("jiyue-rev-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("a.md"), "# A\n").unwrap();
        let mut vault = Vault::open_or_create(&dir);

        let (r0, s0, t0, l0) = (
            vault.revision,
            vault.structure_revision,
            vault.tags_revision,
            vault.links_revision,
        );
        vault.bump_note_edit(false, false, false);
        assert_eq!(vault.revision, r0 + 1);
        assert_eq!(vault.structure_revision, s0);
        assert_eq!(vault.tags_revision, t0);
        assert_eq!(vault.links_revision, l0);

        vault.bump_note_edit(true, false, false);
        assert_eq!(vault.tags_revision, t0 + 1);
        assert_eq!(vault.structure_revision, s0);
        assert_eq!(vault.links_revision, l0);

        vault.bump_note_edit(false, true, true);
        assert_eq!(vault.structure_revision, s0 + 1);
        assert_eq!(vault.links_revision, l0 + 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
