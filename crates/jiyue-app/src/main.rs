#![allow(dead_code)]
// Release builds on Windows use the GUI subsystem, so starting jiyue.exe from Explorer, the Start
// Menu or a shortcut does not open a console window next to the app. Debug builds keep the console
// for log output.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use std::collections::{HashMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use jiyue_core::{buffer, daily, editor_state, md_edit, vault};

mod config_store;
pub mod i18n;
mod jobs;
mod journal;
mod launch;
mod session;
mod single_instance;
mod theme;
mod ui;
pub mod update;
mod vaults;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    Render, SharedString, Subscription, Task, TitlebarOptions, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};
use session::{
    AUTOSAVE_DELAY, Debounce, GRAPH_DEBOUNCE, SAVE_ERROR_SHOW, SAVING_FLASH, SaveStatus, ViewMode,
    mode_after_setting, retain_paths, save_status,
};
use theme::*;
use ui::text_input::{MoveDocEnd, OpenLink, TextEditor};
use vault::Vault;

/// Viewport display mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportMode {
    Editor,
    GraphView,
    Miniflux,
    Stats,
    PropsTable,
}

/// How often the configuration files are checked for changes.
const CONFIG_POLL: Duration = Duration::from_secs(2);

/// Application configuration (values from mechanics.json)
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub base_font_size: f32,
    pub tab_size: usize,
    pub line_height_normal: f32,
    pub header_height: f32,
    pub sidebar_width: f32,
    pub radius_s: f32,
    pub radius_m: f32,
    pub radius_l: f32,
    pub font_ui_small: f32,
    pub font_ui_medium: f32,
    pub readable_line_length: bool,
    pub show_line_number: bool,
    pub fold_heading: bool,
    pub auto_pair_markdown: bool,
    pub auto_pair_brackets: bool,
    pub vim_mode: bool,
    pub live_preview: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            base_font_size: BASE_FONT_SIZE,
            tab_size: TAB_SIZE,
            line_height_normal: LINE_HEIGHT_NORMAL,
            header_height: HEADER_HEIGHT,
            sidebar_width: SIDEBAR_WIDTH,
            radius_s: RADIUS_S,
            radius_m: RADIUS_M,
            radius_l: RADIUS_L,
            font_ui_small: FONT_UI_SMALL,
            font_ui_medium: FONT_UI_MEDIUM,
            readable_line_length: READABLE_LINE_LENGTH,
            show_line_number: SHOW_LINE_NUMBER,
            fold_heading: FOLD_HEADING,
            auto_pair_markdown: AUTO_PAIR_MARKDOWN,
            auto_pair_brackets: AUTO_PAIR_BRACKETS,
            vim_mode: VIM_MODE,
            live_preview: LIVE_PREVIEW,
        }
    }
}

/// One editor per open note. Lives in `RustdianApp::editors`, keyed by the note's path.
pub struct NoteEditor {
    pub editor: Entity<TextEditor>,
    /// Copies the editor's changes into the note and schedules saves and rebuilds.
    _observe: Subscription,
    /// Ctrl+click on a wikilink in the editor opens the target note.
    _links: Subscription,
    /// Dirty flag as of the last observed change (the tab strip repaints when it flips).
    dirty_seen: bool,
    /// Last `EditorState::state_id()` synced into `Vault::notes`.
    pub seen_state_id: u64,
    autosave_debounce: Debounce,
    /// The pending autosave timer. Replacing it cancels the previous one.
    autosave: Option<Task<()>>,
    /// The text was restored from a recovery copy and is not on disk yet. It counts as unsaved,
    /// and autosave waits for an explicit save.
    pub restored: bool,
    /// Modification time (ms) of the disk file when the current unsaved edit began.
    pub base_mtime_ms: Option<i64>,
    /// A recovery copy is queued for the next journal tick.
    journal_pending: bool,
    journal_task: Option<Task<()>>,
    /// The last save failed; the retry timer is running and the toast is already shown.
    save_failing: bool,
}

impl NoteEditor {
    fn new(
        editor: Entity<TextEditor>,
        seen_state_id: u64,
        observe: Subscription,
        links: Subscription,
    ) -> Self {
        Self {
            editor,
            _observe: observe,
            _links: links,
            dirty_seen: false,
            seen_state_id,
            autosave_debounce: Debounce::default(),
            autosave: None,
            restored: false,
            base_mtime_ms: None,
            journal_pending: false,
            journal_task: None,
            save_failing: false,
        }
    }
}

/// Recovered text waiting for its editor to open (see `RustdianApp::restore_recovered`).
pub struct PendingRestore {
    pub text: String,
    pub base_mtime_ms: Option<i64>,
}

/// Save retry delay after a failed write.
const SAVE_RETRY: Duration = Duration::from_secs(5);
/// Delay between recovery copies while text changes (at most one copy per delay). Shorter than
/// the 1.5 s autosave, so the first copy of an edit is on disk before autosave writes the note.
const JOURNAL_DELAY: Duration = Duration::from_millis(1000);

/// The main application state
pub struct RustdianApp {
    pub config: AppConfig,
    /// Live state of the configuration files (broken files, external edits). See `config_store`.
    pub configs: config_store::ConfigStore,
    /// True while the settings poll loop runs (see `ensure_settings_watch`).
    pub settings_watch_live: bool,
    /// Re-checks the configuration files when the window is activated again (focus).
    pub activation_sub: Option<gpui::Subscription>,
    /// Tracks OS light/dark appearance changes for `AppearanceMode::System`.
    pub appearance_sub: Option<gpui::Subscription>,
    pub theme: ActiveTheme,
    pub theme_mode: theme::AppearanceMode,
    pub light_theme: ThemeKind,
    pub dark_theme: ThemeKind,
    pub system_is_dark: bool,
    pub ui_style: theme::UiStyle,
    pub ui_style_onboarding_open: bool,
    pub zen_mode: bool,
    pub zen_prev_panels: Option<(bool, bool)>,
    pub vault: Vault,
    /// Settings value (外观/编辑器 toggle). `true` makes the rendered view the default.
    pub live_preview: bool,
    /// Typewriter scrolling: keeps the active line centered vertically near 42% of the viewport.
    pub typewriter_mode: bool,
    /// Daily writing word goal (0 disables the statusbar progress pill).
    pub daily_word_goal: u32,
    /// How the active note is shown: editor, rendered preview with click-to-edit, or read-only.
    pub view_mode: ViewMode,
    pub viewport_mode: ViewportMode,
    /// The split view (分屏) and the tab strips' state (see `ui/split.rs`).
    pub layout: ui::split::Layout,
    pub left_sidebar_open: bool,
    pub right_sidebar_open: bool,
    pub sidebar_tab: ui::sidebar::SidebarTab,
    pub right_panel_tab: ui::right_panel::RightPanelTab,
    pub local_graph: ui::right_panel::LocalGraphState,
    pub show_palette: bool,
    pub is_command_mode: bool, // true: command palette (actions), false: quick switcher (notes)
    pub palette_query: String,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub collapsed_headings: Vec<usize>,
    /// Folder keys (`想法`, `项目/子目录`) that are expanded in the file tree.
    pub expanded_folders: Vec<String>,
    /// Keyboard focus for the window (shortcuts are handled on the root element).
    pub focus: FocusHandle,
    pub settings: ui::settings::SettingsState,
    pub palette: ui::palette::PaletteState,
    /// The 快捷键 settings page (see `ui/keymap_ui.rs`).
    pub keymap_ui: ui::keymap_ui::State,
    pub graph_ui: ui::graph::GraphState,
    pub calendar: ui::calendar::CalendarState,
    /// Pointer is over the title-bar close button (its glyph turns white on the red hover).
    pub close_hovered: bool,
    /// Editors of the notes shown so far, keyed by note path (indices shift, paths do not).
    editors: HashMap<String, NoteEditor>,
    /// Path of the note that was active at the last sync (detects switches).
    last_active_path: Option<String>,
    /// `live_preview` as seen by the last sync (detects settings toggles).
    live_seen: bool,
    /// Give keyboard focus to the target (active editor or root) at the next render.
    want_focus: bool,
    /// Move the caret of the active editor to the end once it is shown.
    caret_to_end: bool,
    /// Move the caret of the active editor to (row, col) (zero based) once it is shown. Set by a
    /// click on a rendered block or on an outline entry; takes precedence over `caret_to_end`.
    caret_at: Option<(usize, usize)>,
    /// The next active note is new: open it in Source with the caret in the body.
    pending_new_note: bool,
    /// Save the active note at the next render (Ctrl+S, the save command).
    save_requested: bool,
    /// The status bar shows `保存中…` until this instant.
    saving_until: Option<Instant>,
    /// The status bar shows `保存失败` until this instant.
    save_error_until: Option<Instant>,
    graph_debounce: Debounce,
    graph_task: Option<Task<()>>,
    /// Whether the palette or settings overlay was open at the last render (focus follows it).
    overlay_open: bool,
    /// `--open widgets`: the widget catalogue is drawn as an overlay (see `ext::overlays`).
    pub open_widgets_demo: bool,
    /// State and toasts of the feature modules (see `ui/ext.rs`).
    pub ext: ui::ext::ExtState,
    /// Module commands queued by `run_command(AppCommand::Ext(..))`. `run_command` has no
    /// `Context`, so the queue is drained at the next render, which runs them with `cx`.
    /// Use `dispatch_ext` instead when a `Context` is at hand.
    pub pending_ext: Vec<ui::ext::ExtCommand>,
    /// Deferred debounced persistence for appearance updates triggered from `run_command`.
    pub pending_font_save: bool,
    /// Back and forward history of the visited notes (see `nav_history`).
    pub nav: ui::nav_history::NavHistory,
    /// `ExtEvent::Started` has been sent (once, at the first render).
    ext_started: bool,
    /// Theme as last reported to the modules (detects cycles and explicit sets).
    ext_theme_seen: ThemeKind,
    /// Writer of the recovery journal (see `journal.rs`).
    pub journals: journal::Journals,
    /// Recovered text per note, waiting for the note's editor to open.
    pending_restore: HashMap<String, PendingRestore>,
    /// Notes saved by this process; their versions are flushed on exit.
    session_saved: HashSet<String>,
    /// The window may close even though a save failed (set by the confirmation).
    pub force_close: bool,
}

