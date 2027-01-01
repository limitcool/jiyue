//! Attachments UI: paste or drop images and files, render them in the preview (with a lightbox),
//! note and block embeds, block references and the 附件设置 modal.
//!
//! Files: `attach_ui/resolve.rs` (pure rules), `index.rs` (vault scan), `import.rs` (import job and
//! text edits), `settings.rs` (`.jiyue/attach.json` and the modal), `view.rs` (preview blocks).
//!
//! Text edits go through `TextEditor::set_text_undoable`, which changes only the bytes that differ
//! and records one undo step, so Ctrl+Z reverts a property or link edit. The note is saved at once.

pub mod clipboard_win;
pub mod drop_win;
pub mod import;
pub mod index;
pub mod orphans;
pub mod props;
pub mod resolve;
pub mod settings;
pub mod view;

pub use drop_win::install_window_drop;

use std::collections::HashSet;
use std::path::PathBuf;

use gpui::{
    AnyElement, App, ClipboardEntry, ClipboardItem, Context, Entity, FontWeight, IntoElement,
    KeyDownEvent, Pixels, Point, Rgba, SharedString, StyledText, div, prelude::*, px, relative,
};
use jiyue_md::embeds::Anchor;
use jiyue_md::frontmatter;

use crate::AppCommand;
use crate::RustdianApp;
use crate::session::ViewMode;
use crate::ui::ext::{ExtCommand, ExtEvent, PaletteCommand, ToastKind};
use crate::ui::icons::icon;
use crate::ui::widgets::{LineInput, place_popover};
use import::{Outcome, Source};
use jiyue_md::attach::{AttachSettings, LinkStyle};
use resolve::VaultFiles;

/// An open inline editor of a property value.
pub struct PropEdit {
    /// The property key being edited.
    pub key: String,
    pub kind: props::Kind,
    pub input: Entity<LineInput>,
    /// Hint under the field after a rejected value (for example an invalid date).
    pub error: Option<&'static str>,
    /// Keeps the event subscription alive.
    pub _sub: gpui::Subscription,
}

/// An open inline editor of a property name (the key of the row).
pub struct KeyEdit {
    /// The property name being renamed.
    pub key: String,
    pub input: Entity<LineInput>,
    /// Hint under the field after a rejected name (empty, duplicate, ...).
    pub error: Option<&'static str>,
    /// Keeps the event subscription alive.
    pub _sub: gpui::Subscription,
}

/// Module state. The index is refreshed in the background on start-up, after imports and on
/// `VaultFilesChanged`.
#[derive(Default)]
pub struct State {
    /// Files of the vault and image sizes (see `index.rs`).
    pub files: VaultFiles,
    /// The saved attachment settings.
    pub settings: AttachSettings,
    /// The settings being edited in the modal.
    pub draft: AttachSettings,
    pub settings_open: bool,
    /// Text field of the folder name in the modal.
    pub folder_input: Option<Entity<LineInput>>,
    /// The image shown in the lightbox (vault-relative path).
    pub lightbox: Option<String>,
    /// The 属性 section of the right panel is collapsed (kept for the session).
    pub props_collapsed: bool,
    /// The property value being edited inline (text, number or date), when one is open.
    pub prop_edit: Option<PropEdit>,
    /// The 添加标签 field and its subscription, while it is open.
    pub tag_input: Option<(Entity<LineInput>, gpui::Subscription)>,
    /// The property name being renamed inline, while its field is open.
    pub key_edit: Option<KeyEdit>,
    /// Keeps the keystroke interceptor for Ctrl+V alive (see `init`).
    pub key_intercept: Option<gpui::Subscription>,
    /// Vault data of the live view's image and note widgets, shared with every editor (see
    /// `ui/text_input/context.rs`). Synced once per frame by the app.
    pub live: crate::ui::text_input::context::LiveHandle,
    /// True while a native OS file/image drag is hovering over the window.
    pub os_drag_over: bool,
    /// Open state & entries for the orphaned attachment cleaner modal.
    pub orphans_open: bool,
    pub orphans: Vec<orphans::OrphanEntry>,
}

impl State {
    /// The folder-name field of the modal, or empty.
    pub fn name_text(&self, cx: &App) -> String {
        self.folder_input
            .as_ref()
            .map(|input| input.read(cx).text())
            .unwrap_or_default()
    }

    /// The fixed attachment folder, when the settings have one. Used to prefer copies inside it.
    pub fn fixed_folder(&self) -> Option<String> {
        match &self.settings.folder {
            jiyue_md::attach::AttachFolder::Fixed(name) => Some(name.clone()),
            _ => None,
        }
    }
}

/// Commands this module handles (sent as `ExtCommand::Attach`).
#[derive(Clone, Debug)]
pub enum Command {
    PasteImage,
    InsertEmbed,
    ToggleProperties,
    AttachmentSettings,
    CopyBlockLink,
    CleanOrphans,
}

/// Starts the module: loads the settings, creates the folder field and scans the vault.
pub fn init(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.ext.attach.settings = settings::load(&app.vault.root_dir);
    app.ext.attach.folder_input = Some(settings::new_name_input(cx));
    refresh_index(app, cx);
    // The editor binds Ctrl+V to its paste action, and key bindings run before key listeners.
    // This interceptor runs before the bindings: when Ctrl+V would import a clipboard image, the
    // binding is skipped and the key listener (`handle_key`) does the import.
    let weak = cx.entity().downgrade();
    app.ext.attach.key_intercept = Some(cx.intercept_keystrokes(move |ev, window, cx| {
        // Backspace in a focused empty 添加标签 field removes the note's last tag.
        if ev.keystroke.key == "backspace" {
            let m = ev.keystroke.modifiers;
            if m.control || m.alt || m.platform {
                return;
            }
            let Some(entity) = weak.upgrade() else {
                return;
            };
            if tag_field_is_focused_and_empty(entity.read(cx), window, cx) {
                cx.stop_propagation();
                entity.update(cx, remove_last_tag);
            }
            return;
        }
        let m = ev.keystroke.modifiers;
        // Ctrl+V, or Cmd+V on macOS (`keymap::primary_held`).
        if ev.keystroke.key != "v" || !crate::ui::keymap::primary_held(&m) || m.alt || m.shift {
            return;
        }
        if cfg!(target_os = "macos") {
            if m.control {
                return;
            }
        } else if m.platform {
            return;
        }
        let Some(entity) = weak.upgrade() else {
            return;
        };
        if !paste_takes_image(entity.read(cx), window, cx) {
            return;
        }
        // Stopping here also ends the key dispatch, so the import runs now, from the interceptor.
        cx.stop_propagation();
        entity.update(cx, import_clipboard_at_caret);
    }));
}

/// True when the 添加标签 field is open, focused in `window`, and empty.
fn tag_field_is_focused_and_empty(app: &RustdianApp, window: &gpui::Window, cx: &App) -> bool {
    app.ext.attach.tag_input.as_ref().is_some_and(|(input, _)| {
        let field = input.read(cx);
        field.is_focused(window) && field.text().is_empty()
    })
}

/// Removes the last tag of the active note (Backspace in an empty 添加标签 field).
fn remove_last_tag(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let text = app
        .vault
        .active_note()
        .map(|n| n.content().to_string())
        .unwrap_or_default();
    if let Some(tag) = props::last_tag(&text) {
        edit_active_text(app, move |t| frontmatter::remove_tag(t, "tags", &tag), cx);
    }
}

/// Imports the clipboard image or copied files at the caret of the open note (Ctrl+V).
fn import_clipboard_at_caret(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let sources = clipboard_sources(cx);
    if !sources.is_empty() {
        import_sources(app, sources, true, cx);
    }
}

/// True when Ctrl+V should import a clipboard image or file: the active note's editor is focused
/// in Source or Live mode, no overlay is open, and the clipboard holds media.
fn paste_takes_image(app: &RustdianApp, window: &gpui::Window, cx: &App) -> bool {
    app.viewport_mode == crate::ViewportMode::Editor
        && matches!(app.view_mode, ViewMode::Source | ViewMode::Live)
        && !app.show_palette
        && !app.settings.open
        && !crate::ui::ext::overlay_open(app)
        && app
            .active_path()
            .and_then(|path| app.editor_for(path))
            .is_some_and(|editor| editor.read(cx).is_focused(window))
        && clipboard_has_pasteable(cx)
}

