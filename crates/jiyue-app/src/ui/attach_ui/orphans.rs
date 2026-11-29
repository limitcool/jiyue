//! Unreferenced (orphaned) attachment scanning and formatting.

use std::collections::HashSet;
use std::path::Path;

use jiyue_core::buffer::Note;
use jiyue_md::embeds::{EmbedKind, embed_kind, parse_links};

use super::resolve::{VaultFiles, dir_of, is_safe_rel};

/// An attachment file on disk that is not referenced by any note in the vault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrphanEntry {
    pub rel: String,
    pub size: u64,
}

/// Scans `files` for non-note files not referenced by any link or embed in `notes`.
pub fn find_orphans(
    root: &Path,
    notes: &[Note],
    files: &VaultFiles,
    attach_folder: Option<&str>,
) -> Vec<OrphanEntry> {
    let mut referenced: HashSet<String> = HashSet::new();

    for note in notes {
        for link in parse_links(note.content()) {
            if link.external {
                continue;
            }
            let raw = link.target.trim();
            if raw.is_empty() || embed_kind(raw) == EmbedKind::Note {
                continue;
            }
            if let Some(resolved) = resolve_target(&note.path, raw, files, attach_folder) {
                referenced.insert(resolved);
            }
        }
    }

    let mut orphans = Vec::new();
    for rel in &files.files {
        if is_note_or_hidden(rel) || referenced.contains(rel) {
            continue;
        }
        let size = std::fs::metadata(root.join(rel))
            .map(|m| m.len())
            .unwrap_or(0);
        orphans.push(OrphanEntry {
            rel: rel.clone(),
            size,
        });
    }
    orphans.sort_by(|a, b| a.rel.cmp(&b.rel));
    orphans
}

fn is_note_or_hidden(rel: &str) -> bool {
    if rel.split('/').any(|seg| seg.starts_with('.')) {
        return true;
    }
    let lower = rel.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".txt")
}

fn resolve_target(
    note_path: &str,
    raw_target: &str,
    files: &VaultFiles,
    attach_folder: Option<&str>,
) -> Option<String> {
    let norm = raw_target.trim().replace('\\', "/");
    if let Some(rel_joined) = lexical_join(dir_of(note_path), &norm)
        && files.contains(&rel_joined)
    {
        return Some(rel_joined);
    }
    if is_safe_rel(&norm) && files.contains(&norm) {
        return Some(norm);
    }
    files.resolve(note_path, &norm, attach_folder)
}

fn lexical_join(dir: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = if dir.is_empty() {
        Vec::new()
    } else {
        dir.split('/').filter(|s| !s.is_empty()).collect()
    };
    for seg in target.split('/') {
        match seg {
            "" | "." => continue,
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    is_safe_rel(&joined).then_some(joined)
}

/// Formats byte counts cleanly (`B` / `KB` / `MB` / `GB`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn find_orphans_detects_unreferenced_and_keeps_relative_and_bare_links() {
        let root = std::env::temp_dir().join(format!("jiyue-orphans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("assets")).unwrap();
        std::fs::create_dir_all(root.join("files")).unwrap();

        let used_img = root.join("assets/used.png");
        let used_rel = root.join("assets/rel.png");
        let used_pdf = root.join("files/spec.pdf");
        let orphan_img = root.join("assets/unused.png");
        let orphan_bin = root.join("files/stale.pdf");
        std::fs::write(&used_img, b"1234").unwrap();
        std::fs::write(&used_rel, b"12345").unwrap();
        std::fs::write(&used_pdf, b"123456").unwrap();
        std::fs::write(&orphan_img, b"1234567").unwrap();
        std::fs::write(&orphan_bin, b"12345678").unwrap();

        let mut list = vec![
            "assets/rel.png".into(),
            "assets/unused.png".into(),
            "assets/used.png".into(),
            "files/spec.pdf".into(),
            "files/stale.pdf".into(),
            "notes/sub/doc.md".into(),
        ];
        list.sort();
        let files = VaultFiles {
            files: list,
            dims: HashMap::new(),
        };

        let notes = vec![Note::new(
            "doc",
            "notes/sub/doc.md",
            "![[used.png]]\n![](../../assets/rel.png)\n[规格](files/spec.pdf)\n",
        )];

        let found = find_orphans(&root, &notes, &files, Some("assets"));
        assert_eq!(
            found,
            vec![
                OrphanEntry {
                    rel: "assets/unused.png".into(),
                    size: 7,
                },
                OrphanEntry {
                    rel: "files/stale.pdf".into(),
                    size: 8,
                },
            ]
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn format_bytes_scales_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }
}