impl RustdianApp {
    /// While a settings page is open, the configuration files are checked every few seconds. Nothing
    /// runs while settings are closed; focus re-checks the files (see `activation_sub`).
    fn ensure_settings_watch(&mut self, cx: &mut Context<Self>) {
        if !self.settings.open || self.settings_watch_live {
            return;
        }
        self.settings_watch_live = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(CONFIG_POLL).await;
                let keep = this.update(cx, |app, cx| {
                    if app.settings.open {
                        app.poll_config(cx);
                        true
                    } else {
                        app.settings_watch_live = false;
                        false
                    }
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Re-checks the configuration files: reloads the shortcuts when their file changed, and tells
    /// the user about each change (or about the broken file, which the app runs without).
    pub fn poll_config(&mut self, cx: &mut Context<Self>) {
        let changed = self.configs.poll();
        if changed.is_empty() {
            return;
        }
        let user_config = jiyue_core::config::user_file(jiyue_core::config::USER_CONFIG_FILE);
        if changed.iter().any(|p| p == &user_config) {
            // Initialize i18n from user configuration
            i18n::set_locale(&config_store::saved_locale());
            ui::fonts::ensure_installed(|| cx.text_system().all_font_names());
            ui::keymap::init_from_disk();
            ui::keymap::rebind(cx);
        }
        let vault_config = jiyue_core::config::vault_file(
            &self.vault.root_dir,
            jiyue_core::config::VAULT_CONFIG_FILE,
        );
        if changed.iter().any(|p| p == &vault_config) {
            self.vault.refresh_daily_settings();
            ui::memos_ui::invalidate_cache(self);
            ui::miniflux_ui::invalidate_cache(self);
        }
        match self.configs.broken().first() {
            Some(issue) => self.toast(
                ui::ext::ToastKind::Error,
                format!("配置文件有错误，程序继续使用默认值：{issue}"),
            ),
            None => self.toast(ui::ext::ToastKind::Info, crate::t!("config-reloaded-toast")),
        }
        cx.notify();
    }

    /// Loads the vault at `vault_dir` and builds the initial state with `kind` as theme.
    pub fn new(
        cx: &mut Context<Self>,
        kind: ThemeKind,
        vault_dir: &Path,
        open: Option<&str>,
        launch_notes: &[String],
    ) -> Self {
        theme::set_current_theme(kind);
        let vault = Vault::open_or_create(vault_dir);
        let journals = journal::Journals::start(vault.root_dir.clone());
        let mut app = Self {
            journals,
            pending_restore: HashMap::new(),
            session_saved: HashSet::new(),
            force_close: false,
            config: AppConfig::default(),
            configs: Default::default(),
            settings_watch_live: false,
            activation_sub: None,
            appearance_sub: None,
            theme: ActiveTheme::from_kind(kind),
            theme_mode: if kind.is_dark() {
                theme::AppearanceMode::Dark
            } else {
                theme::AppearanceMode::Light
            },
            light_theme: if kind.is_dark() {
                ThemeKind::Paper
            } else {
                kind
            },
            dark_theme: if kind.is_dark() { kind } else { ThemeKind::Ink },
            system_is_dark: kind.is_dark(),
            ui_style: theme::UiStyle::PaperFloat,
            ui_style_onboarding_open: false,
            zen_mode: false,
            zen_prev_panels: None,
            vault,
            live_preview: true,
            typewriter_mode: false,
            daily_word_goal: 0,
            view_mode: ViewMode::Live,
            viewport_mode: ViewportMode::Editor,
            layout: Default::default(),
            left_sidebar_open: true,
            right_sidebar_open: true,
            sidebar_tab: Default::default(),
            right_panel_tab: Default::default(),
            local_graph: Default::default(),
            show_palette: false,
            is_command_mode: false,
            palette_query: String::new(),
            cursor_row: 1,
            cursor_col: 1,
            collapsed_headings: Vec::new(),
            expanded_folders: Vec::new(),
            focus: cx.focus_handle(),
            settings: Default::default(),
            palette: Default::default(),
            keymap_ui: Default::default(),
            graph_ui: Default::default(),
            calendar: Default::default(),
            close_hovered: false,
            editors: HashMap::new(),
            last_active_path: None,
            live_seen: true,
            want_focus: false,
            caret_to_end: false,
            caret_at: None,
            pending_new_note: false,
            save_requested: false,
            saving_until: None,
            save_error_until: None,
            graph_debounce: Debounce::default(),
            graph_task: None,
            overlay_open: false,
            open_widgets_demo: false,
            ext: Default::default(),
            pending_ext: Vec::new(),
            pending_font_save: false,
            nav: ui::nav_history::NavHistory::default(),
            ext_started: false,
            ext_theme_seen: kind,
        };
        ui::palette::install(&mut app, cx);
        ui::keymap_ui::install(&mut app, cx);
        ui::graph::install(&mut app, cx);
        ui::settings::install(&mut app, cx);
        let user_dir = jiyue_core::config::user_dir();
        app.configs.open(&user_dir, Some(&app.vault.root_dir));
        // The interface preferences of the last run (the theme comes from `--theme` or the saved
        // value, see `parse_args`). Written back by `config_store::sync_ui` when they change.
        let ui = app.configs.ui_prefs_on_disk();
        app.theme_mode = theme::AppearanceMode::from_name(ui.resolved_theme_mode());
        app.light_theme =
            ThemeKind::from_name(ui.resolved_light_theme()).unwrap_or(ThemeKind::Paper);
        app.dark_theme = ThemeKind::from_name(ui.resolved_dark_theme()).unwrap_or(ThemeKind::Ink);
        app.ui_style = theme::UiStyle::from_name(ui.ui_style_name()).unwrap_or_default();
        theme::set_current_ui_style(app.ui_style);
        app.ui_style_onboarding_open = !ui.has_chosen_ui_style() && open.is_none();
        app.live_preview = ui.live_preview;
        app.typewriter_mode = ui.typewriter_mode;
        app.daily_word_goal = ui.daily_word_goal;
        app.left_sidebar_open = ui.left_sidebar;
        app.right_sidebar_open = ui.right_sidebar;
        if let Some(notice) = app.configs.startup_notice.clone() {
            app.toast(
                ui::ext::ToastKind::Error,
                format!("{notice}；程序使用默认值运行"),
            );
        }
        app.restore_tabs();
        if open == Some("daily") {
            app.open_today();
        }
        // Notes given on the command line open as tabs; the last one ends up focused.
        for rel in launch_notes {
            if let Some(idx) = app.note_index(rel) {
                app.open_note_by_index(idx);
            }
        }
        app.expanded_folders = app
            .vault
            .active_note()
            .map(|n| ui::sidebar::default_expanded(&n.path))
            .unwrap_or_default();
        app.view_mode = ViewMode::from_live_preview(app.live_preview);
        app.live_seen = app.live_preview;
        match open {
            Some("palette") => {
                app.show_palette = true;
                app.is_command_mode = true;
            }
            Some("switcher") => {
                app.show_palette = true;
                app.is_command_mode = false;
            }
            Some("settings") => app.settings.open = true,
            Some("library") => {
                app.settings.open = true;
                app.settings.category = ui::settings::CAT_LIBRARY;
            }
            Some("calendar") => {
                app.left_sidebar_open = true;
                app.sidebar_tab = ui::sidebar::SidebarTab::Journal;
                app.calendar.collapsed = false;
            }
            Some("graph") => app.viewport_mode = ViewportMode::GraphView,
            Some("editor") => app.view_mode = ViewMode::Source,
            Some("widgets") => app.open_widgets_demo = true,
            _ => {}
        }
        app.overlay_open = app.show_palette
            || app.settings.open
            || app.ui_style_onboarding_open
            || ui::ext::overlay_open(&app);
        app.last_active_path = app.active_path().map(str::to_string);
        if let Some(path) = app.last_active_path.clone() {
            app.ensure_editor(&path, cx);
        }
        ui::files_ui::start_recovery(&mut app, cx);
        ui::ext::init(&mut app, cx);
        ui::search_ui::ensure_sidebar_ready(&mut app, cx);
        app
    }

    /// Window focus at start-up: the active editor in Source mode when no overlay is open.
    pub fn initial_focus(&self, cx: &App) -> FocusHandle {
        self.focus_target(cx)
    }

    /// Restores the tabs and split saved by the last run.
    fn restore_tabs(&mut self) {
        ui::split::restore(self);
    }

    /// Path of the active note.
    pub fn active_path(&self) -> Option<&str> {
        self.vault.active_note().map(|n| n.path.as_str())
    }

    fn note_index(&self, path: &str) -> Option<usize> {
        self.vault.notes.iter().position(|n| n.path == path)
    }

    /// The editor of the note at `path`, if one exists.
    pub fn editor_for(&self, path: &str) -> Option<Entity<TextEditor>> {
        self.editors.get(path).map(|e| e.editor.clone())
    }

    /// Whether the note at `path` has unsaved editor changes.
    pub fn is_dirty(&self, path: &str, cx: &App) -> bool {
        self.editors
            .get(path)
            .is_some_and(|e| e.restored || e.editor.read(cx).is_dirty())
    }

    /// Save state of the active note, for the status bar.
    pub fn active_save_status(&self, cx: &App) -> SaveStatus {
        let dirty = self.active_path().is_some_and(|p| self.is_dirty(p, cx));
        save_status(dirty, self.is_saving(), self.save_failed())
    }

    fn is_saving(&self) -> bool {
        self.saving_until
            .is_some_and(|until| Instant::now() < until)
    }

    fn save_failed(&self) -> bool {
        self.save_error_until
            .is_some_and(|until| Instant::now() < until)
    }

    /// Creates the editor for the note at `path` from its current text, once.
    fn ensure_editor(&mut self, path: &str, cx: &mut Context<Self>) {
        if self.editors.contains_key(path) {
            return;
        }
        let Some(note) = self.vault.notes.iter().find(|n| n.path == path) else {
            return;
        };
        let text = note.content().to_string();
        let theme = self.theme;
        let editor = cx.new(|cx| TextEditor::new(&text, theme, cx));
        let live = self.ext.attach.live.clone();
        let vault_path = path.to_string();
        let typewriter = self.typewriter_mode;
        let seen_state_id = editor.update(cx, |ed, cx| {
            ed.set_vault(live, &vault_path, cx);
            ed.set_typewriter_mode(typewriter, cx);
            ed.state_id()
        });
        let key = path.to_string();
        let observe = cx.observe(&editor, move |this, _, cx| this.on_editor_changed(&key, cx));
        let links = cx.subscribe(&editor, |this, _, ev: &OpenLink, cx| match ev {
            OpenLink::Wiki(raw) => ui::attach_ui::navigate_link(this, raw, cx),
            OpenLink::Markdown(dest) => ui::attach_ui::navigate_md_link(this, dest, cx),
            OpenLink::EncBlock(range) => ui::security_ui::enc::open_block(this, range.clone(), cx),
        });
        let mut entry = NoteEditor::new(editor, seen_state_id, observe, links);
        // Recovered text: the note already holds it, and it stays unsaved until the user saves.
        if let Some(pending) = self.pending_restore.remove(path) {
            entry.restored = true;
            entry.base_mtime_ms = pending.base_mtime_ms;
        }
        self.editors.insert(path.to_string(), entry);
    }

    /// Runs when an editor notifies: copies its text into the note only when `state_id` changed,
    /// schedules autosave and graph rebuild, and follows the caret and dirty flag.
    fn on_editor_changed(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_for(path) else {
            return;
        };
        let (state_id, dirty, cursor) = {
            let ed = editor.read(cx);
            (ed.state_id(), ed.is_dirty(), ed.cursor_row_col())
        };
        let mut changed = false;
        let mut edited = false;
        let text_changed = self
            .editors
            .get(path)
            .is_some_and(|e| e.seen_state_id != state_id);
        let mut links_changed = false;
        if text_changed {
            let text_arc = editor.read(cx).text_arc();
            if let Some(entry) = self.editors.get_mut(path) {
                entry.seen_state_id = state_id;
            }
            if let Some(note) = self
                .note_index(path)
                .and_then(|idx| self.vault.notes.get_mut(idx))
                && !std::sync::Arc::ptr_eq(&note.content_arc(), &text_arc)
                && note.content() != &*text_arc
            {
                let (tags_changed, links, aliases_changed) = note.set_content_arc(text_arc);
                links_changed = links;
                self.vault
                    .bump_note_edit(tags_changed, links_changed, aliases_changed);
                edited = true;
            }
        }
        let mut turned_dirty = false;
        let mut turned_clean = false;
        if let Some(entry) = self.editors.get_mut(path) {
            let dirty = dirty || entry.restored;
            if entry.dirty_seen != dirty {
                entry.dirty_seen = dirty;
                changed = true;
                turned_dirty = dirty;
                turned_clean = !dirty;
            }
        }
        if turned_dirty {
            self.begin_unsaved_edit(path);
        }
        if turned_clean {
            self.journals.remove(path);
        }
        if edited {
            changed = true;
            if self.active_path() != Some(path) {
                self.ext.files.non_active_rev = self.ext.files.non_active_rev.wrapping_add(1);
            }
            if links_changed {
                self.schedule_graph_rebuild(cx);
            }
            self.schedule_autosave(path, cx);
            self.schedule_journal(path, cx);
            ui::files_ui::autoname::on_edit(self, path, cx);
            ui::ext::on_event(self, &ui::ext::ExtEvent::NoteChanged(path.to_string()), cx);
        }
        if self.active_path() == Some(path) && cursor != (self.cursor_row, self.cursor_col) {
            self.cursor_row = cursor.0;
            self.cursor_col = cursor.1;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// Marks the start of an unsaved edit: the disk modification time at that point is kept, unless
    /// a recovered edit already recorded one.
    fn begin_unsaved_edit(&mut self, path: &str) {
        let (_, mtime) = journal::disk_state(&self.vault.root_dir, path);
        if let Some(entry) = self.editors.get_mut(path)
            && entry.base_mtime_ms.is_none()
        {
            entry.base_mtime_ms = mtime;
        }
    }

    /// Queues a recovery copy of the unsaved text: at most one per `JOURNAL_DELAY`, so typing
    /// without pauses still gets copies.
    fn schedule_journal(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(entry) = self.editors.get_mut(path) else {
            return;
        };
        if entry.journal_pending {
            return;
        }
        entry.journal_pending = true;
        let key = path.to_string();
        entry.journal_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(JOURNAL_DELAY).await;
            let _ = this.update(cx, |app, cx| app.journal_tick(&key, cx));
        }));
    }

    /// Writes the recovery copy of a note that is still dirty (off the UI thread, see `journals`).
    fn journal_tick(&mut self, path: &str, cx: &App) {
        match self.editors.get_mut(path) {
            Some(entry) => entry.journal_pending = false,
            None => return,
        }
        if !self.is_dirty(path, cx) {
            return;
        }
        let Some(editor) = self.editor_for(path) else {
            return;
        };
        let text = editor.read(cx).text();
        let base_mtime_ms = self.editors.get(path).and_then(|e| e.base_mtime_ms);
        self.journals.write(jiyue_core::recovery::Journal {
            path: path.to_string(),
            base_mtime_ms,
            saved_at_ms: journal::now_ms(),
            text,
        });
        if journal::test_panic_requested() {
            panic!("JIYUE_TEST_PANIC: forced panic for the crash test");
        }
    }

    /// Retries a failed save after `SAVE_RETRY`, while the note is still dirty and no newer change
    /// has replaced the timer.
    fn schedule_retry(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(entry) = self.editors.get_mut(path) else {
            return;
        };
        let token = entry.autosave_debounce.restart();
        let key = path.to_string();
        entry.autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_RETRY).await;
            let _ = this.update(cx, |app, cx| app.retry_due(&key, token, cx));
        }));
    }

    fn retry_due(&mut self, path: &str, token: u64, cx: &mut Context<Self>) {
        let current = self
            .editors
            .get(path)
            .is_some_and(|e| e.autosave_debounce.is_current(token));
        if current && self.is_dirty(path, cx) && self.save_path(path, cx) {
            let open = self.open_paths().iter().any(|p| p == path);
            let active = self.active_path() == Some(path);
            if !open && !active {
                self.editors.remove(path);
            }
        }
        cx.notify();
    }

    /// Rebuilds the graph and backlinks data after a pause in typing (one pending rebuild).
    fn schedule_graph_rebuild(&mut self, cx: &mut Context<Self>) {
        let token = self.graph_debounce.restart();
        self.graph_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GRAPH_DEBOUNCE).await;
            let _ = this.update(cx, |app, cx| {
                if app.graph_debounce.is_current(token) {
                    // Built on a background thread from cached wikilinks without cloning bodies;
                    // the result is applied only if no newer change was scheduled meanwhile.
                    let sources = app.vault.graph_link_sources();
                    let built = cx
                        .background_executor()
                        .spawn(async move { jiyue_core::vault::build_graph_from_links(&sources) });
                    cx.spawn(async move |this, cx| {
                        let graph = built.await;
                        let _ = this.update(cx, |app, cx| {
                            if app.graph_debounce.is_current(token) {
                                app.vault.graph = graph;
                            }
                            cx.notify();
                        });
                    })
                    .detach();
                }
                cx.notify();
            });
        }));
    }

    /// Starts the autosave timer for `path`. Replacing the stored task cancels the old timer.
    pub(crate) fn schedule_autosave(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(entry) = self.editors.get_mut(path) else {
            return;
        };
        let token = entry.autosave_debounce.restart();
        let key = path.to_string();
        entry.autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AUTOSAVE_DELAY).await;
            let _ = this.update(cx, |app, cx| app.autosave_due(&key, token, cx));
        }));
    }

    fn autosave_due(&mut self, path: &str, token: u64, cx: &mut Context<Self>) {
        let current = self
            .editors
            .get(path)
            .is_some_and(|e| e.autosave_debounce.is_current(token));
        // Recovered text and notes with an unresolved disk/sync conflict stay off the disk until
        // the user explicitly saves or resolves the conflict bar.
        let held = self.editors.get(path).is_some_and(|e| e.restored);
        let conflicted = ui::files_ui::has_conflict(self, path);
        if current && !held && !conflicted && self.is_dirty(path, cx) {
            self.save_path(path, cx);
        }
        cx.notify();
    }

    /// Writes the editor text of the note at `path` to its file and marks it saved.
    /// Returns false when the write failed (the status bar then shows `保存失败`).
    /// The caller repaints.
    pub(crate) fn save_path(&mut self, path: &str, cx: &mut Context<Self>) -> bool {
        let Some(idx) = self.note_index(path) else {
            return true;
        };
        let Some(editor) = self.editor_for(path) else {
            return true;
        };
        if let Some(note) = self.vault.notes.get(idx)
            && note.non_utf8
        {
            self.toast(
                ui::ext::ToastKind::Warn,
                crate::t!("note-readonly-non-utf8-toast", path = path),
            );
            return false;
        }
        let text_arc = editor.read(cx).text_arc();
        if let Some(note) = self.vault.notes.get_mut(idx)
            && !std::sync::Arc::ptr_eq(&note.content_arc(), &text_arc)
            && note.content() != &*text_arc
        {
            let (tags_changed, links_changed, aliases_changed) = note.set_content_arc(text_arc);
            self.vault
                .bump_note_edit(tags_changed, links_changed, aliases_changed);
            if self.active_path() != Some(path) {
                self.ext.files.non_active_rev = self.ext.files.non_active_rev.wrapping_add(1);
            }
        }
        match self.vault.save_note_to_disk(idx) {
            Ok(()) => {
                if let Some(note) = self.vault.notes.get_mut(idx) {
                    note.disk_stamp = std::fs::metadata(self.vault.root_dir.join(path))
                        .ok()
                        .and_then(|m| jiyue_core::buffer::file_disk_stamp(&m));
                }
                editor.update(cx, |ed, _| ed.mark_saved());
                if let Some(entry) = self.editors.get_mut(path) {
                    entry.dirty_seen = false;
                    entry.restored = false;
                    entry.base_mtime_ms = None;
                    entry.save_failing = false;
                }
                self.journals.remove(path);
                ui::files_ui::clear_conflict(self, path);
                self.session_saved.insert(path.to_string());
                self.save_error_until = None;
                self.saving_until = Some(Instant::now() + SAVING_FLASH);
                Self::notify_after(cx, SAVING_FLASH);
                ui::ext::on_event(self, &ui::ext::ExtEvent::NoteSaved(path.to_string()), cx);
                true
            }
            Err(err) => {
                // One toast per failure streak; the retry timer keeps trying.
                let first = match self.editors.get_mut(path) {
                    Some(entry) => {
                        let first = !entry.save_failing;
                        entry.save_failing = true;
                        first
                    }
                    None => true,
                };
                if first {
                    self.toast(
                        ui::ext::ToastKind::Error,
                        format!("保存失败，内容已保留在恢复文件中：{path}（{err}）"),
                    );
                }
                self.save_error_until = Some(Instant::now() + SAVE_ERROR_SHOW);
                Self::notify_after(cx, SAVE_ERROR_SHOW);
                self.schedule_retry(path, cx);
                false
            }
        }
    }

    /// Saves the active note (Ctrl+S).
    fn save_active(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.active_path().map(str::to_string) {
            self.save_path(&path, cx);
        }
    }

    /// Saves every note with unsaved changes (window close, best effort).
    /// Returns the paths whose save failed (their text stays in the recovery copy).
    pub fn save_all_dirty(&mut self, cx: &mut Context<Self>) -> Vec<String> {
        let dirty: Vec<String> = {
            let app_cx: &App = cx;
            self.editors
                .keys()
                .filter(|p| self.is_dirty(p, app_cx))
                .cloned()
                .collect()
        };
        let mut failed = Vec::new();
        for path in dirty {
            if !self.save_path(&path, cx) {
                failed.push(path);
            }
        }
        failed
    }

    /// Everything that must reach disk before the window goes. Dirty notes are saved; the notes whose
    /// save failed are returned, and their recovery copies are written now, on this thread. The
    /// copies queued so far are flushed, and the notes saved in this run get a version of their text
    /// at once, whatever the history's 2-minute interval says.
    pub fn prepare_exit(&mut self, cx: &mut Context<Self>) -> Vec<String> {
        let failed = self.save_all_dirty(cx);
        let root = self.vault.root_dir.clone();
        for path in &failed {
            let text = self.editor_for(path).map(|e| e.read(cx).text());
            let base_mtime_ms = self.editors.get(path).and_then(|e| e.base_mtime_ms);
            if let Some(text) = text {
                journal::write_now(
                    &root,
                    &jiyue_core::recovery::Journal {
                        path: path.clone(),
                        base_mtime_ms,
                        saved_at_ms: journal::now_ms(),
                        text,
                    },
                );
            }
        }
        self.journals.flush(Duration::from_secs(2));
        if let Some(store) = ui::history_ui::store_of(self) {
            for path in self.session_saved.iter() {
                if let Some(note) = self.vault.notes.iter().find(|n| n.path == *path) {
                    let _ = ui::history_ui::keep_now(&store, path, note.content());
                }
            }
            if let Ok(mut history) = store.lock() {
                let _ = history.flush();
            }
        }
        failed
    }

    /// Repaints once `delay` has passed (clears the transient status texts).
    fn notify_after(cx: &mut Context<Self>, delay: Duration) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// Paths whose notes are open (the focused pane's tabs, plus the other pane's when split).
    fn open_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .vault
            .open_tabs
            .iter()
            .filter_map(|&i| self.vault.notes.get(i))
            .map(|n| n.path.clone())
            .collect();
        if let Some(split) = self.layout.split.as_ref() {
            paths.extend(split.other.tabs.iter().cloned());
        }
        paths
    }

    /// Keeps editors in step with the vault. Runs at the start of every render, where the
    /// window is available for focus.
    ///  - Ctrl+S / the save command writes the active note.
    ///  - Editors of deleted notes are dropped; editors of closed notes are saved, then dropped.
    ///  - When the active note changes, the one left is saved and the new one is focused.
    ///  - The active note always has an editor, and its theme and caret are current.
    fn sync_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.save_requested) {
            self.save_active(cx);
        }
        // The other pane's notes are kept in step first, so the open-note list below is current.
        ui::split::sync(self);
        // Theme, sidebars and live preview are saved as soon as they change (deferred while the
        // theme quick-switch popover is open so live theme previewing never blocks on disk I/O).
        if !ui::sidebar::is_theme_menu_open(self) {
            config_store::sync_ui(self);
        }
        // The window title shows the vault's name (see `config_store::sync_window_title`).
        config_store::sync_window_title(self, window);

        // The 外观/编辑器 setting picks the default mode when it changes.
        if let Some(mode) = mode_after_setting(self.live_seen, self.live_preview) {
            self.view_mode = mode;
            self.want_focus = true;
        }
        self.live_seen = self.live_preview;

        let notes = &self.vault.notes;
        retain_paths(&mut self.editors, |p| notes.iter().any(|n| n.path == p));

        let open = self.open_paths();
        let active = self.active_path().map(str::to_string);
        let closed: Vec<String> = self
            .editors
            .keys()
            .filter(|p| !open.contains(*p) && active.as_deref() != Some(p.as_str()))
            .cloned()
            .collect();
        for path in closed {
            // A failed save keeps the editor, so the text is not lost. Its retry timer saves it
            // later; this loop does not retry on every frame.
            if !self.is_dirty(&path, cx)
                || (!self.editors.get(&path).is_some_and(|e| e.save_failing)
                    && self.save_path(&path, cx))
            {
                self.editors.remove(&path);
            }
        }

        if std::mem::take(&mut self.pending_new_note) {
            self.view_mode = ViewMode::Source;
            self.want_focus = true;
            self.caret_to_end = true;
        }

        if active != self.last_active_path {
            if let Some(prev) = self.last_active_path.clone()
                && self.is_dirty(&prev, cx)
            {
                self.save_path(&prev, cx);
            }
            if self.last_active_path.is_some() {
                self.ext.files.non_active_rev = self.ext.files.non_active_rev.wrapping_add(1);
            }
            self.last_active_path = active.clone();
            self.want_focus = true;
            if let Some(path) = active.clone() {
                ui::ext::on_event(self, &ui::ext::ExtEvent::NoteOpened(path), cx);
            }
        }

        if let Some(path) = active.clone() {
            self.ensure_editor(&path, cx);
        }
        // The other pane's note has an editor of its own when it differs from the focused note.
        let other_active = self
            .layout
            .split
            .as_ref()
            .and_then(|s| s.other.active.clone());
        if let Some(path) = other_active {
            self.ensure_editor(&path, cx);
        }
        ui::text_input::context::sync(&self.ext.attach.live, self);
        let theme = self.theme;
        if let Some(editor) = active.as_deref().and_then(|p| self.editor_for(p)) {
            editor.update(cx, |ed, cx| ed.set_theme(theme, cx));
            let (row, col) = editor.read(cx).cursor_row_col();
            self.cursor_row = row;
            self.cursor_col = col;
        }

        ui::palette::sync_open(self, cx);
        let overlay = self.show_palette
            || self.settings.open
            || self.ui_style_onboarding_open
            || ui::ext::overlay_open(self);
        if overlay != self.overlay_open {
            self.overlay_open = overlay;
            self.want_focus = true;
        }
        if std::mem::take(&mut self.want_focus) {
            let handle = self.focus_target(cx);
            window.focus(&handle, cx);
        }
        ui::ai_ui::focus_on_open(self, window, cx);
        ui::template_ui::focus_on_open(self, window, cx);
        ui::clipper_ui::focus_on_open(self, window, cx);

        // After a click on the rendered text the caret goes to the end. The editor is shown in
        // this frame, so the move runs in the next one, where its focus is in the rendered tree.
        // A click on a rendered block or an outline entry sets `caret_at`; a click on empty space
        // sets `caret_to_end`. `caret_at` wins.
        let caret_at = self.caret_at.take();
        let caret_end = std::mem::take(&mut self.caret_to_end);
        let focus_editor = self.view_mode != ViewMode::Read;
        if (caret_at.is_some() || (caret_end && self.view_mode.is_source()))
            && let Some(editor) = active.as_deref().and_then(|p| self.editor_for(p))
        {
            window.refresh();
            window.on_next_frame(move |window, cx| {
                if focus_editor {
                    editor.update(cx, |ed, cx| ed.focus(window, cx));
                }
                match caret_at {
                    Some((row, col)) => {
                        editor.update(cx, |ed, cx| ed.set_caret_to_row_col(row, col, cx));
                    }
                    None => {
                        window.dispatch_action(Box::new(MoveDocEnd), cx);
                    }
                }
            });
        }
    }

    /// The handle that should hold keyboard focus right now.
    fn focus_target(&self, cx: &App) -> FocusHandle {
        if self.show_palette
            && let Some(input) = &self.palette.input
        {
            return input.read(cx).focus_handle(cx);
        }
        if let Some(handle) = ui::files_ui::inline_focus_handle(self, cx) {
            return handle;
        }
        let overlay = self.show_palette
            || self.settings.open
            || self.ui_style_onboarding_open
            || ui::ext::overlay_open(self);
        if !overlay
            && self.view_mode.is_source()
            && let Some(editor) = self.active_path().and_then(|p| self.editor_for(p))
        {
            return editor.read(cx).focus_handle(cx);
        }
        self.focus.clone()
    }

    /// Switches the view mode from the pill. Keyboard focus follows the mode.
    pub fn set_view_mode(&mut self, mode: ViewMode) {
        if mode != self.view_mode {
            self.view_mode = mode;
            self.want_focus = true;
        }
    }

    /// A click on empty space of the rendered note at `path`: Live becomes Source with the caret
    /// at the end. Ignored when that note is not the active one, and when a block already placed
    /// the caret for this click (see `click_rendered_line`).
    pub fn click_rendered_text(&mut self, path: &str) {
        if self.active_path() != Some(path) || self.caret_at.is_some() {
            return;
        }
        let next = self.view_mode.on_click();
        if next != self.view_mode {
            self.view_mode = next;
            self.caret_to_end = true;
            self.want_focus = true;
        }
    }

    /// A click on a rendered block of the note at `path`, which is at source `row` and `col`
    /// (zero based). Live becomes Source with the caret there. Ignored for other notes.
    pub fn click_rendered_line(&mut self, path: &str, row: usize, col: usize) {
        if self.active_path() != Some(path) {
            return;
        }
        let next = self.view_mode.on_click();
        if next != self.view_mode {
            self.view_mode = next;
            self.caret_at = Some((row, col));
            self.want_focus = true;
        }
    }

    /// Opens the active note in Source with the caret at `row` and `col` (zero based), for example
    /// from an outline entry.
    pub fn request_source_caret(&mut self, row: usize, col: usize) {
        self.set_view_mode(ViewMode::Source);
        self.request_caret(row, col);
    }

    /// Moves the caret of the active note to `row` and `col` (zero based) while preserving the
    /// current view mode.
    pub fn request_caret(&mut self, row: usize, col: usize) {
        self.caret_at = Some((row, col));
        self.want_focus = true;
        self.cursor_row = row + 1;
        self.cursor_col = col + 1;
    }

    /// Opens the note a wikilink points at. `raw` is the link body (`Title`, `Title|alias`,
    /// `Title#Heading`, `dir/note`) or a bare title. Matches relative paths, frontmatter aliases,
    /// and folder/index notes before creating a missing note at `raw`.
    pub fn open_wikilink(&mut self, raw: &str) {
        let target = ui::inline::wikilink_target(raw).trim();
        if target.is_empty() {
            return;
        }
        let from_path = self.active_path().unwrap_or("").to_string();
        let refs = ui::files_ui::cached_note_refs(self);
        if let Some(idx) = jiyue_core::links::resolve_link(&refs, target, &from_path) {
            self.open_note_by_index(idx);
            return;
        }
        match ui::attach_ui::resolve_folder_or_index(
            &self.vault.notes,
            &self.vault.folders,
            target,
            &from_path,
        ) {
            ui::attach_ui::FolderResolution::EntryNote(idx) => {
                self.open_note_by_index(idx);
            }
            ui::attach_ui::FolderResolution::FolderOnly(folder_key) => {
                self.viewport_mode = ViewportMode::Editor;
                self.sidebar_tab = ui::sidebar::SidebarTab::Files;
                self.left_sidebar_open = true;
                config_store::sync_ui(self);
                ui::files_ui::expand_folder(self, &folder_key);
                ui::files_ui::reveal_path(self, &folder_key);
            }
            ui::attach_ui::FolderResolution::None => {
                if let Ok(idx) = self.vault.create_link_note_at(target) {
                    self.open_note_by_index(idx);
                    self.pending_new_note = true;
                }
            }
        }
    }

    /// Flips the task on source line `line_no` (1-based) of the note at `path`, from the rendered
    /// preview. The editor is created if needed and the caret and selection are kept. The toggle is
    /// one undo step, the note becomes dirty and autosave writes it.
    pub fn toggle_task_line(&mut self, path: &str, line_no: usize, cx: &mut Context<Self>) {
        self.ensure_editor(path, cx);
        let Some(editor) = self.editor_for(path) else {
            return;
        };
        editor.update(cx, |ed, cx| {
            let (anchor, head) = ed.selection_offsets();
            let offset = ed.line_start(line_no.saturating_sub(1));
            if ed.toggle_task_at(offset, cx) {
                ed.restore_selection(anchor, head, cx);
            }
        });
    }

    /// Open note by title
    pub fn open_note_by_title(&mut self, title: &str) {
        let _ = self.vault.open_note_by_title(title);
        self.show_palette = false;
        self.viewport_mode = ViewportMode::Editor;
    }

    /// Open note by index
    pub fn open_note_by_index(&mut self, idx: usize) {
        if idx < self.vault.notes.len() {
            self.vault.active_note_index = idx;
            if !self.vault.open_tabs.contains(&idx) {
                self.vault.open_tabs.push(idx);
            }
            if let Some(tab_idx) = self.vault.open_tabs.iter().position(|&i| i == idx) {
                self.vault.active_tab_index = tab_idx;
            }
        }
        self.show_palette = false;
        self.viewport_mode = ViewportMode::Editor;
    }

    /// Close tab. The note stays active when it is still open; its editor is saved and
    /// dropped by the next sync.
    pub fn close_tab(&mut self, tab_idx: usize) {
        // In a split view the focused pane's last tab closes the pane (see `ui::split`).
        ui::split::close_tab(self, tab_idx);
    }

    /// Creates an untitled note and opens it in Source mode. The name is the first free `未命名 N`
    /// (an existing note of that name is never overwritten).
    pub fn new_note(&mut self) {
        let mut count = self.vault.notes.len() + 1;
        while self
            .vault
            .notes
            .iter()
            .any(|n| n.path == format!("未命名 {count}.md"))
        {
            count += 1;
        }
        let title = format!("未命名 {}", count);
        self.vault.create_new_note(&title);
        ui::files_ui::autoname::track_new(self, &format!("{title}.md"));
        self.viewport_mode = ViewportMode::Editor;
        self.pending_new_note = true;
    }

    /// Opens today's daily note, creating it from the template if needed.
    pub fn open_today(&mut self) {
        if let Ok(idx) = self.vault.open_or_create_daily(daily::Date::today()) {
            self.open_note_by_index(idx);
        }
    }

    /// Resolves and applies the active theme based on `theme_mode`, `light_theme`, `dark_theme`,
    /// and `system_is_dark`.
    pub fn apply_resolved_theme(&mut self) {
        let target = match self.theme_mode {
            theme::AppearanceMode::System => {
                if self.system_is_dark {
                    self.dark_theme
                } else {
                    self.light_theme
                }
            }
            theme::AppearanceMode::Light => self.light_theme,
            theme::AppearanceMode::Dark => self.dark_theme,
        };
        if self.theme.kind != target {
            self.theme = ActiveTheme::from_kind(target);
            theme::set_current_theme(target);
        }
    }

    /// Cycles through all 5 built-in themes (Ctrl+T), updating the matching light/dark preference.
    pub fn cycle_theme(&mut self) {
        let next = self.theme.kind.next();
        self.run_command(AppCommand::SetTheme(next));
    }

    /// Toggle heading collapse
    pub fn toggle_heading_collapse(&mut self, line_no: usize) {
        if let Some(pos) = self.collapsed_headings.iter().position(|&l| l == line_no) {
            self.collapsed_headings.remove(pos);
        } else {
            self.collapsed_headings.push(line_no);
        }
    }

    /// Keyboard shortcuts on the root element.
    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if ui::security_ui::lock::is_locked(self) {
            ui::security_ui::lock::handle_key(self, ev, cx);
            return;
        }
        let key = ev.keystroke.key.as_str();
        if ui::ext::handle_key(self, ev, window, cx)
            || ui::settings::handle_key(self, ev)
            || ui::palette::handle_key(self, ev)
        {
            return;
        }
        // Customisable shortcuts (ui/keymap.rs): the Global commands of the registry.
        if let Some(id) = ui::keymap::lookup_key(&ev.keystroke, ui::keymap::When::Global) {
            self.run_registry_command(id);
            return;
        }
        if key == "escape" {
            if self.ui_style_onboarding_open {
                self.run_command(AppCommand::ConfirmStyleOnboarding);
                return;
            }
            let overlay = self.show_palette
                || self.settings.open
                || self.ui_style_onboarding_open
                || ui::ext::overlay_open(self);
            self.show_palette = false;
            if !overlay && self.view_mode.is_source() {
                self.view_mode = self.view_mode.on_escape();
                self.want_focus = true;
            }
        }
    }

    /// Runs a registry command that is not an `AppCommand` (tabs and panes, see `ui/keymap.rs`).
    /// Commands that are `AppCommand`s go through `run_command`.
    fn run_registry_command(&mut self, id: &str) {
        if let Some(cmd) = ui::keymap::action_for(id) {
            self.run_command(cmd);
            return;
        }
        match id {
            "view.tab_prev" => ui::tabbar::tab_key(self, false, false),
            "view.tab_next" => ui::tabbar::tab_key(self, true, false),
            "pane.tab_move_prev" => ui::tabbar::tab_key(self, false, true),
            "pane.tab_move_next" => ui::tabbar::tab_key(self, true, true),
            "pane.focus_prev" => ui::split::step_focus(self, false),
            "pane.focus_next" => ui::split::step_focus(self, true),
            _ => {}
        }
    }
}

