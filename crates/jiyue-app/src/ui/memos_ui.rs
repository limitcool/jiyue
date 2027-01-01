//! Local-first Capture & Todo Dashboard UI module, with optional Memos remote enhancement.
//!
//! Works out of the box on plain Markdown files in the vault (stream file, daily note sections,
//! or standalone cards), while optionally syncing with a self-hosted Memos server when enabled.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, MouseButton, SharedString, div,
    prelude::*, px,
};
use jiyue_core::config::credentials::{self, MEMOS_TABLE};
use jiyue_core::daily::{self, Date};
use jiyue_core::fsops;
use jiyue_core::inbox::{
    self, CaptureMode, InboxSettings, LocalCaptureItem, LocalTodo, TodoGroup, TodoScope,
};
use jiyue_export::TemplateRules;
use jiyue_memos::{Memo, MemosClient, MemosConfig};

use crate::RustdianApp;
use crate::theme::{RADIUS_M, RADIUS_S};
use crate::ui::ext::{ExtEvent, ToastKind};
use crate::ui::files_ui;
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, ButtonSize, IconBtnSize, badge, button_loading, choice_chip_icon,
    empty_state, form_block, icon_badge_box, icon_button_loading, icon_button_sized,
    icon_toggle_button, indeterminate_progress_bar, loading_banner, section_title_icon, segmented,
    segmented_full, setting_card, status_banner, toggle,
};
use crate::ui::widgets::form_row;
use crate::ui::widgets::line_input::{LineInput, LineInputEvent};

/// Which tab is active in the Capture & Todos sidebar panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Todos,
    All,
}

type SettingsCache = (PathBuf, MemosConfig, InboxSettings, String);
type PanelCacheKey = (
    u64,
    PathBuf,
    Date,
    TodoScope,
    CaptureMode,
    String,
    String,
    String,
);
type PanelCacheData = Rc<(Vec<LocalTodo>, Vec<LocalCaptureItem>, BTreeSet<String>)>;

/// State for the local Capture & Todos dashboard and optional Memos sync.
pub struct State {
    /// Whether the section is open.
    pub open: bool,
    /// Currently selected tab (`Todos` or `All` captures).
    pub tab: Tab,
    /// Whether completed local/remote todos are shown in the Todos tab.
    pub show_completed_todos: bool,
    /// Cached memos fetched from optional remote Memos server.
    pub memos: Vec<Memo>,
    /// Currently selected `#tag` filter, if any.
    pub selected_tag: Option<String>,
    /// Whether fast input submits as `- [ ] ` todo (true) or timestamped note (false).
    pub as_todo: bool,
    /// Whether a remote Memos network sync is in flight.
    pub loading: bool,
    /// Last remote sync error message, if any.
    pub error: Option<String>,
    /// Fast input editor in sidebar.
    pub input: Option<Entity<LineInput>>,
    /// Subscription to fast input events.
    pub _input_sub: Option<gpui::Subscription>,
    /// Last successful remote Memos sync timestamp.
    pub last_sync: Option<Instant>,
    /// Settings page: server URL input.
    pub settings_url_input: Option<Entity<LineInput>>,
    /// Settings page: token input.
    pub settings_token_input: Option<Entity<LineInput>>,
    /// Settings page: custom stream filename input.
    pub stream_file_input: Option<Entity<LineInput>>,
    /// Subscription for stream filename input.
    pub _stream_file_sub: Option<gpui::Subscription>,
    /// Cached `[memos]` / `[inbox]` settings and resolved templates folder per vault root.
    pub(crate) cached_settings: RefCell<Option<SettingsCache>>,
    /// Cached local todos, captures, and tags keyed by `(vault.revision, settings...)`.
    pub(crate) panel_cache: RefCell<Option<(PanelCacheKey, PanelCacheData)>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: true,
            tab: Tab::Todos,
            show_completed_todos: false,
            memos: Vec::new(),
            selected_tag: None,
            as_todo: false,
            loading: false,
            error: None,
            input: None,
            _input_sub: None,
            last_sync: None,
            settings_url_input: None,
            settings_token_input: None,
            stream_file_input: None,
            _stream_file_sub: None,
            cached_settings: RefCell::new(None),
            panel_cache: RefCell::new(None),
        }
    }
}

/// Drops cached local settings and capture/todo aggregations after configuration changes.
pub fn invalidate_cache(app: &RustdianApp) {
    *app.ext.memos.cached_settings.borrow_mut() = None;
    *app.ext.memos.panel_cache.borrow_mut() = None;
}

fn cached_settings(app: &RustdianApp) -> (MemosConfig, InboxSettings, String) {
    let root = &app.vault.root_dir;
    {
        let cache = app.ext.memos.cached_settings.borrow();
        if let Some((cached_root, memos_cfg, inbox_cfg, tpl_folder)) = cache.as_ref()
            && cached_root == root
        {
            return (memos_cfg.clone(), inbox_cfg.clone(), tpl_folder.clone());
        }
    }
    let memos_cfg = load_config(root);
    let inbox_cfg = InboxSettings::load(root);
    let tpl_configured = TemplateRules::load(root).templates_folder;
    let tpl_folder =
        crate::ui::template_ui::choose_folder(&tpl_configured, |f| root.join(f).is_dir());
    *app.ext.memos.cached_settings.borrow_mut() = Some((
        root.clone(),
        memos_cfg.clone(),
        inbox_cfg.clone(),
        tpl_folder.clone(),
    ));
    (memos_cfg, inbox_cfg, tpl_folder)
}

