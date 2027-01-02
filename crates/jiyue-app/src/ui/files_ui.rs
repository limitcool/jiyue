//! File operations UI (wave 2, W2-F): file watching and external edits, the file tree's inline
//! rename and create rows, context menus, move, delete to trash with undo, the trash view and the
//! conflict bar for notes changed on disk.
//!
//! Layout: `files_ui/pure.rs` (name rules, path mapping, menu rows, diff; unit tested),
//! `files_ui/actions.rs` (file operations and the link-updating rename), `files_ui/watch.rs`
//! (watcher polling, reloads, external edits), `files_ui/menu.rs` (context menus),
//! `files_ui/modals.rs` (trash, move picker, diff, confirmations, undo toast).

pub mod actions;
pub mod autoname;
pub mod batch;
pub mod dnd;
mod menu;
mod modals;
mod pure;
mod recovery;
pub mod selection;
mod watch;

pub use modals::{confirm_close_despite_failures, local_offset_secs};
pub use recovery::start_recovery;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) type BacklinksData = (Vec<(String, String)>, Vec<(String, String)>);
type BacklinksCache = (u64, u64, PathBuf, String, Rc<BacklinksData>);
type TreeCache = (u64, PathBuf, Rc<crate::ui::sidebar::DirNode>);
type FlatTreeCache = (
    u64,
    PathBuf,
    Vec<String>,
    Rc<Vec<crate::ui::sidebar::FlatTreeRow>>,
);
type TagsCache = (u64, PathBuf, Rc<Vec<(String, usize)>>);
type TagTreeCache = (
    u64,
    PathBuf,
    Vec<String>,
    Rc<Vec<crate::ui::sidebar::TagTreeRow>>,
);
type LinkRefsCache = (u64, PathBuf, Rc<Vec<jiyue_core::links::NoteRef>>);
pub(crate) type InspectorData = (
    Rc<Vec<crate::buffer::HeadingItem>>,
    Rc<crate::ui::attach_ui::props::Block>,
);
type InspectorCache = (String, Arc<str>, InspectorData);

use gpui::{
    AnyElement, AppContext, Context, Entity, FocusHandle, KeyDownEvent, Subscription, Window,
};

use crate::ui::ext::{ExtCommand, ExtEvent, PaletteCommand, ToastKind};
use crate::ui::widgets::line_input::{LineInput, LineInputBlur, LineInputEvent};
use crate::{AppCommand, RustdianApp};

pub use pure::Target;
pub use watch::{conflict_bar, handle_sync_changed as on_sync_changed};

/// True when `path` has an unresolved external/sync disk conflict in `ext.files.conflicts`.
pub fn has_conflict(app: &RustdianApp, path: &str) -> bool {
    app.ext.files.conflicts.iter().any(|p| p == path)
}

/// Clears any unresolved external/sync disk conflict for `path`.
pub fn clear_conflict(app: &mut RustdianApp, path: &str) {
    app.ext.files.conflicts.retain(|p| p != path);
}

/// How often the watcher channel is drained.
const POLL_INTERVAL: Duration = Duration::from_millis(100);
/// After a save, the file is read again this long after it: a real external edit made within the
/// watcher's self-write window (2 s) is then still found.
const RECONCILE_DELAY: Duration = Duration::from_millis(2500);