/// Lightbox, the settings modal, and the wikilink hover preview card.
pub fn overlays(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Vec<AnyElement> {
    let mut out = Vec::new();
    if let Some(rel) = app.ext.attach.lightbox.as_deref() {
        out.push(view::lightbox(app, rel, cx));
    }
    if app.ext.attach.orphans_open {
        out.push(render_orphans_modal(app, cx));
    }
    out.extend(settings::render_modal(app, cx));
    if app.ext.attach.lightbox.is_none()
        && !app.ext.attach.orphans_open
        && !app.ext.attach.settings_open
        && !app.show_palette
        && !app.settings.open
        && !app.ext.slash.any_open()
        && !crate::ui::ext::overlay_open(app)
        && let Some(editor) = app.active_path().and_then(|p| app.editor_for(p))
        && let Some((raw, pos)) = editor.read(cx).hovered_wikilink()
    {
        out.push(hover_preview_overlay(app, raw, pos));
    }
    out
}

/// Escape closes the lightbox and the modal. (Ctrl+V is handled before the key bindings, see
/// `init`.)
pub fn handle_key(app: &mut RustdianApp, ev: &KeyDownEvent, cx: &mut Context<RustdianApp>) -> bool {
    if ev.keystroke.key.as_str() != "escape" {
        return false;
    }
    if app.ext.attach.lightbox.take().is_some() {
        cx.notify();
        return true;
    }
    if app.ext.attach.orphans_open {
        app.ext.attach.orphans_open = false;
        cx.notify();
        return true;
    }
    if app.ext.attach.settings_open {
        app.ext.attach.settings_open = false;
        cx.notify();
        return true;
    }
    false
}

/// Module events: the index follows the vault files; active inline fields follow note switches and theme.
pub fn on_event(app: &mut RustdianApp, ev: &ExtEvent, cx: &mut Context<RustdianApp>) {
    match ev {
        ExtEvent::Started => refresh_index(app, cx),
        ExtEvent::VaultFilesChanged(paths) => {
            let md_only_existing = !app.ext.attach.files.files.is_empty()
                && paths.iter().all(|p| {
                    jiyue_md::embeds::embed_kind(p) != jiyue_md::embeds::EmbedKind::Image
                        && !p.is_empty()
                        && app.ext.attach.files.contains(p)
                        && app.vault.root_dir.join(p).is_file()
                });
            if !md_only_existing {
                refresh_index_dirty(app, paths, cx);
            }
        }
        ExtEvent::NoteOpened(_) => {
            app.ext.attach.tag_input = None;
            app.ext.attach.prop_edit = None;
            app.ext.attach.key_edit = None;
        }
        ExtEvent::ThemeChanged => {
            let theme = app.theme;
            if let Some(input) = app.ext.attach.folder_input.as_ref() {
                let input = input.clone();
                input.update(cx, |field, cx| field.set_theme(theme, cx));
            }
        }
        _ => {}
    }
}

/// Runs a command of this module.
pub fn run(app: &mut RustdianApp, cmd: Command, cx: &mut Context<RustdianApp>) {
    match cmd {
        Command::PasteImage => paste_image(app, cx),
        Command::InsertEmbed => insert_embed(app, cx),
        Command::ToggleProperties => {
            app.ext.attach.props_collapsed = !app.ext.attach.props_collapsed;
        }
        Command::AttachmentSettings => open_settings(app, cx),
        Command::CopyBlockLink => copy_block_link(app, cx),
        Command::CleanOrphans => open_orphans_modal(app, cx),
    }
    cx.notify();
}

/// Command rows for the command palette.
pub fn palette_commands() -> Vec<PaletteCommand> {
    let cmd = |c: Command| AppCommand::Ext(ExtCommand::Attach(c));
    vec![
        PaletteCommand {
            label: "粘贴图片", // i18n-allow-cjk: search key; shown via `display_label`
            icon: "plus",
            shortcut: "Ctrl+V",
            command: cmd(Command::PasteImage),
        },
        PaletteCommand {
            label: "插入嵌入", // i18n-allow-cjk: search key; shown via `display_label`
            icon: "square-rounded-plus",
            shortcut: "",
            command: cmd(Command::InsertEmbed),
        },
        PaletteCommand {
            label: "复制块链接", // i18n-allow-cjk: search key; shown via `display_label`
            icon: "link",
            shortcut: "",
            command: cmd(Command::CopyBlockLink),
        },
        PaletteCommand {
            label: "附件设置", // i18n-allow-cjk: search key; shown via `display_label`
            icon: "settings",
            shortcut: "",
            command: cmd(Command::AttachmentSettings),
        },
        PaletteCommand {
            label: "显示或隐藏属性", // i18n-allow-cjk: search key; shown via `display_label`
            icon: "tag",
            shortcut: "",
            command: cmd(Command::ToggleProperties),
        },
        PaletteCommand {
            label: "清理孤立附件", // i18n-allow-cjk: search key; shown via `display_label`
            icon: "trash",
            shortcut: "",
            command: cmd(Command::CleanOrphans),
        },
    ]
}

/// No status bar items.
pub fn statusbar_items(_app: &RustdianApp, _cx: &mut Context<RustdianApp>) -> Vec<AnyElement> {
    Vec::new()
}

/// True while the lightbox, orphans cleaner, or the settings modal is open.
pub fn overlay_open(app: &RustdianApp) -> bool {
    app.ext.attach.lightbox.is_some() || app.ext.attach.orphans_open || app.ext.attach.settings_open
}

// ---------------------------------------------------------------------------
// Index
// ---------------------------------------------------------------------------

/// Scans the vault in the background and stores the result.
pub fn refresh_index(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    refresh_index_dirty(app, &[], cx);
}

/// Scans the vault in the background, reusing cached image dimensions for paths not in `dirty_paths`.
pub fn refresh_index_dirty(
    app: &mut RustdianApp,
    dirty_paths: &[String],
    cx: &mut Context<RustdianApp>,
) {
    let root = app.vault.root_dir.clone();
    let prev_dims = app.ext.attach.files.dims.clone();
    let dirty = dirty_paths.to_vec();
    let task = cx
        .background_executor()
        .spawn(async move { index::scan_with_cache(&root, &prev_dims, &dirty) });
    cx.spawn(async move |this, cx| {
        let files = task.await;
        let _ = this.update(cx, |app, cx| {
            app.ext.attach.files = files;
            cx.notify();
        });
    })
    .detach();
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

fn is_image_ext(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg"
            )
        })
}

fn clipboard_gpui_image(cx: &App) -> Option<Source> {
    let item = cx.read_from_clipboard()?;
    item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::Image(image) => Some(Source::Clipboard {
            bytes: image.bytes.clone(),
            ext: import::ext_for_format(image.format),
        }),
        _ => None,
    })
}

/// Parses newline-delimited `file://` URIs or file paths from clipboard text (e.g. macOS/Linux file managers).
pub(crate) fn parse_clipboard_file_uris(text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let decoded = if let Some(rest) = trimmed
            .strip_prefix("file://localhost/")
            .map(|r| format!("/{r}"))
            .or_else(|| trimmed.strip_prefix("file:///").map(|r| format!("/{r}")))
        {
            crate::launch::percent_decode(&rest)
        } else {
            trimmed.to_owned()
        };
        let path = PathBuf::from(decoded);
        if is_image_ext(&path) {
            out.push(path);
        }
    }
    out
}

/// Sources available from the clipboard (encoded images, `CF_DIB` screenshots, or copied image files).
fn clipboard_sources(cx: &App) -> Vec<Source> {
    #[cfg(windows)]
    {
        let sources = clipboard_win::read_pasteable_sources();
        if !sources.is_empty() {
            return sources;
        }
    }
    if let Some(src) = clipboard_gpui_image(cx) {
        return vec![src];
    }
    #[cfg(not(windows))]
    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
        let paths: Vec<Source> = parse_clipboard_file_uris(&text)
            .into_iter()
            .filter(|p| p.is_file())
            .map(Source::File)
            .collect();
        if !paths.is_empty() {
            return paths;
        }
    }
    Vec::new()
}

/// True when the clipboard holds pasteable image bytes or files.
fn clipboard_has_pasteable(cx: &App) -> bool {
    #[cfg(windows)]
    {
        clipboard_win::has_pasteable_media() || clipboard_gpui_image(cx).is_some()
    }
    #[cfg(not(windows))]
    {
        !clipboard_sources(cx).is_empty()
    }
}

/// Ctrl+V or palette: imports the clipboard image/file at the caret when editing.
fn paste_image(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if app.active_path().is_none() {
        app.toast(ToastKind::Warn, crate::t!("attach-toast-no-note"));
        return;
    }
    let sources = clipboard_sources(cx);
    if sources.is_empty() {
        app.toast(
            ToastKind::Warn,
            crate::t!("attach-toast-no-image-in-clipboard"),
        );
        return;
    }
    let at_caret = matches!(app.view_mode, ViewMode::Source | ViewMode::Live);
    import_sources(app, sources, at_caret, cx);
}

/// Resolves an OS file path inside `vault_root` to a vault-relative Markdown note path.
fn vault_note_rel(vault_root: &std::path::Path, file: &std::path::Path) -> Option<String> {
    let rel = if let Ok(r) = file.strip_prefix(vault_root) {
        r.to_path_buf()
    } else {
        let root_c = std::fs::canonicalize(vault_root).ok()?;
        let file_c = std::fs::canonicalize(file).ok()?;
        file_c.strip_prefix(&root_c).ok()?.to_path_buf()
    };
    let rel_str = rel.to_string_lossy().replace('\\', "/");
    rel_str.ends_with(".md").then_some(rel_str)
}

/// Handles external files or clipboard images dropped onto the editor window.
/// Moves the caret to `at_pos` when editing in Source or Live mode before importing.
pub fn drop_sources_at(
    app: &mut RustdianApp,
    sources: Vec<Source>,
    at_pos: Option<gpui::Point<gpui::Pixels>>,
    window: &mut gpui::Window,
    cx: &mut Context<RustdianApp>,
) {
    if sources.is_empty()
        || app.show_palette
        || app.settings.open
        || crate::ui::ext::overlay_open(app)
    {
        return;
    }
    let Some(note_path) = app.active_path().map(str::to_string) else {
        let mut opened = false;
        for src in &sources {
            if let Source::File(path) = src
                && let Some(rel) = vault_note_rel(&app.vault.root_dir, path)
                && let Some(idx) = app.note_index(&rel)
            {
                app.open_note_by_index(idx);
                opened = true;
            }
        }
        if !opened {
            app.toast(
                ToastKind::Warn,
                crate::t!("attach-toast-open-note-first-drop"),
            );
        }
        cx.notify();
        return;
    };

    let at_caret = app.viewport_mode == crate::ViewportMode::Editor
        && matches!(app.view_mode, ViewMode::Source | ViewMode::Live);
    if at_caret && let Some(pos) = at_pos {
        app.ensure_editor(&note_path, cx);
        if let Some(editor) = app.editor_for(&note_path) {
            editor.update(cx, |ed, cx| {
                ed.place_caret_at_window(pos, window, cx);
            });
        }
    }
    import_sources(app, sources, at_caret, cx);
}

/// Files dropped from the OS via GPUI `ExternalPaths` (macOS / Linux).
pub fn drop_files(
    app: &mut RustdianApp,
    paths: &[PathBuf],
    at_pos: Option<gpui::Point<gpui::Pixels>>,
    window: &mut gpui::Window,
    cx: &mut Context<RustdianApp>,
) {
    let sources: Vec<Source> = paths
        .iter()
        .filter(|p| p.is_file())
        .cloned()
        .map(Source::File)
        .collect();
    if sources.is_empty() {
        app.toast(ToastKind::Warn, crate::t!("attach-toast-dropped-not-file"));
        return;
    }
    drop_sources_at(app, sources, at_pos, window, cx);
}

