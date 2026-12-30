//! Vault watching: drains the watcher channel on a timer, reloads the note list after files were
//! created, removed or renamed, and reconciles notes changed on disk. A note whose editor is clean
//! is reloaded silently; a note with unsaved edits gets the conflict bar in the breadcrumb.

use std::fs;
use std::sync::mpsc::Receiver;

use gpui::{AnyElement, Context, Task, div, prelude::*, px};
use jiyue_core::fsops;
use jiyue_core::watch::{VaultEvent, VaultWatcher};

use super::{POLL_INTERVAL, RECONCILE_DELAY, actions, modals, pure};
use crate::RustdianApp;
use crate::ui::ext::{ExtEvent, ToastKind};
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{ButtonKind, button};

/// The watcher, its event channel and the polling task. Dropping it stops the watch.
pub struct WatchService {
    rx: Receiver<VaultEvent>,
    _watcher: VaultWatcher,
    _poll: Task<()>,
}

/// Starts watching the vault. Called once, on `ExtEvent::Started`.
pub fn start(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = match VaultWatcher::start(&app.vault.root_dir, tx) {
        Ok(watcher) => watcher,
        Err(err) => {
            app.toast(ToastKind::Warn, format!("无法监听笔记库的文件变化：{err}"));
            return;
        }
    };
    let poll = cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(POLL_INTERVAL).await;
            if this.update(cx, drain).is_err() {
                break;
            }
        }
    });
    app.ext.files.watch = Some(WatchService {
        rx,
        _watcher: watcher,
        _poll: poll,
    });
}

/// Handles everything the watcher reported since the last tick.
fn drain(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let events: Vec<VaultEvent> = match app.ext.files.watch.as_ref() {
        Some(service) => service.rx.try_iter().collect(),
        None => Vec::new(),
    };
    if super::purge_undo(app) {
        cx.notify();
    }
    if !events.is_empty() {
        handle_events(app, events, cx);
        cx.notify();
    }
}

/// Applies a batch of watcher events. Structural changes reload the note list once; modified
/// notes are reconciled one by one. Other modules hear about the paths through `VaultFilesChanged`.
pub fn handle_events(
    app: &mut RustdianApp,
    events: Vec<VaultEvent>,
    cx: &mut Context<RustdianApp>,
) {
    let mut structural = false;
    let mut changed: Vec<String> = Vec::new();
    let mut modified: Vec<String> = Vec::new();
    let mut removed: Vec<String> = Vec::new();
    let mut renames: Vec<(String, String)> = Vec::new();
    for event in events {
        match event {
            VaultEvent::Created(path) => {
                structural = true;
                changed.push(path);
            }
            VaultEvent::Removed(path) => {
                structural = true;
                changed.push(path.clone());
                removed.push(path);
            }
            VaultEvent::Renamed { from, to } => {
                structural = true;
                changed.push(from.clone());
                changed.push(to.clone());
                renames.push((from, to));
            }
            VaultEvent::Modified(path) => {
                if path.ends_with(".md") {
                    modified.push(path.clone());
                }
                changed.push(path);
            }
        }
    }
    changed.sort();
    changed.dedup();
    if changed.is_empty() {
        return;
    }

    // Renames of notes (a file, or a folder and every note below it): editors, tabs and the
    // remembered state follow the notes to their new paths before the list is reloaded.
    let before: Vec<String> = app.vault.notes.iter().map(|n| n.path.clone()).collect();
    let mut note_renames: Vec<(String, String)> = Vec::new();
    for (from, to) in &renames {
        note_renames.extend(pure::note_renames(&before, from, to));
    }
    actions::remap_state(app, &note_renames, None, cx);
    for (from, to) in renames.iter().filter(|(from, _)| !from.ends_with(".md")) {
        app.expanded_folders = pure::remap_keys(&app.expanded_folders, from, to);
    }

    // A dirty note whose file vanished (and that was not renamed) would lose its text when its
    // editor is dropped: write it back to its path.
    let dirty_paths: Vec<String> = app
        .editors
        .keys()
        .filter(|p| app.is_dirty(p, cx))
        .cloned()
        .collect();
    for path in dirty_paths {
        let gone = !app.vault.root_dir.join(&path).exists();
        let renamed = note_renames.iter().any(|(old, _)| *old == path);
        if gone && !renamed && removed.iter().any(|r| pure::is_under(&path, r)) {
            let text = app.editor_for(&path).map(|e| e.read(cx).text());
            if let Some(text) = text
                && fsops::write_atomic(&app.vault.root_dir.join(&path), text.as_bytes()).is_ok()
            {
                app.toast(
                    ToastKind::Warn,
                    format!("文件已在外部删除，未保存的内容已写回：{path}"),
                );
            }
        }
    }

    if structural {
        // Editors were re-keyed above, so their keys are the post-change paths.
        let keep: Vec<String> = app
            .editors
            .keys()
            .filter(|p| app.is_dirty(p, cx))
            .cloned()
            .collect();
        app.vault.reload_from_disk(&keep, &note_renames);
        let paths: Vec<String> = app.vault.notes.iter().map(|n| n.path.clone()).collect();
        app.ext.files.conflicts.retain(|p| paths.contains(p));
    }

    let mut any_links_changed = false;
    for path in modified {
        if handle_modified(app, &path, cx) {
            any_links_changed = true;
        }
    }
    if changed.iter().any(|p| p == ".jiyue/config.toml") {
        app.vault.refresh_daily_settings();
    }
    if any_links_changed {
        app.vault.rebuild_graph();
    }
    crate::ui::ext::on_event(app, &ExtEvent::VaultFilesChanged(changed), cx);
}