/// Module state. Lives in `ExtState::files`.
#[derive(Default)]
pub struct State {
    /// The vault watcher and its polling task (started on `ExtEvent::Started`).
    watch: Option<watch::WatchService>,
    /// Keyboard focus of the file tree. Delete, F2, Enter and Menu act on the tree only while it
    /// holds the focus.
    pub tree_focus: Option<FocusHandle>,
    /// The tree row last clicked (a note path or a folder key).
    pub selected: Option<String>,
    /// The inline row being typed into (new note, new folder, rename).
    inline: Option<Inline>,
    /// Open context menu.
    menu: Option<menu::Menu>,
    /// Open modal (trash, move picker, diff, confirmation).
    modal: Option<modals::Modal>,
    /// The undo toast of the last file operation.
    pub(crate) undo: Option<UndoToast>,
    /// Notes whose file changed on disk while their editor has unsaved changes.
    conflicts: Vec<String>,
    /// The text this process last wrote to each note's file. Watcher events that just repeat it
    /// are not external changes.
    pub(crate) last_written: HashMap<String, String>,
    /// The closed folder under the dragged row and when the pointer arrived (see `dnd`).
    pub drag_hover: Option<(String, Instant)>,
    /// The automatic file name of new notes (see `autoname`).
    pub autoname: autoname::Session,
    /// The rows selected with Ctrl+click, Shift+click or Ctrl+A (see `selection`).
    pub selection: selection::Selection,
    /// Cached folder/file tree keyed by `(vault.revision, vault.root_dir)`.
    pub(crate) tree_cache: RefCell<Option<TreeCache>>,
    /// Cached visible flattened tree rows keyed by `(vault.revision, vault.root_dir, expanded_folders)`.
    pub(crate) flat_tree_cache: RefCell<Option<FlatTreeCache>>,
    /// Virtualized scroll handle for the sidebar file tree.
    pub tree_scroll: gpui::UniformListScrollHandle,
    /// Virtualized scroll handle for the sidebar tag list.
    pub tag_scroll: gpui::UniformListScrollHandle,
    /// Cached tag counts keyed by `(vault.revision, vault.root_dir)`.
    pub(crate) tags_cache: RefCell<Option<TagsCache>>,
    /// Cached flattened nested tag tree rows.
    pub(crate) tag_tree_cache: RefCell<Option<TagTreeCache>>,
    /// Expanded parent tags in the sidebar tag tree (e.g. `"work"`, `"work/project"`).
    pub(crate) expanded_tags: Vec<String>,
    /// Cached backlinks and unlinked mentions keyed by `(vault.revision, vault.root_dir, title)`.
    pub(crate) backlinks_cache: RefCell<Option<BacklinksCache>>,
    /// Cached link resolution targets keyed by `(vault.revision, vault.root_dir)`.
    pub(crate) link_refs_cache: RefCell<Option<LinkRefsCache>>,
    /// Cached outline headings and frontmatter block keyed by `(note.path, content_arc)`.
    pub(crate) inspector_cache: RefCell<Option<InspectorCache>>,
    /// Cached file creation date labels keyed by `(vault.root_dir, note.path)`.
    pub(crate) created_cache: RefCell<HashMap<(PathBuf, String), String>>,
    /// Incremented when another note (or external reload) changes, without invalidating on active-note typing.
    pub(crate) non_active_rev: u64,
}

/// Commands this module handles (sent as `ExtCommand::Files`).
#[derive(Clone, Debug)]
pub enum Command {
    NewFolder,
    RenameActive,
    DeleteActive,
    RestoreTrash,
    OpenTrash,
}

/// What the inline row creates or renames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineKind {
    /// A new note in the folder `dir` (`""` for the root).
    NewNote { dir: String },
    /// A new folder in `dir`.
    NewFolder { dir: String },
    /// Rename of a note (`is_dir` false, `path` ends with `.md`) or a folder.
    Rename { path: String, is_dir: bool },
}

/// The inline row of the file tree: an input with a red hint under it when the name is invalid.
pub struct Inline {
    pub kind: InlineKind,
    pub input: Entity<LineInput>,
    pub error: Option<String>,
    _sub: Subscription,
    _blur_sub: Subscription,
}

/// The undo toast: a message and an action that reverts the operation.
pub struct UndoToast {
    pub text: String,
    op: actions::UndoOp,
    until: std::time::Instant,
}

/// How long the undo toast stays.
const UNDO_LIFETIME: Duration = Duration::from_secs(8);

pub fn init(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.ext.files.tree_focus = Some(cx.focus_handle());
}