/// Everything the UI can ask the app to do. UI modules call `app.run_command(..)`.
#[derive(Clone)]
pub enum AppCommand {
    NewNote,
    SaveNote,
    CycleTheme,
    SetTheme(ThemeKind),
    SetAppearanceMode(theme::AppearanceMode),
    SetLightTheme(ThemeKind),
    SetDarkTheme(ThemeKind),
    OpenGraph,
    OpenStats,
    OpenPropsTable,
    OpenWebClipper,
    OpenRandomNote,
    ToggleTypewriterMode,
    SetDailyWordGoal(u32),
    /// Splits when there is no split, closes the split otherwise.
    ToggleSplit,
    /// 向右拆分: a second pane (side by side) with the same tabs, focused.
    SplitRight,
    /// 向下拆分: a second pane (stacked) with the same tabs, focused.
    SplitDown,
    /// 关闭分屏: the focused pane stays, the other closes.
    CloseSplit,
    OpenQuickSwitcher,
    OpenCommandPalette,
    ClosePalette,
    OpenSettings,
    CloseSettings,
    OpenToday,
    OpenDaily(daily::Date),
    DailyPrev,
    DailyNext,
    ToggleSidebar,
    ToggleRightPanel,
    CycleViewMode,
    ToggleReadMode,
    ToggleZenMode,
    SetUiStyle(theme::UiStyle),
    CycleUiStyle,
    OpenStyleOnboarding,
    ConfirmStyleOnboarding,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    OpenNote(usize),
    /// 后退 / 前进: back and forward in the note history (`nav_history`).
    NavBack,
    NavForward,
    /// A command of a feature module (`ui/ext.rs`).
    Ext(ui::ext::ExtCommand),
}