/// Refreshes open editors and vault index right after a sync run changed files on disk.
/// Clean open editors reload silently; dirty editors surface the conflict bar.
pub fn handle_sync_changed(
    app: &mut RustdianApp,
    changed: &[String],
    cx: &mut Context<RustdianApp>,
) {
    if changed.is_empty() {
        return;
    }
    let keep: Vec<String> = app
        .editors
        .keys()
        .filter(|p| app.is_dirty(p, cx))
        .cloned()
        .collect();
    app.vault.reload_from_disk(&keep, &[]);
    let vault_paths: Vec<String> = app.vault.notes.iter().map(|n| n.path.clone()).collect();
    app.ext.files.conflicts.retain(|p| vault_paths.contains(p));
    app.ext.files.non_active_rev = app.ext.files.non_active_rev.wrapping_add(1);

    let mut any_links_changed = false;
    for path in changed {
        if path.to_ascii_lowercase().ends_with(".md")
            && app.vault.root_dir.join(path).is_file()
            && handle_modified_inner(app, path, true, cx)
        {
            any_links_changed = true;
        }
    }
    if changed.iter().any(|p| p == ".jiyue/config.toml") {
        app.vault.refresh_daily_settings();
    }
    if any_links_changed {
        app.vault.rebuild_graph();
    }
    cx.notify();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReconcileAction {
    /// No open editor for this note; update the vault index only.
    NoEditor,
    /// The editor buffer already matches the disk text.
    Unchanged,
    /// Clean editor (and not composing via IME): reload from disk, keeping caret/scroll.
    Reload,
    /// Unsaved edits, restored recovery copy, or active IME composition: raise the conflict bar.
    Conflict,
}

fn should_skip_echo(last_written: Option<&str>, disk: &str, from_sync: bool) -> bool {
    !from_sync && last_written == Some(disk)
}

fn reconcile_decision(
    editor_text: Option<&str>,
    disk: &str,
    dirty_or_restored: bool,
    composing: bool,
) -> ReconcileAction {
    let Some(text) = editor_text else {
        return ReconcileAction::NoEditor;
    };
    if text == disk {
        return ReconcileAction::Unchanged;
    }
    if dirty_or_restored || composing {
        ReconcileAction::Conflict
    } else {
        ReconcileAction::Reload
    }
}

/// Reconciles one note with its file. Our own writes (the text we last saved) are ignored, and so
/// is a file that already equals the editor. Otherwise a clean editor is reloaded and a dirty one
/// gets the conflict bar. Returns `true` when the note's cached wikilinks changed.
pub fn handle_modified(app: &mut RustdianApp, path: &str, cx: &mut Context<RustdianApp>) -> bool {
    handle_modified_inner(app, path, false, cx)
}

fn handle_modified_inner(
    app: &mut RustdianApp,
    path: &str,
    from_sync: bool,
    cx: &mut Context<RustdianApp>,
) -> bool {
    let Ok(disk) = fs::read_to_string(app.vault.root_dir.join(path)) else {
        return false;
    };
    let last_written = app.ext.files.last_written.get(path).map(String::as_str);
    if should_skip_echo(last_written, &disk, from_sync) {
        return false;
    }
    let Some(idx) = app.vault.notes.iter().position(|n| n.path == path) else {
        return false;
    };
    let editor = app.editor_for(path);
    let action = if let Some(ed) = editor.as_ref() {
        let view = ed.read(cx);
        let restored = app.editors.get(path).is_some_and(|e| e.restored);
        reconcile_decision(
            Some(&view.text()),
            &disk,
            view.is_dirty() || restored,
            view.is_composing(),
        )
    } else {
        ReconcileAction::NoEditor
    };
    match action {
        ReconcileAction::Unchanged => {
            if app.ext.files.conflicts.iter().any(|p| p == path) {
                app.ext.files.conflicts.retain(|p| p != path);
                cx.notify();
            }
            return false;
        }
        ReconcileAction::Conflict => {
            let added = if !app.ext.files.conflicts.iter().any(|p| p == path) {
                app.ext.files.conflicts.push(path.to_string());
                true
            } else {
                false
            };
            if from_sync && added {
                let title = app.vault.notes[idx].title.clone();
                app.toast(
                    ToastKind::Warn,
                    crate::t!("sync-note-conflict-toast", title = title),
                );
            }
            cx.notify();
            return false;
        }
        ReconcileAction::Reload => {
            app.ext.files.conflicts.retain(|p| p != path);
            app.ext.files.last_written.remove(path);
            if let Some(ed) = editor.as_ref() {
                ed.update(cx, |ed, cx| ed.reload_disk_text(&disk, cx));
            }
            if let Some(entry) = app.editors.get_mut(path) {
                entry.dirty_seen = false;
            }
        }
        ReconcileAction::NoEditor => {}
    }
    let arc: std::sync::Arc<str> = std::sync::Arc::from(disk);
    let (tags_changed, links_changed, aliases_changed) = app.vault.notes[idx].set_content_arc(arc);
    app.vault.notes[idx].disk_stamp = fs::metadata(app.vault.root_dir.join(path))
        .ok()
        .and_then(|m| jiyue_core::buffer::file_disk_stamp(&m));
    app.vault
        .bump_note_edit(tags_changed, links_changed, aliases_changed);
    app.ext.files.non_active_rev = app.ext.files.non_active_rev.wrapping_add(1);
    if editor.is_some() {
        let title = app.vault.notes[idx].title.clone();
        app.toast(ToastKind::Info, format!("已从磁盘更新：{title}"));
    }
    cx.notify();
    links_changed
}

/// Records what this process just saved to `path`, and schedules a re-read a little later. The
/// watcher drops events for our own writes for two seconds, so an external edit made in that
/// window would otherwise go unnoticed.
pub fn note_saved(app: &mut RustdianApp, path: &str, cx: &mut Context<RustdianApp>) {
    if let Some(note) = app.vault.notes.iter().find(|n| n.path == path) {
        let text = note.content().to_string();
        app.ext.files.last_written.insert(path.to_string(), text);
    }
    let key = path.to_string();
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(RECONCILE_DELAY).await;
        let _ = this.update(cx, |app, cx| handle_modified(app, &key, cx));
    })
    .detach();
}