/// Overlays of this module: context menu, modal, undo toast.
pub fn overlays(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Vec<AnyElement> {
    let mut out = Vec::new();
    if let Some(el) = menu::overlay(app, cx) {
        out.push(el);
    }
    if let Some(el) = modals::overlay(app, cx) {
        out.push(el);
    }
    if let Some(el) = actions::undo_overlay(app, cx) {
        out.push(el);
    }
    out
}

/// Menu keys (arrows, Enter, Escape) and the Escape of the modal and the inline row. Other keys
/// go on to the app.
pub fn handle_key(app: &mut RustdianApp, ev: &KeyDownEvent, cx: &mut Context<RustdianApp>) -> bool {
    let key = ev.keystroke.key.as_str();
    if app.ext.files.menu.is_some() {
        return menu::handle_key(app, key, cx);
    }
    let modifiers = ev.keystroke.modifiers;
    if key == "enter"
        && !(modifiers.control || modifiers.alt || modifiers.platform)
        && matches!(app.ext.files.modal, Some(modals::Modal::Confirm(_)))
    {
        return modals::confirm_enter(app, cx);
    }
    if key == "escape" {
        if app.ext.files.modal.is_some() {
            app.ext.files.modal = None;
            cx.notify();
            return true;
        }
        if app.ext.files.inline.is_some() {
            app.ext.files.inline = None;
            cx.notify();
            return true;
        }
    }
    false
}

/// Starts the watcher on `ExtEvent::Started`; reacts to saves and theme changes.
pub fn on_event(app: &mut RustdianApp, ev: &ExtEvent, cx: &mut Context<RustdianApp>) {
    match ev {
        ExtEvent::Started => watch::start(app, cx),
        ExtEvent::NoteSaved(path) => watch::note_saved(app, path, cx),
        ExtEvent::ThemeChanged => {
            let theme = app.theme;
            if let Some(inline) = app.ext.files.inline.as_ref() {
                inline
                    .input
                    .update(cx, |input, cx| input.set_theme(theme, cx));
            }
            if let Some(modals::Modal::Move { filter, .. }) = app.ext.files.modal.as_ref() {
                let filter = filter.clone();
                filter.update(cx, |input, cx| input.set_theme(theme, cx));
            }
        }
        _ => {}
    }
}

/// Runs a command. Palette rows and the tree both come here.
pub fn run(app: &mut RustdianApp, cmd: Command, cx: &mut Context<RustdianApp>) {
    match cmd {
        Command::NewFolder => {
            let dir = app
                .active_path()
                .map(pure::parent_of)
                .unwrap_or("")
                .to_string();
            start_inline(app, InlineKind::NewFolder { dir }, cx);
        }
        Command::RenameActive => {
            if let Some(path) = app.active_path().map(str::to_string) {
                reveal_path(app, &path);
                start_inline(
                    app,
                    InlineKind::Rename {
                        path,
                        is_dir: false,
                    },
                    cx,
                );
            }
        }
        Command::DeleteActive => {
            if let Some(path) = app.active_path().map(str::to_string) {
                modals::confirm_delete(app, path, false);
            }
        }
        Command::RestoreTrash => {
            let entries = jiyue_core::fsops::list_trash(&app.vault.root_dir).unwrap_or_default();
            match entries.into_iter().next() {
                Some(entry) => {
                    if let Err(message) = actions::restore_entry(app, &entry, cx) {
                        app.toast(ToastKind::Error, message);
                    }
                }
                None => app.toast(ToastKind::Info, "回收站是空的"),
            }
        }
        Command::OpenTrash => modals::open_trash(app),
    }
    cx.notify();
}

/// Palette rows of this module.
pub fn palette_commands() -> Vec<PaletteCommand> {
    let files = |c: Command| AppCommand::Ext(ExtCommand::Files(c));
    vec![
        PaletteCommand {
            label: "新建文件夹",
            icon: "folder-plus",
            shortcut: "",
            command: files(Command::NewFolder),
        },
        PaletteCommand {
            label: "重命名当前笔记",
            icon: "pencil",
            shortcut: "F2",
            command: files(Command::RenameActive),
        },
        PaletteCommand {
            label: "删除当前笔记",
            icon: "trash",
            shortcut: "",
            command: files(Command::DeleteActive),
        },
        PaletteCommand {
            label: "回收站",
            icon: "trash",
            shortcut: "",
            command: files(Command::OpenTrash),
        },
        PaletteCommand {
            label: "恢复最近删除的项目",
            icon: "arrow-up",
            shortcut: "",
            command: files(Command::RestoreTrash),
        },
    ]
}

pub fn statusbar_items(_app: &RustdianApp, _cx: &mut Context<RustdianApp>) -> Vec<AnyElement> {
    Vec::new()
}

/// True while a context menu or a modal is open (it then takes the focus).
pub fn overlay_open(app: &RustdianApp) -> bool {
    app.ext.files.menu.is_some() || app.ext.files.modal.is_some()
}

// ---------------------------------------------------------------------------
// Shared helpers used by the sub-modules and the sidebar, tab strip and crumb.
// ---------------------------------------------------------------------------

fn app_window_handle(cx: &gpui::App) -> Option<gpui::AnyWindowHandle> {
    cx.active_window()
        .filter(|h| h.downcast::<RustdianApp>().is_some())
        .or_else(|| {
            cx.windows()
                .into_iter()
                .find(|h| h.downcast::<RustdianApp>().is_some())
        })
}

/// Runs `f` with the window once the current event is over. Entities that are updated from a
/// subscription or a timer have no `Window`; this prefers the active window and falls back to the
/// app's own window handle (on Linux `active_window()` reflects `keyboard_focused_window`, which
/// can be `None` on blur or across compositor focus transitions).
fn with_window(
    cx: &mut Context<RustdianApp>,
    f: impl FnOnce(&mut RustdianApp, &mut Window, &mut Context<RustdianApp>) + 'static,
) {
    let Some(handle) = app_window_handle(cx) else {
        eprintln!("files_ui: no app window handle available for deferred action");
        return;
    };
    let weak = cx.weak_entity();
    cx.spawn(async move |_, cx| {
        if let Err(err) = cx.update_window(handle, |_, window, cx| {
            let _ = weak.update(cx, |app, cx| f(app, window, cx));
        }) {
            eprintln!("files_ui: failed to update window for deferred action: {err}");
        }
    })
    .detach();
}

/// Makes `path` visible in the tree: its folders are expanded and the row is selected and scrolled
/// into view.
pub fn reveal_path(app: &mut RustdianApp, path: &str) {
    for key in pure::ancestor_keys(path) {
        if !app.expanded_folders.contains(&key) {
            app.expanded_folders.push(key);
        }
    }
    app.ext.files.selected = Some(path.to_string());
    let rows = super::sidebar::cached_flat_rows(app);
    if let Some(ix) = rows.iter().position(|row| match row {
        super::sidebar::FlatTreeRow::Folder { key, .. } => key == path,
        super::sidebar::FlatTreeRow::File { path: p, .. } => p == path,
    }) {
        app.ext
            .files
            .tree_scroll
            .scroll_to_item(ix, gpui::ScrollStrategy::Center);
    }
}

/// Expands a folder and its parents (`key` is a folder key such as `a/b`).
pub fn expand_folder(app: &mut RustdianApp, key: &str) {
    if key.is_empty() {
        return;
    }
    for part in pure::ancestor_keys(&format!("{key}/x")) {
        if !app.expanded_folders.contains(&part) {
            app.expanded_folders.push(part);
        }
    }
}

/// Opens the context menu of the file tree or the tab strip at window point `pos`.
pub fn open_menu(app: &mut RustdianApp, target: Target, pos: (f32, f32), window: &Window) {
    let size = window.viewport_size();
    let win = (f32::from(size.width), f32::from(size.height));
    menu::open(app, target, pos, win);
}

/// Opens the trash view (the sidebar's trash button).
pub fn open_trash_view(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    modals::open_trash(app);
    cx.notify();
}

/// A click on a tree row (see `selection`): the selection follows the modifiers of the click.
pub fn select_row(app: &mut RustdianApp, path: &str, mode: selection::ClickMode) {
    let visible = super::sidebar::visible_rows(app);
    app.ext.files.selection.click(&visible, path, mode);
    app.ext.files.selected = Some(path.to_string());
}

/// Ctrl+A in the tree: every visible row is selected.
pub fn select_all_rows(app: &mut RustdianApp) {
    let visible = super::sidebar::visible_rows(app);
    app.ext.files.selection.select_all(&visible);
}

/// A right click on a tree row: a row outside the selection replaces it; a row inside keeps the
/// selection, so the menu acts on all of it.
pub fn context_select(app: &mut RustdianApp, path: &str) {
    if app.ext.files.selection.contains(path) {
        app.ext.files.selected = Some(path.to_string());
    } else {
        select_row(app, path, selection::ClickMode::Plain);
    }
}

/// Whether a context menu on `path` acts on the whole selection (a multi-selection that holds it).
pub fn acts_on_selection(app: &RustdianApp, path: &str) -> bool {
    app.ext.files.selection.len() > 1 && app.ext.files.selection.contains(path)
}

/// The rows a drag of `path` carries: the whole selection when `path` is part of a multi-selection.
pub fn drag_items(app: &RustdianApp, path: &str, is_dir: bool) -> Vec<(String, bool)> {
    if acts_on_selection(app, path) {
        selected_items(app)
    } else {
        vec![(path.to_string(), is_dir)]
    }
}

/// The rows a batch action acts on, as `(path, is_dir)`: the selection without the rows inside a
/// selected folder. Notes end in `.md`; every other row is a folder.
pub fn selected_items(app: &RustdianApp) -> Vec<(String, bool)> {
    let items = app.ext.files.selection.items().to_vec();
    selection::effective_roots(&items, |p| !p.ends_with(".md"))
        .into_iter()
        .map(|p| {
            let is_dir = !p.ends_with(".md");
            (p, is_dir)
        })
        .collect()
}

/// Focuses the tree (so that Delete, F2 and Enter act on the selection).
pub fn focus_tree(app: &RustdianApp, window: &mut Window, cx: &mut gpui::App) {
    if let Some(handle) = app.ext.files.tree_focus.as_ref() {
        window.focus(handle, cx);
    }
}

/// Key handling of the file tree (called from the tree's own key listener).
pub fn tree_key(
    app: &mut RustdianApp,
    ev: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<RustdianApp>,
) {
    // Keys typed into an inline row bubble up to the tree too; the row owns them.
    if app.ext.files.inline.is_some() {
        return;
    }
    let key = ev.keystroke.key.as_str();
    let modifiers = ev.keystroke.modifiers;
    // Ctrl+A selects every visible row; Escape clears a multi-selection.
    if key == "a" && modifiers.control && !modifiers.shift && !modifiers.alt {
        select_all_rows(app);
        cx.notify();
        return;
    }
    if key == "escape" && !app.ext.files.selection.is_empty() {
        app.ext.files.selection.clear();
        cx.notify();
        return;
    }
    let Some(selected) = app.ext.files.selected.clone() else {
        return;
    };
    // Notes always end in `.md`; every other tree row is a folder.
    let is_dir = !selected.ends_with(".md");
    // Rename and delete are registry commands of the sidebar (ui/keymap.rs).
    let command = crate::ui::keymap::lookup_key(&ev.keystroke, crate::ui::keymap::When::Sidebar);
    if command == Some("file.rename") {
        start_inline(
            app,
            InlineKind::Rename {
                path: selected,
                is_dir,
            },
            cx,
        );
        return;
    }
    if command == Some("file.delete") {
        if app.ext.files.selection.len() > 1 {
            modals::confirm_delete_many(app, selected_items(app));
        } else {
            modals::confirm_delete(app, selected, is_dir);
        }
        return;
    }
    match key {
        "enter" if is_dir => {
            if let Some(pos) = app.expanded_folders.iter().position(|k| *k == selected) {
                app.expanded_folders.remove(pos);
            } else {
                app.expanded_folders.push(selected);
            }
        }
        "enter" => {
            if let Some(idx) = app.note_index(&selected) {
                app.open_note_by_index(idx);
            }
        }
        "menu" => {
            let pos = (260.0, 200.0);
            open_menu(
                app,
                Target::Tree {
                    path: selected,
                    is_dir,
                },
                pos,
                window,
            );
        }
        _ => return,
    }
    cx.notify();
}

/// Whether an inline create/rename input row is currently open in the file tree.
pub fn has_inline(app: &RustdianApp) -> bool {
    app.ext.files.inline.is_some()
}

/// The focus handle of the open inline row (new note, new folder, rename), if any.
pub fn inline_focus_handle(app: &RustdianApp, cx: &gpui::App) -> Option<gpui::FocusHandle> {
    app.ext
        .files
        .inline
        .as_ref()
        .map(|i| gpui::Focusable::focus_handle(i.input.read(cx), cx))
}

/// Starts an inline row: creates the input, expands the folder it lives in and focuses it.
pub fn start_inline(app: &mut RustdianApp, kind: InlineKind, cx: &mut Context<RustdianApp>) {
    app.ext.files.menu = None;
    let theme = app.theme;
    let (placeholder, initial) = match &kind {
        InlineKind::NewNote { .. } => ("笔记名称", String::new()),
        InlineKind::NewFolder { .. } => ("文件夹名称", String::new()),
        InlineKind::Rename { path, is_dir } => {
            let name = pure::name_of(path);
            let initial = if *is_dir {
                name.to_string()
            } else {
                name.strip_suffix(".md").unwrap_or(name).to_string()
            };
            ("新名称", initial)
        }
    };
    match &kind {
        InlineKind::NewNote { dir } | InlineKind::NewFolder { dir } => {
            let dir = dir.clone();
            expand_folder(app, &dir);
        }
        InlineKind::Rename { path, .. } => reveal_path(app, path),
    }
    let input = cx.new(|cx| {
        let mut input = LineInput::new(cx, placeholder);
        input.set_theme(theme, cx);
        input.set_text(&initial, cx);
        input
    });
    let sub = cx.subscribe(
        &input,
        |app: &mut RustdianApp, _, ev: &LineInputEvent, cx| match ev {
            LineInputEvent::Changed(text) => {
                let error = inline_error(app, text);
                if let Some(inline) = app.ext.files.inline.as_mut() {
                    inline.error = error;
                }
                cx.notify();
            }
            LineInputEvent::Submit(text) => commit_inline(app, text.clone(), false, cx),
            LineInputEvent::Cancel => {
                app.ext.files.inline = None;
                cx.notify();
            }
        },
    );
    let blur_sub = cx.subscribe(
        &input,
        |app: &mut RustdianApp, _, ev: &LineInputBlur, cx| {
            let is_rename = app
                .ext
                .files
                .inline
                .as_ref()
                .is_some_and(|i| matches!(i.kind, InlineKind::Rename { .. }));
            if is_rename {
                commit_inline(app, ev.0.clone(), true, cx);
            }
        },
    );
    let focus_input = input.clone();
    app.ext.files.inline = Some(Inline {
        kind,
        input,
        error: None,
        _sub: sub,
        _blur_sub: blur_sub,
    });
    // The focus moves immediately via `want_focus`, and the next-frame callback acts as a
    // fallback after a context menu overlay closes. Guard on identity so a cancelled or already
    // committed row never steals focus back.
    app.want_focus = true;
    with_window(cx, move |_, window, cx| {
        let input = focus_input.clone();
        let app_weak = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let still_active = app_weak
                .read_with(cx, |app, _| {
                    app.ext
                        .files
                        .inline
                        .as_ref()
                        .is_some_and(|i| i.input == input)
                })
                .unwrap_or(false);
            if still_active {
                input.update(cx, |i, cx| {
                    if !i.is_focused(window) {
                        i.focus(window, cx);
                    }
                });
            }
        });
        window.refresh();
    });
    cx.notify();
}