impl RustdianApp {
    /// Executes a command. Callers are responsible for `cx.notify()`.
    ///
    /// `run_command` takes no `Context`, so `AppCommand::Ext` is only queued in `pending_ext`;
    /// `render` runs the queue with a `Context` before it draws. Listeners that hold a `cx`
    /// should call `dispatch_ext` instead, which runs the command at once.
    pub fn run_command(&mut self, cmd: AppCommand) {
        match cmd {
            AppCommand::Ext(c) => self.pending_ext.push(c),
            AppCommand::NewNote => self.new_note(),
            AppCommand::SaveNote => self.save_requested = true,
            AppCommand::CycleTheme => self.cycle_theme(),
            AppCommand::SetTheme(kind) => {
                if kind.is_dark() {
                    self.dark_theme = kind;
                    self.theme_mode = theme::AppearanceMode::Dark;
                } else {
                    self.light_theme = kind;
                    self.theme_mode = theme::AppearanceMode::Light;
                }
                self.apply_resolved_theme();
            }
            AppCommand::SetAppearanceMode(mode) => {
                self.theme_mode = mode;
                self.apply_resolved_theme();
            }
            AppCommand::SetLightTheme(kind) => {
                if !kind.is_dark() {
                    self.light_theme = kind;
                    self.apply_resolved_theme();
                }
            }
            AppCommand::SetDarkTheme(kind) => {
                if kind.is_dark() {
                    self.dark_theme = kind;
                    self.apply_resolved_theme();
                }
            }
            AppCommand::OpenGraph => self.viewport_mode = ViewportMode::GraphView,
            AppCommand::OpenStats => self
                .pending_ext
                .push(ui::ext::ExtCommand::Stats(ui::stats_ui::Command::Open)),
            AppCommand::OpenPropsTable => self.pending_ext.push(ui::ext::ExtCommand::PropsTable(
                ui::props_table_ui::Command::Open,
            )),
            AppCommand::OpenWebClipper => self
                .pending_ext
                .push(ui::ext::ExtCommand::Clipper(ui::clipper_ui::Command::Open)),
            AppCommand::OpenRandomNote => self.pending_ext.push(ui::ext::ExtCommand::Stats(
                ui::stats_ui::Command::RandomNote,
            )),
            AppCommand::ToggleTypewriterMode => {
                self.typewriter_mode = !self.typewriter_mode;
                self.sync_typewriter_pending();
            }
            AppCommand::SetDailyWordGoal(goal) => {
                self.daily_word_goal = goal;
            }
            AppCommand::ToggleSplit => ui::split::toggle(self),
            AppCommand::SplitRight => ui::split::split(self, ui::split_model::SplitDir::Right),
            AppCommand::SplitDown => ui::split::split(self, ui::split_model::SplitDir::Down),
            AppCommand::CloseSplit => ui::split::close_split(self),
            AppCommand::OpenQuickSwitcher => {
                self.show_palette = true;
                self.is_command_mode = false;
                self.palette_query.clear();
            }
            AppCommand::OpenCommandPalette => {
                self.show_palette = true;
                self.is_command_mode = true;
                self.palette_query.clear();
            }
            // Focus moves on at the next render: a command that opens a module dialog keeps the
            // overlay flag set, so the flag alone would leave focus on the closed palette input.
            AppCommand::ClosePalette => {
                self.show_palette = false;
                self.want_focus = true;
            }
            AppCommand::OpenSettings => {
                self.show_palette = false;
                self.settings.open = true;
                self.settings
                    .scroll
                    .set_offset(gpui::point(px(0.0), px(0.0)));
            }
            AppCommand::CloseSettings => {
                self.settings.open = false;
                ui::settings::close_submodals(self);
            }
            AppCommand::OpenToday => self.open_today(),
            AppCommand::OpenDaily(date) => {
                if let Ok(idx) = self.vault.open_or_create_daily(date) {
                    self.open_note_by_index(idx);
                }
            }
            AppCommand::DailyPrev => self.open_adjacent_daily(false),
            AppCommand::DailyNext => self.open_adjacent_daily(true),
            AppCommand::NavBack => ui::nav_history::go(self, false),
            AppCommand::NavForward => ui::nav_history::go(self, true),
            AppCommand::ToggleSidebar => self.left_sidebar_open = !self.left_sidebar_open,
            AppCommand::ToggleRightPanel => self.right_sidebar_open = !self.right_sidebar_open,
            AppCommand::CycleViewMode => {
                let next = self.view_mode.cycle();
                self.set_view_mode(next);
            }
            AppCommand::ToggleReadMode => {
                let next = if self.view_mode == ViewMode::Read {
                    ViewMode::from_live_preview(self.live_preview)
                } else {
                    ViewMode::Read
                };
                self.set_view_mode(next);
            }
            AppCommand::ToggleZenMode => {
                if self.zen_mode {
                    self.zen_mode = false;
                    if let Some((left, right)) = self.zen_prev_panels.take() {
                        self.left_sidebar_open = left;
                        self.right_sidebar_open = right;
                    }
                } else {
                    self.zen_prev_panels = Some((self.left_sidebar_open, self.right_sidebar_open));
                    self.zen_mode = true;
                    self.left_sidebar_open = false;
                    self.right_sidebar_open = false;
                }
                self.want_focus = true;
            }
            AppCommand::SetUiStyle(style) => {
                self.ui_style = style;
                theme::set_current_ui_style(style);
            }
            AppCommand::CycleUiStyle => {
                let next = self.ui_style.next();
                self.ui_style = next;
                theme::set_current_ui_style(next);
                self.toast(
                    ui::ext::ToastKind::Info,
                    crate::t!("toast-ui-style-switched", style = next.localized_name()),
                );
            }
            AppCommand::OpenStyleOnboarding => {
                self.show_palette = false;
                self.settings.open = false;
                ui::settings::close_submodals(self);
                self.ui_style_onboarding_open = true;
            }
            AppCommand::ConfirmStyleOnboarding => {
                self.ui_style_onboarding_open = false;
                config_store::sync_ui(self);
                self.want_focus = true;
            }
            AppCommand::ZoomIn => ui::fonts_ui::zoom_editor_size_sync(self, Some(1.0)),
            AppCommand::ZoomOut => ui::fonts_ui::zoom_editor_size_sync(self, Some(-1.0)),
            AppCommand::ZoomReset => ui::fonts_ui::zoom_editor_size_sync(self, None),
            AppCommand::OpenNote(idx) => self.open_note_by_index(idx),
        }
    }