/// Percent-encodes one path segment matching `jiyue_md::attach` link conventions.
fn encode_link_segment(seg: &str) -> String {
    let mut out = String::with_capacity(seg.len());
    for b in seg.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Relative, percent-encoded href from folder `from_dir` to vault-relative file `target_rel`.
pub(crate) fn relative_href(from_dir: &str, target_rel: &str) -> String {
    let from: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let target: Vec<&str> = target_rel.split('/').filter(|s| !s.is_empty()).collect();
    let common = from
        .iter()
        .zip(target.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts = Vec::new();
    for _ in common..from.len() {
        parts.push("..".to_string());
    }
    for seg in &target[common..] {
        parts.push(encode_link_segment(seg));
    }
    parts.join("/")
}

/// Formats a vault-relative file dropped from the sidebar tree as a Markdown/Wiki link.
pub(crate) fn format_tree_link(
    target_rel: &str,
    active_note_path: &str,
    link_style: LinkStyle,
    dup_note_stem: bool,
    dup_file_name: bool,
) -> String {
    let name = resolve::basename(target_rel);
    if let Some(stem_rel) = target_rel.strip_suffix(".md") {
        let stem = name.strip_suffix(".md").unwrap_or(name);
        let target = if dup_note_stem { stem_rel } else { stem };
        return format!("[[{target}]]");
    }
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    match link_style {
        LinkStyle::WikiEmbed => {
            let target = if dup_file_name { target_rel } else { name };
            format!("![[{target}]]")
        }
        LinkStyle::Markdown => {
            let href = relative_href(resolve::dir_of(active_note_path), target_rel);
            if jiyue_md::embeds::embed_kind(target_rel) == jiyue_md::embeds::EmbedKind::Image {
                format!("![{stem}]({href})")
            } else {
                format!("[{name}]({href})")
            }
        }
    }
}

/// Handles items dragged from the left file tree onto the editor at `pos`, inserting links.
pub fn drop_tree_items_at(
    app: &mut RustdianApp,
    items: &[(String, bool)],
    pos: gpui::Point<gpui::Pixels>,
    window: &mut gpui::Window,
    cx: &mut Context<RustdianApp>,
) {
    app.ext.files.drag_hover = None;
    if app.show_palette || app.settings.open || crate::ui::ext::overlay_open(app) {
        return;
    }
    let Some(note_path) = app.active_path().map(str::to_string) else {
        let mut opened = false;
        for (path, is_dir) in items {
            if !*is_dir
                && path.ends_with(".md")
                && let Some(idx) = app.note_index(path)
            {
                app.open_note_by_index(idx);
                opened = true;
            }
        }
        if !opened {
            app.toast(ToastKind::Warn, crate::t!("attach-toast-open-note-first"));
        }
        cx.notify();
        return;
    };

    let link_style = app.ext.attach.settings.link_style;
    let mut links = Vec::new();
    for (path, is_dir) in items {
        if *is_dir {
            continue;
        }
        let name = resolve::basename(path);
        let dup_note_stem = if let Some(stem) = name.strip_suffix(".md") {
            app.vault
                .notes
                .iter()
                .filter(|n| resolve::basename(&n.path).strip_suffix(".md") == Some(stem))
                .count()
                > 1
        } else {
            false
        };
        let dup_file_name = app
            .ext
            .attach
            .files
            .files
            .iter()
            .filter(|f| resolve::basename(f) == name)
            .count()
            > 1;
        links.push(format_tree_link(
            path,
            &note_path,
            link_style,
            dup_note_stem,
            dup_file_name,
        ));
    }
    if links.is_empty() {
        return;
    }

    if app.view_mode == ViewMode::Read {
        app.set_view_mode(ViewMode::Live);
    }
    app.ensure_editor(&note_path, cx);
    let Some(editor) = app.editor_for(&note_path) else {
        return;
    };
    let live_mode = app.view_mode == ViewMode::Live;
    let (text, row, col) = editor.update(cx, |ed, cx| {
        ed.set_read_only(false, cx);
        ed.set_live(live_mode, cx);
        ed.place_caret_at_window(pos, window, cx);
        let (r, c) = ed.cursor_row_col();
        (ed.text(), r, c)
    });
    let joined = links.join(" ");
    let (new_text, r, c) = import::insert_at(&text, row - 1, col - 1, &joined);
    editor.update(cx, |ed, cx| {
        ed.set_text_undoable(&new_text, cx);
        ed.set_caret_to_row_col(r, c, cx);
    });
    app.save_path(&note_path, cx);
    cx.notify();
}

/// Imports `sources` for the active note: the files are copied on a background thread, then the
/// links are inserted at the caret (`at_caret`) or at the end of the note.
pub fn import_sources(
    app: &mut RustdianApp,
    sources: Vec<Source>,
    at_caret: bool,
    cx: &mut Context<RustdianApp>,
) {
    let Some(note_path) = app.active_path().map(str::to_string) else {
        app.toast(ToastKind::Warn, crate::t!("attach-toast-no-note"));
        return;
    };
    if sources.is_empty() {
        return;
    }
    let name_taken: HashSet<String> = app
        .ext
        .attach
        .files
        .files
        .iter()
        .map(|f| resolve::basename(f).to_string())
        .collect();
    let job = import::Job {
        root: app.vault.root_dir.clone(),
        settings: app.ext.attach.settings.clone(),
        note_path: note_path.clone(),
        sources,
        now: import::now_stamp(),
        name_taken,
    };
    let task = cx
        .background_executor()
        .spawn(async move { import::run_job(&job) });
    cx.spawn(async move |this, cx| {
        let outcomes = task.await;
        let _ = this.update(cx, |app, cx| {
            finish_import(app, &note_path, at_caret, outcomes, cx);
        });
    })
    .detach();
}

/// Inserts the links of finished imports into `note_path` and reports the result.
fn finish_import(
    app: &mut RustdianApp,
    note_path: &str,
    at_caret: bool,
    outcomes: Vec<Outcome>,
    cx: &mut Context<RustdianApp>,
) {
    let mut links = Vec::new();
    let mut saved = Vec::new();
    let mut errors = Vec::new();
    for outcome in outcomes {
        match outcome {
            Outcome::Saved { dest_rel, link } => {
                links.push(link);
                saved.push(dest_rel);
            }
            Outcome::Failed(error) => errors.push(error),
        }
    }
    refresh_index(app, cx);
    if links.is_empty() {
        let text = errors
            .first()
            .cloned()
            .unwrap_or_else(|| crate::t!("attach-toast-import-failed"));
        app.toast(ToastKind::Error, text);
        cx.notify();
        return;
    }

    app.ensure_editor(note_path, cx);
    let Some(editor) = app.editor_for(note_path) else {
        app.toast(
            ToastKind::Error,
            crate::t!("attach-toast-cannot-insert-link"),
        );
        return;
    };
    let joined = links.join(" ");
    let is_active = app.active_path() == Some(note_path);
    let (text, row, col) = {
        let ed = editor.read(cx);
        (ed.text(), ed.cursor_row_col().0, ed.cursor_row_col().1)
    };
    let (new_text, r, c) = if at_caret && is_active {
        import::insert_at(&text, row - 1, col - 1, &joined)
    } else {
        import::append(&text, &joined)
    };
    editor.update(cx, |ed, cx| {
        ed.set_text_undoable(&new_text, cx);
        ed.set_caret_to_row_col(r, c, cx);
    });
    app.save_path(note_path, cx);
    if is_active && app.view_mode == ViewMode::Read {
        app.set_view_mode(ViewMode::Live);
    }

    let message = if saved.len() == 1 {
        crate::t!("attach-toast-image-saved", path = saved[0].to_string())
    } else {
        crate::t!("attach-toast-files-imported", count = saved.len())
    };
    app.toast(ToastKind::Success, message);
    if !errors.is_empty() {
        app.toast(ToastKind::Error, errors[0].clone());
    }
    cx.notify();
}

/// Inserts `![[]]` at the caret (Source mode) and puts the caret between the brackets.
fn insert_embed(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(path) = app.active_path().map(str::to_string) else {
        app.toast(ToastKind::Warn, crate::t!("attach-toast-no-note"));
        return;
    };
    app.set_view_mode(ViewMode::Source);
    app.ensure_editor(&path, cx);
    let Some(editor) = app.editor_for(&path) else {
        return;
    };
    let (text, row, col) = {
        let ed = editor.read(cx);
        let (r, c) = ed.cursor_row_col();
        (ed.text(), r, c)
    };
    let (new_text, r, c) = import::insert_at(&text, row - 1, col - 1, "![[]]");
    editor.update(cx, |ed, cx| {
        ed.set_text_undoable(&new_text, cx);
        ed.set_caret_to_row_col(r, c.saturating_sub(2), cx);
    });
    app.save_path(&path, cx);
}

/// Replaces the text of the active note with `edit(text)` through the editor, then saves it.
/// Nothing happens when `edit` leaves the text unchanged. Used by the 属性 panel.
pub fn edit_active_text(
    app: &mut RustdianApp,
    edit: impl FnOnce(&str) -> String,
    cx: &mut Context<RustdianApp>,
) {
    let Some(path) = app.active_path().map(str::to_string) else {
        return;
    };
    app.ensure_editor(&path, cx);
    let Some(editor) = app.editor_for(&path) else {
        return;
    };
    let (text, row, col) = {
        let ed = editor.read(cx);
        let (r, c) = ed.cursor_row_col();
        (ed.text(), r, c)
    };
    let next = edit(&text);
    if next == text {
        return;
    }
    editor.update(cx, |ed, cx| {
        ed.set_text_undoable(&next, cx);
        ed.set_caret_to_row_col(row - 1, col - 1, cx);
    });
    app.save_path(&path, cx);
    cx.notify();
}

// ---------------------------------------------------------------------------
// Orphaned attachment cleaner
// ---------------------------------------------------------------------------

fn open_orphans_modal(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let files = index::scan(&app.vault.root_dir);
    app.ext.attach.files = files;
    let folder = app.ext.attach.fixed_folder();
    app.ext.attach.orphans = orphans::find_orphans(
        &app.vault.root_dir,
        &app.vault.notes,
        &app.ext.attach.files,
        folder.as_deref(),
    );
    app.ext.attach.orphans_open = true;
    cx.notify();
}

fn trash_orphan(app: &mut RustdianApp, rel: &str, cx: &mut Context<RustdianApp>) {
    match jiyue_core::fsops::delete_to_trash(&app.vault.root_dir, rel) {
        Ok(_) => {
            app.ext.attach.orphans.retain(|o| o.rel != rel);
            refresh_index(app, cx);
            app.toast(
                ToastKind::Info,
                crate::t!("attach-toast-trash-moved", rel = rel),
            );
        }
        Err(e) => {
            app.toast(
                ToastKind::Error,
                crate::t!("attach-toast-trash-move-failed", error = e.to_string()),
            );
        }
    }
    cx.notify();
}

fn trash_all_orphans(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let targets: Vec<String> = app
        .ext
        .attach
        .orphans
        .iter()
        .map(|o| o.rel.clone())
        .collect();
    let mut moved = 0usize;
    let mut failed = 0usize;
    for rel in &targets {
        match jiyue_core::fsops::delete_to_trash(&app.vault.root_dir, rel) {
            Ok(_) => moved += 1,
            Err(_) => failed += 1,
        }
    }
    let folder = app.ext.attach.fixed_folder();
    let files = index::scan(&app.vault.root_dir);
    app.ext.attach.files = files;
    app.ext.attach.orphans = orphans::find_orphans(
        &app.vault.root_dir,
        &app.vault.notes,
        &app.ext.attach.files,
        folder.as_deref(),
    );
    if failed == 0 {
        app.toast(
            ToastKind::Success,
            crate::t!("attach-toast-orphans-moved", moved = moved),
        );
    } else {
        app.toast(
            ToastKind::Warn,
            crate::t!(
                "attach-toast-orphans-partial",
                moved = moved,
                failed = failed
            ),
        );
    }
    cx.notify();
}

fn render_orphans_modal(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    use crate::ui::widgets::{ButtonKind, button, modal};

    let t = app.theme;
    let items = &app.ext.attach.orphans;
    let total_bytes: u64 = items.iter().map(|o| o.size).sum();

    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w_full()
        .font_family(crate::ui::fonts::ui_name());

    if items.is_empty() {
        body = body.child(
            div()
                .py(px(18.0))
                .text_size(px(13.0))
                .text_color(t.tx2)
                .child(crate::t!("attach-orphans-empty")),
        );
    } else {
        body = body
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(t.tx2)
                    .child(SharedString::from(crate::t!(
                        "attach-orphans-summary",
                        count = items.len(),
                        size = orphans::format_bytes(total_bytes)
                    ))),
            )
            .child(
                div()
                    .id("orphans_list")
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .max_h(px(300.0))
                    .overflow_y_scroll()
                    .children(items.iter().enumerate().map(|(ix, entry)| {
                        let rel = entry.rel.clone();
                        let del_rel = entry.rel.clone();
                        let size_str = orphans::format_bytes(entry.size);
                        div()
                            .id(gpui::ElementId::NamedInteger(
                                SharedString::from("orphan_row"),
                                ix as u64,
                            ))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(8.0))
                            .bg(t.surface)
                            .border_1()
                            .border_color(t.border_subtle)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .text_color(t.tx)
                                    .child(SharedString::from(rel)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.5))
                                    .text_color(t.tx3)
                                    .child(SharedString::from(size_str)),
                            )
                            .child(button(
                                &t,
                                &crate::t!("attach-orphans-move"),
                                ButtonKind::Secondary,
                                None,
                                cx.listener(move |this, _, _, cx| {
                                    trash_orphan(this, &del_rel, cx);
                                }),
                            ))
                    })),
            );
    }

    let mut footer = Vec::new();
    if !items.is_empty() {
        footer.push(
            button(
                &t,
                &crate::t!("attach-orphans-move-all"),
                ButtonKind::Danger,
                Some("trash"),
                cx.listener(|this, _, _, cx| {
                    trash_all_orphans(this, cx);
                }),
            )
            .into_any_element(),
        );
    }
    footer.push(
        button(
            &t,
            &crate::t!("attach-close"),
            ButtonKind::Primary,
            None,
            cx.listener(|this, _, _, cx| {
                this.ext.attach.orphans_open = false;
                cx.notify();
            }),
        )
        .into_any_element(),
    );

    modal(
        &t,
        &crate::t!("attach-orphans-title"),
        body,
        footer,
        520.0,
        cx.listener(|this, _, _, cx| {
            this.ext.attach.orphans_open = false;
            cx.notify();
        }),
    )
}