/// Initializes the Capture & Todos sidebar module.
pub fn init(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let t = app.theme;
    let input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, crate::t!("memos-placeholder"));
        inp.set_theme(t, cx);
        inp.set_borderless(true, cx);
        inp
    });
    let sub = cx.subscribe(
        &input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| {
            if let LineInputEvent::Submit(_) = ev {
                submit_new_memo(this, cx);
            }
        },
    );
    app.ext.memos._input_sub = Some(sub);
    app.ext.memos.input = Some(input);

    let cfg = load_config(&app.vault.root_dir);
    let token = load_token().unwrap_or_default();
    let url_input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, "http://localhost:5230");
        inp.set_theme(t, cx);
        inp.set_text(&cfg.base_url, cx);
        inp
    });
    let token_input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, "Access Token");
        inp.set_theme(t, cx);
        inp.set_password(true, cx);
        inp.set_text(&token, cx);
        inp
    });
    app.ext.memos.settings_url_input = Some(url_input);
    app.ext.memos.settings_token_input = Some(token_input);

    let inbox_cfg = InboxSettings::load(&app.vault.root_dir);
    let stream_input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, inbox::DEFAULT_STREAM_FILE);
        inp.set_theme(t, cx);
        inp.set_text(&inbox_cfg.stream_file, cx);
        inp
    });
    let stream_sub = cx.subscribe(
        &stream_input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| match ev {
            LineInputEvent::Changed(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut cfg = InboxSettings::load(&root);
                    cfg.stream_file = trimmed.to_string();
                    let _ = cfg.save(&root);
                    invalidate_cache(this);
                    cx.notify();
                }
            }
            LineInputEvent::Submit(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut cfg = InboxSettings::load(&root);
                    cfg.stream_file = trimmed.to_string();
                    let _ = cfg.save(&root);
                    invalidate_cache(this);
                    this.toast(
                        ToastKind::Success,
                        crate::t!("memos-err-stream-name-set", name = trimmed),
                    );
                    cx.notify();
                }
            }
            LineInputEvent::Cancel => {}
        },
    );
    app.ext.memos._stream_file_sub = Some(stream_sub);
    app.ext.memos.stream_file_input = Some(stream_input);

    // Optional remote Memos initial sync only when explicitly enabled.
    if cfg.enabled && !cfg.base_url.trim().is_empty() {
        refresh_silent(app, cx);
    }

    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(180))
                .await;
            let ok = this.update(cx, |app, cx| {
                let cfg = load_config(&app.vault.root_dir);
                if cfg.enabled && !cfg.base_url.trim().is_empty() {
                    refresh_silent(app, cx);
                }
            });
            if ok.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Handles broadcast app events (keeps embedded `LineInput`s in sync with the active theme and
/// clears config/aggregation caches on vault file or config changes).
pub fn on_event(app: &mut RustdianApp, ev: &ExtEvent, cx: &mut Context<RustdianApp>) {
    match ev {
        ExtEvent::VaultFilesChanged(paths) => {
            if paths.iter().any(|p| p.starts_with(".jiyue/")) {
                invalidate_cache(app);
            } else {
                *app.ext.memos.panel_cache.borrow_mut() = None;
            }
        }
        ExtEvent::ThemeChanged => {
            let t = app.theme;
            if let Some(inp) = &app.ext.memos.input {
                inp.update(cx, |i, cx| i.set_theme(t, cx));
            }
            if let Some(inp) = &app.ext.memos.settings_url_input {
                inp.update(cx, |i, cx| i.set_theme(t, cx));
            }
            if let Some(inp) = &app.ext.memos.settings_token_input {
                inp.update(cx, |i, cx| i.set_theme(t, cx));
            }
            if let Some(inp) = &app.ext.memos.stream_file_input {
                inp.update(cx, |i, cx| i.set_theme(t, cx));
            }
        }
        _ => {}
    }
}

/// Loads the `[memos]` section from `<vault>/.jiyue/config.toml`.
pub fn load_config(root: &Path) -> MemosConfig {
    let loaded: jiyue_core::config::Loaded<MemosConfig> = jiyue_core::config::load_section(
        &jiyue_core::config::vault_file(root, jiyue_core::config::VAULT_CONFIG_FILE),
        "memos",
    );
    loaded.value
}

/// Saves the `[memos]` section to `<vault>/.jiyue/config.toml`.
pub fn save_config(root: &Path, cfg: &MemosConfig) -> Result<(), String> {
    jiyue_core::config::save_section(
        &jiyue_core::config::vault_file(root, jiyue_core::config::VAULT_CONFIG_FILE),
        "memos",
        cfg,
        jiyue_core::config::templates::VAULT_CONFIG,
        &[],
    )
}

/// Reads the Memos token from `credentials.toml`.
pub fn load_token() -> Option<String> {
    let creds = credentials::load();
    creds.value.memos.get("default").map(|c| c.token.clone())
}

/// Writes the Memos token to `credentials.toml`.
pub fn save_token(token: &str) -> Result<(), String> {
    let path = credentials::path();
    credentials::write_field(&path, MEMOS_TABLE, "default", "token", Some(token)).map(|_| ())
}

/// Creates a MemosClient from vault config and credentials when remote enhancement is enabled.
pub fn create_client(vault_root: &Path) -> Option<MemosClient> {
    let cfg = load_config(vault_root);
    if !cfg.enabled || cfg.base_url.trim().is_empty() {
        return None;
    }
    let token = load_token();
    MemosClient::new(&cfg.base_url, token.as_deref()).ok()
}

/// Writes `new_text` to `rel_path` cleanly, keeping open editors, undo history, watcher
/// `last_written`, and vault note state in sync without false conflict prompts.
fn write_vault_markdown_synced(
    app: &mut RustdianApp,
    rel_path: &str,
    new_text: &str,
    cx: &mut Context<RustdianApp>,
) -> Result<(), String> {
    let rel = rel_path.replace('\\', "/");
    fsops::safe_rel_path(&rel)
        .map_err(|e| crate::t!("memos-err-invalid-path", error = e.to_string()))?;

    if let Some(editor) = app.editor_for(&rel) {
        editor.update(cx, |ed, cx| {
            ed.set_text_undoable(new_text, cx);
        });
        if app.note_index(&rel).is_some() {
            if !app.save_path(&rel, cx) {
                return Err(crate::t!("memos-err-save-note", rel = rel));
            }
            return Ok(());
        }
    }

    let root = app.vault.root_dir.clone();
    let abs = root.join(&rel);
    if let Some(parent) = abs.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| crate::t!("memos-err-create-dir", error = e.to_string()))?;
    }
    fsops::write_atomic(&abs, new_text.as_bytes())
        .map_err(|e| crate::t!("memos-err-write-file", error = e.to_string()))?;
    app.ext
        .files
        .last_written
        .insert(rel.clone(), new_text.to_string());

    if let Some(idx) = app
        .vault
        .notes
        .iter()
        .position(|n| n.path.eq_ignore_ascii_case(&rel))
    {
        let arc: Arc<str> = Arc::from(new_text);
        let (tags_changed, links_changed, aliases_changed) =
            app.vault.notes[idx].set_content_arc(arc);
        app.vault.notes[idx].disk_stamp = fs::metadata(&abs)
            .ok()
            .and_then(|m| jiyue_core::buffer::file_disk_stamp(&m));
        app.vault
            .bump_note_edit(tags_changed, links_changed, aliases_changed);
        if app.active_path() != Some(app.vault.notes[idx].path.as_str()) {
            app.ext.files.non_active_rev = app.ext.files.non_active_rev.wrapping_add(1);
        }
        if links_changed {
            app.vault.rebuild_graph();
        }
    } else {
        files_ui::actions::reload(app, &[], cx);
        app.ext.files.non_active_rev = app.ext.files.non_active_rev.wrapping_add(1);
    }
    Ok(())
}

/// Reads the freshest text for `rel_path` (open editor text first, then vault cache, then disk).
fn read_freshest_note_text(app: &RustdianApp, rel_path: &str, cx: &Context<RustdianApp>) -> String {
    let rel = rel_path.replace('\\', "/");
    if let Some(ed) = app.editor_for(&rel) {
        return ed.read(cx).text();
    }
    if let Some(note) = app
        .vault
        .notes
        .iter()
        .find(|n| n.path.eq_ignore_ascii_case(&rel))
    {
        return note.content().to_string();
    }
    fs::read_to_string(app.vault.root_dir.join(&rel)).unwrap_or_default()
}

/// Returns today's daily note vault-relative path (`Daily/YYYY-MM-DD.md` etc.) with `/` separators.
fn today_daily_rel_path(app: &RustdianApp, date: Date) -> String {
    let daily_cfg = app.vault.daily_settings();
    let title = daily::format_date(date, &daily_cfg.date_format);
    let folder = daily_cfg.folder.trim().replace('\\', "/");
    let folder = folder.trim_matches('/');
    if folder.is_empty() {
        format!("{title}.md")
    } else {
        format!("{folder}/{title}.md")
    }
}

/// Renders today's daily note initial text if it does not yet exist, without switching open tabs.
fn initial_daily_content(app: &RustdianApp, date: Date) -> String {
    let daily_cfg = app.vault.daily_settings();
    let title = daily::format_date(date, &daily_cfg.date_format);
    let tpl_path = daily_cfg.template_path.trim().replace('\\', "/");
    let tpl = if !tpl_path.is_empty() {
        jiyue_export::templates::read_template(&app.vault.root_dir, &tpl_path)
    } else {
        None
    }
    .unwrap_or_else(|| daily::DEFAULT_TEMPLATE.to_string());
    daily::render_template(
        &tpl,
        date,
        &title,
        &daily_cfg.date_format,
        &daily::local_hhmm(),
    )
}

/// Generates a unique card note path inside `inbox.folder` for `CaptureMode::CardNote`.
fn allocate_card_rel_path(root: &Path, folder: &str, raw_text: &str) -> String {
    let clean_dir = folder.trim().replace('\\', "/");
    let clean_dir = clean_dir.trim_matches('/');
    let prefix = if clean_dir.is_empty() {
        String::new()
    } else {
        format!("{clean_dir}/")
    };

    let first_line = raw_text
        .trim()
        .lines()
        .next()
        .unwrap_or("")
        .strip_prefix("- [ ] ")
        .or_else(|| {
            raw_text
                .trim()
                .lines()
                .next()
                .unwrap_or("")
                .strip_prefix("- ")
        })
        .unwrap_or(raw_text.trim().lines().next().unwrap_or(""));
    let snippet: String = first_line
        .chars()
        .take(24)
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|#[]".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let clean_snippet = snippet.split_whitespace().collect::<Vec<_>>().join(" ");
    let stamp = {
        let now = jiyue_history::system_now_ms();
        let m = crate::ui::template_ui::moment(now);
        match m {
            Some(m) => format!("{:04}{:02}{:02}-{:02}{:02}", m.y, m.m, m.d, m.h, m.mi),
            None => Date::today().to_days().to_string(),
        }
    };
    let base_stem = if clean_snippet.is_empty() {
        // i18n-allow-cjk: file name written into the vault, not UI text
        format!("随手记 {stamp}")
    } else {
        format!("{stamp} {clean_snippet}")
    };
    for n in 0..1000u32 {
        let stem = if n == 0 {
            base_stem.clone()
        } else {
            format!("{base_stem} {n}")
        };
        let rel = format!("{prefix}{stem}.md");
        if !root.join(&rel).exists() {
            return rel;
        }
    }
    // i18n-allow-cjk: file name written into the vault, not UI text
    format!("{prefix}随手记-{}.md", jiyue_history::system_now_ms())
}