/// The active note's disk file replaces its editor text, unsaved edits included.
pub fn discard_and_reload(app: &mut RustdianApp, path: &str, cx: &mut Context<RustdianApp>) {
    let Ok(disk) = fs::read_to_string(app.vault.root_dir.join(path)) else {
        app.toast(ToastKind::Error, "无法读取磁盘上的文件");
        return;
    };
    app.ext.files.conflicts.retain(|p| p != path);
    if let Some(ed) = app.editor_for(path) {
        ed.update(cx, |ed, cx| ed.reload_disk_text(&disk, cx));
    }
    if let Some(entry) = app.editors.get_mut(path) {
        entry.dirty_seen = false;
    }
    if let Some(idx) = app.vault.notes.iter().position(|n| n.path == path) {
        let arc: std::sync::Arc<str> = std::sync::Arc::from(disk.as_str());
        let (tags_changed, links_changed, aliases_changed) =
            app.vault.notes[idx].set_content_arc(arc);
        app.vault.notes[idx].disk_stamp = fs::metadata(app.vault.root_dir.join(path))
            .ok()
            .and_then(|m| jiyue_core::buffer::file_disk_stamp(&m));
        app.vault
            .bump_note_edit(tags_changed, links_changed, aliases_changed);
        app.ext.files.non_active_rev = app.ext.files.non_active_rev.wrapping_add(1);
    }
    // The unsaved text is gone: the note is clean and its recovery copy is no longer needed.
    if let Some(entry) = app.editors.get_mut(path) {
        entry.restored = false;
        entry.base_mtime_ms = None;
        entry.save_failing = false;
    }
    app.journals.remove(path);
    app.ext.files.last_written.insert(path.to_string(), disk);
    cx.notify();
}