// ---------------------------------------------------------------------------
// Block links and navigation
// ---------------------------------------------------------------------------

/// 复制块链接: gives the caret's block an id (adds ` ^id` to its line when needed) and copies
/// `[[笔记#^id]]` to the clipboard.
pub fn copy_block_link(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(path) = app.active_path().map(str::to_string) else {
        app.toast(ToastKind::Warn, crate::t!("attach-toast-no-note"));
        return;
    };
    app.ensure_editor(&path, cx);
    let Some(editor) = app.editor_for(&path) else {
        return;
    };
    let (text, row, col) = {
        let ed = editor.read(cx);
        let (r, c) = ed.cursor_row_col();
        (ed.text(), r, c)
    };
    let Some((new_text, id)) = import::ensure_block_id(&text, row - 1, import::time_seed()) else {
        app.toast(ToastKind::Warn, crate::t!("attach-toast-empty-line"));
        return;
    };
    let title = app
        .vault
        .notes
        .iter()
        .find(|n| n.path == path)
        .map(|n| n.title.clone())
        .unwrap_or_default();
    if new_text != text {
        editor.update(cx, |ed, cx| {
            ed.set_text_undoable(&new_text, cx);
            ed.set_caret_to_row_col(row - 1, col - 1, cx);
        });
        app.save_path(&path, cx);
    }
    cx.write_to_clipboard(ClipboardItem::new_string(format!("[[{title}#^{id}]]")));
    app.toast(
        ToastKind::Success,
        crate::t!("attach-toast-block-link-copied"),
    );
    cx.notify();
}

/// Parses an anchor fragment (`^block-id` or `Heading`) after `#`.
fn parse_anchor(raw_anchor: &str) -> Option<Anchor> {
    let anchor = raw_anchor.trim();
    match anchor.strip_prefix('^') {
        Some(id) if !id.is_empty() => Some(Anchor::Block(id.to_string())),
        Some(_) => None,
        None if !anchor.is_empty() => Some(Anchor::Heading(anchor.to_string())),
        None => None,
    }
}

/// Splits a link body (`笔记#Heading`, `笔记#^id`, `#Heading`) into the note target and the anchor.
pub fn split_target(inner: &str) -> (&str, Option<Anchor>) {
    match inner.split_once('#') {
        None => (inner.trim(), None),
        Some((title, anchor)) => (title.trim(), parse_anchor(anchor)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FolderResolution {
    EntryNote(usize),
    FolderOnly(String),
    None,
}

fn find_note_path_ci(notes: &[jiyue_core::buffer::Note], candidate: &str) -> Option<usize> {
    notes
        .iter()
        .position(|n| n.path.replace('\\', "/").eq_ignore_ascii_case(candidate))
}

fn strip_index_prefix(stem: &str) -> &str {
    let bytes = stem.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return stem;
    }
    while i < bytes.len() && matches!(bytes[i], b'-' | b'_' | b'.' | b' ') {
        i += 1;
    }
    let rest = stem[i..].trim();
    if rest.is_empty() { stem } else { rest }
}

/// Matches a link target against vault folders and known index/entry notes (`<dir>/<dir>.md`,
/// `<dir>/README.md`, `<dir>/index.md`, `_indexes/<name>.md`).
pub(crate) fn resolve_folder_or_index(
    notes: &[jiyue_core::buffer::Note],
    folders: &[String],
    target_raw: &str,
    from_path: &str,
) -> FolderResolution {
    let normalized = target_raw.trim().replace('\\', "/");
    let clean = normalized
        .strip_prefix("./")
        .unwrap_or(&normalized)
        .trim_matches('/');
    if clean.is_empty() {
        return FolderResolution::None;
    }
    let base = clean.rsplit('/').next().unwrap_or(clean).trim();

    let from_dir = from_path
        .replace('\\', "/")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap_or_default();

    let mut matched_folder: Option<String> = None;
    if !from_dir.is_empty() {
        let rel_cand = format!("{from_dir}/{clean}");
        matched_folder = folders
            .iter()
            .find(|f| f.eq_ignore_ascii_case(&rel_cand))
            .cloned();
    }
    if matched_folder.is_none() {
        matched_folder = folders
            .iter()
            .find(|f| f.eq_ignore_ascii_case(clean))
            .cloned();
    }
    if matched_folder.is_none() && !clean.contains('/') {
        let mut leaf_matches: Vec<&String> = folders
            .iter()
            .filter(|f| {
                f.rsplit('/')
                    .next()
                    .is_some_and(|seg| seg.eq_ignore_ascii_case(clean))
            })
            .collect();
        leaf_matches.sort_by_key(|f| (f.chars().count(), f.as_str()));
        if let Some(first) = leaf_matches.first() {
            matched_folder = Some((*first).clone());
        }
    }

    if let Some(folder) = matched_folder.as_deref() {
        let folder_base = folder.rsplit('/').next().unwrap_or(folder);
        for candidate in [
            format!("{folder}/{folder_base}.md"),
            format!("{folder}/README.md"),
            format!("{folder}/index.md"),
        ] {
            if let Some(idx) = find_note_path_ci(notes, &candidate) {
                return FolderResolution::EntryNote(idx);
            }
        }
    }

    if !base.is_empty() {
        if let Some(idx) = find_note_path_ci(notes, &format!("_indexes/{base}.md")) {
            return FolderResolution::EntryNote(idx);
        }
        let mut idx_matches: Vec<usize> = notes
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                let p = n.path.replace('\\', "/");
                let prefix = "_indexes/";
                let Some(file) = p
                    .get(..prefix.len())
                    .filter(|s| s.eq_ignore_ascii_case(prefix))
                    .and_then(|_| p.get(prefix.len()..))
                else {
                    return false;
                };
                if file.is_empty() || file.contains('/') {
                    return false;
                }
                let stem = if file.len() >= 3
                    && file.as_bytes()[file.len() - 3..].eq_ignore_ascii_case(b".md")
                {
                    &file[..file.len() - 3]
                } else {
                    file
                };
                strip_index_prefix(stem).eq_ignore_ascii_case(base)
            })
            .map(|(i, _)| i)
            .collect();
        if idx_matches.len() == 1 {
            return FolderResolution::EntryNote(idx_matches.remove(0));
        }
    }

    match matched_folder {
        Some(folder) => FolderResolution::FolderOnly(folder),
        None => FolderResolution::None,
    }
}