/// Commits an open inline rename when the user clicks outside the inline row. Running this in
/// the capture phase clears `app.ext.files.inline` before any subsequent click handler opens
/// another note or shifts focus, preventing `focus_target` from bouncing focus back to the input.
pub fn commit_inline_on_outside_click(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(input) = app
        .ext
        .files
        .inline
        .as_ref()
        .filter(|i| matches!(i.kind, InlineKind::Rename { .. }))
        .map(|i| i.input.clone())
    else {
        return;
    };
    let text = input.update(cx, |i, _| {
        i.commit_marked();
        i.text()
    });
    commit_inline(app, text, true, cx);
}

#[derive(Debug, PartialEq, Eq)]
enum InlineCommitDecision {
    CancelEmpty,
    KeepOpenError(String),
    CloseAndToastError(String),
    Commit(String),
}

fn decide_inline_commit(kind: &InlineKind, text: &str, from_blur: bool) -> InlineCommitDecision {
    let note_like = matches!(
        kind,
        InlineKind::NewNote { .. } | InlineKind::Rename { is_dir: false, .. }
    );
    let name = if note_like {
        pure::note_title_from_input(text)
    } else {
        text.trim().to_string()
    };
    let name = if matches!(kind, InlineKind::NewNote { .. }) && name.is_empty() {
        "未命名".to_string()
    } else {
        name
    };
    if name.is_empty() {
        return InlineCommitDecision::CancelEmpty;
    }
    if let Err(message) = pure::validate_item_name(&name) {
        return if from_blur {
            InlineCommitDecision::CloseAndToastError(message)
        } else {
            InlineCommitDecision::KeepOpenError(message)
        };
    }
    InlineCommitDecision::Commit(name)
}