/// Opens `note_path` in the workspace and moves the caret to `line_index` if provided.
fn open_local_note_at(
    app: &mut RustdianApp,
    note_path: &str,
    line_index: Option<usize>,
    cx: &mut Context<RustdianApp>,
) {
    let Some(idx) = app
        .vault
        .notes
        .iter()
        .position(|n| n.path.eq_ignore_ascii_case(note_path))
    else {
        files_ui::actions::reload(app, &[], cx);
        let Some(idx2) = app
            .vault
            .notes
            .iter()
            .position(|n| n.path.eq_ignore_ascii_case(note_path))
        else {
            app.toast(
                ToastKind::Warn,
                crate::t!("memos-toast-note-not-found", path = note_path),
            );
            return;
        };
        app.open_note_by_index(idx2);
        if let Some(line) = line_index {
            app.request_caret(line, 0);
        }
        cx.notify();
        return;
    };
    app.open_note_by_index(idx);
    if let Some(line) = line_index {
        app.request_caret(line, 0);
    }
    cx.notify();
}

/// Opens the configured local capture stream file (creating it cleanly if needed).
pub fn open_stream_note(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let root = app.vault.root_dir.clone();
    let inbox = InboxSettings::load(&root);
    let today = Date::today();
    let rel = inbox.stream_rel_path(today);
    if !root.join(&rel).is_file() {
        let stem = inbox.stream_title(today);
        let date_hdr = format!(
            "## {} {}",
            daily::format_date(today, "YYYY-MM-DD"),
            daily::weekday_name_zh(today)
        );
        let body = format!("# {stem}\n\n{date_hdr}\n");
        if let Err(err) = write_vault_markdown_synced(app, &rel, &body, cx) {
            app.toast(ToastKind::Error, err);
            return;
        }
    }
    open_local_note_at(app, &rel, None, cx);
}

/// Triggers a silent refresh of remote Memos without showing any error toast.
pub fn refresh_silent(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let vault_root = app.vault.root_dir.clone();
    let Some(client) = create_client(&vault_root) else {
        return;
    };

    cx.spawn(async move |this, cx| {
        let result = cx
            .background_executor()
            .spawn(async move { client.list_memos_blocking(50, None) })
            .await;
        let _ = this.update(cx, |app, cx| {
            if let Ok((memos, _)) = result {
                app.ext.memos.memos = memos;
                app.ext.memos.last_sync = Some(Instant::now());
                app.ext.memos.error = None;
                cx.notify();
            }
        });
    })
    .detach();
}