const HOVER_PREVIEW_W: f32 = 380.0;
const HOVER_PREVIEW_MAX_LINES: usize = 6;
const HOVER_PREVIEW_MAX_CHARS: usize = 90;
const HOVER_PREVIEW_MAX_UNITS: usize = 8;
const HOVER_PREVIEW_MAX_TABLE_ROWS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PreviewBlock {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph(String),
    ListItem {
        bullet: String,
        text: String,
        checked: Option<bool>,
    },
    Quote(String),
    Table {
        aligns: Vec<crate::ui::text_input::table::Align>,
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
        truncated_rows: usize,
    },
    Code {
        lang: String,
        preview: String,
    },
    Encrypted,
    Note(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HoverPreview {
    pub title: String,
    pub subtitle: String,
    pub blocks: Vec<PreviewBlock>,
    pub truncated: bool,
    pub icon: &'static str,
}

fn clip_preview_line(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in s.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn is_preview_hr(trimmed: &str) -> bool {
    trimmed == "---" || trimmed == "***" || trimmed == "___"
}

fn preview_fence_info(trimmed: &str) -> Option<(char, usize, String)> {
    let ch = trimmed.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let count = trimmed.bytes().take_while(|&b| b == ch as u8).count();
    if count < 3 {
        return None;
    }
    let info = trimmed[count..].trim();
    let lang = info.split_whitespace().next().unwrap_or("").to_string();
    Some((ch, count, lang))
}

fn is_closing_preview_fence(trimmed: &str, fence_ch: char, min_len: usize) -> bool {
    let count = trimmed.bytes().take_while(|&b| b == fence_ch as u8).count();
    count >= min_len && trimmed[count..].trim().is_empty()
}

fn is_table_delimiter_line(trimmed: &str) -> bool {
    trimmed.contains('|')
        && trimmed
            .bytes()
            .all(|b| matches!(b, b'|' | b'-' | b':' | b' ' | b'\t'))
        && trimmed.contains('-')
}

fn parse_preview_heading(trimmed: &str) -> Option<(u8, &str)> {
    let level = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&level) && trimmed.as_bytes().get(level) == Some(&b' ') {
        Some((level as u8, trimmed[level + 1..].trim()))
    } else {
        None
    }
}

fn parse_preview_task(trimmed: &str) -> Option<(bool, &str)> {
    for prefix in ["- ", "* "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if let Some(text) = rest.strip_prefix("[ ] ") {
                return Some((false, text.trim()));
            }
            if let Some(text) = rest
                .strip_prefix("[x] ")
                .or_else(|| rest.strip_prefix("[X] "))
            {
                return Some((true, text.trim()));
            }
        }
    }
    None
}

fn parse_preview_list(trimmed: &str) -> Option<(String, &str)> {
    if let Some(rest) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
    {
        return Some(("•".to_string(), rest.trim()));
    }
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && trimmed[digits..].starts_with(". ") {
        return Some((
            format!("{}.", &trimmed[..digits]),
            trimmed[digits + 2..].trim(),
        ));
    }
    None
}

fn unescape_table_pipe(s: &str) -> String {
    s.replace("\\|", "|")
}

/// Cleans inline Markdown noise (`[label](url)` -> `label`, `![alt](url)` -> `alt`) while
/// preserving `**bold**`, `*italic*`, `~~strike~~`, `==highlight==`, `` `code` ``, and
/// `[[wikilink]]` for `ui::inline::build_with_resolver`.
fn clean_preview_inline(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while !rest.is_empty() {
        if rest.starts_with("![")
            && let Some(mid) = rest.find("](")
            && let Some(end_rel) = rest[mid + 2..].find(')')
        {
            let alt = &rest[2..mid];
            if !alt.is_empty() {
                out.push_str(alt);
            }
            rest = &rest[mid + 2 + end_rel + 1..];
            continue;
        }
        if rest.starts_with('[')
            && !rest.starts_with("[[")
            && let Some(mid) = rest.find("](")
            && let Some(end_rel) = rest[mid + 2..].find(')')
            && !rest[1..mid].contains('[')
        {
            out.push_str(&rest[1..mid]);
            rest = &rest[mid + 2 + end_rel + 1..];
            continue;
        }
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }
    out
}

fn clean_preview_plain_text(s: &str) -> String {
    let cleaned = clean_preview_inline(s);
    let mut out = String::with_capacity(cleaned.len());
    let mut rest = cleaned.as_str();
    while let Some(open) = rest.find("[[") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        if let Some(close) = after.find("]]") {
            let inner = &after[..close];
            let shown = inner
                .split_once('|')
                .map(|(_, alias)| alias.trim())
                .filter(|a| !a.is_empty())
                .unwrap_or_else(|| inner.split('|').next().unwrap_or("").trim());
            out.push_str(shown);
            rest = &after[close + 2..];
        } else {
            out.push_str("[[");
            rest = after;
        }
    }
    out.push_str(rest);
    out.replace("**", "")
        .replace('`', "")
        .replace("~~", "")
        .replace("==", "")
}

/// Parses up to `max_units` structured preview blocks from `content`, skipping frontmatter,
/// duplicate leading H1 titles, horizontal rules, and encrypted block ciphertexts.
pub(crate) fn extract_preview_blocks(
    content: &str,
    note_title: &str,
    anchor: Option<&Anchor>,
    max_units: usize,
) -> (Vec<PreviewBlock>, bool) {
    if max_units == 0 {
        return (Vec::new(), false);
    }
    let slice: String;
    let lines: Vec<&str> = match anchor {
        Some(Anchor::Heading(heading)) => {
            let Some(section) = jiyue_md::embeds::extract_section(content, heading) else {
                return (Vec::new(), false);
            };
            slice = section;
            slice.lines().skip(1).collect()
        }
        Some(Anchor::Block(id)) => {
            let Some(block) = jiyue_md::embeds::extract_block_text(content, id) else {
                return (Vec::new(), false);
            };
            let suffix = format!("^{id}");
            slice = block
                .lines()
                .map(|l| l.trim().strip_suffix(&suffix).unwrap_or(l).trim())
                .collect::<Vec<_>>()
                .join("\n");
            slice.lines().collect()
        }
        None => {
            let fm_lines = props::leading_block_lines(content);
            content.lines().skip(fm_lines).collect()
        }
    };

    let mut blocks = Vec::new();
    let mut used_units = 0usize;
    let mut truncated = false;
    let mut i = 0usize;
    let mut checked_leading_h1 = anchor.is_some();

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() || is_preview_hr(trimmed) {
            i += 1;
            continue;
        }

        if used_units >= max_units {
            truncated = true;
            break;
        }

        // Fenced code or encrypted block.
        if let Some((fence_ch, fence_len, lang)) = preview_fence_info(trimmed) {
            i += 1;
            let mut first_code_line: Option<String> = None;
            while i < lines.len() {
                let l = lines[i].trim();
                if is_closing_preview_fence(l, fence_ch, fence_len) {
                    i += 1;
                    break;
                }
                if first_code_line.is_none() && !l.is_empty() {
                    first_code_line = Some(clip_preview_line(l, 72));
                }
                i += 1;
            }
            if jiyue_core::enc::is_enc_fence(&lang) {
                blocks.push(PreviewBlock::Encrypted);
            } else {
                blocks.push(PreviewBlock::Code {
                    lang,
                    preview: first_code_line.unwrap_or_default(),
                });
            }
            used_units += 1;
            checked_leading_h1 = true;
            continue;
        }

        // GFM table (SSOT: reuse `text_input::table::parse`).
        if trimmed.contains('|') && i + 1 < lines.len() {
            let probe = format!("{}\n{}", lines[i].trim(), lines[i + 1].trim());
            if crate::ui::text_input::table::parse(&probe, 0..probe.len()).is_some() {
                let mut tbl_lines = vec![lines[i].trim(), lines[i + 1].trim()];
                let mut j = i + 2;
                while j < lines.len() {
                    let row = lines[j].trim();
                    if row.is_empty() || !row.contains('|') {
                        break;
                    }
                    tbl_lines.push(row);
                    j += 1;
                }
                let joined = tbl_lines.join("\n");
                if let Some(parsed) = crate::ui::text_input::table::parse(&joined, 0..joined.len())
                {
                    let headers: Vec<String> = parsed.rows[0]
                        .iter()
                        .map(|r| {
                            let raw = joined.get(r.clone()).unwrap_or("");
                            clean_preview_inline(&unescape_table_pipe(raw))
                        })
                        .collect();
                    let body_total = parsed.rows.len().saturating_sub(1);
                    let kept_count = if body_total <= HOVER_PREVIEW_MAX_TABLE_ROWS + 1 {
                        body_total
                    } else {
                        HOVER_PREVIEW_MAX_TABLE_ROWS
                    };
                    let rows: Vec<Vec<String>> = parsed.rows[1..1 + kept_count]
                        .iter()
                        .map(|row| {
                            row.iter()
                                .map(|r| {
                                    let raw = joined.get(r.clone()).unwrap_or("");
                                    clean_preview_inline(&unescape_table_pipe(raw))
                                })
                                .collect()
                        })
                        .collect();
                    let truncated_rows = body_total.saturating_sub(kept_count);
                    blocks.push(PreviewBlock::Table {
                        aligns: parsed.aligns,
                        headers,
                        rows,
                        truncated_rows,
                    });
                    used_units += 1 + kept_count;
                    i = j;
                    checked_leading_h1 = true;
                    continue;
                }
            }
        }

        // Heading (skip duplicate leading H1 when it repeats the card title).
        if let Some((level, heading_text)) = parse_preview_heading(trimmed) {
            if !checked_leading_h1
                && level == 1
                && heading_text.eq_ignore_ascii_case(note_title.trim())
            {
                checked_leading_h1 = true;
                i += 1;
                continue;
            }
            blocks.push(PreviewBlock::Heading {
                level,
                text: clip_preview_line(
                    &clean_preview_inline(heading_text),
                    HOVER_PREVIEW_MAX_CHARS,
                ),
            });
            used_units += 1;
            checked_leading_h1 = true;
            i += 1;
            continue;
        }

        checked_leading_h1 = true;

        // Quote / callout line.
        if let Some(rest) = trimmed.strip_prefix("> [!") {
            let label = match rest.find(']') {
                Some(end) => {
                    let kind = rest[..end].trim();
                    let title = rest[end + 1..].trim();
                    if title.is_empty() { kind } else { title }
                }
                None => rest.trim(),
            };
            if !label.is_empty() {
                blocks.push(PreviewBlock::Quote(clip_preview_line(
                    &clean_preview_inline(label),
                    HOVER_PREVIEW_MAX_CHARS,
                )));
                used_units += 1;
            }
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('>') {
            let body = rest.trim();
            if !body.is_empty() {
                blocks.push(PreviewBlock::Quote(clip_preview_line(
                    &clean_preview_inline(body),
                    HOVER_PREVIEW_MAX_CHARS,
                )));
                used_units += 1;
            }
            i += 1;
            continue;
        }

        // Task list item.
        if let Some((checked, body)) = parse_preview_task(trimmed) {
            blocks.push(PreviewBlock::ListItem {
                bullet: String::new(),
                text: clip_preview_line(&clean_preview_inline(body), HOVER_PREVIEW_MAX_CHARS),
                checked: Some(checked),
            });
            used_units += 1;
            i += 1;
            continue;
        }

        // Bullet or ordered list item.
        if let Some((bullet, body)) = parse_preview_list(trimmed) {
            blocks.push(PreviewBlock::ListItem {
                bullet,
                text: clip_preview_line(&clean_preview_inline(body), HOVER_PREVIEW_MAX_CHARS),
                checked: None,
            });
            used_units += 1;
            i += 1;
            continue;
        }

        // Plain paragraph line.
        blocks.push(PreviewBlock::Paragraph(clip_preview_line(
            &clean_preview_inline(trimmed),
            HOVER_PREVIEW_MAX_CHARS,
        )));
        used_units += 1;
        i += 1;
    }

    if truncated {
        while matches!(blocks.last(), Some(PreviewBlock::Heading { .. })) {
            blocks.pop();
        }
    }

    (blocks, truncated)
}