/// The hint for an inline name, or `None` when it is fine (an empty name is fine: it means the
/// default name).
fn inline_error(app: &RustdianApp, text: &str) -> Option<String> {
    let inline = app.ext.files.inline.as_ref()?;
    if text.trim().is_empty() {
        return None;
    }
    let name = match inline.kind {
        InlineKind::NewNote { .. } | InlineKind::Rename { is_dir: false, .. } => {
            pure::note_title_from_input(text)
        }
        _ => text.trim().to_string(),
    };
    pure::validate_item_name(&name).err()
}

/// Commits an inline row (on Enter, or on blur for renames). On Enter an invalid name keeps the
/// row open with the hint; on blur it closes the row and reports the error via a toast.
fn commit_inline(
    app: &mut RustdianApp,
    text: String,
    from_blur: bool,
    cx: &mut Context<RustdianApp>,
) {
    let Some(kind) = app.ext.files.inline.as_ref().map(|i| i.kind.clone()) else {
        return;
    };
    let name = match decide_inline_commit(&kind, &text, from_blur) {
        InlineCommitDecision::CancelEmpty => {
            // Empty rename or folder name: nothing to do.
            app.ext.files.inline = None;
            cx.notify();
            return;
        }
        InlineCommitDecision::KeepOpenError(message) => {
            if let Some(inline) = app.ext.files.inline.as_mut() {
                inline.error = Some(message);
            }
            cx.notify();
            return;
        }
        InlineCommitDecision::CloseAndToastError(message) => {
            app.ext.files.inline = None;
            app.toast(ToastKind::Error, message);
            cx.notify();
            return;
        }
        InlineCommitDecision::Commit(name) => name,
    };
    app.ext.files.inline = None;
    cx.notify();
    with_window(cx, move |app, window, cx| {
        match kind {
            InlineKind::NewNote { dir } => {
                if let Err(message) = actions::create_note(app, &dir, &name, cx) {
                    app.toast(ToastKind::Error, message);
                }
            }
            InlineKind::NewFolder { dir } => {
                let rel = pure::join(&dir, &name);
                if let Err(message) = actions::create_folder(app, &rel, cx) {
                    app.toast(ToastKind::Error, message);
                }
            }
            InlineKind::Rename { path, is_dir } => {
                let new_name = if is_dir { name } else { format!("{name}.md") };
                let new_path = pure::join(pure::parent_of(&path), &new_name);
                if new_path != path
                    && let Err(message) = actions::rename(app, window, &path, &new_path, is_dir, cx)
                {
                    app.toast(ToastKind::Error, message);
                }
            }
        }
        cx.notify();
    });
}