    /// Runs a feature-module command now. Callers are responsible for `cx.notify()`.
    pub fn dispatch_ext(&mut self, cmd: ui::ext::ExtCommand, cx: &mut Context<Self>) {
        ui::ext::run(self, cmd, cx);
    }

    fn sync_typewriter_pending(&mut self) {
        self.want_focus = false;
    }

    fn sync_editors_typewriter(&self, cx: &mut Context<Self>) {
        let on = self.typewriter_mode;
        for entry in self.editors.values() {
            entry.editor.update(cx, |ed, cx| {
                ed.set_typewriter_mode(on, cx);
            });
        }
    }

    /// Previous / next existing daily note relative to the active daily note (or today).
    fn open_adjacent_daily(&mut self, forward: bool) {
        let fmt = self.vault.daily_settings().date_format;
        let base = self
            .vault
            .active_note()
            .and_then(|n| daily::parse_date(&n.title, &fmt))
            .unwrap_or_else(daily::Date::today);
        if let Some(date) = self.vault.daily_adjacent_existing(base, forward)
            && let Ok(idx) = self.vault.open_or_create_daily(date)
        {
            self.open_note_by_index(idx);
        }
    }
}

impl RustdianApp {
    /// Feature-module housekeeping at the start of every render (it has a `Context`): runs the
    /// queued `AppCommand::Ext` commands, sends `Started` once and `ThemeChanged` when the theme
    /// differs from the last report, and drops expired toasts.
    fn drive_ext(&mut self, cx: &mut Context<Self>) {
        self.sync_editors_typewriter(cx);
        for cmd in std::mem::take(&mut self.pending_ext) {
            ui::ext::run(self, cmd, cx);
        }
        ui::nav_history::observe(self);
        if !self.ext_started {
            self.ext_started = true;
            ui::ext::on_event(self, &ui::ext::ExtEvent::Started, cx);
        }
        if self.theme.kind != self.ext_theme_seen {
            self.ext_theme_seen = self.theme.kind;
            ui::ext::on_event(self, &ui::ext::ExtEvent::ThemeChanged, cx);
        }
        self.ext.toasts.purge();
        // Problems found while reading keymap.json (see ui/keymap.rs), reported once.
        for warning in ui::keymap::take_warnings() {
            self.toast(ui::ext::ToastKind::Warn, warning);
        }
    }
}