/// Extracts up to `max_lines` clean plain-text body lines from `content`, skipping leading YAML
/// frontmatter, encrypted block ciphertexts, and table delimiter rows.
pub(crate) fn extract_preview_lines(
    content: &str,
    anchor: Option<&Anchor>,
    max_lines: usize,
) -> Vec<String> {
    if max_lines == 0 {
        return Vec::new();
    }
    let slice: String;
    let lines: Vec<&str> = match anchor {
        Some(Anchor::Heading(heading)) => {
            let Some(section) = jiyue_md::embeds::extract_section(content, heading) else {
                return Vec::new();
            };
            slice = section;
            slice.lines().skip(1).collect()
        }
        Some(Anchor::Block(id)) => {
            let Some(block) = jiyue_md::embeds::extract_block_text(content, id) else {
                return Vec::new();
            };
            let suffix = format!("^{id}");
            slice = block
                .lines()
                .map(|l| l.trim().strip_suffix(&suffix).unwrap_or(l).trim())
                .collect::<Vec<_>>()
                .join("\n");
            slice.lines().collect()
        }
        None => {
            let fm_lines = props::leading_block_lines(content);
            content.lines().skip(fm_lines).collect()
        }
    };

    let mut out = Vec::new();
    let mut in_fence: Option<(char, usize, bool)> = None;
    for raw in lines {
        if out.len() >= max_lines {
            break;
        }
        let trimmed = raw.trim();
        if let Some((fc, fl, is_enc)) = in_fence {
            if is_closing_preview_fence(trimmed, fc, fl) {
                in_fence = None;
            } else if is_enc {
                continue;
            }
            continue;
        }
        if let Some((fc, fl, lang)) = preview_fence_info(trimmed) {
            let is_enc = jiyue_core::enc::is_enc_fence(&lang);
            if is_enc {
                out.push(crate::t!("sec-enc-card-label"));
            }
            in_fence = Some((fc, fl, is_enc));
            continue;
        }
        if trimmed.is_empty() || is_preview_hr(trimmed) || is_table_delimiter_line(trimmed) {
            continue;
        }
        let text = if let Some((_, h)) = parse_preview_heading(trimmed) {
            clean_preview_plain_text(h)
        } else {
            clean_preview_plain_text(trimmed)
        };
        if !text.trim().is_empty() {
            out.push(clip_preview_line(&text, HOVER_PREVIEW_MAX_CHARS));
        }
    }
    out
}

fn note_snippet(note: &jiyue_core::buffer::Note, label: &str) -> String {
    let snippet = extract_preview_lines(note.content(), None, 3);
    if snippet.is_empty() {
        format!("[[{label}]]\n{}", crate::t!("attach-ghost-blank-note"))
    } else {
        format!("[[{label}]]\n{}", snippet.join("\n"))
    }
}

fn preview_for_note(
    note: &jiyue_core::buffer::Note,
    anchor: Option<&Anchor>,
    anchor_tag: Option<String>,
) -> HoverPreview {
    let (mut blocks, truncated) =
        extract_preview_blocks(note.content(), &note.title, anchor, HOVER_PREVIEW_MAX_UNITS);
    if blocks.is_empty() {
        let empty_hint = if anchor.is_some() {
            crate::t!("attach-ghost-no-more-text")
        } else {
            crate::t!("attach-ghost-blank-note")
        };
        blocks.push(PreviewBlock::Note(empty_hint));
    }
    let subtitle = match anchor_tag {
        Some(tag) => format!("{} · {tag}", note.path),
        None => note.path.clone(),
    };
    HoverPreview {
        title: note.title.clone(),
        subtitle,
        blocks,
        truncated,
        icon: "file-text",
    }
}

pub(crate) fn build_hover_preview(app: &RustdianApp, raw: &str) -> HoverPreview {
    let inner = raw.split('|').next().unwrap_or("").trim();
    let (target_raw, anchor) = split_target(inner);
    let anchor_tag = match &anchor {
        Some(Anchor::Heading(h)) => Some(format!("#{h}")),
        Some(Anchor::Block(id)) => Some(format!("#^{id}")),
        None => None,
    };

    if target_raw.is_empty() {
        if let Some(note) = app.vault.active_note() {
            return preview_for_note(note, anchor.as_ref(), anchor_tag);
        }
        return HoverPreview {
            title: inner.to_string(),
            subtitle: crate::t!("attach-ghost-current-note"),
            blocks: vec![PreviewBlock::Note(crate::t!("attach-ghost-no-section"))],
            truncated: false,
            icon: "file-text",
        };
    }

    let from_path = app.active_path().unwrap_or("");
    let refs = crate::ui::files_ui::cached_note_refs(app);
    if let Some(idx) = jiyue_core::links::resolve_link(&refs, target_raw, from_path) {
        return preview_for_note(&app.vault.notes[idx], anchor.as_ref(), anchor_tag);
    }

    match resolve_folder_or_index(&app.vault.notes, &app.vault.folders, target_raw, from_path) {
        FolderResolution::EntryNote(idx) => {
            preview_for_note(&app.vault.notes[idx], anchor.as_ref(), anchor_tag)
        }
        FolderResolution::FolderOnly(folder) => HoverPreview {
            title: folder,
            subtitle: crate::t!("attach-ghost-folder"),
            blocks: vec![PreviewBlock::Note(crate::t!("attach-ghost-expand-hint"))],
            truncated: false,
            icon: "folder",
        },
        FolderResolution::None => {
            let norm = target_raw.replace('\\', "/");
            if let Some(file_path) = app.ext.attach.files.files.iter().find(|f| {
                f.eq_ignore_ascii_case(&norm) || resolve::basename(f).eq_ignore_ascii_case(&norm)
            }) {
                return HoverPreview {
                    title: resolve::basename(file_path).to_string(),
                    subtitle: crate::t!("attach-ghost-attachment"),
                    blocks: vec![PreviewBlock::Note(file_path.clone())],
                    truncated: false,
                    icon: if crate::ui::ext::slash::picker::is_image(file_path) {
                        "photo"
                    } else {
                        "file-text"
                    },
                };
            }
            HoverPreview {
                title: target_raw.to_string(),
                subtitle: crate::t!("attach-ghost-not-created"),
                blocks: vec![PreviewBlock::Note(crate::t!("attach-ghost-create-hint"))],
                truncated: false,
                icon: "file-plus",
            }
        }
    }
}

fn preview_rich(
    text: &str,
    t: &crate::theme::ActiveTheme,
    color: Rgba,
    family: &str,
    is_existing: impl Fn(&str) -> bool,
) -> AnyElement {
    let rich =
        crate::ui::inline::build_with_resolver(text, t, color, family, None, false, is_existing);
    StyledText::new(SharedString::from(rich.text))
        .with_runs(rich.runs)
        .into_any_element()
}

fn estimate_preview_height(blocks: &[PreviewBlock], truncated: bool) -> f32 {
    let mut h = 62.0;
    for block in blocks {
        h += match block {
            PreviewBlock::Heading { .. } => 26.0,
            PreviewBlock::Paragraph(_) => 24.0,
            PreviewBlock::ListItem { .. } => 22.0,
            PreviewBlock::Quote(_) => 24.0,
            PreviewBlock::Table {
                rows,
                truncated_rows,
                ..
            } => 30.0 + rows.len() as f32 * 28.0 + if *truncated_rows > 0 { 22.0 } else { 0.0 },
            PreviewBlock::Code { .. } => 30.0,
            PreviewBlock::Encrypted => 34.0,
            PreviewBlock::Note(_) => 22.0,
        };
    }
    if truncated {
        h += 20.0;
    }
    h.clamp(88.0, 360.0)
}