/// Keeps the editor text. The conflict bar goes away; autosave is rescheduled to write the editor text.
pub fn keep_mine(app: &mut RustdianApp, path: &str, cx: &mut Context<RustdianApp>) {
    app.ext.files.conflicts.retain(|p| p != path);
    if app.is_dirty(path, cx) {
        app.schedule_autosave(path, cx);
    }
    cx.notify();
}

/// The conflict bar for the active note, when its file changed on disk under unsaved edits.
pub fn conflict_bar(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Option<AnyElement> {
    let path = app.active_path()?.to_string();
    if !app.ext.files.conflicts.contains(&path) {
        return None;
    }
    let t = app.theme;
    let me = cx.entity();
    let (reload_me, keep_me, diff_me) = (me.clone(), me.clone(), me.clone());
    let (reload_path, keep_path) = (path.clone(), path);
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .h(px(40.0))
            .px(px(14.0))
            .bg(t.ac_soft)
            .border_b_1()
            .border_color(t.line_soft)
            .font_family(crate::ui::fonts::ui_name())
            .text_size(px(12.5))
            .text_color(t.tx)
            .child(icon("info-circle", 15.0, t.ac))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child("磁盘上的文件已被外部修改"),
            )
            .child(button(
                &t,
                "重新加载（丢弃我的修改）",
                ButtonKind::Ghost,
                None,
                move |_, _, cx| {
                    let path = reload_path.clone();
                    reload_me.update(cx, |app, cx| discard_and_reload(app, &path, cx));
                },
            ))
            .child(button(
                &t,
                "保留我的修改",
                ButtonKind::Ghost,
                None,
                move |_, _, cx| {
                    let path = keep_path.clone();
                    keep_me.update(cx, |app, cx| keep_mine(app, &path, cx));
                },
            ))
            .child(button(
                &t,
                "查看差异",
                ButtonKind::Secondary,
                None,
                move |_, _, cx| {
                    diff_me.update(cx, modals::open_diff);
                },
            ))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_updates_bypass_last_written_echo_guard() {
        assert!(should_skip_echo(Some("same"), "same", false));
        assert!(!should_skip_echo(Some("old"), "same", false));
        assert!(!should_skip_echo(None, "same", false));
        // A sync-reported disk change must never be swallowed by `last_written`.
        assert!(!should_skip_echo(Some("same"), "same", true));
    }

    #[test]
    fn reconcile_decision_covers_clean_dirty_composing_and_unchanged() {
        assert_eq!(
            reconcile_decision(None, "disk", false, false),
            ReconcileAction::NoEditor
        );
        assert_eq!(
            reconcile_decision(Some("same"), "same", false, false),
            ReconcileAction::Unchanged
        );
        assert_eq!(
            reconcile_decision(Some("same"), "same", true, true),
            ReconcileAction::Unchanged
        );
        assert_eq!(
            reconcile_decision(Some("old"), "new", false, false),
            ReconcileAction::Reload
        );
        assert_eq!(
            reconcile_decision(Some("local"), "remote", true, false),
            ReconcileAction::Conflict
        );
        assert_eq!(
            reconcile_decision(Some("preedit"), "remote", false, true),
            ReconcileAction::Conflict
        );
    }
}