impl Render for RustdianApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::set_current_theme(self.theme.kind);
        theme::set_current_ui_style(self.ui_style);
        if self.pending_font_save {
            self.pending_font_save = false;
            ui::fonts_ui::schedule_save_public(self, cx);
        }
        self.ensure_settings_watch(cx);
        self.drive_ext(cx);
        self.sync_editors(window, cx);

        let t = self.theme;
        let m = self.ui_style.metrics();
        let this: &RustdianApp = self;
        let welcome = this.is_welcome_view();

        let body_slot: gpui::AnyElement = if self.zen_mode {
            let mut pill_bg = t.raised;
            pill_bg.a = 0.92;
            let cur_mode = this.view_mode;
            let zen_seg = |ic: &'static str, label: String, mode: ViewMode| {
                let on = cur_mode == mode;
                let fg = if on { t.ac } else { t.tx3 };
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .h(px(22.0))
                    .px(px(7.0))
                    .rounded(px(theme::RADIUS_M))
                    .text_size(px(11.5))
                    .font_weight(if on {
                        gpui::FontWeight::MEDIUM
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .text_color(fg)
                    .cursor_pointer()
                    .when(on, |d| d.bg(t.control_bg).shadow(t.shadow_control()))
                    .when(!on, |d| d.hover(|s| s.bg(t.hover).text_color(t.tx2)))
                    .child(ui::icons::icon(ic, 12.5, fg))
                    .child(gpui::SharedString::from(label))
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.set_view_mode(mode);
                            cx.notify();
                        }),
                    )
            };
            let zen_controls = div()
                .absolute()
                .top(px(10.0))
                .right(px(if cfg!(target_os = "macos") {
                    16.0
                } else {
                    152.0
                }))
                .flex()
                .items_center()
                .gap(px(6.0))
                .p(px(3.0))
                .rounded(px(theme::RADIUS_L))
                .bg(pill_bg)
                .border_1()
                .border_color(t.border_default)
                .shadow(t.shadow_popover())
                .child(zen_seg(
                    "code",
                    crate::t!("mode-short-source"),
                    ViewMode::Source,
                ))
                .child(zen_seg("eye", crate::t!("mode-short-live"), ViewMode::Live))
                .child(zen_seg(
                    "book-2",
                    crate::t!("mode-short-read"),
                    ViewMode::Read,
                ))
                .child(div().w(px(1.0)).h(px(14.0)).bg(t.border_subtle))
                .child({
                    let tw_on = this.typewriter_mode;
                    let tw_fg = if tw_on { t.ac } else { t.tx3 };
                    div()
                        .id("zen_typewriter_btn")
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .h(px(22.0))
                        .px(px(7.0))
                        .rounded(px(theme::RADIUS_M))
                        .text_size(px(11.5))
                        .font_weight(if tw_on {
                            gpui::FontWeight::MEDIUM
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(tw_fg)
                        .cursor_pointer()
                        .when(tw_on, |d| d.bg(t.ac_soft))
                        .when(!tw_on, |d| d.hover(|s| s.bg(t.hover).text_color(t.tx2)))
                        .child(ui::icons::icon("arrows-sort", 12.5, tw_fg))
                        .child(gpui::SharedString::from(crate::t!("typewriter-short")))
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.run_command(AppCommand::ToggleTypewriterMode);
                                cx.notify();
                            }),
                        )
                })
                .child(div().w(px(1.0)).h(px(14.0)).bg(t.border_subtle))
                .child(
                    div()
                        .id("zen_exit_btn")
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .h(px(22.0))
                        .px(px(8.0))
                        .rounded(px(theme::RADIUS_M))
                        .cursor_pointer()
                        .text_size(px(11.5))
                        .text_color(t.tx2)
                        .hover(|s| s.bg(t.hover).text_color(t.tx))
                        .child(ui::icons::icon("focus-2", 13.0, t.tx2))
                        .child(gpui::SharedString::from(crate::t!("zen-exit")))
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.run_command(AppCommand::ToggleZenMode);
                                cx.notify();
                            }),
                        ),
                );
            let drag_bar = div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(32.0))
                .window_control_area(gpui::WindowControlArea::Drag)
                .when(!cfg!(windows), |d| {
                    d.on_mouse_down(gpui::MouseButton::Left, ui::tabbar::title_click())
                });
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(t.canvas)
                .p(px(12.0))
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .rounded(px(theme::RADIUS_L))
                        .overflow_hidden()
                        .bg(t.surface)
                        .border_1()
                        .border_color(t.border_subtle)
                        .shadow(t.shadow_card())
                        .child(this.editor_area(cx)),
                )
                .child(drag_bar)
                .child(zen_controls)
                .into_any_element()
        } else {
            let sheet_core = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .bg(t.surface)
                .when(m.floating_sheet, |d| {
                    d.rounded(px(theme::RADIUS_L))
                        .overflow_hidden()
                        .mx(px(6.0))
                        .mb(px(4.0))
                        .border_1()
                        .border_color(t.border_subtle)
                        .shadow(t.shadow_card())
                })
                .when(
                    !welcome && this.viewport_mode == ViewportMode::Editor,
                    |d| d.child(ui::crumb::render_crumb(this, cx)),
                )
                .child(this.editor_area(cx));

            let main_column = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(if m.floating_sheet {
                    t.canvas
                } else {
                    t.surface
                })
                .child(ui::tabbar::render_tabbar(this, window, cx))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .child(sheet_core)
                        .when(
                            this.right_sidebar_open
                                && !welcome
                                && this.viewport_mode == ViewportMode::Editor,
                            |d| d.child(ui::right_panel::render_right_panel(this, cx)),
                        ),
                )
                .child(ui::statusbar::render_statusbar(this, cx));

            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_w_0()
                .h_full()
                .when(!m.hide_activity_bar, |d| {
                    d.child(ui::sidebar::render_activity_bar(this, window, cx))
                })
                .when(self.left_sidebar_open, |d| {
                    d.child(ui::sidebar::render_sidebar(this, window, cx))
                })
                .child(main_column)
                .into_any_element()
        };

        if ui::security_ui::lock::is_locked(self) {
            let lock_focus = ui::security_ui::lock::focus_handle(self);
            return div()
                .relative()
                .size_full()
                .bg(t.canvas)
                .text_color(t.tx)
                .when_some(lock_focus, |d, fh| d.track_focus(&fh))
                .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                    if ui::security_ui::lock::intercept_capture_key(this, ev, cx) {
                        cx.stop_propagation();
                    }
                    cx.notify();
                }))
                .on_mouse_up(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _: &gpui::MouseUpEvent, _window, cx| {
                        ui::security_ui::lock::finish_pattern_drag(this, cx);
                    }),
                )
                .children(ui::security_ui::lock::overlay(this, cx))
                .child(ui::tabbar::render_captions(this, window, cx))
                .into_any_element();
        }

        div()
            .relative()
            .flex()
            .flex_row()
            .size_full()
            .bg(t.canvas)
            .text_color(t.tx)
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                ui::security_ui::lock::touch_activity(this);
                if ui::security_ui::lock::intercept_capture_key(this, ev, cx)
                    || ui::security_ui::settings::handle_key(this, ev, cx)
                    || ui::keymap_ui::capture_key(this, ev, window, cx)
                    || ui::fonts_ui::handle_key(this, ev, cx)
                    || ui::template_ui::handle_settings_picker_key(this, ev, cx)
                    || ui::settings_search::handle_key(this, ev, window, cx)
                {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(|this, _: &gpui::MouseMoveEvent, _window, _cx| {
                ui::security_ui::lock::touch_activity(this);
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.on_key(ev, window, cx);
                cx.notify();
            }))
            // A tab drag that ended without a drop target ends here (drops clear it themselves).
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _: &gpui::MouseUpEvent, _window, cx| {
                    ui::security_ui::settings::finish_pattern_drag(this, cx);
                    if this.layout.tab_drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            // Mouse buttons 4 and 5 go back and forward in the note history (see `nav_history`).
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(|this, _: &gpui::MouseDownEvent, _window, cx| {
                    if ui::security_ui::lock::is_locked(this) {
                        return;
                    }
                    this.run_command(AppCommand::NavBack);
                    cx.notify();
                }),
            )
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Forward),
                cx.listener(|this, _: &gpui::MouseDownEvent, _window, cx| {
                    if ui::security_ui::lock::is_locked(this) {
                        return;
                    }
                    this.run_command(AppCommand::NavForward);
                    cx.notify();
                }),
            )
            .child(body_slot)
            // The caption buttons float over the title bar's right end (see `ui/tabbar.rs`).
            .child(ui::tabbar::render_captions(this, window, cx))
            .when(self.show_palette, |d| {
                d.child(this.render_palette_modal(cx))
            })
            .when(self.settings.open, |d| d.child(this.render_settings(cx)))
            .when(self.ui_style_onboarding_open, |d| {
                d.child(ui::style_onboarding::render_onboarding(this, cx))
            })
            .when(
                self.settings.open && self.keymap_ui.capturing.is_some(),
                |d| d.child(ui::keymap_ui::render_capture_modal(this, cx)),
            )
            .when(
                self.settings.open && self.keymap_ui.confirm_reset_all,
                |d| d.child(ui::keymap_ui::render_confirm(this, cx)),
            )
            // Feature-module overlays and the toast layer come last, so they paint on top.
            .children(ui::ext::overlays(this, cx))
            .into_any_element()
    }
}