fn hover_preview_overlay(app: &RustdianApp, raw: &str, pos: Point<Pixels>) -> AnyElement {
    let preview = build_hover_preview(app, raw);
    let t = app.theme;
    let win = app.ext.slash.viewport_size();
    let est_h = estimate_preview_height(&preview.blocks, preview.truncated);
    let (left, top) = place_popover(
        (f32::from(pos.x), f32::from(pos.y) + 8.0, 1.0, 18.0),
        (HOVER_PREVIEW_W, est_h),
        win,
        8.0,
    );
    let ui_font = crate::ui::fonts::ui_name();
    let code_font = crate::ui::fonts::code_name();
    let refs = crate::ui::files_ui::cached_note_refs(app);
    let from_path = app.active_path().unwrap_or("");
    let exists_fn = |target: &str| {
        jiyue_core::links::resolve_link(&refs, target, from_path).is_some()
            || !matches!(
                resolve_folder_or_index(&app.vault.notes, &app.vault.folders, target, from_path),
                FolderResolution::None
            )
    };
    let zebra = t.table_zebra_bg();

    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .px(px(12.0))
        .py(px(10.0));
    for block in preview.blocks {
        let el: AnyElement = match block {
            PreviewBlock::Heading { level, text } => div()
                .mt(px(3.0))
                .text_size(px(if level <= 2 { 13.0 } else { 12.5 }))
                .font_weight(if level <= 2 {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .line_height(relative(1.4))
                .text_color(t.tx)
                .child(preview_rich(&text, &t, t.tx, ui_font.as_str(), exists_fn))
                .into_any_element(),
            PreviewBlock::Paragraph(text) => div()
                .text_size(px(12.5))
                .line_height(relative(1.55))
                .text_color(t.tx2)
                .child(preview_rich(&text, &t, t.tx2, ui_font.as_str(), exists_fn))
                .into_any_element(),
            PreviewBlock::ListItem {
                bullet,
                text,
                checked,
            } => {
                let marker: AnyElement = match checked {
                    Some(true) => div()
                        .flex_none()
                        .mt(px(3.0))
                        .size(px(12.0))
                        .rounded(px(3.0))
                        .bg(t.ac)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("check", 9.0, t.ac_on))
                        .into_any_element(),
                    Some(false) => div()
                        .flex_none()
                        .mt(px(3.0))
                        .size(px(12.0))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(t.tx3)
                        .into_any_element(),
                    None if bullet == "•" => div()
                        .flex_none()
                        .mt(px(7.5))
                        .size(px(4.5))
                        .rounded_full()
                        .bg(t.tx3)
                        .into_any_element(),
                    None => div()
                        .flex_none()
                        .text_size(px(12.0))
                        .text_color(t.tx3)
                        .child(SharedString::from(bullet))
                        .into_any_element(),
                };
                div()
                    .flex()
                    .items_start()
                    .gap(px(7.0))
                    .text_size(px(12.5))
                    .line_height(relative(1.5))
                    .text_color(if checked == Some(true) { t.tx3 } else { t.tx2 })
                    .child(marker)
                    .child(div().flex_1().min_w_0().child(preview_rich(
                        &text,
                        &t,
                        if checked == Some(true) { t.tx3 } else { t.tx2 },
                        ui_font.as_str(),
                        exists_fn,
                    )))
                    .into_any_element()
            }
            PreviewBlock::Quote(text) => div()
                .pl(px(8.0))
                .border_l_2()
                .border_color(t.ac_line)
                .text_size(px(12.0))
                .line_height(relative(1.5))
                .text_color(t.tx2)
                .child(preview_rich(&text, &t, t.tx2, ui_font.as_str(), exists_fn))
                .into_any_element(),
            PreviewBlock::Table {
                aligns,
                headers,
                rows,
                truncated_rows,
            } => {
                let cols = headers.len().max(1);
                let mut natural = vec![48.0f32; cols];
                for (c, h) in headers.iter().enumerate() {
                    natural[c] =
                        natural[c].max(crate::ui::text_input::table::text_units(h) * 7.5 + 18.0);
                }
                for row in &rows {
                    for (c, cell) in row.iter().enumerate().take(cols) {
                        natural[c] = natural[c]
                            .max(crate::ui::text_input::table::text_units(cell) * 7.5 + 18.0);
                    }
                }
                let widths = crate::ui::text_input::table::allocate_widths(
                    &natural,
                    HOVER_PREVIEW_W - 24.0,
                    48.0,
                );
                let total_w: f32 = widths.iter().sum::<f32>().max(1.0);
                let align_cell = |d: gpui::Div, c: usize| match aligns
                    .get(c)
                    .copied()
                    .unwrap_or(crate::ui::text_input::table::Align::Left)
                {
                    crate::ui::text_input::table::Align::Left => d.text_left(),
                    crate::ui::text_input::table::Align::Center => d.text_center(),
                    crate::ui::text_input::table::Align::Right => d.text_right(),
                };
                let mut head_row = div()
                    .flex()
                    .items_stretch()
                    .w_full()
                    .bg(t.table_header_bg())
                    .border_b_1()
                    .border_color(t.border_default);
                for (c, cell) in headers.iter().enumerate() {
                    let frac = widths[c] / total_w;
                    let cell_div = align_cell(
                        div()
                            .w(relative(frac))
                            .min_w_0()
                            .px(px(10.0))
                            .py(px(6.0))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(relative(1.4))
                            .text_color(t.tx)
                            .when(c > 0, |d| d.border_l_1().border_color(t.border_subtle))
                            .child(preview_rich(cell, &t, t.tx, ui_font.as_str(), exists_fn)),
                        c,
                    );
                    head_row = head_row.child(cell_div);
                }
                let mut tbl = div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .my(px(2.0))
                    .rounded(px(crate::theme::RADIUS_S))
                    .border_1()
                    .border_color(t.border_subtle)
                    .bg(t.surface)
                    .overflow_hidden()
                    .child(head_row);
                for (ri, row) in rows.iter().enumerate() {
                    let mut r_div = div()
                        .flex()
                        .items_stretch()
                        .w_full()
                        .when(ri > 0, |d| d.border_t_1().border_color(t.border_subtle))
                        .when(ri % 2 == 1, |d| d.bg(zebra));
                    for (c, &col_w) in widths.iter().enumerate().take(cols) {
                        let cell = row.get(c).map(String::as_str).unwrap_or("");
                        let frac = col_w / total_w;
                        let cell_div = align_cell(
                            div()
                                .w(relative(frac))
                                .min_w_0()
                                .px(px(10.0))
                                .py(px(6.0))
                                .text_size(px(11.5))
                                .line_height(relative(1.45))
                                .text_color(t.tx2)
                                .when(c > 0, |d| d.border_l_1().border_color(t.border_subtle))
                                .child(preview_rich(cell, &t, t.tx2, ui_font.as_str(), exists_fn)),
                            c,
                        );
                        r_div = r_div.child(cell_div);
                    }
                    tbl = tbl.child(r_div);
                }
                if truncated_rows > 0 {
                    tbl = tbl.child(
                        div()
                            .w_full()
                            .px(px(8.0))
                            .py(px(4.0))
                            .border_t_1()
                            .border_color(t.border_subtle)
                            .bg(t.surface)
                            .text_center()
                            .text_size(px(11.0))
                            .text_color(t.tx3)
                            .child(SharedString::from(crate::t!(
                                "attach-preview-more-rows",
                                count = truncated_rows
                            ))),
                    );
                }
                tbl.into_any_element()
            }
            PreviewBlock::Code { lang, preview } => {
                let tag = if lang.is_empty() {
                    crate::t!("attach-preview-code-label")
                } else {
                    lang
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .w_full()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(crate::theme::RADIUS_S))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border_subtle)
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_none()
                            .font_family(code_font.clone())
                            .text_size(px(10.5))
                            .text_color(t.tx3)
                            .child(SharedString::from(tag)),
                    )
                    .when(!preview.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(code_font.clone())
                                .text_size(px(11.0))
                                .text_color(t.tx2)
                                .child(SharedString::from(preview)),
                        )
                    })
                    .into_any_element()
            }
            PreviewBlock::Encrypted => div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .w_full()
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(crate::theme::RADIUS_S))
                .bg(t.ac_soft)
                .border_1()
                .border_color(t.ac_line)
                .child(icon("shield", 13.0, t.ac))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.ac)
                        .child(SharedString::from(crate::t!("sec-enc-card-label"))),
                )
                .into_any_element(),
            PreviewBlock::Note(text) => div()
                .text_size(px(12.0))
                .line_height(relative(1.45))
                .text_color(t.tx3)
                .child(SharedString::from(text))
                .into_any_element(),
        };
        body = body.child(el);
    }
    if preview.truncated {
        body = body.child(
            div()
                .pt(px(2.0))
                .text_size(px(11.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("attach-preview-more-content"))),
        );
    }

    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(HOVER_PREVIEW_W))
        .rounded(px(crate::theme::RADIUS_L))
        .border_1()
        .border_color(t.border_default)
        .bg(t.elevated)
        .shadow(t.shadow_popover())
        .overflow_hidden()
        .font_family(ui_font)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(12.0))
                .py(px(9.0))
                .border_b_1()
                .border_color(t.line_soft)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(icon(preview.icon, 14.0, t.ac))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.tx)
                                .child(SharedString::from(preview.title)),
                        ),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(t.tx3)
                        .child(SharedString::from(preview.subtitle)),
                ),
        )
        .child(body)
        .into_any_element()
}

/// Returns hover tooltip text for a wikilink target (`Title`, path, alias, or folder).
pub fn tooltip_preview(app: &RustdianApp, clean_title: &str) -> String {
    let from_path = app.active_path().unwrap_or("");
    let refs = crate::ui::files_ui::cached_note_refs(app);
    if let Some(idx) = jiyue_core::links::resolve_link(&refs, clean_title, from_path) {
        return note_snippet(&app.vault.notes[idx], clean_title);
    }
    match resolve_folder_or_index(&app.vault.notes, &app.vault.folders, clean_title, from_path) {
        FolderResolution::EntryNote(idx) => note_snippet(&app.vault.notes[idx], clean_title),
        FolderResolution::FolderOnly(folder) => {
            crate::t!("attach-ghost-folder-line", folder = folder)
        }
        FolderResolution::None => {
            crate::t!("attach-ghost-not-created-line", title = clean_title)
        }
    }
}

fn open_resolved_note(app: &mut RustdianApp, idx: usize, anchor: Option<&Anchor>) {
    app.open_note_by_index(idx);
    if let Some(anchor) = anchor {
        jump_to_anchor(app, idx, anchor);
    }
}

fn reveal_folder_in_sidebar(app: &mut RustdianApp, folder: &str) {
    app.viewport_mode = crate::ViewportMode::Editor;
    app.sidebar_tab = crate::ui::sidebar::SidebarTab::Files;
    app.left_sidebar_open = true;
    crate::config_store::sync_ui(app);
    crate::ui::files_ui::expand_folder(app, folder);
    crate::ui::files_ui::reveal_path(app, folder);
}

/// Opens the note a wikilink points at and moves the caret to its heading or block. `raw` is the
/// link body as written (`笔记`, `笔记|别名`, `笔记#标题`, `笔记#^id`, `目录/笔记`, `#标题`).
/// Matches relative paths, frontmatter aliases, and folders before falling back to note creation.
pub fn navigate_link(app: &mut RustdianApp, raw: &str, cx: &mut Context<RustdianApp>) {
    let inner = raw.split('|').next().unwrap_or("").trim();
    let (target_raw, anchor) = split_target(inner);
    if target_raw.is_empty() {
        // `[[#Heading]]`: a link inside the open note.
        if let (Some(anchor), Some(path)) = (anchor, app.active_path().map(str::to_string))
            && let Some(idx) = app.vault.notes.iter().position(|n| n.path == path)
        {
            jump_to_anchor(app, idx, &anchor);
        }
        cx.notify();
        return;
    }

    let from_path = app.active_path().unwrap_or("").to_string();
    let refs = crate::ui::files_ui::cached_note_refs(app);
    if let Some(idx) = jiyue_core::links::resolve_link(&refs, target_raw, &from_path) {
        open_resolved_note(app, idx, anchor.as_ref());
        cx.notify();
        return;
    }

    match resolve_folder_or_index(&app.vault.notes, &app.vault.folders, target_raw, &from_path) {
        FolderResolution::EntryNote(idx) => open_resolved_note(app, idx, anchor.as_ref()),
        FolderResolution::FolderOnly(folder) => reveal_folder_in_sidebar(app, &folder),
        FolderResolution::None => match app.vault.create_link_note_at(target_raw) {
            Ok(idx) => {
                app.open_note_by_index(idx);
                app.pending_new_note = true;
            }
            Err(err) => app.toast(
                ToastKind::Warn,
                crate::t!("attach-toast-link-open-failed", error = err.to_string()),
            ),
        },
    }
    cx.notify();
}

/// Opens an internal Markdown link `[text](rel_path#anchor)`, decoding percent-escapes and
/// falling back cleanly to matching folders without creating stray files.
pub fn navigate_md_link(app: &mut RustdianApp, raw_dest: &str, cx: &mut Context<RustdianApp>) {
    let trimmed = raw_dest.trim();
    let (raw_path, raw_anchor) = match trimmed.split_once('#') {
        Some((p, a)) => (p, Some(a)),
        None => (trimmed, None),
    };
    let decoded_path = jiyue_core::links::percent_decode(raw_path)
        .trim()
        .to_string();
    let anchor = raw_anchor
        .map(jiyue_core::links::percent_decode)
        .and_then(|s| parse_anchor(&s));

    if decoded_path.is_empty() {
        if let (Some(anchor), Some(path)) = (anchor, app.active_path().map(str::to_string))
            && let Some(idx) = app.vault.notes.iter().position(|n| n.path == path)
        {
            jump_to_anchor(app, idx, &anchor);
        }
        cx.notify();
        return;
    }

    let from_path = app.active_path().unwrap_or("").to_string();
    let refs = crate::ui::files_ui::cached_note_refs(app);
    let occ = jiyue_core::links::LinkOccurrence {
        range: 0..0,
        target_range: 0..0,
        kind: jiyue_core::links::LinkKind::MdLink,
        target: decoded_path.clone(),
        anchor: None,
        alias: None,
    };
    if let Some(idx) = jiyue_core::links::resolve_occurrence(&refs, &occ, &from_path)
        .or_else(|| jiyue_core::links::resolve_link(&refs, &decoded_path, &from_path))
    {
        open_resolved_note(app, idx, anchor.as_ref());
        cx.notify();
        return;
    }

    match resolve_folder_or_index(
        &app.vault.notes,
        &app.vault.folders,
        &decoded_path,
        &from_path,
    ) {
        FolderResolution::EntryNote(idx) => open_resolved_note(app, idx, anchor.as_ref()),
        FolderResolution::FolderOnly(folder) => reveal_folder_in_sidebar(app, &folder),
        FolderResolution::None => {
            app.toast(
                ToastKind::Warn,
                crate::t!("attach-toast-link-target-missing", path = decoded_path),
            );
        }
    }
    cx.notify();
}