/// Refreshes local view and, when remote Memos enhancement is enabled, fetches remote Memos.
pub fn refresh(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let vault_root = app.vault.root_dir.clone();
    let Some(client) = create_client(&vault_root) else {
        cx.notify();
        return;
    };

    app.ext.memos.loading = true;
    app.ext.memos.error = None;
    cx.notify();

    cx.spawn(async move |this, cx| {
        let result = cx
            .background_executor()
            .spawn(async move { client.list_memos_blocking(50, None) })
            .await;
        let _ = this.update(cx, |app, cx| {
            app.ext.memos.loading = false;
            match result {
                Ok((memos, _)) => {
                    app.ext.memos.memos = memos;
                    app.ext.memos.last_sync = Some(Instant::now());
                    app.ext.memos.error = None;
                }
                Err(e) => {
                    let err = e.to_string();
                    app.ext.memos.error = Some(err.clone());
                    app.toast(
                        ToastKind::Error,
                        format!("{}: {}", crate::t!("memos-status-error"), err),
                    );
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Deletes a remote memo by resource name with optimistic removal from local cache.
pub fn delete_memo(app: &mut RustdianApp, memo_name: &str, cx: &mut Context<RustdianApp>) {
    let vault_root = app.vault.root_dir.clone();
    let Some(client) = create_client(&vault_root) else {
        return;
    };

    let name = memo_name.to_string();
    let original_memos = app.ext.memos.memos.clone();
    app.ext.memos.memos.retain(|m| m.name != name);
    cx.notify();

    cx.spawn(async move |this, cx| {
        let result = cx
            .background_executor()
            .spawn(async move { client.delete_memo_blocking(&name) })
            .await;
        let _ = this.update(cx, |app, cx| {
            match result {
                Ok(()) => app.toast(ToastKind::Info, crate::t!("memos-toast-deleted-remote")),
                Err(e) => {
                    app.ext.memos.memos = original_memos;
                    app.toast(
                        ToastKind::Error,
                        crate::t!("memos-toast-delete-remote-failed", error = e.to_string()),
                    );
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Captures a new thought or todo from sidebar fast input directly into the local Markdown vault,
/// and optionally mirrors it to remote Memos if configured.
pub fn submit_new_memo(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let raw_text = if let Some(i) = &app.ext.memos.input {
        i.read(cx).text().trim().to_string()
    } else {
        return;
    };
    if raw_text.is_empty() {
        return;
    }

    let as_todo = app.ext.memos.as_todo
        || raw_text.starts_with("- [ ] ")
        || raw_text.starts_with("- [x] ")
        || raw_text.starts_with("- [X] ");
    let root = app.vault.root_dir.clone();
    let inbox = InboxSettings::load(&root);
    let today = Date::today();
    let hhmm = daily::local_hhmm();

    let save_res = match inbox.capture_mode {
        CaptureMode::StreamFile => {
            let rel = inbox.stream_rel_path(today);
            let existing = read_freshest_note_text(app, &rel, cx);
            let title = inbox.stream_title(today);
            let updated = inbox::append_to_stream_markdown(
                &existing, &title, today, &hhmm, &raw_text, as_todo,
            );
            write_vault_markdown_synced(app, &rel, &updated, cx).map(|()| rel)
        }
        CaptureMode::DailyNote => {
            let rel = today_daily_rel_path(app, today);
            let existing = {
                let cur = read_freshest_note_text(app, &rel, cx);
                if cur.trim().is_empty() && !root.join(&rel).is_file() {
                    initial_daily_content(app, today)
                } else {
                    cur
                }
            };
            let updated = inbox::append_to_daily_markdown(&existing, &hhmm, &raw_text, as_todo);
            write_vault_markdown_synced(app, &rel, &updated, cx).map(|()| rel)
        }
        CaptureMode::CardNote => {
            let rel = allocate_card_rel_path(&root, &inbox.folder, &raw_text);
            let stem = Path::new(&rel)
                .file_stem()
                .and_then(|s| s.to_str())
                // i18n-allow-cjk: fallback file stem, not UI text
                .unwrap_or("随手记");
            let entry =
                if as_todo && !raw_text.starts_with("- [ ] ") && !raw_text.starts_with("- [x] ") {
                    format!("- [ ] {raw_text}")
                } else {
                    raw_text.clone()
                };
            let tpl = {
                let custom = inbox.inbox_template_path.trim();
                if !custom.is_empty() {
                    jiyue_export::templates::read_template(&root, custom)
                } else {
                    None
                }
            }
            .unwrap_or_else(|| inbox::DEFAULT_INBOX_CARD_TEMPLATE.to_string());
            let body = if tpl.contains("{{cursor}}") {
                let rendered =
                    crate::ui::template_ui::render_template_for_note(app, &tpl, stem, &rel, "", cx)
                        .map(|r| r.text)
                        .unwrap_or_else(|| format!("# {stem}\n\n{entry}\n"));
                format!("{rendered}{entry}\n")
            } else {
                let rendered =
                    crate::ui::template_ui::render_template_for_note(app, &tpl, stem, &rel, "", cx)
                        .map(|r| r.text)
                        .unwrap_or_else(|| format!("# {stem}\n\n"));
                format!("{}\n\n{entry}\n", rendered.trim_end())
            };
            write_vault_markdown_synced(app, &rel, &body, cx).map(|()| rel)
        }
    };

    match save_res {
        Ok(rel) => {
            if let Some(i) = &app.ext.memos.input {
                i.update(cx, |i, cx| i.set_text("", cx));
            }
            let tip = if as_todo {
                crate::t!("memos-toast-todo-added", rel = rel)
            } else {
                crate::t!("memos-toast-recorded", rel = rel)
            };
            app.toast(ToastKind::Success, tip);
        }
        Err(err) => {
            app.toast(ToastKind::Error, err);
            cx.notify();
            return;
        }
    }

    // Optional enhancement: sync to Memos server in the background without blocking local flow.
    if let Some(client) = create_client(&root) {
        let remote_text =
            if as_todo && !raw_text.starts_with("- [ ] ") && !raw_text.starts_with("- [x] ") {
                format!("- [ ] {raw_text}")
            } else {
                raw_text
            };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.create_memo_blocking(&remote_text, None) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Ok(memo) = result {
                    app.ext.memos.memos.insert(0, memo);
                } else {
                    app.toast(ToastKind::Warn, crate::t!("memos-toast-remote-unsynced"));
                }
                cx.notify();
            });
        })
        .detach();
    }

    cx.notify();
}

/// Toggles a local todo checkbox inside `note_path` at `line_index`.
pub fn toggle_local_todo(
    app: &mut RustdianApp,
    note_path: &str,
    line_index: usize,
    cx: &mut Context<RustdianApp>,
) {
    let current = read_freshest_note_text(app, note_path, cx);
    let Some(updated) = inbox::toggle_todo_line(&current, line_index) else {
        app.toast(ToastKind::Warn, crate::t!("memos-toast-todo-not-found"));
        return;
    };
    if let Err(err) = write_vault_markdown_synced(app, note_path, &updated, cx) {
        app.toast(ToastKind::Error, err);
    }
    cx.notify();
}

/// Deletes a local todo or capture entry from its Markdown file, or moves a standalone card note
/// to trash.
pub fn delete_local_entry(
    app: &mut RustdianApp,
    note_path: &str,
    line_index: Option<usize>,
    cx: &mut Context<RustdianApp>,
) {
    if let Some(line) = line_index {
        let current = read_freshest_note_text(app, note_path, cx);
        let Some(updated) = inbox::delete_list_entry(&current, line) else {
            app.toast(ToastKind::Warn, crate::t!("memos-toast-entry-not-found"));
            return;
        };
        if let Err(err) = write_vault_markdown_synced(app, note_path, &updated, cx) {
            app.toast(ToastKind::Error, err);
        } else {
            app.toast(ToastKind::Info, crate::t!("memos-toast-entry-removed"));
        }
        cx.notify();
    } else if let Err(err) = files_ui::actions::delete_item(app, note_path, false, cx) {
        app.toast(ToastKind::Error, err);
    }
}

/// Toggles a todo checkbox in a remote Memos entry.
pub fn toggle_todo(
    app: &mut RustdianApp,
    memo_id: &str,
    line_index: usize,
    cx: &mut Context<RustdianApp>,
) {
    let vault_root = app.vault.root_dir.clone();
    let Some(client) = create_client(&vault_root) else {
        return;
    };

    let memo_pos = app.ext.memos.memos.iter().position(|m| m.id == memo_id);
    let (memo_name, new_content) = if let Some(pos) = memo_pos {
        let m = &app.ext.memos.memos[pos];
        if let Some(new_c) = m.toggle_todo_content(line_index) {
            let name = m.name.clone();
            app.ext.memos.memos[pos] = Memo::from_raw(
                m.name.clone(),
                new_c.clone(),
                m.create_time.clone(),
                m.update_time.clone(),
                Some(m.visibility.clone()),
                m.pinned,
            );
            cx.notify();
            (name, new_c)
        } else {
            return;
        }
    } else {
        return;
    };

    cx.spawn(async move |this, cx| {
        let result = cx
            .background_executor()
            .spawn(async move { client.update_memo_content_blocking(&memo_name, &new_content) })
            .await;
        let _ = this.update(cx, |app, cx| {
            if let Err(e) = result {
                app.toast(
                    ToastKind::Error,
                    crate::t!("memos-toast-update-todo-failed", error = e.to_string()),
                );
                refresh(app, cx);
            }
        });
    })
    .detach();
}

/// Inserts a snippet into the active editor (or informs the user if none is open).
pub fn insert_memo_to_active(
    app: &mut RustdianApp,
    memo_content: &str,
    cx: &mut Context<RustdianApp>,
) {
    let Some(path) = app.active_path().map(str::to_string) else {
        app.toast(ToastKind::Warn, crate::t!("memos-toast-open-note-first"));
        return;
    };

    app.ensure_editor(&path, cx);
    if let Some(editor) = app.editor_for(&path) {
        editor.update(cx, |ed, cx| {
            let current = ed.text();
            let trimmed = current.trim_end();
            let new_text = if trimmed.is_empty() {
                format!("{memo_content}\n")
            } else {
                format!("{trimmed}\n\n{memo_content}\n")
            };
            ed.set_text_undoable(&new_text, cx);
        });
        app.save_path(&path, cx);
        app.toast(ToastKind::Success, crate::t!("memos-toast-inserted"));
    }
}

/// Appends remote Memos / local captures to today's daily note (compatibility entry point).
pub fn append_today_memos_to_daily(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.open_today();
    let Some(path) = app.active_path().map(str::to_string) else {
        return;
    };
    if !app.ext.memos.memos.is_empty() {
        // i18n-allow-cjk: heading appended to the user's note, not UI text
        let mut lines = vec!["\n\n## Memos 闪念与待办\n".to_string()];
        for memo in &app.ext.memos.memos {
            lines.extend(memo.content.lines().map(str::to_string));
            lines.push(String::new());
        }
        let append_text = lines.join("\n");
        if let Some(editor) = app.editor_for(&path) {
            editor.update(cx, |ed, cx| {
                let current = ed.text();
                ed.set_text_undoable(&format!("{current}{append_text}"), cx);
            });
            app.save_path(&path, cx);
            app.toast(ToastKind::Info, crate::t!("memos-toast-appended"));
        }
    }
    cx.notify();
}

fn collect_note_snapshots<'a>(
    app: &'a RustdianApp,
    cx: &Context<RustdianApp>,
) -> Vec<(&'a str, &'a str, Arc<str>)> {
    app.vault
        .notes
        .iter()
        .map(|n| {
            let content = app
                .editor_for(&n.path)
                .map(|ed| ed.read(cx).text_arc())
                .unwrap_or_else(|| n.content_arc());
            (n.path.as_str(), n.title.as_str(), content)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn cached_panel_data(
    app: &RustdianApp,
    today: Date,
    inbox_cfg: &InboxSettings,
    daily_folder: &str,
    tpl_folder: &str,
    today_rel: &str,
    stream_rel: &str,
    cx: &Context<RustdianApp>,
) -> PanelCacheData {
    let key: PanelCacheKey = (
        app.vault.revision,
        app.vault.root_dir.clone(),
        today,
        inbox_cfg.todo_scope,
        inbox_cfg.capture_mode,
        stream_rel.to_string(),
        daily_folder.to_string(),
        tpl_folder.to_string(),
    );
    {
        let cache = app.ext.memos.panel_cache.borrow();
        if let Some((cached_key, data)) = cache.as_ref()
            && *cached_key == key
        {
            return Rc::clone(data);
        }
    }
    let snapshots = collect_note_snapshots(app, cx);
    let local_todos = inbox::collect_local_todos(
        snapshots
            .iter()
            .map(|(p, title, c)| (*p, *title, c.as_ref())),
        today_rel,
        daily_folder,
        tpl_folder,
        inbox_cfg,
    );
    let local_captures = inbox::collect_local_captures(
        snapshots
            .iter()
            .map(|(p, title, c)| (*p, *title, c.as_ref())),
        today_rel,
        stream_rel,
        tpl_folder,
        inbox_cfg,
    );
    let mut local_tags = BTreeSet::new();
    for td in &local_todos {
        for tag in &td.tags {
            local_tags.insert(tag.clone());
        }
    }
    for cap in &local_captures {
        for tag in &cap.tags {
            local_tags.insert(tag.clone());
        }
    }
    let data = Rc::new((local_todos, local_captures, local_tags));
    *app.ext.memos.panel_cache.borrow_mut() = Some((key, Rc::clone(&data)));
    data
}

/// Renders the full-height Capture & Todos sidebar panel.
pub fn render_sidebar_panel(
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
) -> impl IntoElement + use<> {
    let t = app.theme;
    let (memos_cfg, inbox_cfg, _) = cached_settings(app);
    let memos_active = memos_cfg.enabled && !memos_cfg.base_url.trim().is_empty();

    let mut top_left = div().flex().items_center().gap(px(5.0)).min_w_0();
    if app.ext.memos.tab == Tab::Todos {
        let core_on = inbox_cfg.todo_scope == TodoScope::CoreFolders;
        let show_done = app.ext.memos.show_completed_todos;
        top_left = top_left
            .child(choice_chip_icon(
                &t,
                "folder",
                &if core_on {
                    crate::t!("memos-scope-core")
                } else {
                    crate::t!("memos-scope-all")
                },
                true,
                cx.listener(move |this, _, _, cx| {
                    let root = this.vault.root_dir.clone();
                    let mut c = InboxSettings::load(&root);
                    c.todo_scope = if c.todo_scope == TodoScope::CoreFolders {
                        TodoScope::AllNotes
                    } else {
                        TodoScope::CoreFolders
                    };
                    let _ = c.save(&root);
                    invalidate_cache(this);
                    cx.notify();
                }),
            ))
            .child(icon_toggle_button(
                &t,
                "check",
                show_done,
                IconBtnSize::Small,
                cx.listener(|this, _, _, cx| {
                    this.ext.memos.show_completed_todos = !this.ext.memos.show_completed_todos;
                    cx.notify();
                }),
            ));
    } else {
        top_left = top_left.child(choice_chip_icon(
            &t,
            "file-text",
            &crate::t!("memos-btn-open-capture"),
            false,
            cx.listener(|this, _, _, cx| {
                open_stream_note(this, cx);
            }),
        ));
    }

    let mut top_right = div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .child(icon_button_sized(
            &t,
            "file-plus",
            IconBtnSize::Small,
            cx.listener(|this, _, _, cx| {
                crate::ui::template_ui::run(this, crate::ui::template_ui::Command::NewTodoNote, cx);
            }),
        ))
        .child(icon_button_sized(
            &t,
            "calendar-event",
            IconBtnSize::Small,
            cx.listener(|this, _, _, cx| {
                this.open_today();
                cx.notify();
            }),
        ));
    if memos_active {
        top_right = top_right.child(icon_button_loading(
            &t,
            "memos-refresh-spin",
            "refresh",
            IconBtnSize::Small,
            app.ext.memos.loading,
            cx.listener(|this, _, _, cx| {
                refresh(this, cx);
            }),
        ));
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .px(px(8.0))
        .py(px(6.0))
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(top_left)
                .child(top_right),
        )
        .when(memos_active && app.ext.memos.loading, |d| {
            d.child(indeterminate_progress_bar(&t, "memos-sidebar-bar"))
        })
        .child(render_memos_body(app, true, cx))
}

fn render_memos_body(app: &RustdianApp, full_panel: bool, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let tab = app.ext.memos.tab;
    let (memos_cfg, inbox_cfg, tpl_folder) = cached_settings(app);
    let daily_cfg = app.vault.daily_settings();
    let today = Date::today();
    let today_rel = today_daily_rel_path(app, today);
    let stream_rel = inbox_cfg.stream_rel_path(today);
    let memos_active = memos_cfg.enabled && !memos_cfg.base_url.trim().is_empty();

    let panel_data = cached_panel_data(
        app,
        today,
        &inbox_cfg,
        &daily_cfg.folder,
        &tpl_folder,
        &today_rel,
        &stream_rel,
        cx,
    );
    let (local_todos, local_captures, local_tags) = &*panel_data;

    let pending_local = local_todos.iter().filter(|x| !x.done).count();
    let pending_remote: usize = if memos_active {
        app.ext
            .memos
            .memos
            .iter()
            .flat_map(|m| m.todos.iter())
            .filter(|t| !t.done)
            .count()
    } else {
        0
    };
    let pending_total = pending_local + pending_remote;

    let mut body = div().flex().flex_col().w_full();
    if full_panel {
        body = body.flex_1().min_h_0();
    }

    // Tab switcher: 待办 (N) | 随手记
    let tab_todos_label = if pending_total > 0 {
        format!("{} ({pending_total})", crate::t!("memos-tab-todos"))
    } else {
        crate::t!("memos-tab-todos")
    };
    let tab_all_label = crate::t!("memos-tab-all");
    let tab_bar = div().py(px(2.0)).child(segmented_full(
        &t,
        &[tab_todos_label.as_str(), tab_all_label.as_str()],
        if tab == Tab::Todos { 0 } else { 1 },
        Rc::new(cx.listener(|this, &idx, _, cx| {
            this.ext.memos.tab = if idx == 0 { Tab::Todos } else { Tab::All };
            cx.notify();
        })),
    ));
    body = body.child(tab_bar);

    // Merge cached local tags with optional remote tags
    let mut merged_tags: Option<BTreeSet<String>> = None;
    if memos_active && !app.ext.memos.memos.is_empty() {
        let mut set = local_tags.clone();
        for memo in &app.ext.memos.memos {
            for tag in &memo.tags {
                set.insert(tag.clone());
            }
        }
        merged_tags = Some(set);
    }
    let tag_set: &BTreeSet<String> = merged_tags.as_ref().unwrap_or(local_tags);

    if !tag_set.is_empty() {
        let is_all_sel = app.ext.memos.selected_tag.is_none();
        type TagClick = Box<dyn Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App)>;
        let compact_tag = |label: String, selected: bool, on_click: TagClick| {
            let mut el = div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(22.0))
                .px(px(7.5))
                .rounded(px(RADIUS_S))
                .text_size(px(11.0))
                .cursor_pointer()
                .whitespace_nowrap()
                .child(SharedString::from(label))
                .on_mouse_down(MouseButton::Left, move |ev, w, cx| on_click(ev, w, cx));
            if selected {
                el = el
                    .bg(t.ac_soft)
                    .border_1()
                    .border_color(t.ac_line)
                    .text_color(t.ac)
                    .font_weight(FontWeight::MEDIUM);
            } else {
                el = el
                    .bg(t.input_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .text_color(t.tx2)
                    .hover(|s| s.bg(t.hover).text_color(t.tx));
            }
            el
        };
        let mut tag_bar = div()
            .id("memos_tag_strip")
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.0))
            .max_h(px(62.0))
            .overflow_y_scroll()
            .p(px(5.0))
            .my(px(4.0))
            .rounded(px(RADIUS_M))
            .bg(t.elevated)
            .border_1()
            .border_color(t.border_subtle)
            .child(compact_tag(
                crate::t!("memos-tab-all"),
                is_all_sel,
                Box::new(cx.listener(|this, _, _, cx| {
                    this.ext.memos.selected_tag = None;
                    cx.notify();
                })),
            ));

        for tag in tag_set.iter().take(12) {
            let is_sel = app.ext.memos.selected_tag.as_deref() == Some(tag.as_str());
            let t_clone = tag.clone();
            tag_bar = tag_bar.child(compact_tag(
                format!("#{tag}"),
                is_sel,
                Box::new(cx.listener(move |this, _, _, cx| {
                    if this.ext.memos.selected_tag.as_deref() == Some(&t_clone) {
                        this.ext.memos.selected_tag = None;
                    } else {
                        this.ext.memos.selected_tag = Some(t_clone.clone());
                    }
                    cx.notify();
                })),
            ));
        }
        body = body.child(tag_bar);
    }

    // Fast Input Card (two-row layout so placeholder never collides with the action button)
    let as_todo = app.ext.memos.as_todo;
    let placeholder_text = match (as_todo, inbox_cfg.capture_mode) {
        (true, CaptureMode::DailyNote) => crate::t!("memos-placeholder-todo-daily"),
        (true, _) => crate::t!("memos-placeholder-todo-inbox"),
        (false, CaptureMode::DailyNote) => crate::t!("memos-placeholder-capture-daily"),
        (false, CaptureMode::CardNote) => crate::t!("memos-placeholder-capture-card"),
        (false, CaptureMode::StreamFile) => crate::t!("memos-placeholder-capture-stream"),
    };
    let input_el = if let Some(inp) = &app.ext.memos.input {
        inp.update(cx, |i, cx| {
            i.set_theme(t, cx);
            i.set_borderless(true, cx);
            i.set_placeholder(placeholder_text, cx);
        });
        let mode_pill = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .h(px(22.0))
            .px(px(7.0))
            .rounded(px(RADIUS_S))
            .cursor_pointer()
            .text_size(px(11.0))
            .when(as_todo, |d| {
                d.bg(t.ac_soft)
                    .border_1()
                    .border_color(t.ac_line)
                    .text_color(t.ac)
                    .font_weight(FontWeight::MEDIUM)
            })
            .when(!as_todo, |d| {
                d.bg(t.input_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .text_color(t.tx2)
                    .hover(|h| h.bg(t.hover).text_color(t.tx))
            })
            .child(icon(
                if as_todo { "checkbox" } else { "pencil" },
                12.0,
                if as_todo { t.ac } else { t.tx3 },
            ))
            .child(SharedString::from(if as_todo {
                crate::t!("memos-tab-todos")
            } else {
                crate::t!("memos-tab-all")
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.ext.memos.as_todo = !this.ext.memos.as_todo;
                    cx.notify();
                }),
            );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(6.0))
            .p(px(7.0))
            .my(px(4.0))
            .bg(t.elevated)
            .border_1()
            .border_color(t.border_default)
            .rounded(px(RADIUS_M))
            .shadow(t.shadow_control())
            .hover(|d| d.border_color(t.border_hover))
            .child(div().w_full().h(px(26.0)).child(inp.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .pt(px(4.0))
                    .border_t_1()
                    .border_color(t.line_soft)
                    .child(mode_pill)
                    .child(
                        div()
                            .flex_none()
                            .h(px(22.0))
                            .px(px(9.0))
                            .rounded(px(RADIUS_S))
                            .bg(t.ac)
                            .text_color(t.ac_on)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .justify_center()
                            .cursor_pointer()
                            .hover(|h| h.bg(t.ac_hover))
                            .child(icon("corner-down-left", 11.0, t.ac_on))
                            .child(crate::t!("memos-tab-log"))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    submit_new_memo(this, cx);
                                }),
                            ),
                    ),
            )
    } else {
        div().h(px(0.0))
    };

    body = body.child(input_el);

    let mut card_container = div()
        .id("memos_card_container")
        .flex()
        .flex_col()
        .gap(px(4.0))
        .overflow_y_scroll()
        .px(px(2.0))
        .py(px(4.0));
    if full_panel {
        card_container = card_container.flex_1().min_h_0();
    } else {
        card_container = card_container.max_h(px(260.0));
    }

    let sel_tag = app.ext.memos.selected_tag.clone();
    let show_done = app.ext.memos.show_completed_todos;
    let mut displayed_count = 0usize;

    if tab == Tab::Todos {
        let mut today_rows: Vec<&LocalTodo> = Vec::new();
        let mut core_rows: Vec<&LocalTodo> = Vec::new();
        let mut other_rows: Vec<&LocalTodo> = Vec::new();
        for item in local_todos {
            if !show_done && item.done {
                continue;
            }
            if let Some(ref tag) = sel_tag
                && !item.tags.contains(tag)
            {
                continue;
            }
            match item.group {
                TodoGroup::TodayDaily => today_rows.push(item),
                TodoGroup::CoreFolder => core_rows.push(item),
                TodoGroup::OtherNote => other_rows.push(item),
            }
        }

        let groups = [
            (crate::t!("memos-group-today-todos"), today_rows),
            (crate::t!("memos-group-inbox"), core_rows),
            (crate::t!("memos-group-other"), other_rows),
        ];
        for (heading, items) in groups {
            if items.is_empty() {
                continue;
            }
            card_container = card_container.child(
                div()
                    .px(px(4.0))
                    .pt(px(6.0))
                    .pb(px(2.0))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.tx3)
                    .child(SharedString::from(format!("{heading} ({})", items.len()))),
            );
            for todo in items {
                displayed_count += 1;
                card_container = card_container.child(render_local_todo_row(&t, todo, cx));
            }
        }

        if memos_active {
            let mut remote_rows = Vec::new();
            for memo in &app.ext.memos.memos {
                if let Some(ref tag) = sel_tag
                    && !memo.tags.contains(tag)
                {
                    continue;
                }
                for todo in &memo.todos {
                    if !show_done && todo.done {
                        continue;
                    }
                    remote_rows.push((memo.id.clone(), memo.name.clone(), todo.clone()));
                }
            }
            if !remote_rows.is_empty() {
                card_container = card_container.child(
                    div()
                        .px(px(4.0))
                        .pt(px(6.0))
                        .pb(px(2.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.tx3)
                        .child(SharedString::from(crate::t!(
                            "memos-remote-count",
                            count = remote_rows.len()
                        ))),
                );
                for (mid, mname, todo) in remote_rows {
                    displayed_count += 1;
                    let is_done = todo.done;
                    let l_idx = todo.line_index;
                    let m_del = mname.clone();
                    card_container = card_container.child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(6.0))
                            .p(px(4.0))
                            .rounded(px(RADIUS_S))
                            .hover(|d| d.bg(t.hover))
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(6.0))
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .mt(px(2.0))
                                            .cursor_pointer()
                                            .child(icon(
                                                if is_done { "checkbox" } else { "square" },
                                                13.0,
                                                if is_done { t.tx3 } else { t.ac },
                                            ))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    toggle_todo(this, &mid, l_idx, cx);
                                                }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_size(px(12.0))
                                            .text_color(if is_done { t.tx3 } else { t.tx })
                                            .when(is_done, |d| d.line_through())
                                            .child(todo.text.clone()),
                                    ),
                            )
                            .child(icon_button_sized(
                                &t,
                                "trash",
                                IconBtnSize::Xs,
                                cx.listener(move |this, _, _, cx| {
                                    delete_memo(this, &m_del, cx);
                                }),
                            )),
                    );
                }
            }
        }
    } else {
        // Tab::All (随手记时间流：本地笔记卡片 + 可选 Memos 远端)
        for cap in local_captures {
            if let Some(ref tag) = sel_tag
                && !cap.tags.contains(tag)
            {
                continue;
            }
            displayed_count += 1;
            card_container = card_container.child(render_local_capture_card(&t, cap, cx));
        }

        if memos_active {
            for memo in &app.ext.memos.memos {
                if let Some(ref tag) = sel_tag
                    && !memo.tags.contains(tag)
                {
                    continue;
                }
                displayed_count += 1;
                let m_content = memo.content.clone();
                let m_del_name = memo.name.clone();
                let card = div()
                    .flex()
                    .flex_col()
                    .p(px(6.0))
                    .rounded(px(RADIUS_S))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border_subtle)
                    .hover(|d| d.border_color(t.border_default))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .mb(px(3.0))
                            .child(badge(
                                &t,
                                &crate::t!("memos-remote-badge"),
                                BadgeKind::Accent,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.tx)
                            .child(memo.content.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .mt(px(4.0))
                            .child(div().flex().items_center().gap(px(4.0)).children(
                                memo.tags.iter().map(|tag| {
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(t.tx3)
                                        .child(format!("#{}", tag))
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(t.tx3)
                                            .cursor_pointer()
                                            .hover(|d| d.text_color(t.ac))
                                            .child(crate::t!("memos-insert-note"))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    insert_memo_to_active(this, &m_content, cx);
                                                }),
                                            ),
                                    )
                                    .child(icon_button_sized(
                                        &t,
                                        "trash",
                                        IconBtnSize::Xs,
                                        cx.listener(move |this, _, _, cx| {
                                            delete_memo(this, &m_del_name, cx);
                                        }),
                                    )),
                            ),
                    );
                card_container = card_container.child(card);
            }
        }
    }

    if displayed_count == 0 {
        let (title, hint) = if tab == Tab::Todos {
            (
                crate::t!("memos-empty-todos"),
                crate::t!("memos-hint-select-todo"),
            )
        } else {
            (
                crate::t!("memos-empty-all"),
                crate::t!("memos-hint-local-capture"),
            )
        };
        card_container = card_container.child(empty_state(
            &t,
            if tab == Tab::Todos {
                "check"
            } else {
                "file-text"
            },
            &title,
            &hint,
        ));
    }

    body.child(card_container)
}