/// The inline row for the tree, when it lives in the folder `dir` as a creation row.
pub fn inline_in_dir(app: &RustdianApp, dir: &str) -> Option<(Entity<LineInput>, Option<String>)> {
    let inline = app.ext.files.inline.as_ref()?;
    match &inline.kind {
        InlineKind::NewNote { dir: d } | InlineKind::NewFolder { dir: d } if d == dir => {
            Some((inline.input.clone(), inline.error.clone()))
        }
        _ => None,
    }
}

/// The inline rename row that replaces the tree row of `path`, if one is open.
pub fn inline_renaming(
    app: &RustdianApp,
    path: &str,
) -> Option<(Entity<LineInput>, Option<String>)> {
    let inline = app.ext.files.inline.as_ref()?;
    match &inline.kind {
        InlineKind::Rename { path: p, .. } if p == path => {
            Some((inline.input.clone(), inline.error.clone()))
        }
        _ => None,
    }
}

/// Starts the watcher's undo toast for `op`.
fn set_undo(app: &mut RustdianApp, text: String, op: actions::UndoOp) {
    app.ext.files.undo = Some(UndoToast {
        text,
        op,
        until: std::time::Instant::now() + UNDO_LIFETIME,
    });
}

/// Expires the undo toast when its time is up. Returns true when it was removed.
fn purge_undo(app: &mut RustdianApp) -> bool {
    let expired = app
        .ext
        .files
        .undo
        .as_ref()
        .is_some_and(|u| std::time::Instant::now() >= u.until);
    if expired {
        app.ext.files.undo = None;
    }
    expired
}