impl RustdianApp {
    /// True when the center slot displays the welcome screen (no active note, split, or graph).
    pub fn is_welcome_view(&self) -> bool {
        self.viewport_mode == ViewportMode::Editor
            && self.vault.active_note().is_none()
            && self.layout.split.is_none()
    }

    /// The editor slot: graph view, the note, or the two panes of a split (see `ui/split.rs`).
    fn editor_area(&self, cx: &mut Context<Self>) -> AnyElement {
        ui::split::render_editor_area(self, cx)
    }

    /// Executes a `jiyue://` custom URI action on the active vault.
    pub fn apply_uri(&mut self, uri: launch::JiyueUri, cx: &mut Context<Self>) {
        if ui::security_ui::lock::is_locked(self) {
            return;
        }
        if let Some(target_vault) = uri.vault() {
            let target_norm = target_vault.trim_end_matches(['/', '\\']);
            let cur_norm = self
                .vault
                .root_dir
                .to_string_lossy()
                .trim_end_matches(['/', '\\'])
                .to_string();
            let same = if cfg!(windows) {
                target_norm.eq_ignore_ascii_case(&cur_norm)
            } else {
                target_norm == cur_norm
            };
            if !same && !target_norm.is_empty() {
                self.toast(
                    ui::ext::ToastKind::Warn,
                    format!("URI 指定的笔记库不是当前打开的库：{target_norm}"),
                );
            }
        }
        match uri {
            launch::JiyueUri::Open { file, .. } => {
                if let Some(file) = file {
                    let norm = file.replace('\\', "/");
                    if !self.vault.open_note_by_title(&norm) {
                        self.toast(ui::ext::ToastKind::Warn, format!("未找到笔记：{norm}"));
                    } else {
                        self.show_palette = false;
                        self.viewport_mode = ViewportMode::Editor;
                    }
                }
            }
            launch::JiyueUri::Daily { .. } => {
                self.open_today();
            }
            launch::JiyueUri::New {
                title,
                content,
                append,
                ..
            } => {
                let raw_title = title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
                let body = content.unwrap_or_default();
                if append
                    && let Some(ref t) = raw_title
                    && self.vault.open_note_by_title(t)
                {
                    let idx = self.vault.active_note_index;
                    let rel = self.vault.notes[idx].path.clone();
                    if !body.is_empty() {
                        if let Some(ed) = self.editor_for(&rel) {
                            ed.update(cx, |ed, cx| {
                                let cur = ed.text();
                                let sep = if cur.is_empty() || cur.ends_with('\n') {
                                    ""
                                } else {
                                    "\n"
                                };
                                let next = format!("{cur}{sep}{body}");
                                let len = cur.len();
                                ed.restore_selection(len, len, cx);
                                ed.set_text(&next, cx);
                            });
                        } else {
                            let cur = self.vault.notes[idx].content().to_string();
                            let sep = if cur.is_empty() || cur.ends_with('\n') {
                                ""
                            } else {
                                "\n"
                            };
                            let next = format!("{cur}{sep}{body}");
                            self.vault.notes[idx].set_content(&next);
                            let _ = self.vault.save_note_to_disk(idx);
                            self.vault.bump_revision();
                        }
                    }
                    self.show_palette = false;
                    self.viewport_mode = ViewportMode::Editor;
                    self.caret_to_end = true;
                    cx.notify();
                    return;
                }

                let target_title = raw_title
                    .and_then(|t| jiyue_core::vault::safe_note_title(&t))
                    .unwrap_or_else(|| {
                        let mut count = self.vault.notes.len() + 1;
                        while self
                            .vault
                            .notes
                            .iter()
                            .any(|n| n.path == format!("未命名 {count}.md"))
                        {
                            count += 1;
                        }
                        format!("未命名 {count}")
                    });
                let mut final_title = target_title.clone();
                let mut seq = 2usize;
                while self
                    .vault
                    .notes
                    .iter()
                    .any(|n| n.path.eq_ignore_ascii_case(&format!("{final_title}.md")))
                {
                    final_title = format!("{target_title} {seq}");
                    seq += 1;
                }
                self.vault.create_new_note(&final_title);
                if !body.is_empty() {
                    let idx = self.vault.active_note_index;
                    self.vault.notes[idx].set_content(&body);
                    let _ = self.vault.save_note_to_disk(idx);
                    self.vault.bump_revision();
                }
                self.show_palette = false;
                self.viewport_mode = ViewportMode::Editor;
                self.pending_new_note = true;
            }
            launch::JiyueUri::Search { query, .. } => {
                ui::search_ui::open_query(self, &query, cx);
            }
        }
        cx.notify();
    }

    /// Applies CLI arguments forwarded from a secondary launch via single-instance IPC.
    pub fn apply_external_launch(
        &mut self,
        payload: single_instance::InstancePayload,
        cx: &mut Context<Self>,
    ) {
        if ui::security_ui::lock::is_locked(self) {
            return;
        }
        let plan = launch::resolve_launch(&payload.args, &payload.cwd, &launch::RealFs);
        if let Some(uri) = plan.uri {
            self.apply_uri(uri, cx);
            return;
        }
        if let Some(open) = plan.open.as_deref() {
            match open {
                "daily" => self.open_today(),
                "graph" => self.viewport_mode = ViewportMode::GraphView,
                "settings" => self.run_command(AppCommand::OpenSettings),
                "palette" => self.run_command(AppCommand::OpenCommandPalette),
                "switcher" => self.run_command(AppCommand::OpenQuickSwitcher),
                _ => {}
            }
        }
        if !plan.notes.is_empty() {
            let cur_norm = self
                .vault
                .root_dir
                .to_string_lossy()
                .trim_end_matches(['/', '\\'])
                .to_string();
            let same_vault = plan.vault.as_deref().is_some_and(|v| {
                let vn = v.trim_end_matches(['/', '\\']);
                if cfg!(windows) {
                    vn.eq_ignore_ascii_case(&cur_norm)
                } else {
                    vn == cur_norm
                }
            });
            if same_vault {
                for note in &plan.notes {
                    let _ = self.vault.open_note_by_title(note);
                }
                self.viewport_mode = ViewportMode::Editor;
            } else if let Some(v) = plan.vault {
                self.toast(
                    ui::ext::ToastKind::Info,
                    format!("外部文件位于另一个笔记库：{v}"),
                );
            }
        }
        cx.notify();
    }
}

/// Command line options.
struct Cli {
    theme: ThemeKind,
    explicit_theme: bool,
    /// The vault to open. `None` shows the first-run chooser (see `launch::choose_startup`).
    vault: Option<PathBuf>,
    /// `--wait-parent PID`: a relaunched copy waits for that process to exit first (see `vaults.rs`).
    wait_parent: Option<u32>,
    /// `--open palette|switcher|settings|library|graph|calendar|daily|editor|widgets`: start with that screen open (for captures).
    /// `library` is the 笔记库 page of the settings dialog.
    /// `widgets` shows the widget catalogue (`ui::widgets::demo`) on top of the app.
    /// `daily` opens or creates today's daily note. `editor` opens the active note in Source mode.
    open: Option<String>,
    /// Note files given on the command line, as vault-relative paths (see `launch.rs`).
    notes: Vec<String>,
    /// Parsed `jiyue://` URI if provided on the command line.
    uri: Option<launch::JiyueUri>,
}