fn render_local_todo_row(
    t: &crate::theme::ActiveTheme,
    todo: &LocalTodo,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let is_done = todo.done;
    let path_toggle = todo.note_path.clone();
    let path_open = todo.note_path.clone();
    let path_del = todo.note_path.clone();
    let l_idx = todo.line_index;

    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(6.0))
        .p(px(5.0))
        .rounded(px(RADIUS_S))
        .hover(|d| d.bg(t.hover))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(6.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .mt(px(2.0))
                        .cursor_pointer()
                        .child(icon(
                            if is_done { "checkbox" } else { "square" },
                            13.0,
                            if is_done { t.tx3 } else { t.ac },
                        ))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                toggle_local_todo(this, &path_toggle, l_idx, cx);
                            }),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                open_local_note_at(this, &path_open, Some(l_idx), cx);
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(if is_done { t.tx3 } else { t.tx })
                                .when(is_done, |d| d.line_through())
                                .child(todo.text.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(t.tx3)
                                .truncate()
                                .child(SharedString::from(todo.note_title.clone())),
                        ),
                ),
        )
        .child(icon_button_sized(
            t,
            "trash",
            IconBtnSize::Xs,
            cx.listener(move |this, _, _, cx| {
                delete_local_entry(this, &path_del, Some(l_idx), cx);
            }),
        ))
}