/// Returns cached `NoteRef` entries (including YAML frontmatter aliases) keyed by
/// `(vault.structure_revision, vault.root_dir)` for link resolution and tooltips.
pub(crate) fn cached_note_refs(app: &RustdianApp) -> Rc<Vec<jiyue_core::links::NoteRef>> {
    let rev = app.vault.structure_revision;
    let mut cache = app.ext.files.link_refs_cache.borrow_mut();
    if let Some((cached_rev, cached_root, refs)) = cache.as_ref()
        && *cached_rev == rev
        && *cached_root == app.vault.root_dir
    {
        return Rc::clone(refs);
    }
    let built: Vec<jiyue_core::links::NoteRef> = app
        .vault
        .notes
        .iter()
        .map(|note| jiyue_core::links::NoteRef {
            path: note.path.clone(),
            aliases: note.aliases.clone(),
        })
        .collect();
    let refs = Rc::new(built);
    *cache = Some((rev, app.vault.root_dir.clone(), Rc::clone(&refs)));
    refs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rename_note_kind() -> InlineKind {
        InlineKind::Rename {
            path: "未命名 43.md".to_string(),
            is_dir: false,
        }
    }

    #[test]
    fn decide_rename_commit_on_blur_strips_md_suffix() {
        let kind = rename_note_kind();
        assert_eq!(
            decide_inline_commit(&kind, "  新标题.md  ", true),
            InlineCommitDecision::Commit("新标题".to_string())
        );
    }

    #[test]
    fn decide_rename_empty_on_blur_cancels() {
        let kind = rename_note_kind();
        assert_eq!(
            decide_inline_commit(&kind, "", true),
            InlineCommitDecision::CancelEmpty
        );
        assert_eq!(
            decide_inline_commit(&kind, "   ", true),
            InlineCommitDecision::CancelEmpty
        );
        // Bare ".md" is preserved by `note_title_from_input` and rejected as a leading-dot name.
        assert!(matches!(
            decide_inline_commit(&kind, ".md", true),
            InlineCommitDecision::CloseAndToastError(_)
        ));
    }

    #[test]
    fn decide_rename_invalid_differs_between_blur_and_enter() {
        let kind = rename_note_kind();
        match decide_inline_commit(&kind, "a/b", true) {
            InlineCommitDecision::CloseAndToastError(msg) => assert!(!msg.is_empty()),
            other => panic!("expected CloseAndToastError, got {other:?}"),
        }
        match decide_inline_commit(&kind, "foo*bar", false) {
            InlineCommitDecision::KeepOpenError(msg) => assert!(!msg.is_empty()),
            other => panic!("expected KeepOpenError, got {other:?}"),
        }
    }

    #[test]
    fn decide_new_note_and_folder_empty_behavior() {
        assert_eq!(
            decide_inline_commit(&InlineKind::NewNote { dir: String::new() }, "  ", false),
            InlineCommitDecision::Commit("未命名".to_string())
        );
        assert_eq!(
            decide_inline_commit(&InlineKind::NewFolder { dir: String::new() }, "  ", false),
            InlineCommitDecision::CancelEmpty
        );
    }
}