/// Opens the note `title` and, when there is an anchor, moves the caret to it. A missing note is
/// created like a plain wikilink.
pub fn open_target(
    app: &mut RustdianApp,
    title: &str,
    anchor: Option<Anchor>,
    cx: &mut Context<RustdianApp>,
) {
    let raw = match anchor {
        Some(Anchor::Heading(h)) => format!("{title}#{h}"),
        Some(Anchor::Block(id)) => format!("{title}#^{id}"),
        None => title.to_string(),
    };
    navigate_link(app, &raw, cx);
}

/// Moves the caret of note `idx` to the line of `anchor` without forcing Source mode. Does nothing
/// when the anchor is not in the note.
fn jump_to_anchor(app: &mut RustdianApp, idx: usize, anchor: &Anchor) {
    let Some(note) = app.vault.notes.get(idx) else {
        return;
    };
    if let Some(row) = anchor_row(note.content(), anchor) {
        app.request_caret(row, 0);
    }
}

/// Zero-based line of a heading or block in `text`.
pub fn anchor_row(text: &str, anchor: &Anchor) -> Option<usize> {
    match anchor {
        Anchor::Heading(heading) => {
            jiyue_md::embeds::find_heading(text, heading).map(|r| resolve::line_of(text, r.start))
        }
        Anchor::Block(id) => jiyue_md::embeds::find_block(text, id).map(|b| b.line_start),
    }
}

// ---------------------------------------------------------------------------
// Settings modal
// ---------------------------------------------------------------------------

pub fn open_settings(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.show_palette = false;
    app.ext.attach.draft = app.ext.attach.settings.clone();
    let name = settings::folder_name(&app.ext.attach.draft.folder);
    let name = if name.is_empty() {
        settings::DEFAULT_FOLDER.to_string()
    } else {
        name
    };
    if let Some(input) = app.ext.attach.folder_input.clone() {
        input.update(cx, |field, cx| field.set_text(&name, cx));
    }
    app.ext.attach.settings_open = true;
}

/// Saves the modal's settings to `.jiyue/attach.json` and closes it.
pub fn save_settings(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let name = app.ext.attach.name_text(cx);
    let mut next = app.ext.attach.draft.clone();
    next.folder = settings::folder_for(settings::mode_index(&next.folder), &name);
    match settings::save(&app.vault.root_dir, &next) {
        Ok(()) => {
            let unknown_vars = match &next.folder {
                jiyue_md::attach::AttachFolder::SubfolderOfNote(sub) => {
                    jiyue_md::attach::unknown_folder_vars(sub)
                }
                _ => Vec::new(),
            };
            app.ext.attach.settings = next;
            app.ext.attach.settings_open = false;
            if unknown_vars.is_empty() {
                app.toast(ToastKind::Success, crate::t!("attach-toast-settings-saved"));
            } else {
                let vars = unknown_vars
                    .iter()
                    .map(|v| format!("${{{v}}}"))
                    .collect::<Vec<_>>()
                    .join("、");
                app.toast(
                    ToastKind::Warn,
                    crate::t!("attach-toast-settings-saved-unknown", vars = vars),
                );
            }
        }
        Err(e) => app.toast(
            ToastKind::Error,
            crate::t!("attach-toast-settings-save-failed", error = e.to_string()),
        ),
    }
    cx.notify();
}

#[cfg(test)]
mod link_resolution_tests {
    use super::*;
    use jiyue_core::buffer::Note;
    use jiyue_core::links::{self, NoteRef};

    #[test]
    fn folder_and_index_resolution_handles_readme_indexes_and_folder_only() {
        let notes = vec![
            Note::new(
                "后端与数据库",
                "💻 后端与数据库/README.md",
                "# README\n正文",
            ),
            Note::new("01-安全与逆向", "_indexes/01-安全与逆向.md", "# 索引\n正文"),
            Note::new(
                "工作流指南",
                "docs/workflow.md",
                "---\naliases:\n  - \"🧠 AI 与智能工作流\"\n---\n# 内容\n",
            ),
        ];
        let folders = vec![
            "_indexes".to_string(),
            "💻 后端与数据库".to_string(),
            "🏗️ 运维与基础设施".to_string(),
            "🔒 账号与隐私".to_string(),
        ];

        assert_eq!(
            resolve_folder_or_index(&notes, &folders, "💻 后端与数据库", "README.md"),
            FolderResolution::EntryNote(0)
        );
        assert_eq!(
            resolve_folder_or_index(&notes, &folders, "安全与逆向", "README.md"),
            FolderResolution::EntryNote(1)
        );
        assert_eq!(
            resolve_folder_or_index(&notes, &folders, "🏗️ 运维与基础设施", "README.md"),
            FolderResolution::FolderOnly("🏗️ 运维与基础设施".to_string())
        );
        assert_eq!(
            resolve_folder_or_index(&notes, &folders, "不存在的笔记", "README.md"),
            FolderResolution::None
        );

        let refs = vec![
            NoteRef::new(notes[0].path.clone()),
            NoteRef::new(notes[1].path.clone()),
            NoteRef::with_aliases(notes[2].path.clone(), &["🧠 AI 与智能工作流"]),
        ];
        assert_eq!(
            links::resolve_link(&refs, "🧠 AI 与智能工作流", "README.md"),
            Some(2)
        );
        assert_eq!(
            links::resolve_link(&refs, "💻 后端与数据库/README", "README.md"),
            Some(0)
        );
    }

    #[test]
    fn tree_drop_formats_notes_and_attachments() {
        assert_eq!(
            format_tree_link(
                "笔记/随笔.md",
                "首页.md",
                LinkStyle::WikiEmbed,
                false,
                false
            ),
            "[[随笔]]"
        );
        assert_eq!(
            format_tree_link("笔记/随笔.md", "首页.md", LinkStyle::Markdown, true, false),
            "[[笔记/随笔]]"
        );
        assert_eq!(
            format_tree_link(
                "附件/截图 1.png",
                "笔记/首页.md",
                LinkStyle::WikiEmbed,
                false,
                false
            ),
            "![[截图 1.png]]"
        );
        assert_eq!(
            format_tree_link(
                "附件/pic 1.png",
                "笔记/sub/首页.md",
                LinkStyle::Markdown,
                false,
                false
            ),
            "![pic 1](../../%E9%99%84%E4%BB%B6/pic%201.png)"
        );
    }

    #[test]
    fn preview_lines_skip_frontmatter_slice_heading_and_handle_empty_notes() {
        let md = "---\ntitle: 测试\ntags: [rust]\n---\n\n第一段内容\n\n## 安装\n运行 cargo build\n\n## 使用\n开始写作\n";
        assert_eq!(
            extract_preview_lines(md, None, 3),
            vec!["第一段内容", "安装", "运行 cargo build"]
        );
        assert_eq!(
            extract_preview_lines(md, Some(&Anchor::Heading("安装".into())), 4),
            vec!["运行 cargo build"]
        );
        assert!(extract_preview_lines("---\ntitle: 空\n---\n\n", None, 4).is_empty());
    }

    #[test]
    fn preview_blocks_parse_tables_hide_enc_and_skip_duplicate_title() {
        let md = "# 欢迎使用 Jiyue\n\nJiyue 是本地笔记，支持 [官网](https://example.com) 与 ==高亮==。\n\n## 核心功能\n| 功能 | 说明 |\n| --- | --- |\n| 双向链接 | 使用 [[知识图谱]] 连接 |\n| 同步 | WebDAV |\n| 导出 | HTML |\n| 搜索 | 全文 |\n\n```jiyue-enc\nsecret-ciphertext-should-never-appear\n```\n";
        let (blocks, truncated) = extract_preview_blocks(md, "欢迎使用 Jiyue", None, 8);
        assert!(!truncated);
        assert_eq!(
            blocks[0],
            PreviewBlock::Paragraph("Jiyue 是本地笔记，支持 官网 与 ==高亮==。".to_string())
        );
        assert_eq!(
            blocks[1],
            PreviewBlock::Heading {
                level: 2,
                text: "核心功能".to_string()
            }
        );
        match &blocks[2] {
            PreviewBlock::Table {
                headers,
                rows,
                truncated_rows,
                ..
            } => {
                assert_eq!(headers, &vec!["功能".to_string(), "说明".to_string()]);
                assert_eq!(rows.len(), 4);
                assert_eq!(rows[0][1], "使用 [[知识图谱]] 连接");
                assert_eq!(*truncated_rows, 0);
            }
            other => panic!("expected Table block, got {other:?}"),
        }
        assert_eq!(blocks[3], PreviewBlock::Encrypted);

        let plain = extract_preview_lines(md, None, 10).join("\n");
        assert!(!plain.contains("secret-ciphertext-should-never-appear"));
        assert!(!plain.contains("| --- |"));
    }

    #[test]
    fn preview_blocks_truncate_long_tables_and_drop_orphan_heading() {
        let md =
            "| A | B |\n| --- | --- |\n| 1 | a |\n| 2 | b |\n| 3 | c |\n| 4 | d |\n| 5 | e |\n";
        let (blocks, _) = extract_preview_blocks(md, "表", None, 10);
        match &blocks[0] {
            PreviewBlock::Table {
                rows,
                truncated_rows,
                ..
            } => {
                assert_eq!(rows.len(), 3);
                assert_eq!(*truncated_rows, 2);
            }
            other => panic!("expected Table block, got {other:?}"),
        }

        let trailing = "第一段\n\n## 孤儿标题\n\n第二段\n";
        let (blocks, truncated) = extract_preview_blocks(trailing, "测试", None, 2);
        assert!(truncated);
        assert_eq!(blocks, vec![PreviewBlock::Paragraph("第一段".to_string())]);
    }

    #[test]
    fn parse_clipboard_file_uris_decodes_utf8_and_filters_images() {
        let raw = "# comment\r\nfile:///Users/a/%E5%9B%BE%201.png\nfile://localhost/tmp/note.md\n/tmp/photo.webp\n";
        let got = parse_clipboard_file_uris(raw);
        assert_eq!(
            got,
            vec![
                PathBuf::from("/Users/a/图 1.png"),
                PathBuf::from("/tmp/photo.webp"),
            ]
        );
    }
}