fn render_local_capture_card(
    t: &crate::theme::ActiveTheme,
    cap: &LocalCaptureItem,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let path_open = cap.note_path.clone();
    let path_del = cap.note_path.clone();
    let line_opt = cap.line_index;
    let insert_content = cap.content.clone();
    let meta = match cap.time_label.as_deref() {
        Some(tm) => format!("{} · {tm}", cap.date_label),
        None => cap.date_label.clone(),
    };

    div()
        .flex()
        .flex_col()
        .p(px(7.0))
        .rounded(px(RADIUS_S))
        .bg(t.surface)
        .border_1()
        .border_color(t.border_subtle)
        .hover(|d| d.border_color(t.border_default))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .mb(px(4.0))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(t.tx3)
                        .truncate()
                        .child(SharedString::from(meta)),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(t.ac)
                        .cursor_pointer()
                        .truncate()
                        .child(SharedString::from(cap.note_title.clone()))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                open_local_note_at(this, &path_open, line_opt, cx);
                            }),
                        ),
                ),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx)
                .child(cap.content.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .mt(px(5.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .children(cap.tags.iter().map(|tag| {
                            div()
                                .text_size(px(10.0))
                                .text_color(t.tx3)
                                .child(format!("#{tag}"))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(t.tx3)
                                .cursor_pointer()
                                .hover(|d| d.text_color(t.ac))
                                .child(crate::t!("memos-insert-note"))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        insert_memo_to_active(this, &insert_content, cx);
                                    }),
                                ),
                        )
                        .child(icon_button_sized(
                            t,
                            "trash",
                            IconBtnSize::Xs,
                            cx.listener(move |this, _, _, cx| {
                                delete_local_entry(this, &path_del, line_opt, cx);
                            }),
                        )),
                ),
        )
}