fn parse_args() -> Cli {
    let args: Vec<String> = env::args().skip(1).collect();
    let cwd = env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let plan = launch::resolve_launch(&args, &cwd, &launch::RealFs);
    // `--theme` wins when it names a known theme; otherwise the theme saved in config.toml; otherwise ink.
    if let Some(name) = plan.theme.as_deref()
        && !jiyue_core::config::prefs::is_known_theme(name)
    {
        eprintln!("unknown theme '{name}', using the saved theme");
    }
    let explicit_theme = plan
        .theme
        .as_deref()
        .is_some_and(jiyue_core::config::prefs::is_known_theme);
    let saved = config_store::saved_theme();
    let theme_name = jiyue_core::config::prefs::startup_theme(plan.theme.as_deref(), &saved);
    let theme = ThemeKind::from_name(&theme_name).unwrap_or(ThemeKind::Ink);
    let (recent, warning) = vaults::load_store(&vaults::store_path());
    if let Some(warning) = warning {
        eprintln!("{warning}");
    }
    let vault = match launch::choose_startup(&plan, recent.last_opened(), &launch::RealFs) {
        launch::Startup::Open(path) => Some(PathBuf::from(path)),
        launch::Startup::Chooser => None,
    };
    Cli {
        theme,
        explicit_theme,
        vault,
        wait_parent: vaults::parse_wait_parent(&args),
        open: plan.open,
        notes: plan.notes,
        uri: plan.uri,
    }
}

/// The first-run chooser window (no vault is known yet).
fn open_chooser(cx: &mut App, kind: ThemeKind) {
    let bounds = Bounds::centered(None, size(px(720.0), px(560.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::from("霁月 Jiyue")),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        app_id: Some("jiyue".to_string()),
        window_min_size: Some(size(px(640.0), px(480.0))),
        window_decorations: cfg!(target_os = "linux").then_some(gpui::WindowDecorations::Client),
        ..Default::default()
    };
    cx.open_window(options, move |_, cx| {
        cx.new(|cx| ui::vaults_ui::VaultChooser::new(cx, kind))
    })
    .detach();
}

fn main() {
    if env::args().nth(1).as_deref() == Some("mcp") {
        let code = jiyue_mcp::run_stdio_cli(env::args().skip(2));
        std::process::exit(code);
    }
    // Crash safety first: a panic writes the recovery copies and the crash log (see journal.rs).
    journal::install_panic_hook();
    #[cfg(not(feature = "no-self-update"))]
    {
        let raw_args: Vec<String> = env::args().skip(1).collect();
        if let Some(updater_args) = update::parse_updater_args(&raw_args) {
            ui::updater_ui::run_updater_window(updater_args);
            return;
        }
    }
    let updated_from = update::parse_updated_from(&env::args().skip(1).collect::<Vec<_>>());
    // The Mermaid renderer (mermaid-rs-renderer) caches font metrics under $XDG_CACHE_HOME/mmdr,
    // or $HOME/.cache/mmdr when that is unset. Point it at the app's own cache folder, before any
    // thread exists, so nothing is written to the user's home cache.
    // The folder is per OS (`jiyue_core::platform::cache_dir`; `%LOCALAPPDATA%\Jiyue\cache` on Windows).
    let cache_root = jiyue_core::platform::cache_dir();
    // SAFETY: this runs first in main, before any other thread is started.
    unsafe { std::env::set_var("XDG_CACHE_HOME", cache_root) };
    let cli = parse_args();
    let kind = cli.theme;
    let explicit_theme = cli.explicit_theme;
    let vault_dir = cli.vault;
    let open = cli.open;
    let notes = cli.notes;
    let startup_uri = cli.uri;
    // A relaunched copy (vault switch) waits until the old process has released the vault.
    if let Some(pid) = cli.wait_parent {
        vaults::wait_for_parent_exit(pid, Duration::from_secs(10));
    } else {
        let lock_path = single_instance::default_lock_path();
        let payload = single_instance::InstancePayload {
            args: env::args().skip(1).collect(),
            cwd: env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        };
        if single_instance::try_forward(&lock_path, &payload) {
            return;
        }
    }
    let (instance_guard, ipc_rx) =
        match single_instance::InstanceGuard::start(single_instance::default_lock_path()) {
            Some((g, rx)) => (Some(g), Some(rx)),
            None => (None, None),
        };
    if let Some(dir) = &vault_dir
        && let Err(err) = vaults::record_opened(&dir.display().to_string())
    {
        eprintln!("无法记录最近笔记库：{err}");
    }

    gpui_platform::application()
        .with_assets(ui::assets::Assets)
        .run(move |cx: &mut App| {
            // The place and size of the last run (state.toml [window]), or centred 1280 x 800.
            let window_bounds = config_store::startup_window(cx, (1280.0, 800.0));
            // Windows: `appears_transparent` removes the native title bar (WM_NCCALCSIZE) and the
            // tab strip becomes the title bar (see ui/tabbar.rs). The title is kept for the taskbar.
            let options = WindowOptions {
                window_bounds: Some(window_bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from("霁月 Jiyue")),
                    appears_transparent: true,
                    traffic_light_position: cfg!(target_os = "macos")
                        .then_some(gpui::point(px(12.0), px(11.0))),
                }),
                app_id: Some("jiyue".to_string()),
                window_min_size: Some(size(px(960.0), px(600.0))),
                // Linux: the tab strip is the title bar, so the desktop's own bar is turned off.
                // Windows and macOS keep their defaults (the native frame is kept or hidden by
                // `appears_transparent`).
                window_decorations: cfg!(target_os = "linux")
                    .then_some(gpui::WindowDecorations::Client),
                ..Default::default()
            };
            // The shortcut registry: read keymap.json, then bind the GPUI keys from it.
            let _ = jiyue_core::config::ensure_template(
                &jiyue_core::config::user_file(jiyue_core::config::USER_CONFIG_FILE),
                jiyue_core::config::templates::USER_CONFIG,
            );
            // Initialize i18n from user configuration
            i18n::set_locale(&config_store::saved_locale());
            ui::fonts::ensure_installed(|| cx.text_system().all_font_names());
            ui::keymap::init_from_disk();
            ui::keymap::rebind(cx);
            let Some(vault_dir) = vault_dir else {
                open_chooser(cx, kind);
                cx.activate(true);
                return;
            };
            let ipc_rx = std::sync::Mutex::new(ipc_rx);
            let mut startup_uri = startup_uri;
            let open_task = cx.open_window(options, move |window, cx| {
                let view =
                    cx.new(|cx| RustdianApp::new(cx, kind, &vault_dir, open.as_deref(), &notes));
                if let Some(uri) = startup_uri.take() {
                    view.update(cx, |app, cx| app.apply_uri(uri, cx));
                }
                let had_update = updated_from.is_some();
                if had_update {
                    view.update(cx, |app, _| {
                        app.toast(
                            ui::ext::ToastKind::Success,
                            crate::t!("update-toast-updated", version = env!("CARGO_PKG_VERSION")),
                        );
                    });
                }
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    cx.update(|_| update::cleanup_updater_artifacts(had_update));
                })
                .detach();
                ui::attach_ui::install_window_drop(window, &view, cx);
                // Focus: check the configuration files again (cheap, once per activation).
                let activation = view.update(cx, |_, cx| {
                    cx.observe_window_activation(window, |app: &mut RustdianApp, window, cx| {
                        app.poll_config(cx);
                        ui::security_ui::on_window_activation(app, window.is_window_active(), cx);
                    })
                });
                let sys_dark = matches!(
                    window.appearance(),
                    gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
                );
                view.update(cx, |app, _| {
                    app.system_is_dark = sys_dark;
                    if !explicit_theme {
                        app.apply_resolved_theme();
                    }
                    app.activation_sub = Some(activation);
                });
                let appearance_view = view.clone();
                let appearance_sub = window.observe_window_appearance(move |window, cx| {
                    let is_dark = matches!(
                        window.appearance(),
                        gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
                    );
                    appearance_view.update(cx, |app, cx| {
                        app.system_is_dark = is_dark;
                        if app.theme_mode == theme::AppearanceMode::System {
                            app.apply_resolved_theme();
                            cx.notify();
                        }
                    });
                });
                view.update(cx, |app, _| app.appearance_sub = Some(appearance_sub));
                let focus = view.read(cx).initial_focus(cx);
                window.focus(&focus, cx);

                if let Some(rx) = ipc_rx.lock().ok().and_then(|mut g| g.take()) {
                    let ipc_view = view.clone();
                    let handle = window.window_handle();
                    cx.spawn(async move |cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(150))
                                .await;
                            let mut batch = Vec::new();
                            while let Ok(payload) = rx.try_recv() {
                                batch.push(payload);
                            }
                            if batch.is_empty() {
                                continue;
                            }
                            let alive = cx.update_window(handle, |_, window, cx| {
                                window.activate_window();
                                ipc_view.update(cx, |app, cx| {
                                    for payload in batch {
                                        app.apply_external_launch(payload, cx);
                                    }
                                });
                            });
                            if alive.is_err() {
                                break;
                            }
                        }
                    })
                    .detach();
                }

                // Auto update: silently check for updates in background 10 seconds after startup.
                // Disabled at compile time via `--features no-self-update` and at runtime inside Flatpak.
                #[cfg(not(feature = "no-self-update"))]
                if !update::is_update_disabled() {
                    let update_view = view.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor()
                            .timer(Duration::from_secs(10))
                            .await;
                        update_view.update(cx, |app, cx| {
                            app.trigger_check_update(false, cx);
                        });
                    })
                    .detach();
                }
                // Window close: save what is unsaved (best effort), then close.
                let on_close = view.clone();
                // The sync module saves dirty notes and may keep the window open for one last
                // sync (bounded, see `sync_ui::on_close_requested`).
                window.on_window_should_close(cx, move |window, cx| {
                    config_store::save_window(window);
                    on_close.update(cx, ui::sync_ui::on_close_requested)
                });
                view
            });
            cx.spawn(async move |_| {
                if let Err(err) = open_task.await {
                    // i18n-allow-cjk: startup stderr error log
                    eprintln!("无法打开主窗口：{err:#}");
                }
            })
            .detach();
            cx.activate(true);
        });
    drop(instance_guard);
    // The event loop has ended: the old window and its locks are gone. A vault switch starts the
    // new copy now (see `vaults::request_relaunch`).
    if let Some(request) = vaults::take_relaunch()
        && let Err(err) = vaults::spawn_relaunch(&request)
    {
        eprintln!("无法打开所选笔记库：{err}");
    }
}