/// Renders the Capture & Todos settings page inside the Settings dialog.
pub fn render_settings_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let vault_root = app.vault.root_dir.clone();
    let inbox_cfg = InboxSettings::load(&vault_root);
    let memos_cfg = load_config(&vault_root);

    let url_input = app.ext.memos.settings_url_input.clone();
    let token_input = app.ext.memos.settings_token_input.clone();
    if let Some(inp) = &url_input {
        inp.update(cx, |i, cx| i.set_theme(t, cx));
    }
    if let Some(inp) = &token_input {
        inp.update(cx, |i, cx| i.set_theme(t, cx));
    }
    if let Some(inp) = &app.ext.memos.stream_file_input {
        inp.update(cx, |i, cx| i.set_theme(t, cx));
    }

    let mode_name = match inbox_cfg.capture_mode {
        CaptureMode::StreamFile => crate::t!("memos-capture-stream-file"),
        CaptureMode::DailyNote => crate::t!("memos-capture-daily-block"),
        CaptureMode::CardNote => crate::t!("memos-capture-card"),
    };
    let scope_name = match inbox_cfg.todo_scope {
        TodoScope::CoreFolders => crate::t!("memos-stream-scope-core"),
        TodoScope::AllNotes => crate::t!("memos-stream-scope-vault"),
    };
    let top_banner = status_banner(
        &t,
        if memos_cfg.enabled {
            "cloud"
        } else {
            "checkbox"
        },
        &crate::t!(if memos_cfg.enabled {
            "memos-status-remote-title"
        } else {
            "memos-status-local-title"
        }),
        Some(&crate::t!(
            "memos-status-sub",
            mode = mode_name.as_str(),
            scope = scope_name.as_str()
        )),
        if memos_cfg.enabled {
            BadgeKind::Ok
        } else {
            BadgeKind::Accent
        },
        if memos_cfg.enabled {
            badge(&t, &crate::t!("memos-badge-enabled"), BadgeKind::Ok)
        } else {
            badge(&t, &crate::t!("memos-badge-local-only"), BadgeKind::Neutral)
        },
    );

    // 1. Local capture mode as 3 semantic tile cards
    let capture_tile = |id: &'static str,
                        mode: CaptureMode,
                        ic: &'static str,
                        tint_kind: BadgeKind,
                        title_key: &'static str,
                        desc_key: &'static str,
                        cx: &mut Context<RustdianApp>| {
        let selected = inbox_cfg.capture_mode == mode;
        div()
            .id(id)
            .flex()
            .flex_1()
            .min_w_0()
            .flex_col()
            .gap(px(8.0))
            .p(px(11.0))
            .rounded(px(10.0))
            .bg(if selected { t.ac_soft } else { t.elevated })
            .border_1()
            .border_color(if selected { t.ac } else { t.border_default })
            .shadow(t.shadow_control())
            .cursor_pointer()
            .hover(|s| s.border_color(t.ac_line))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    let root = this.vault.root_dir.clone();
                    let mut c = InboxSettings::load(&root);
                    c.capture_mode = mode;
                    let _ = c.save(&root);
                    invalidate_cache(this);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(icon_badge_box(&t, ic, tint_kind, 30.0))
                    .when(selected, |d| d.child(icon("check", 14.0, t.ac))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if selected { t.ac } else { t.tx })
                            .child(SharedString::from(crate::t!(title_key))),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(15.5))
                            .text_color(t.tx3)
                            .child(SharedString::from(crate::t!(desc_key))),
                    ),
            )
    };

    let mode_tiles = div()
        .flex()
        .gap(px(8.0))
        .w_full()
        .child(capture_tile(
            "memos-mode-stream",
            CaptureMode::StreamFile,
            "list",
            BadgeKind::Accent,
            "memos-capture-stream-file",
            "memos-capture-stream-desc",
            cx,
        ))
        .child(capture_tile(
            "memos-mode-daily",
            CaptureMode::DailyNote,
            "calendar",
            BadgeKind::Ok,
            "memos-capture-daily-block",
            "memos-capture-daily-desc",
            cx,
        ))
        .child(capture_tile(
            "memos-mode-card",
            CaptureMode::CardNote,
            "file-plus",
            BadgeKind::Warn,
            "memos-capture-card",
            "memos-capture-card-desc",
            cx,
        ));

    let scope_labels = [
        crate::t!("memos-stream-scope-core"),
        crate::t!("memos-stream-scope-vault"),
    ];
    let scope_idx = usize::from(inbox_cfg.todo_scope == TodoScope::AllNotes);
    let scope_seg = segmented(
        &t,
        &scope_labels,
        scope_idx,
        Rc::new(cx.listener(|this, idx: &usize, _, cx| {
            let root = this.vault.root_dir.clone();
            let mut c = InboxSettings::load(&root);
            c.todo_scope = if *idx == 1 {
                TodoScope::AllNotes
            } else {
                TodoScope::CoreFolders
            };
            let _ = c.save(&root);
            invalidate_cache(this);
            cx.notify();
        })),
    );

    let is_stream = inbox_cfg.capture_mode == CaptureMode::StreamFile;
    let mut local_card = setting_card(&t).child(form_block(
        &t,
        &crate::t!("memos-capture-mode"),
        &crate::t!("memos-capture-mode-desc"),
        Some("checkbox"),
        mode_tiles,
        false,
    ));

    if is_stream {
        let preview = inbox_cfg.stream_rel_path(Date::today());
        // Pattern and its localized label; the pattern is the value, `i18n-allow-cjk` marks it
        // because it is written to the settings file, never shown as-is.
        let stream_patterns = [
            // i18n-allow-cjk: stored value, not display text
            "随手记",
            "YYYY-MM",
            "YYYY",
        ];
        let stream_labels = [
            crate::t!("memos-stream-name-single"),
            crate::t!("memos-stream-name-monthly"),
            crate::t!("memos-stream-name-yearly"),
        ];
        let stream_idx = stream_patterns
            .iter()
            .position(|&p| p == inbox_cfg.stream_file)
            .unwrap_or(usize::MAX);
        let stream_seg = segmented(
            &t,
            &stream_labels,
            stream_idx,
            Rc::new(cx.listener(move |this, idx: &usize, _, cx| {
                let Some(&pattern) = stream_patterns.get(*idx) else {
                    return;
                };
                let root = this.vault.root_dir.clone();
                let mut c = InboxSettings::load(&root);
                c.stream_file = pattern.to_string();
                let _ = c.save(&root);
                invalidate_cache(this);
                if let Some(inp) = &this.ext.memos.stream_file_input {
                    inp.update(cx, |i, cx| i.set_text(pattern, cx));
                }
                cx.notify();
            })),
        );
        let preset_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(stream_seg)
            .child(badge(
                &t,
                &crate::t!("memos-stream-current-target", preview = preview),
                BadgeKind::Accent,
            ));

        let stream_input_box = div()
            .w(px(180.0))
            .when_some(app.ext.memos.stream_file_input.clone(), |d, inp| {
                d.child(inp)
            });
        local_card = local_card.child(crate::ui::widgets::controls::form_row_with_extra(
            &t,
            &crate::t!("memos-stream-naming-title"),
            &crate::t!("memos-stream-naming-desc"),
            stream_input_box,
            preset_row,
            false,
        ));
    }

    local_card = local_card.child(form_row(
        &t,
        &crate::t!("memos-todo-scope"),
        &crate::t!("memos-todo-scope-desc"),
        scope_seg,
        true,
    ));

    // 2. Optional Memos enhancement card
    let toggle_btn = toggle(
        &t,
        memos_cfg.enabled,
        cx.listener(move |this, _, _, cx| {
            let root = this.vault.root_dir.clone();
            let mut c = load_config(&root);
            c.enabled = !c.enabled;
            let _ = save_config(&root, &c);
            invalidate_cache(this);
            cx.notify();
        }),
    );

    let mut memos_card = setting_card(&t).child(form_row(
        &t,
        &crate::t!("settings-memos-enabled"),
        &crate::t!("memos-remote-enable-hint"),
        toggle_btn,
        !memos_cfg.enabled,
    ));

    if memos_cfg.enabled {
        let has_url = url_input.is_some();
        let has_token = token_input.is_some();
        if let Some(inp) = url_input {
            memos_card = memos_card.child(form_row(
                &t,
                &crate::t!("settings-memos-url"),
                &crate::t!("memos-remote-url-placeholder"),
                div().w(px(280.0)).flex_none().child(inp),
                !has_token,
            ));
        }
        if let Some(inp) = token_input {
            memos_card = memos_card.child(form_row(
                &t,
                &crate::t!("settings-memos-token"),
                &crate::t!("memos-remote-token-placeholder"),
                div().w(px(280.0)).flex_none().child(inp),
                true,
            ));
        }
        if !has_url && !has_token {
            memos_card = memos_card.child(div());
        }
    }

    let mut root_col = div()
        .flex()
        .flex_col()
        .w_full()
        .pb(px(16.0))
        .child(top_banner)
        .child(section_title_icon(
            &t,
            Some("checkbox"),
            &crate::t!("memos-local-workflow"),
        ))
        .child(local_card)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt(px(14.0))
                .pb(px(6.0))
                .child(
                    section_title_icon(&t, Some("cloud"), &crate::t!("memos-remote-enhancement"))
                        .pt(px(0.0))
                        .pb(px(0.0)),
                )
                .child(if memos_cfg.enabled {
                    badge(&t, &crate::t!("memos-badge-enabled"), BadgeKind::Ok)
                } else {
                    badge(&t, &crate::t!("memos-badge-local-only"), BadgeKind::Neutral)
                }),
        )
        .child(memos_card);

    if memos_cfg.enabled {
        if app.ext.memos.loading {
            root_col = root_col.child(div().mt(px(8.0)).child(loading_banner(
                &t,
                "memos-sync-loading",
                &crate::t!("memos-status-syncing"),
                None,
            )));
        }
        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .mt(px(12.0))
            .child(button_loading(
                &t,
                "memos-save-spin",
                &crate::t!(if app.ext.memos.loading {
                    "memos-status-syncing"
                } else {
                    "memos-remote-save"
                }),
                ButtonKind::Primary,
                ButtonSize::Medium,
                app.ext.memos.loading,
                Some("check"),
                cx.listener(move |this, _, _, cx| {
                    let root = this.vault.root_dir.clone();
                    let mut c = load_config(&root);
                    if let Some(inp) = &this.ext.memos.settings_url_input {
                        c.base_url = inp.read(cx).text().trim().to_string();
                    }
                    let _ = save_config(&root, &c);
                    invalidate_cache(this);

                    if let Some(inp) = &this.ext.memos.settings_token_input {
                        let tok = inp.read(cx).text().trim().to_string();
                        let _ = save_token(&tok);
                    }

                    this.toast(
                        ToastKind::Info,
                        crate::t!("memos-toast-remote-settings-saved"),
                    );
                    refresh(this, cx);
                    cx.notify();
                }),
            ));
        root_col = root_col.child(footer);
    }

    root_col.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_todo_prefix_normalization() {
        assert_eq!(
            inbox::format_capture_entry("09:00", "买牛奶", true),
            "- [ ] 买牛奶"
        );
        assert_eq!(
            inbox::format_capture_entry("09:00", "- [ ] 买牛奶", true),
            "- [ ] 买牛奶"
        );
        assert_eq!(
            inbox::format_capture_entry("09:00", "闪念笔记", false),
            "- 09:00 闪念笔记"
        );
    }

    #[test]
    fn test_memo_tag_toggle_and_filter() {
        let mut state = State::default();
        assert_eq!(state.tab, Tab::Todos);
        assert!(state.selected_tag.is_none());
        let tag = "工作".to_string();
        state.selected_tag = Some(tag.clone());
        assert_eq!(state.selected_tag.as_deref(), Some("工作"));
    }
}
