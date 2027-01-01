//! Optional self-hosted Miniflux RSS reader & Markdown clipper (off by default).
//!
//! Credentials live exclusively in user-level `credentials.toml` under `[miniflux.default]`.
//! Vault configuration lives in `<vault>/.jiyue/config.toml` under `[miniflux]`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{
    AnyElement, ClipboardItem, Context, Div, Entity, FontWeight, IntoElement, KeyDownEvent,
    MouseButton, ScrollHandle, SharedString, Subscription, div, prelude::*, px,
};
use jiyue_core::config::credentials::{self, MINIFLUX_TABLE};
use jiyue_core::daily::Date;
use jiyue_core::fsops;
use jiyue_core::inbox::InboxSettings;
use jiyue_miniflux::{
    Category, ClipOptions, DEFAULT_CLIP_FOLDER, Entry, EntryFilter, Feed, MinifluxClient,
    MinifluxConfig, html_to_markdown, normalize_folder, note_has_miniflux_id,
    render_clipped_markdown, rewrite_markdown_images, sanitize_filename_stem,
};

use crate::theme::{RADIUS_L, RADIUS_M, RADIUS_S};
use crate::ui::ai_ui;
use crate::ui::attach_ui;
use crate::ui::ext::{ExtCommand, ExtEvent, PaletteCommand, ToastKind};
use crate::ui::files_ui;
use crate::ui::icons::icon;
use crate::ui::inline;
use crate::ui::miniflux_reader::{self, RemoteImageState};
use crate::ui::settings;
use crate::ui::sidebar::SidebarTab;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, ButtonSize, IconBtnSize, badge, button_loading, button_sized,
    callout_banner, choice_chip, empty_state, form_row, form_row_with_extra, icon_button_loading,
    icon_button_sized, icon_toggle_button, indeterminate_progress_bar, loading_banner, search_bar,
    section_title_icon, segmented, segmented_full, selectable_row, setting_card, status_banner,
    toggle,
};
use crate::ui::widgets::line_input::{LineInput, LineInputEvent};
use crate::ui::widgets::overlay::{self, tooltip};
use crate::{AppCommand, RustdianApp, ViewportMode};

const PAGE_LIMIT: usize = 50;

/// Active filter tab in the Miniflux sidebar feed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterTab {
    #[default]
    Unread,
    Starred,
    All,
}

/// Connection test status shown on the Miniflux settings page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TestState {
    #[default]
    Idle,
    Testing,
    Ok(String),
    Err(String),
}

/// Commands dispatched through `ExtCommand::Miniflux`.
#[derive(Debug, Clone)]
pub enum Command {
    Open,
    Refresh,
}

/// Scope for the "mark all as read" confirmation dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkAllScope {
    Feed { id: i64, title: String },
    Category { id: i64, title: String },
    All,
}

/// Module state owned by `ExtState::miniflux`.
pub struct State {
    pub filter_tab: FilterTab,
    pub selected_category: Option<i64>,
    pub selected_feed: Option<i64>,
    pub search_query: String,
    pub search_input: Option<Entity<LineInput>>,
    pub _search_sub: Option<Subscription>,
    pub categories: Vec<Category>,
    pub feeds: Vec<Feed>,
    pub entries: Vec<Entry>,
    pub total: usize,
    pub selected_entry_id: Option<i64>,
    /// Full HTML fetched via `GET /v1/entries/{id}/fetch-content`.
    pub fetched_full_content: HashMap<i64, String>,
    /// Cached cleaned Markdown per entry id: `(is_full_content, markdown)`.
    pub markdown_cache: RefCell<HashMap<i64, (bool, String)>>,
    /// Cached remote article images keyed by image URL.
    pub image_cache: HashMap<String, RemoteImageState>,
    /// Optional on-demand AI summaries keyed by entry id.
    pub ai_summaries: HashMap<i64, String>,
    pub ai_summarizing_id: Option<i64>,
    pub clipping_entry_id: Option<i64>,
    pub marking_all_read: bool,
    pub mark_all_confirm: Option<MarkAllScope>,
    pub loading: bool,
    pub loading_more: bool,
    pub fetching_content_id: Option<i64>,
    pub refreshing_server: bool,
    pub error: Option<String>,
    pub list_scroll: ScrollHandle,
    pub reader_scroll: ScrollHandle,
    pub settings_url_input: Option<Entity<LineInput>>,
    pub settings_token_input: Option<Entity<LineInput>>,
    pub settings_folder_input: Option<Entity<LineInput>>,
    pub _folder_sub: Option<Subscription>,
    pub test_state: TestState,
    pub(crate) cached_config: RefCell<Option<(PathBuf, MinifluxConfig)>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            filter_tab: FilterTab::Unread,
            selected_category: None,
            selected_feed: None,
            search_query: String::new(),
            search_input: None,
            _search_sub: None,
            categories: Vec::new(),
            feeds: Vec::new(),
            entries: Vec::new(),
            total: 0,
            selected_entry_id: None,
            fetched_full_content: HashMap::new(),
            markdown_cache: RefCell::new(HashMap::new()),
            image_cache: HashMap::new(),
            ai_summaries: HashMap::new(),
            ai_summarizing_id: None,
            clipping_entry_id: None,
            marking_all_read: false,
            mark_all_confirm: None,
            loading: false,
            loading_more: false,
            fetching_content_id: None,
            refreshing_server: false,
            error: None,
            list_scroll: ScrollHandle::default(),
            reader_scroll: ScrollHandle::default(),
            settings_url_input: None,
            settings_token_input: None,
            settings_folder_input: None,
            _folder_sub: None,
            test_state: TestState::Idle,
            cached_config: RefCell::new(None),
        }
    }
}

/// Drops the cached `[miniflux]` config for the active vault.
pub fn invalidate_cache(app: &RustdianApp) {
    *app.ext.miniflux.cached_config.borrow_mut() = None;
}

/// Returns the cached `[miniflux]` config for the current vault.
pub fn cached_config(app: &RustdianApp) -> MinifluxConfig {
    let root = &app.vault.root_dir;
    {
        let cache = app.ext.miniflux.cached_config.borrow();
        if let Some((cached_root, cfg)) = cache.as_ref()
            && cached_root == root
        {
            return cfg.clone();
        }
    }
    let cfg = load_config(root);
    *app.ext.miniflux.cached_config.borrow_mut() = Some((root.clone(), cfg.clone()));
    cfg
}

/// Fast check used by the sidebar rail to hide Miniflux completely when disabled.
pub fn is_enabled(app: &RustdianApp) -> bool {
    cached_config(app).enabled
}

/// Loads the `[miniflux]` section from `<vault>/.jiyue/config.toml`.
pub fn load_config(root: &Path) -> MinifluxConfig {
    let loaded: jiyue_core::config::Loaded<MinifluxConfig> = jiyue_core::config::load_section(
        &jiyue_core::config::vault_file(root, jiyue_core::config::VAULT_CONFIG_FILE),
        "miniflux",
    );
    loaded.value
}

/// Saves the `[miniflux]` section to `<vault>/.jiyue/config.toml`.
pub fn save_config(root: &Path, cfg: &MinifluxConfig) -> Result<(), String> {
    jiyue_core::config::save_section(
        &jiyue_core::config::vault_file(root, jiyue_core::config::VAULT_CONFIG_FILE),
        "miniflux",
        cfg,
        jiyue_core::config::templates::VAULT_CONFIG,
        &[],
    )
}

/// Reads the raw stored API token (without resolving `env:` / `cmd:`) for the settings field.
pub fn load_raw_token() -> String {
    let creds = credentials::load();
    creds
        .value
        .miniflux
        .get("default")
        .map(|c| c.api_key.clone())
        .unwrap_or_default()
}

/// Reads and resolves the API token from `credentials.toml` (supports `env:` and `cmd:`).
pub fn load_token() -> Result<Option<String>, String> {
    let raw = load_raw_token();
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let secret = jiyue_core::config::secret::resolve_secret(&raw).map_err(|e| e.to_string())?;
    Ok(Some(secret.expose().to_string()))
}

/// Persists the API token solely inside user-level `credentials.toml`.
pub fn save_token(token: &str) -> Result<(), String> {
    let path = credentials::path();
    credentials::write_field(&path, MINIFLUX_TABLE, "default", "api_key", Some(token)).map(|_| ())
}

fn create_client(vault_root: &Path) -> Result<Option<MinifluxClient>, String> {
    let cfg = load_config(vault_root);
    if !cfg.enabled || cfg.base_url.trim().is_empty() {
        return Ok(None);
    }
    let token = load_token()?;
    let client = MinifluxClient::new(&cfg.base_url, token.as_deref()).map_err(|e| e.to_string())?;
    Ok(Some(client))
}

/// Initializes inputs and starts silent background sync only when explicitly enabled.
pub fn init(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let t = app.theme;
    let search_input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, crate::t!("miniflux-search-placeholder"));
        inp.set_theme(t, cx);
        inp.set_borderless(true, cx);
        inp
    });
    let search_sub = cx.subscribe(
        &search_input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| match ev {
            LineInputEvent::Changed(text) => {
                this.ext.miniflux.search_query = text.clone();
                if text.trim().is_empty() {
                    refresh_entries(this, false, cx);
                }
                cx.notify();
            }
            LineInputEvent::Submit(text) => {
                this.ext.miniflux.search_query = text.clone();
                refresh_entries(this, false, cx);
                cx.notify();
            }
            LineInputEvent::Cancel => {
                this.ext.miniflux.search_query.clear();
                if let Some(inp) = &this.ext.miniflux.search_input {
                    inp.update(cx, |i, cx| i.set_text("", cx));
                }
                refresh_entries(this, false, cx);
                cx.notify();
            }
        },
    );
    app.ext.miniflux._search_sub = Some(search_sub);
    app.ext.miniflux.search_input = Some(search_input);

    let cfg = load_config(&app.vault.root_dir);
    let raw_token = load_raw_token();
    let url_input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, "https://rss.example.com");
        inp.set_theme(t, cx);
        inp.set_text(&cfg.base_url, cx);
        inp
    });
    let token_input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, "API Token");
        inp.set_theme(t, cx);
        inp.set_password(true, cx);
        inp.set_text(&raw_token, cx);
        inp
    });
    let folder_input = cx.new(|cx| {
        let mut inp = LineInput::new(cx, DEFAULT_CLIP_FOLDER);
        inp.set_theme(t, cx);
        inp.set_text(&cfg.clip_folder, cx);
        inp
    });
    let folder_sub = cx.subscribe(
        &folder_input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| {
            if let LineInputEvent::Changed(text) | LineInputEvent::Submit(text) = ev {
                let normalized = normalize_folder(text, DEFAULT_CLIP_FOLDER);
                if !normalized.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut c = load_config(&root);
                    c.clip_folder = normalized;
                    let _ = save_config(&root, &c);
                    invalidate_cache(this);
                    cx.notify();
                }
            }
        },
    );
    app.ext.miniflux.settings_url_input = Some(url_input);
    app.ext.miniflux.settings_token_input = Some(token_input);
    app.ext.miniflux.settings_folder_input = Some(folder_input);
    app.ext.miniflux._folder_sub = Some(folder_sub);

    if cfg.enabled && !cfg.base_url.trim().is_empty() {
        refresh_all(app, true, cx);
    }

    cx.spawn(async move |this, cx| {
        let mut elapsed_secs: u64 = 0;
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(60))
                .await;
            elapsed_secs = elapsed_secs.saturating_add(60);
            let alive = this.update(cx, |app, cx| {
                let cfg = cached_config(app);
                if !cfg.enabled || cfg.base_url.trim().is_empty() || cfg.auto_refresh_secs == 0 {
                    elapsed_secs = 0;
                    return;
                }
                if elapsed_secs >= cfg.auto_refresh_secs {
                    elapsed_secs = 0;
                    refresh_all(app, true, cx);
                }
            });
            if alive.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Keeps embedded inputs themed and invalidates config cache on `.jiyue/` updates.
pub fn on_event(app: &mut RustdianApp, ev: &ExtEvent, cx: &mut Context<RustdianApp>) {
    match ev {
        ExtEvent::VaultFilesChanged(paths) => {
            if paths.iter().any(|p| p.starts_with(".jiyue/")) {
                invalidate_cache(app);
            }
        }
        ExtEvent::ThemeChanged => {
            let t = app.theme;
            for inp in [
                &app.ext.miniflux.search_input,
                &app.ext.miniflux.settings_url_input,
                &app.ext.miniflux.settings_token_input,
                &app.ext.miniflux.settings_folder_input,
            ]
            .into_iter()
            .flatten()
            {
                inp.update(cx, |i, cx| i.set_theme(t, cx));
            }
        }
        _ => {}
    }
}

/// Palette commands contributed by Miniflux integration.
pub fn palette_commands() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            label: "打开 Miniflux 订阅", // i18n-allow-cjk: palette command label matching sibling modules
            icon: "rss",
            shortcut: "",
            command: AppCommand::Ext(ExtCommand::Miniflux(Command::Open)),
        },
        PaletteCommand {
            label: "刷新 Miniflux 订阅", // i18n-allow-cjk: palette command label matching sibling modules
            icon: "refresh",
            shortcut: "",
            command: AppCommand::Ext(ExtCommand::Miniflux(Command::Refresh)),
        },
    ]
}

/// Runs a `Command` dispatched via `ExtCommand::Miniflux`.
pub fn run(app: &mut RustdianApp, cmd: Command, cx: &mut Context<RustdianApp>) {
    if !is_enabled(app) {
        app.toast(ToastKind::Info, crate::t!("miniflux-toast-disabled"));
        app.settings.category = settings::CAT_MINIFLUX;
        app.run_command(AppCommand::OpenSettings);
        cx.notify();
        return;
    }
    match cmd {
        Command::Open => {
            app.left_sidebar_open = true;
            app.sidebar_tab = SidebarTab::Miniflux;
            if app.ext.miniflux.selected_entry_id.is_some() {
                app.viewport_mode = ViewportMode::Miniflux;
            }
            if app.ext.miniflux.entries.is_empty() && !app.ext.miniflux.loading {
                refresh_all(app, false, cx);
            }
        }
        Command::Refresh => {
            refresh_all(app, false, cx);
        }
    }
    cx.notify();
}

fn current_filter(app: &RustdianApp, offset: usize) -> EntryFilter {
    let status = match app.ext.miniflux.filter_tab {
        FilterTab::Unread => Some("unread".to_string()),
        FilterTab::Starred | FilterTab::All => None,
    };
    let starred = match app.ext.miniflux.filter_tab {
        FilterTab::Starred => Some(true),
        _ => None,
    };
    let search = {
        let q = app.ext.miniflux.search_query.trim();
        if q.is_empty() {
            None
        } else {
            Some(q.to_string())
        }
    };
    EntryFilter {
        status,
        starred,
        category_id: app.ext.miniflux.selected_category,
        feed_id: app.ext.miniflux.selected_feed,
        search,
        limit: PAGE_LIMIT,
        offset,
    }
}

/// Fetches categories, feeds, and the first page of filtered entries.
pub fn refresh_all(app: &mut RustdianApp, silent: bool, cx: &mut Context<RustdianApp>) {
    let root = app.vault.root_dir.clone();
    let client = match create_client(&root) {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(err) => {
            if !silent {
                app.ext.miniflux.error = Some(err.clone());
                app.toast(ToastKind::Error, err);
                cx.notify();
            }
            return;
        }
    };
    let filter = current_filter(app, 0);
    if !silent {
        app.ext.miniflux.loading = true;
        app.ext.miniflux.error = None;
        cx.notify();
    }

    cx.spawn(async move |this, cx| {
        let res = cx
            .background_executor()
            .spawn(async move {
                let cats = client.list_categories_blocking()?;
                let feeds = client.list_feeds_blocking()?;
                let entries = client.list_entries_blocking(&filter)?;
                Ok::<_, jiyue_miniflux::MinifluxError>((cats, feeds, entries))
            })
            .await;

        let _ = this.update(cx, |app, cx| {
            app.ext.miniflux.loading = false;
            match res {
                Ok((cats, feeds, page)) => {
                    app.ext.miniflux.categories = cats;
                    app.ext.miniflux.feeds = feeds;
                    app.ext.miniflux.total = page.total;
                    app.ext.miniflux.entries = page.entries;
                    app.ext.miniflux.error = None;
                    app.ext.miniflux.markdown_cache.borrow_mut().clear();
                    sync_selected_after_refresh(app, cx);
                }
                Err(e) => {
                    let msg = e.to_string();
                    app.ext.miniflux.error = Some(msg.clone());
                    if !silent {
                        app.toast(
                            ToastKind::Error,
                            crate::t!("miniflux-toast-refresh-failed", error = msg),
                        );
                    }
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Fetches entries for the active filter (either replacing or appending for pagination).
pub fn refresh_entries(app: &mut RustdianApp, append: bool, cx: &mut Context<RustdianApp>) {
    let root = app.vault.root_dir.clone();
    let client = match create_client(&root) {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(err) => {
            app.ext.miniflux.error = Some(err.clone());
            app.toast(ToastKind::Error, err);
            cx.notify();
            return;
        }
    };
    let offset = if append {
        app.ext.miniflux.entries.len()
    } else {
        0
    };
    let filter = current_filter(app, offset);
    if append {
        app.ext.miniflux.loading_more = true;
    } else {
        app.ext.miniflux.loading = true;
        app.ext.miniflux.error = None;
    }
    cx.notify();

    cx.spawn(async move |this, cx| {
        let res = cx
            .background_executor()
            .spawn(async move { client.list_entries_blocking(&filter) })
            .await;

        let _ = this.update(cx, |app, cx| {
            app.ext.miniflux.loading = false;
            app.ext.miniflux.loading_more = false;
            match res {
                Ok(page) => {
                    app.ext.miniflux.total = page.total;
                    if append {
                        for entry in page.entries {
                            if !app.ext.miniflux.entries.iter().any(|e| e.id == entry.id) {
                                app.ext.miniflux.entries.push(entry);
                            }
                        }
                    } else {
                        app.ext.miniflux.entries = page.entries;
                        app.ext.miniflux.markdown_cache.borrow_mut().clear();
                        sync_selected_after_refresh(app, cx);
                    }
                    app.ext.miniflux.error = None;
                }
                Err(e) => {
                    let msg = e.to_string();
                    app.ext.miniflux.error = Some(msg.clone());
                    app.toast(
                        ToastKind::Error,
                        crate::t!("miniflux-toast-refresh-failed", error = msg),
                    );
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// Triggers `PUT /v1/feeds/refresh` on the Miniflux server, then reloads entries.
fn trigger_server_refresh(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let root = app.vault.root_dir.clone();
    let client = match create_client(&root) {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(err) => {
            app.toast(ToastKind::Error, err);
            cx.notify();
            return;
        }
    };
    app.ext.miniflux.refreshing_server = true;
    cx.notify();

    cx.spawn(async move |this, cx| {
        let res = cx
            .background_executor()
            .spawn(async move { client.refresh_all_feeds_blocking() })
            .await;
        let _ = this.update(cx, |app, cx| {
            app.ext.miniflux.refreshing_server = false;
            match res {
                Ok(()) => {
                    app.toast(
                        ToastKind::Success,
                        crate::t!("miniflux-toast-refresh-triggered"),
                    );
                    refresh_all(app, false, cx);
                }
                Err(e) => {
                    app.toast(
                        ToastKind::Error,
                        crate::t!("miniflux-toast-refresh-failed", error = e.to_string()),
                    );
                }
            }
            cx.notify();
        });
    })
    .detach();
}

fn toggle_entry_read(app: &mut RustdianApp, entry_id: i64, cx: &mut Context<RustdianApp>) {
    let Some(pos) = app
        .ext
        .miniflux
        .entries
        .iter()
        .position(|e| e.id == entry_id)
    else {
        return;
    };
    let old_status = app.ext.miniflux.entries[pos].status.clone();
    let new_status = if app.ext.miniflux.entries[pos].is_unread() {
        "read"
    } else {
        "unread"
    };
    app.ext.miniflux.entries[pos].status = new_status.to_string();
    cx.notify();

    let root = app.vault.root_dir.clone();
    let client = match create_client(&root) {
        Ok(Some(c)) => c,
        _ => return,
    };
    let status_owned = new_status.to_string();
    cx.spawn(async move |this, cx| {
        let res = cx
            .background_executor()
            .spawn(async move { client.set_entries_status_blocking(&[entry_id], &status_owned) })
            .await;
        if let Err(e) = res {
            let _ = this.update(cx, |app, cx| {
                if let Some(item) = app
                    .ext
                    .miniflux
                    .entries
                    .iter_mut()
                    .find(|x| x.id == entry_id)
                {
                    item.status = old_status;
                }
                app.toast(
                    ToastKind::Error,
                    crate::t!("miniflux-toast-status-failed", error = e.to_string()),
                );
                cx.notify();
            });
        }
    })
    .detach();
}

fn toggle_entry_star(app: &mut RustdianApp, entry_id: i64, cx: &mut Context<RustdianApp>) {
    let Some(pos) = app
        .ext
        .miniflux
        .entries
        .iter()
        .position(|e| e.id == entry_id)
    else {
        return;
    };
    let old_star = app.ext.miniflux.entries[pos].starred;
    app.ext.miniflux.entries[pos].starred = !old_star;
    cx.notify();

    let root = app.vault.root_dir.clone();
    let client = match create_client(&root) {
        Ok(Some(c)) => c,
        _ => return,
    };
    cx.spawn(async move |this, cx| {
        let res = cx
            .background_executor()
            .spawn(async move { client.toggle_bookmark_blocking(entry_id) })
            .await;
        if let Err(e) = res {
            let _ = this.update(cx, |app, cx| {
                if let Some(item) = app
                    .ext
                    .miniflux
                    .entries
                    .iter_mut()
                    .find(|x| x.id == entry_id)
                {
                    item.starred = old_star;
                }
                app.toast(
                    ToastKind::Error,
                    crate::t!("miniflux-toast-star-failed", error = e.to_string()),
                );
                cx.notify();
            });
        }
    })
    .detach();
}

fn fetch_full_content(app: &mut RustdianApp, entry_id: i64, cx: &mut Context<RustdianApp>) {
    let root = app.vault.root_dir.clone();
    let client = match create_client(&root) {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(err) => {
            app.toast(ToastKind::Error, err);
            cx.notify();
            return;
        }
    };
    if app.ext.miniflux.fetching_content_id == Some(entry_id) {
        return;
    }
    app.ext.miniflux.fetching_content_id = Some(entry_id);
    cx.notify();

    cx.spawn(async move |this, cx| {
        let res = cx
            .background_executor()
            .spawn(async move { client.fetch_entry_content_blocking(entry_id) })
            .await;
        let _ = this.update(cx, |app, cx| {
            if app.ext.miniflux.fetching_content_id == Some(entry_id) {
                app.ext.miniflux.fetching_content_id = None;
            }
            match res {
                Ok(html) if !html.trim().is_empty() => {
                    app.ext.miniflux.fetched_full_content.insert(entry_id, html);
                    app.ext
                        .miniflux
                        .markdown_cache
                        .borrow_mut()
                        .remove(&entry_id);
                    if let Some(entry) = app
                        .ext
                        .miniflux
                        .entries
                        .iter()
                        .find(|e| e.id == entry_id)
                        .cloned()
                    {
                        let md = entry_markdown(app, &entry);
                        miniflux_reader::prefetch_entry_images(app, &md, cx);
                    }
                    app.toast(ToastKind::Success, crate::t!("miniflux-toast-full-loaded"));
                }
                Ok(_) => {
                    app.toast(
                        ToastKind::Warn,
                        crate::t!("miniflux-toast-full-failed", error = "empty content"),
                    );
                }
                Err(e) => {
                    app.toast(
                        ToastKind::Error,
                        crate::t!("miniflux-toast-full-failed", error = e.to_string()),
                    );
                }
            }
            cx.notify();
        });
    })
    .detach();
}

fn entry_markdown(app: &RustdianApp, entry: &Entry) -> String {
    let full = app.ext.miniflux.fetched_full_content.get(&entry.id);
    let is_full = full.is_some();
    if let Some((cached_full, md)) = app.ext.miniflux.markdown_cache.borrow().get(&entry.id)
        && *cached_full == is_full
    {
        return md.clone();
    }
    let html = full.map(String::as_str).unwrap_or(&entry.content);
    let base = (!entry.url.trim().is_empty()).then_some(entry.url.trim());
    let md = html_to_markdown(html, base);
    app.ext
        .miniflux
        .markdown_cache
        .borrow_mut()
        .insert(entry.id, (is_full, md.clone()));
    md
}

fn request_ai_summary(app: &mut RustdianApp, entry_id: i64, cx: &mut Context<RustdianApp>) {
    let Some(entry) = app
        .ext
        .miniflux
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .cloned()
    else {
        return;
    };
    if !app.ext.ai.config.enabled
        || ai_ui::effective_config(&app.ext.ai)
            .chat_provider()
            .is_none()
    {
        // `oneshot` surfaces the exact warning toast when AI is disabled or missing a provider.
        let body = entry_markdown(app, &entry);
        let (cut, _) = ai_ui::context::cut_chars(&body, ai_ui::notes::MAX_NOTE_CHARS);
        let prompt = jiyue_ai::prompts::summarize(&cut);
        ai_ui::chat::oneshot(app, prompt.messages, cx, |_, _, _| {});
        return;
    }

    let body = entry_markdown(app, &entry);
    let (cut, _) = ai_ui::context::cut_chars(&body, ai_ui::notes::MAX_NOTE_CHARS);
    let prompt = jiyue_ai::prompts::summarize(&cut);
    app.ext.miniflux.ai_summarizing_id = Some(entry_id);
    cx.notify();

    ai_ui::chat::oneshot(app, prompt.messages, cx, move |app, result, cx| {
        if app.ext.miniflux.ai_summarizing_id == Some(entry_id) {
            app.ext.miniflux.ai_summarizing_id = None;
        }
        match result {
            Ok(text) => {
                let clean = jiyue_ai::prompts::clean_output(&text);
                if !clean.is_empty() {
                    app.ext.miniflux.ai_summaries.insert(entry_id, clean);
                }
            }
            Err(e) => {
                app.toast(
                    ToastKind::Error,
                    crate::t!("miniflux-ai-summary-failed", error = e.to_string()),
                );
            }
        }
        cx.notify();
    });
}

fn find_clipped_note_index(app: &RustdianApp, entry_id: i64) -> Option<usize> {
    app.vault
        .notes
        .iter()
        .position(|n| note_has_miniflux_id(n.content(), entry_id))
}

fn allocate_clip_rel_path(
    root: &Path,
    folder: &str,
    title: &str,
    entry_id: i64,
) -> Result<String, String> {
    let clean_dir = normalize_folder(folder, DEFAULT_CLIP_FOLDER);
    let stem = sanitize_filename_stem(title, entry_id);
    for n in 0..1000u32 {
        let candidate = if n == 0 {
            format!("{stem}.md")
        } else {
            format!("{stem} {n}.md")
        };
        let rel = if clean_dir.is_empty() {
            candidate
        } else {
            format!("{clean_dir}/{candidate}")
        };
        fsops::safe_rel_path(&rel).map_err(|e| e.to_string())?;
        if !root.join(&rel).exists() {
            return Ok(rel);
        }
    }
    let fallback = if clean_dir.is_empty() {
        format!("miniflux-{entry_id}.md")
    } else {
        format!("{clean_dir}/miniflux-{entry_id}.md")
    };
    fsops::safe_rel_path(&fallback).map_err(|e| e.to_string())?;
    Ok(fallback)
}

fn clip_entry(app: &mut RustdianApp, entry_id: i64, cx: &mut Context<RustdianApp>) {
    if app.ext.miniflux.clipping_entry_id.is_some() {
        return;
    }
    if let Some(idx) = find_clipped_note_index(app, entry_id) {
        app.viewport_mode = ViewportMode::Editor;
        app.open_note_by_index(idx);
        app.toast(ToastKind::Info, crate::t!("miniflux-toast-already-clipped"));
        cx.notify();
        return;
    }

    let Some(entry) = app
        .ext
        .miniflux
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .cloned()
    else {
        return;
    };

    let root = app.vault.root_dir.clone();
    let cfg = cached_config(app);
    let folder = if cfg.clip_folder.trim().is_empty() {
        let inbox = InboxSettings::load(&root);
        if inbox.folder.trim().is_empty() {
            DEFAULT_CLIP_FOLDER.to_string()
        } else {
            inbox.folder
        }
    } else {
        cfg.clip_folder.clone()
    };

    let rel = match allocate_clip_rel_path(&root, &folder, &entry.title, entry.id) {
        Ok(r) => r,
        Err(err) => {
            app.toast(
                ToastKind::Error,
                crate::t!("miniflux-toast-clip-failed", error = err),
            );
            cx.notify();
            return;
        }
    };

    let body_md = entry_markdown(app, &entry);
    let today = Date::today();
    let opts = ClipOptions {
        folder: folder.clone(),
        clipped_date: format!("{:04}-{:02}-{:02}", today.year, today.month, today.day),
        ai_summary: app.ext.miniflux.ai_summaries.get(&entry.id).cloned(),
    };
    let attach_settings = app.ext.attach.settings.clone();
    let now = attach_ui::import::now_stamp();
    let mut name_taken: HashSet<String> = app
        .ext
        .attach
        .files
        .files
        .iter()
        .map(|f| attach_ui::resolve::basename(f).to_string())
        .collect();
    let download_images = cfg.clip_download_images;
    let mark_read_on_clip = cfg.mark_read_on_clip;
    let open_after_clip = cfg.open_after_clip;
    let entry_id = entry.id;
    let was_unread = entry.is_unread();

    app.ext.miniflux.clipping_entry_id = Some(entry_id);
    cx.notify();

    cx.spawn(async move |this, cx| {
        let task_res = cx
            .background_executor()
            .spawn(async move {
                let mut saved_images = 0usize;
                let final_body = if download_images {
                    let mut url_map: HashMap<String, Option<String>> = HashMap::new();
                    let mut seq = 0usize;
                    let (rewritten, count) = rewrite_markdown_images(&body_md, |_alt, url| {
                        if let Some(cached) = url_map.get(url) {
                            return cached.clone();
                        }
                        let localized = (|| {
                            let (bytes, ext) = miniflux_reader::load_or_fetch_image_bytes(url)?;
                            seq += 1;
                            let suggested = format!("rss-{}-{seq}.{ext}", entry.id);
                            let plan = jiyue_md::attach::plan_import_checked(
                                &attach_settings,
                                &rel,
                                Some(&suggested),
                                &bytes,
                                now,
                                &|r| fs::read(root.join(r)).ok(),
                                &|f| name_taken.contains(f),
                            );
                            jiyue_md::attach::write_import(&root, &plan, &bytes).ok()?;
                            let fname = attach_ui::resolve::basename(&plan.dest_rel).to_string();
                            name_taken.insert(fname);
                            Some(plan.link_text)
                        })();
                        url_map.insert(url.to_string(), localized.clone());
                        localized
                    });
                    saved_images = count;
                    rewritten
                } else {
                    body_md
                };

                let doc = render_clipped_markdown(&entry, &final_body, &opts);
                let abs = root.join(&rel);
                if let Some(parent) = abs.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fsops::write_atomic(&abs, doc.as_bytes()).map_err(|e| e.to_string())?;
                Ok::<_, String>((rel, doc, saved_images))
            })
            .await;

        let _ = this.update(cx, |app, cx| {
            app.ext.miniflux.clipping_entry_id = None;
            match task_res {
                Ok((rel, doc, saved_images)) => {
                    app.ext.files.last_written.insert(rel.clone(), doc);
                    files_ui::actions::reload(app, &[], cx);
                    if saved_images > 0 {
                        app.toast(
                            ToastKind::Success,
                            crate::t!(
                                "miniflux-toast-clipped-images",
                                path = rel.as_str(),
                                count = saved_images
                            ),
                        );
                    } else {
                        app.toast(
                            ToastKind::Success,
                            crate::t!("miniflux-toast-clipped", path = rel.as_str()),
                        );
                    }

                    if mark_read_on_clip && was_unread {
                        toggle_entry_read(app, entry_id, cx);
                    }

                    if open_after_clip && let Some(idx) = app.note_index(&rel) {
                        app.viewport_mode = ViewportMode::Editor;
                        app.open_note_by_index(idx);
                    }
                }
                Err(err) => {
                    app.toast(
                        ToastKind::Error,
                        crate::t!("miniflux-toast-clip-failed", error = err),
                    );
                }
            }
            cx.notify();
        });
    })
    .detach();
}

fn current_mark_all_scope(app: &RustdianApp) -> MarkAllScope {
    if let Some(fid) = app.ext.miniflux.selected_feed {
        let title = app
            .ext
            .miniflux
            .feeds
            .iter()
            .find(|f| f.id == fid)
            .map(|f| f.title.clone())
            .unwrap_or_else(|| fid.to_string());
        return MarkAllScope::Feed { id: fid, title };
    }
    if let Some(cid) = app.ext.miniflux.selected_category {
        let title = app
            .ext
            .miniflux
            .categories
            .iter()
            .find(|c| c.id == cid)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| cid.to_string());
        return MarkAllScope::Category { id: cid, title };
    }
    MarkAllScope::All
}

fn execute_mark_all_read(
    app: &mut RustdianApp,
    scope: MarkAllScope,
    cx: &mut Context<RustdianApp>,
) {
    if app.ext.miniflux.marking_all_read {
        return;
    }
    let root = app.vault.root_dir.clone();
    let client = match create_client(&root) {
        Ok(Some(c)) => c,
        Ok(None) => {
            app.toast(ToastKind::Warn, crate::t!("miniflux-toast-need-config"));
            cx.notify();
            return;
        }
        Err(err) => {
            app.toast(
                ToastKind::Error,
                crate::t!("miniflux-toast-mark-all-failed", error = err),
            );
            cx.notify();
            return;
        }
    };
    app.ext.miniflux.marking_all_read = true;
    app.ext.miniflux.mark_all_confirm = None;
    cx.notify();

    cx.spawn(async move |this, cx| {
        let res = cx
            .background_executor()
            .spawn(async move {
                match scope {
                    MarkAllScope::Feed { id, .. } => client.mark_feed_entries_read_blocking(id),
                    MarkAllScope::Category { id, .. } => {
                        client.mark_category_entries_read_blocking(id)
                    }
                    MarkAllScope::All => {
                        let me = client.me_blocking()?;
                        client.mark_user_entries_read_blocking(me.id)
                    }
                }
            })
            .await;

        let _ = this.update(cx, |app, cx| {
            app.ext.miniflux.marking_all_read = false;
            match res {
                Ok(()) => {
                    app.toast(
                        ToastKind::Success,
                        crate::t!("miniflux-toast-marked-all-read"),
                    );
                    refresh_entries(app, false, cx);
                }
                Err(err) => {
                    app.toast(
                        ToastKind::Error,
                        crate::t!("miniflux-toast-mark-all-failed", error = err.to_string()),
                    );
                }
            }
            cx.notify();
        });
    })
    .detach();
}

/// True while the Miniflux confirmation modal is open.
pub fn overlay_open(app: &RustdianApp) -> bool {
    app.ext.miniflux.mark_all_confirm.is_some()
}

/// Renders the confirmation modal for marking all entries as read.
pub fn overlays(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Vec<AnyElement> {
    let Some(scope) = app.ext.miniflux.mark_all_confirm.clone() else {
        return Vec::new();
    };
    let t = app.theme;
    let desc = match &scope {
        MarkAllScope::All => crate::t!("miniflux-mark-all-desc-all"),
        MarkAllScope::Category { title, .. } => {
            crate::t!("miniflux-mark-all-desc-cat", name = title.as_str())
        }
        MarkAllScope::Feed { title, .. } => {
            crate::t!("miniflux-mark-all-desc-feed", name = title.as_str())
        }
    };
    let body = div()
        .text_size(px(13.0))
        .line_height(gpui::relative(1.5))
        .text_color(t.tx2)
        .child(SharedString::from(desc));
    let footer = vec![
        button_sized(
            &t,
            &crate::t!("miniflux-mark-all-cancel"),
            ButtonKind::Secondary,
            ButtonSize::Small,
            None,
            cx.listener(|this, _, _, cx| {
                this.ext.miniflux.mark_all_confirm = None;
                cx.notify();
            }),
        )
        .into_any_element(),
        button_sized(
            &t,
            &crate::t!("miniflux-mark-all-confirm"),
            ButtonKind::Primary,
            ButtonSize::Small,
            Some("check"),
            cx.listener(move |this, _, _, cx| {
                execute_mark_all_read(this, scope.clone(), cx);
            }),
        )
        .into_any_element(),
    ];
    vec![crate::ui::widgets::modal(
        &t,
        &crate::t!("miniflux-mark-all-title"),
        body,
        footer,
        420.0,
        cx.listener(|this, _, _, cx| {
            this.ext.miniflux.mark_all_confirm = None;
            cx.notify();
        }),
    )]
}

fn format_short_date(raw: &str) -> String {
    raw.trim()
        .get(..10)
        .filter(|d| d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-')
        .unwrap_or(raw.trim())
        .to_string()
}

fn format_compact_date(raw: &str) -> String {
    let full = format_short_date(raw);
    if full.len() == 10 && full.as_bytes()[4] == b'-' && full.as_bytes()[7] == b'-' {
        full[5..].to_string()
    } else {
        full
    }
}

fn short_chip_label(raw: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= max_chars {
        trimmed.to_string()
    } else {
        let mut s: String = chars
            .into_iter()
            .take(max_chars.saturating_sub(1))
            .collect();
        s.push('…');
        s
    }
}

/// Selects an entry, opens the calm reader view, and prefetches any remote images in the background.
pub fn select_entry(app: &mut RustdianApp, entry_id: i64, cx: &mut Context<RustdianApp>) {
    app.ext.miniflux.selected_entry_id = Some(entry_id);
    app.ext
        .miniflux
        .reader_scroll
        .set_offset(gpui::point(px(0.0), px(0.0)));
    app.viewport_mode = ViewportMode::Miniflux;
    if let Some(entry) = app
        .ext
        .miniflux
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .cloned()
    {
        let md = entry_markdown(app, &entry);
        miniflux_reader::prefetch_entry_images(app, &md, cx);
    }
    cx.notify();
}

fn resolve_selected_after_refresh(
    current: Option<i64>,
    entries: &[Entry],
    reader_active: bool,
) -> Option<i64> {
    if let Some(id) = current
        && entries.iter().any(|e| e.id == id)
    {
        return Some(id);
    }
    if reader_active && let Some(first) = entries.first() {
        return Some(first.id);
    }
    current
}

fn sync_selected_after_refresh(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let prev_sel = app.ext.miniflux.selected_entry_id;
    let next_sel = resolve_selected_after_refresh(
        prev_sel,
        &app.ext.miniflux.entries,
        app.viewport_mode == ViewportMode::Miniflux,
    );
    if next_sel != prev_sel {
        app.ext.miniflux.selected_entry_id = next_sel;
        app.ext
            .miniflux
            .reader_scroll
            .set_offset(gpui::point(px(0.0), px(0.0)));
        if let Some(id) = next_sel
            && let Some(entry) = app
                .ext
                .miniflux
                .entries
                .iter()
                .find(|e| e.id == id)
                .cloned()
        {
            let md = entry_markdown(app, &entry);
            miniflux_reader::prefetch_entry_images(app, &md, cx);
        }
    }
}

fn any_input_focused(app: &RustdianApp, window: &gpui::Window, cx: &gpui::App) -> bool {
    if files_ui::has_inline(app) {
        return true;
    }
    if app
        .ext
        .miniflux
        .search_input
        .as_ref()
        .is_some_and(|i| i.read(cx).is_focused(window))
    {
        return true;
    }
    if app
        .ext
        .memos
        .input
        .as_ref()
        .is_some_and(|i| i.read(cx).is_focused(window))
    {
        return true;
    }
    app.ext
        .ai
        .inputs
        .all()
        .into_iter()
        .any(|i| i.read(cx).is_focused(window))
}

/// Keyboard navigation inside the Miniflux reader (`j` next entry, `k` previous entry).
pub fn handle_key(
    app: &mut RustdianApp,
    ev: &KeyDownEvent,
    window: &gpui::Window,
    cx: &mut Context<RustdianApp>,
) -> bool {
    if app.ext.miniflux.mark_all_confirm.is_some() {
        if overlay::is_escape(ev) {
            app.ext.miniflux.mark_all_confirm = None;
            cx.notify();
            return true;
        }
        return false;
    }
    if app.viewport_mode != ViewportMode::Miniflux
        || app.settings.open
        || app.show_palette
        || super::ext::overlay_open(app)
        || any_input_focused(app, window, cx)
        || ev.keystroke.modifiers.control
        || ev.keystroke.modifiers.alt
        || ev.keystroke.modifiers.platform
    {
        return false;
    }
    let delta: isize = match ev.keystroke.key.as_str() {
        "j" => 1,
        "k" => -1,
        _ => return false,
    };
    let len = app.ext.miniflux.entries.len();
    if len == 0 {
        return false;
    }
    let cur = app
        .ext
        .miniflux
        .selected_entry_id
        .and_then(|id| app.ext.miniflux.entries.iter().position(|e| e.id == id))
        .unwrap_or(0);
    let next = (cur as isize + delta).clamp(0, len as isize - 1) as usize;
    if next != cur {
        let next_id = app.ext.miniflux.entries[next].id;
        select_entry(app, next_id, cx);
        return true;
    }
    false
}

/// Renders the Miniflux feed list inside the left sidebar.
pub fn render_sidebar_panel(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let cfg = cached_config(app);
    if !cfg.enabled {
        return div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .p(px(12.0))
            .gap(px(10.0))
            .child(empty_state(
                &t,
                "rss",
                &crate::t!("miniflux-disabled-title"),
                &crate::t!("miniflux-disabled-desc"),
            ))
            .child(button_sized(
                &t,
                &crate::t!("miniflux-open-settings"),
                ButtonKind::Primary,
                ButtonSize::Small,
                Some("settings"),
                cx.listener(|this, _, _, cx| {
                    this.settings.category = settings::CAT_MINIFLUX;
                    this.run_command(AppCommand::OpenSettings);
                    cx.notify();
                }),
            ))
            .into_any_element();
    }

    let tab_idx = match app.ext.miniflux.filter_tab {
        FilterTab::Unread => 0,
        FilterTab::Starred => 1,
        FilterTab::All => 2,
    };
    let tab_labels = [
        crate::t!("miniflux-tab-unread"),
        crate::t!("miniflux-tab-starred"),
        crate::t!("miniflux-tab-all"),
    ];
    let tab_row = div().flex().flex_none().w_full().child(segmented_full(
        &t,
        &tab_labels,
        tab_idx,
        Rc::new(cx.listener(|this, &idx, _, cx| {
            this.ext.miniflux.filter_tab = match idx {
                0 => FilterTab::Unread,
                1 => FilterTab::Starred,
                _ => FilterTab::All,
            };
            refresh_entries(this, false, cx);
            cx.notify();
        })),
    ));

    let search_el: AnyElement = if let Some(inp) = &app.ext.miniflux.search_input {
        inp.update(cx, |i, cx| {
            i.set_theme(t, cx);
            i.set_borderless(true, cx);
        });
        let clear_btn = (!app.ext.miniflux.search_query.is_empty()).then(|| {
            icon_button_sized(
                &t,
                "x",
                IconBtnSize::Xs,
                cx.listener(|this, _, _, cx| {
                    this.ext.miniflux.search_query.clear();
                    if let Some(i) = &this.ext.miniflux.search_input {
                        i.update(cx, |inp, cx| inp.set_text("", cx));
                    }
                    refresh_entries(this, false, cx);
                    cx.notify();
                }),
            )
            .into_any_element()
        });
        search_bar(
            &t,
            inp.clone(),
            28.0,
            !app.ext.miniflux.search_query.is_empty(),
            clear_btn,
        )
        .flex_1()
        .min_w_0()
        .into_any_element()
    } else {
        div().flex_1().into_any_element()
    };

    let search_action_row = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .child(search_el)
        .child(
            icon_button_loading(
                &t,
                "mf-refresh-spin",
                "refresh",
                IconBtnSize::Small,
                app.ext.miniflux.loading,
                cx.listener(|this, _, _, cx| {
                    refresh_all(this, false, cx);
                }),
            )
            .id("mf_btn_refresh")
            .tooltip(tooltip(t, crate::t!("miniflux-btn-refresh"))),
        )
        .child(
            icon_button_loading(
                &t,
                "mf-pull-spin",
                "download",
                IconBtnSize::Small,
                app.ext.miniflux.refreshing_server,
                cx.listener(|this, _, _, cx| {
                    trigger_server_refresh(this, cx);
                }),
            )
            .id("mf_btn_pull")
            .tooltip(tooltip(t, crate::t!("miniflux-btn-pull-feeds"))),
        )
        .when(
            app.ext.miniflux.filter_tab != FilterTab::Starred
                && !app.ext.miniflux.entries.is_empty(),
            |d| {
                d.child(
                    icon_button_loading(
                        &t,
                        "mf-mark-all-spin",
                        "check",
                        IconBtnSize::Small,
                        app.ext.miniflux.marking_all_read,
                        cx.listener(|this, _, _, cx| {
                            if !this.ext.miniflux.marking_all_read {
                                let scope = current_mark_all_scope(this);
                                this.ext.miniflux.mark_all_confirm = Some(scope);
                                cx.notify();
                            }
                        }),
                    )
                    .id("mf_btn_mark_all")
                    .tooltip(tooltip(t, crate::t!("miniflux-btn-mark-all-read"))),
                )
            },
        );

    // When there are multiple categories show category pills; when there is only 1 category
    // (or a category is selected) expose feed pills directly so filtering is genuinely useful.
    let show_cats = app.ext.miniflux.categories.len() > 1;
    let mut filter_chips = div()
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap(px(4.0));
    if show_cats {
        let all_on = app.ext.miniflux.selected_category.is_none()
            && app.ext.miniflux.selected_feed.is_none();
        filter_chips = filter_chips.child(choice_chip(
            &t,
            &crate::t!("miniflux-filter-all-cats"),
            all_on,
            cx.listener(|this, _, _, cx| {
                this.ext.miniflux.selected_category = None;
                this.ext.miniflux.selected_feed = None;
                refresh_entries(this, false, cx);
                cx.notify();
            }),
        ));
        for cat in app.ext.miniflux.categories.iter().take(10) {
            let cid = cat.id;
            let on = app.ext.miniflux.selected_category == Some(cid);
            filter_chips = filter_chips.child(choice_chip(
                &t,
                &short_chip_label(&cat.title, 14),
                on,
                cx.listener(move |this, _, _, cx| {
                    if this.ext.miniflux.selected_category == Some(cid) {
                        this.ext.miniflux.selected_category = None;
                    } else {
                        this.ext.miniflux.selected_category = Some(cid);
                    }
                    this.ext.miniflux.selected_feed = None;
                    refresh_entries(this, false, cx);
                    cx.notify();
                }),
            ));
        }
    }

    let candidate_feeds: Vec<&Feed> = if let Some(sel_cat) = app.ext.miniflux.selected_category {
        app.ext
            .miniflux
            .feeds
            .iter()
            .filter(|f| f.category.as_ref().is_some_and(|c| c.id == sel_cat))
            .take(8)
            .collect()
    } else if !show_cats {
        app.ext.miniflux.feeds.iter().take(8).collect()
    } else {
        Vec::new()
    };
    let show_feeds = candidate_feeds.len() > 1;
    let mut feed_chips = div()
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap(px(4.0));
    if show_feeds {
        feed_chips = feed_chips.child(choice_chip(
            &t,
            &crate::t!("miniflux-filter-all-feeds"),
            app.ext.miniflux.selected_feed.is_none(),
            cx.listener(|this, _, _, cx| {
                this.ext.miniflux.selected_feed = None;
                refresh_entries(this, false, cx);
                cx.notify();
            }),
        ));
        for feed in &candidate_feeds {
            let fid = feed.id;
            let on = app.ext.miniflux.selected_feed == Some(fid);
            feed_chips = feed_chips.child(choice_chip(
                &t,
                &short_chip_label(&feed.title, 15),
                on,
                cx.listener(move |this, _, _, cx| {
                    this.ext.miniflux.selected_feed =
                        if this.ext.miniflux.selected_feed == Some(fid) {
                            None
                        } else {
                            Some(fid)
                        };
                    refresh_entries(this, false, cx);
                    cx.notify();
                }),
            ));
        }
    }

    let count_bar = (!app.ext.miniflux.entries.is_empty()).then(|| {
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .px(px(2.0))
            .text_size(px(11.0))
            .text_color(t.tx3)
            .child(SharedString::from(crate::t!(
                "miniflux-entry-count",
                count = app.ext.miniflux.total
            )))
    });

    let mut list = div()
        .id("miniflux_entry_list")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&app.ext.miniflux.list_scroll)
        .gap(px(5.0))
        .pr(px(2.0));

    if let Some(err) = &app.ext.miniflux.error {
        list = list.child(callout_banner(&t, "alert-triangle", err, BadgeKind::Danger).flex_none());
    }

    if app.ext.miniflux.loading && app.ext.miniflux.entries.is_empty() {
        list = list.child(loading_banner(
            &t,
            "mf-list-loading",
            &crate::t!("miniflux-loading"),
            None,
        ));
    } else if app.ext.miniflux.entries.is_empty() {
        list = list.child(
            empty_state(
                &t,
                "rss",
                &crate::t!("miniflux-empty-title"),
                &crate::t!("miniflux-empty-desc"),
            )
            .flex_none(),
        );
    } else {
        for entry in &app.ext.miniflux.entries {
            let eid = entry.id;
            let selected = app.ext.miniflux.selected_entry_id == Some(eid)
                && app.viewport_mode == ViewportMode::Miniflux;
            let unread = entry.is_unread();
            let starred = entry.starred;
            let clipped = find_clipped_note_index(app, eid).is_some();
            let short_date = format_compact_date(&entry.published_at);
            let feed_name = entry.feed_title().to_string();

            let row = selectable_row(&t, selected)
                .relative()
                .overflow_hidden()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(4.0))
                .pl(px(if selected { 11.0 } else { 9.0 }))
                .pr(px(8.0))
                .py(px(8.0))
                .when(!selected, |d| d.bg(t.elevated))
                .border_1()
                .border_color(if selected { t.ac_line } else { t.border_subtle })
                .when(selected, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(3.0))
                            .bg(t.ac),
                    )
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        window.focus(&this.focus, cx);
                        select_entry(this, eid, cx);
                    }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .flex_1()
                                .min_w_0()
                                .when(unread, |d| {
                                    d.child(div().size(px(5.5)).flex_none().rounded_full().bg(t.ac))
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(10.5))
                                        .text_color(if selected { t.ac } else { t.tx3 })
                                        .truncate()
                                        .child(SharedString::from(feed_name)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(px(4.0))
                                .when(starred, |d| d.child(icon("star-filled", 11.0, t.warn)))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(t.tx3)
                                        .child(SharedString::from(short_date)),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .text_size(px(12.5))
                        .line_height(px(17.5))
                        .font_weight(if unread {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if selected {
                            t.ac
                        } else if unread {
                            t.tx
                        } else {
                            t.tx2
                        })
                        .child(SharedString::from(entry.title.clone())),
                )
                .when(entry.reading_time > 0 || clipped, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(4.0))
                            .child(div().text_size(px(10.5)).text_color(t.tx3).child(
                                SharedString::from(if entry.reading_time > 0 {
                                    crate::t!("miniflux-reading-time", min = entry.reading_time)
                                } else {
                                    String::new()
                                }),
                            ))
                            .when(clipped, |b| {
                                b.child(badge(
                                    &t,
                                    &crate::t!("miniflux-clipped-badge"),
                                    BadgeKind::Ok,
                                ))
                            }),
                    )
                });

            list = list.child(row);
        }

        if app.ext.miniflux.entries.len() < app.ext.miniflux.total {
            let shown = app.ext.miniflux.entries.len();
            let total = app.ext.miniflux.total;
            list = list.child(
                div()
                    .flex_none()
                    .pt(px(4.0))
                    .pb(px(8.0))
                    .flex()
                    .justify_center()
                    .child(button_loading(
                        &t,
                        "mf-load-more-spin",
                        &if app.ext.miniflux.loading_more {
                            crate::t!("miniflux-loading-more")
                        } else {
                            crate::t!("miniflux-btn-load-more", shown = shown, total = total)
                        },
                        ButtonKind::Secondary,
                        ButtonSize::Small,
                        app.ext.miniflux.loading_more,
                        None,
                        cx.listener(|this, _, _, cx| {
                            if !this.ext.miniflux.loading_more {
                                refresh_entries(this, true, cx);
                            }
                        }),
                    )),
            );
        }
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .px(px(8.0))
        .py(px(6.0))
        .gap(px(6.0))
        .child(tab_row)
        .child(search_action_row)
        .when(
            app.ext.miniflux.loading || app.ext.miniflux.refreshing_server,
            |d| d.child(indeterminate_progress_bar(&t, "mf-sidebar-bar")),
        )
        .when(show_cats, |d| d.child(filter_chips))
        .when(show_feeds, |d| d.child(feed_chips))
        .children(count_bar)
        .child(list)
        .into_any_element()
}

/// Renders the calm reading & clipping view inside the main editor slot (`ViewportMode::Miniflux`).
pub fn render_reader_view(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let Some(entry_id) = app.ext.miniflux.selected_entry_id else {
        return div()
            .flex()
            .flex_1()
            .size_full()
            .items_center()
            .justify_center()
            .bg(t.surface)
            .child(empty_state(
                &t,
                "rss",
                &crate::t!("miniflux-reader-empty-title"),
                &crate::t!("miniflux-reader-empty-desc"),
            ))
            .into_any_element();
    };
    let Some(entry_pos) = app
        .ext
        .miniflux
        .entries
        .iter()
        .position(|e| e.id == entry_id)
    else {
        return div()
            .flex()
            .flex_1()
            .size_full()
            .items_center()
            .justify_center()
            .bg(t.canvas)
            .child(empty_state(
                &t,
                "rss",
                &crate::t!("miniflux-reader-empty-title"),
                &crate::t!("miniflux-reader-empty-desc"),
            ))
            .into_any_element();
    };
    let entry = app.ext.miniflux.entries[entry_pos].clone();
    let prev_id = (entry_pos > 0).then(|| app.ext.miniflux.entries[entry_pos - 1].id);
    let next_id = app.ext.miniflux.entries.get(entry_pos + 1).map(|e| e.id);

    let unread = entry.is_unread();
    let starred = entry.starred;
    let clipped_idx = find_clipped_note_index(app, entry.id);
    let has_full = app
        .ext
        .miniflux
        .fetched_full_content
        .contains_key(&entry.id);
    let url_for_toolbar = entry.url.clone();
    let url_for_meta = entry.url.clone();
    let url_for_hint = entry.url.clone();
    let is_fetching = app.ext.miniflux.fetching_content_id == Some(entry.id);
    let is_summarizing = app.ext.miniflux.ai_summarizing_id == Some(entry.id);
    let ai_on = app.ext.ai.config.enabled;
    let ai_summary = app.ext.miniflux.ai_summaries.get(&entry.id).cloned();

    // Non-wrapping, non-clipping toolbar: compact icon toggles + primary clipping actions on the right.
    let toolbar = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .h(px(44.0))
        .px(px(14.0))
        .border_b_1()
        .border_color(t.border_subtle)
        .bg(t.surface)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .flex_1()
                .min_w_0()
                .child(button_sized(
                    &t,
                    &crate::t!("miniflux-back-editor"),
                    ButtonKind::Ghost,
                    ButtonSize::Small,
                    Some("chevron-left"),
                    cx.listener(|this, _, _, cx| {
                        this.viewport_mode = ViewportMode::Editor;
                        cx.notify();
                    }),
                ))
                .when(!entry.feed_title().is_empty(), |d| {
                    d.child(
                        div()
                            .min_w_0()
                            .max_w(px(220.0))
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(RADIUS_S))
                            .bg(t.ac_soft)
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.ac)
                            .truncate()
                            .child(SharedString::from(entry.feed_title().to_string())),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.0))
                .child(
                    icon_toggle_button(
                        &t,
                        "check",
                        !unread,
                        IconBtnSize::Small,
                        cx.listener(move |this, _, _, cx| {
                            toggle_entry_read(this, entry_id, cx);
                        }),
                    )
                    .id("mf_btn_read")
                    .tooltip(tooltip(
                        t,
                        crate::t!(if unread {
                            "miniflux-mark-read"
                        } else {
                            "miniflux-mark-unread"
                        }),
                    )),
                )
                .child(
                    icon_toggle_button(
                        &t,
                        if starred { "star-filled" } else { "star" },
                        starred,
                        IconBtnSize::Small,
                        cx.listener(move |this, _, _, cx| {
                            toggle_entry_star(this, entry_id, cx);
                        }),
                    )
                    .id("mf_btn_star")
                    .tooltip(tooltip(
                        t,
                        crate::t!(if starred {
                            "miniflux-unstar"
                        } else {
                            "miniflux-star"
                        }),
                    )),
                )
                .child(
                    icon_button_sized(
                        &t,
                        "globe",
                        IconBtnSize::Small,
                        cx.listener(move |this, _, _, cx| {
                            if inline::is_openable_url(&url_for_toolbar) {
                                cx.open_url(&url_for_toolbar);
                            } else {
                                this.toast(
                                    ToastKind::Warn,
                                    crate::t!("miniflux-toast-url-invalid"),
                                );
                                cx.notify();
                            }
                        }),
                    )
                    .id("mf_btn_open_url")
                    .tooltip(tooltip(t, crate::t!("miniflux-open-browser"))),
                )
                .child(div().w(px(1.0)).h(px(16.0)).mx(px(3.0)).bg(t.border_subtle))
                .child(button_loading(
                    &t,
                    "mf-fetch-full-spin",
                    &crate::t!(if is_fetching {
                        "miniflux-fetching-full"
                    } else {
                        "miniflux-fetch-full"
                    }),
                    ButtonKind::Secondary,
                    ButtonSize::Small,
                    is_fetching,
                    Some("download"),
                    cx.listener(move |this, _, _, cx| {
                        if this.ext.miniflux.fetching_content_id != Some(entry_id) {
                            fetch_full_content(this, entry_id, cx);
                        }
                    }),
                ))
                .when(ai_on, |d| {
                    d.child(button_loading(
                        &t,
                        "mf-ai-summary-spin",
                        &crate::t!(if is_summarizing {
                            "miniflux-ai-summarizing"
                        } else {
                            "miniflux-ai-summary"
                        }),
                        ButtonKind::Secondary,
                        ButtonSize::Small,
                        is_summarizing,
                        Some("sparkles"),
                        cx.listener(move |this, _, _, cx| {
                            if this.ext.miniflux.ai_summarizing_id.is_none() {
                                request_ai_summary(this, entry_id, cx);
                            }
                        }),
                    ))
                })
                .child(if let Some(idx) = clipped_idx {
                    button_sized(
                        &t,
                        &crate::t!("miniflux-open-clipped"),
                        ButtonKind::Primary,
                        ButtonSize::Small,
                        Some("file-text"),
                        cx.listener(move |this, _, _, cx| {
                            this.viewport_mode = ViewportMode::Editor;
                            this.open_note_by_index(idx);
                            cx.notify();
                        }),
                    )
                } else {
                    let is_clipping = app.ext.miniflux.clipping_entry_id == Some(entry_id);
                    button_loading(
                        &t,
                        "mf-clip-spin",
                        &crate::t!(if is_clipping {
                            "miniflux-clipping"
                        } else {
                            "miniflux-clip"
                        }),
                        ButtonKind::Primary,
                        ButtonSize::Small,
                        is_clipping,
                        Some("file-plus"),
                        cx.listener(move |this, _, _, cx| {
                            clip_entry(this, entry_id, cx);
                        }),
                    )
                }),
        );

    let mut meta_parts: Vec<String> = Vec::new();
    if !entry.author.trim().is_empty() {
        meta_parts.push(entry.author.trim().to_string());
    }
    if !entry.published_at.trim().is_empty() {
        meta_parts.push(format_short_date(&entry.published_at));
    }
    if entry.reading_time > 0 {
        meta_parts.push(crate::t!("miniflux-reading-time", min = entry.reading_time));
    }

    let source_link_row = (!entry.url.trim().is_empty() && inline::is_openable_url(&entry.url))
        .then(|| {
            let short = miniflux_reader::shorten_display_url(&entry.url, 68);
            div()
                .id("mf_source_url")
                .flex()
                .items_center()
                .gap(px(6.0))
                .w_full()
                .px(px(10.0))
                .py(px(6.0))
                .mb(px(18.0))
                .rounded(px(RADIUS_M))
                .bg(t.input_bg)
                .border_1()
                .border_color(t.border_subtle)
                .cursor_pointer()
                .hover(|s| s.border_color(t.ac_line))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        cx.open_url(&url_for_meta);
                    }),
                )
                .child(icon("link", 13.0, t.ac))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.0))
                        .text_color(t.ac)
                        .truncate()
                        .child(SharedString::from(short)),
                )
                .child(icon("globe", 12.5, t.tx3))
        });

    let summary_card: Option<Div> = if is_summarizing {
        Some(
            loading_banner(
                &t,
                "mf-ai-summary-loading",
                &crate::t!("miniflux-ai-summarizing"),
                Some(&crate::t!("miniflux-ai-summarizing-sub")),
            )
            .mb(px(16.0)),
        )
    } else {
        ai_summary.map(|summary| {
            let copy_text = summary.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .p(px(14.0))
                .mb(px(18.0))
                .rounded(px(RADIUS_M))
                .bg(t.ac_soft)
                .border_1()
                .border_color(t.ac_line)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.ac)
                                .child(icon("sparkles", 14.0, t.ac))
                                .child(SharedString::from(crate::t!("miniflux-ai-summary-title"))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(button_sized(
                                    &t,
                                    &crate::t!("miniflux-ai-summary-copy"),
                                    ButtonKind::Ghost,
                                    ButtonSize::Small,
                                    Some("copy"),
                                    cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy_text.clone(),
                                        ));
                                        this.toast(
                                            ToastKind::Success,
                                            crate::t!("miniflux-ai-summary-copied"),
                                        );
                                        cx.notify();
                                    }),
                                ))
                                .child(button_sized(
                                    &t,
                                    &crate::t!("miniflux-ai-summary-clear"),
                                    ButtonKind::Ghost,
                                    ButtonSize::Small,
                                    Some("x"),
                                    cx.listener(move |this, _, _, cx| {
                                        this.ext.miniflux.ai_summaries.remove(&entry_id);
                                        cx.notify();
                                    }),
                                )),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(t.tx)
                        .child(SharedString::from(summary)),
                )
        })
    };

    let markdown = entry_markdown(app, &entry);
    let body_char_count = markdown.chars().filter(|c| !c.is_whitespace()).count();
    let is_short_excerpt = body_char_count < 220 && !has_full && !is_fetching;
    let rendered_blocks = miniflux_reader::render_article_blocks(app, &markdown, cx);

    let short_hint_card =
        is_short_excerpt.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .w_full()
                .mt(px(18.0))
                .p(px(14.0))
                .rounded(px(RADIUS_M))
                .bg(t.input_bg)
                .border_1()
                .border_color(t.border_subtle)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("info-circle", 15.0, t.ac))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.tx)
                                        .child(SharedString::from(crate::t!(
                                            "miniflux-short-hint-title"
                                        ))),
                                )
                                .child(div().text_size(px(11.5)).text_color(t.tx3).child(
                                    SharedString::from(crate::t!("miniflux-short-hint-desc")),
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(button_loading(
                            &t,
                            "mf-hint-fetch-spin",
                            &crate::t!("miniflux-fetch-full"),
                            ButtonKind::Primary,
                            ButtonSize::Small,
                            is_fetching,
                            Some("download"),
                            cx.listener(move |this, _, _, cx| {
                                if this.ext.miniflux.fetching_content_id != Some(entry_id) {
                                    fetch_full_content(this, entry_id, cx);
                                }
                            }),
                        ))
                        .child(button_sized(
                            &t,
                            &crate::t!("miniflux-open-browser"),
                            ButtonKind::Secondary,
                            ButtonSize::Small,
                            Some("globe"),
                            cx.listener(move |this, _, _, cx| {
                                if inline::is_openable_url(&url_for_hint) {
                                    cx.open_url(&url_for_hint);
                                } else {
                                    this.toast(
                                        ToastKind::Warn,
                                        crate::t!("miniflux-toast-url-invalid"),
                                    );
                                    cx.notify();
                                }
                            }),
                        )),
                )
        });

    let nav_footer = (prev_id.is_some() || next_id.is_some()).then(|| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .w_full()
            .mt(px(28.0))
            .pt(px(16.0))
            .border_t_1()
            .border_color(t.border_subtle)
            .child(if let Some(pid) = prev_id {
                button_sized(
                    &t,
                    &crate::t!("miniflux-prev-entry"),
                    ButtonKind::Secondary,
                    ButtonSize::Small,
                    Some("chevron-left"),
                    cx.listener(move |this, _, _, cx| {
                        select_entry(this, pid, cx);
                    }),
                )
                .into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if let Some(nid) = next_id {
                let mut row = div().flex().items_center().gap(px(8.0));
                if unread {
                    row = row.child(button_sized(
                        &t,
                        &crate::t!("miniflux-read-next"),
                        ButtonKind::Primary,
                        ButtonSize::Small,
                        Some("check"),
                        cx.listener(move |this, _, _, cx| {
                            toggle_entry_read(this, entry_id, cx);
                            select_entry(this, nid, cx);
                        }),
                    ));
                } else {
                    row = row.child(button_sized(
                        &t,
                        &crate::t!("miniflux-next-entry"),
                        ButtonKind::Secondary,
                        ButtonSize::Small,
                        Some("chevron-right"),
                        cx.listener(move |this, _, _, cx| {
                            select_entry(this, nid, cx);
                        }),
                    ));
                }
                row.into_any_element()
            } else {
                div().into_any_element()
            })
    });

    let card = div()
        .flex()
        .flex_col()
        .w_full()
        .max_w(px(740.0))
        .px(px(36.0))
        .py(px(30.0))
        .rounded(px(RADIUS_L))
        .bg(t.surface)
        .border_1()
        .border_color(t.border_subtle)
        .shadow(t.shadow_card())
        .font_family(crate::ui::fonts::face_name(
            crate::ui::fonts::Face::Editor,
            t.kind,
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .mb(px(12.0))
                .when(!entry.feed_title().is_empty(), |d| {
                    d.child(badge(&t, entry.feed_title(), BadgeKind::Accent))
                })
                .when(!entry.category_title().is_empty(), |d| {
                    d.child(badge(&t, entry.category_title(), BadgeKind::Neutral))
                })
                .when(clipped_idx.is_some(), |d| {
                    d.child(badge(
                        &t,
                        &crate::t!("miniflux-clipped-badge"),
                        BadgeKind::Ok,
                    ))
                }),
        )
        .child(
            div()
                .font_family(crate::ui::display_family(&t))
                .text_size(px(26.0))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(gpui::relative(1.3))
                .text_color(t.tx)
                .mb(px(10.0))
                .child(SharedString::from(entry.title.clone())),
        )
        .when(!meta_parts.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .mb(px(12.0))
                    .text_size(px(12.5))
                    .text_color(t.tx3)
                    .child(SharedString::from(meta_parts.join(" · "))),
            )
        })
        .children(source_link_row)
        .children(summary_card)
        .children(rendered_blocks)
        .children(short_hint_card)
        .children(nav_footer);

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .bg(t.canvas)
        .child(toolbar)
        .when(is_fetching || is_summarizing, |d| {
            d.child(indeterminate_progress_bar(&t, "mf-reader-bar"))
        })
        .child(
            div()
                .id("miniflux_reader_scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&app.ext.miniflux.reader_scroll)
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .w_full()
                        .px(px(28.0))
                        .py(px(26.0))
                        .child(card),
                ),
        )
        .into_any_element()
}

fn test_connection(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let url = app
        .ext
        .miniflux
        .settings_url_input
        .as_ref()
        .map(|i| i.read(cx).text())
        .unwrap_or_default();
    let raw_token = app
        .ext
        .miniflux
        .settings_token_input
        .as_ref()
        .map(|i| i.read(cx).text())
        .unwrap_or_default();
    if url.trim().is_empty() || raw_token.trim().is_empty() {
        app.toast(ToastKind::Warn, crate::t!("miniflux-toast-need-config"));
        cx.notify();
        return;
    }
    let resolved_token = match jiyue_core::config::secret::resolve_secret(&raw_token) {
        Ok(s) => s.expose().to_string(),
        Err(e) => {
            app.ext.miniflux.test_state = TestState::Err(e.to_string());
            cx.notify();
            return;
        }
    };
    let client = match MinifluxClient::new(&url, Some(&resolved_token)) {
        Ok(c) => c,
        Err(e) => {
            app.ext.miniflux.test_state = TestState::Err(e.to_string());
            cx.notify();
            return;
        }
    };
    app.ext.miniflux.test_state = TestState::Testing;
    cx.notify();

    cx.spawn(async move |this, cx| {
        let res = cx
            .background_executor()
            .spawn(async move { client.me_blocking() })
            .await;
        let _ = this.update(cx, |app, cx| {
            app.ext.miniflux.test_state = match res {
                Ok(me) => TestState::Ok(me.username),
                Err(e) => TestState::Err(e.to_string()),
            };
            cx.notify();
        });
    })
    .detach();
}

/// Renders the Miniflux settings page inside the Settings dialog.
pub fn render_settings_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let cfg = cached_config(app);

    let url_input = app.ext.miniflux.settings_url_input.clone();
    let token_input = app.ext.miniflux.settings_token_input.clone();
    let folder_input = app.ext.miniflux.settings_folder_input.clone();
    for inp in [&url_input, &token_input, &folder_input]
        .into_iter()
        .flatten()
    {
        inp.update(cx, |i, cx| i.set_theme(t, cx));
    }

    let banner = status_banner(
        &t,
        "rss",
        &crate::t!(if cfg.enabled {
            "miniflux-set-status-on-title"
        } else {
            "miniflux-set-status-off-title"
        }),
        Some(&if cfg.enabled {
            crate::t!(
                "miniflux-set-status-on-sub",
                folder = cfg.clip_folder.as_str()
            )
        } else {
            crate::t!("miniflux-set-status-off-sub")
        }),
        if cfg.enabled {
            BadgeKind::Ok
        } else {
            BadgeKind::Neutral
        },
        badge(
            &t,
            &crate::t!(if cfg.enabled {
                "miniflux-set-badge-on"
            } else {
                "miniflux-set-badge-off"
            }),
            if cfg.enabled {
                BadgeKind::Ok
            } else {
                BadgeKind::Neutral
            },
        ),
    );

    let mut conn_card = setting_card(&t).child(form_row(
        &t,
        &crate::t!("miniflux-set-enable"),
        &crate::t!("miniflux-set-enable-desc"),
        toggle(
            &t,
            cfg.enabled,
            cx.listener(|this, _, _, cx| {
                let root = this.vault.root_dir.clone();
                let mut c = load_config(&root);
                c.enabled = !c.enabled;
                let _ = save_config(&root, &c);
                invalidate_cache(this);
                if !c.enabled {
                    if this.sidebar_tab == SidebarTab::Miniflux {
                        this.sidebar_tab = SidebarTab::Files;
                    }
                    if this.viewport_mode == ViewportMode::Miniflux {
                        this.viewport_mode = ViewportMode::Editor;
                    }
                }
                cx.notify();
            }),
        ),
        false,
    ));

    if let Some(inp) = url_input {
        conn_card = conn_card.child(form_row(
            &t,
            &crate::t!("miniflux-set-url"),
            &crate::t!("miniflux-set-url-desc"),
            div().w(px(280.0)).flex_none().child(inp),
            false,
        ));
    }
    if let Some(inp) = token_input {
        conn_card = conn_card.child(form_row(
            &t,
            &crate::t!("miniflux-set-token"),
            &crate::t!("miniflux-set-token-desc"),
            div().w(px(280.0)).flex_none().child(inp),
            true,
        ));
    }

    let is_testing = matches!(app.ext.miniflux.test_state, TestState::Testing);
    let is_syncing = app.ext.miniflux.loading;
    let test_banner: Option<AnyElement> = match &app.ext.miniflux.test_state {
        TestState::Idle if is_syncing => Some(
            loading_banner(&t, "mf-sync-loading", &crate::t!("miniflux-loading"), None)
                .into_any_element(),
        ),
        TestState::Idle => None,
        TestState::Testing => Some(
            loading_banner(
                &t,
                "mf-test-loading",
                &crate::t!("miniflux-set-testing"),
                Some(&crate::t!("miniflux-set-testing-sub")),
            )
            .into_any_element(),
        ),
        TestState::Ok(user) => Some(
            callout_banner(
                &t,
                "check",
                &crate::t!("miniflux-set-test-ok", user = user.as_str()),
                BadgeKind::Ok,
            )
            .into_any_element(),
        ),
        TestState::Err(err) => Some(
            callout_banner(
                &t,
                "alert-triangle",
                &crate::t!("miniflux-set-test-fail", error = err.as_str()),
                BadgeKind::Danger,
            )
            .into_any_element(),
        ),
    };

    let conn_actions = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .mt(px(10.0))
        .child(button_loading(
            &t,
            "mf-test-btn-spin",
            &crate::t!(if is_testing {
                "miniflux-set-testing"
            } else {
                "miniflux-set-test"
            }),
            ButtonKind::Secondary,
            ButtonSize::Medium,
            is_testing,
            Some("bolt"),
            cx.listener(|this, _, _, cx| {
                test_connection(this, cx);
            }),
        ))
        .child(button_loading(
            &t,
            "mf-save-btn-spin",
            &crate::t!(if is_syncing {
                "miniflux-loading"
            } else {
                "miniflux-set-save"
            }),
            ButtonKind::Primary,
            ButtonSize::Medium,
            is_syncing,
            Some("check"),
            cx.listener(|this, _, _, cx| {
                let root = this.vault.root_dir.clone();
                let mut c = load_config(&root);
                if let Some(inp) = &this.ext.miniflux.settings_url_input {
                    c.base_url = inp.read(cx).text().trim().to_string();
                }
                if let Some(inp) = &this.ext.miniflux.settings_folder_input {
                    c.clip_folder = normalize_folder(&inp.read(cx).text(), DEFAULT_CLIP_FOLDER);
                }
                if let Err(err) = save_config(&root, &c) {
                    this.toast(ToastKind::Error, err);
                    cx.notify();
                    return;
                }
                invalidate_cache(this);
                if let Some(inp) = &this.ext.miniflux.settings_token_input {
                    let tok = inp.read(cx).text().trim().to_string();
                    if let Err(err) = save_token(&tok) {
                        this.toast(ToastKind::Error, err);
                        cx.notify();
                        return;
                    }
                }
                this.toast(
                    ToastKind::Success,
                    crate::t!("miniflux-toast-settings-saved"),
                );
                if c.enabled && !c.base_url.trim().is_empty() {
                    refresh_all(this, false, cx);
                }
                cx.notify();
            }),
        ));

    // Folder presets: stored vault-relative values paired with localized labels.
    let folder_presets = [
        ("Inbox/RSS", "miniflux-set-folder-preset-default"),
        ("Reading", "miniflux-set-folder-preset-reading"),
        // i18n-allow-cjk: stored folder value written to config.toml, not UI text
        ("剪藏", "miniflux-set-folder-preset-clip"),
    ];
    let mut preset_row = div().flex().flex_wrap().items_center().gap(px(6.0));
    for (folder_val, label_key) in folder_presets {
        let on = cfg.clip_folder == folder_val;
        preset_row = preset_row.child(choice_chip(
            &t,
            &crate::t!(label_key),
            on,
            cx.listener(move |this, _, _, cx| {
                let root = this.vault.root_dir.clone();
                let mut c = load_config(&root);
                c.clip_folder = folder_val.to_string();
                let _ = save_config(&root, &c);
                invalidate_cache(this);
                if let Some(inp) = &this.ext.miniflux.settings_folder_input {
                    inp.update(cx, |i, cx| i.set_text(folder_val, cx));
                }
                cx.notify();
            }),
        ));
    }

    let intervals: [u64; 4] = [0, 300, 900, 1800];
    let interval_labels = [
        crate::t!("miniflux-set-interval-manual"),
        crate::t!("miniflux-set-interval-5m"),
        crate::t!("miniflux-set-interval-15m"),
        crate::t!("miniflux-set-interval-30m"),
    ];
    let interval_idx = intervals
        .iter()
        .position(|&v| v == cfg.auto_refresh_secs)
        .unwrap_or(1);

    let clip_card = setting_card(&t)
        .child(form_row_with_extra(
            &t,
            &crate::t!("miniflux-set-folder"),
            &crate::t!("miniflux-set-folder-desc"),
            div()
                .w(px(220.0))
                .flex_none()
                .when_some(folder_input, |d, inp| d.child(inp)),
            preset_row,
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("miniflux-set-download-images"),
            &crate::t!("miniflux-set-download-images-desc"),
            toggle(
                &t,
                cfg.clip_download_images,
                cx.listener(|this, _, _, cx| {
                    let root = this.vault.root_dir.clone();
                    let mut c = load_config(&root);
                    c.clip_download_images = !c.clip_download_images;
                    let _ = save_config(&root, &c);
                    invalidate_cache(this);
                    cx.notify();
                }),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("miniflux-set-mark-read"),
            &crate::t!("miniflux-set-mark-read-desc"),
            toggle(
                &t,
                cfg.mark_read_on_clip,
                cx.listener(|this, _, _, cx| {
                    let root = this.vault.root_dir.clone();
                    let mut c = load_config(&root);
                    c.mark_read_on_clip = !c.mark_read_on_clip;
                    let _ = save_config(&root, &c);
                    invalidate_cache(this);
                    cx.notify();
                }),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("miniflux-set-open-after"),
            &crate::t!("miniflux-set-open-after-desc"),
            toggle(
                &t,
                cfg.open_after_clip,
                cx.listener(|this, _, _, cx| {
                    let root = this.vault.root_dir.clone();
                    let mut c = load_config(&root);
                    c.open_after_clip = !c.open_after_clip;
                    let _ = save_config(&root, &c);
                    invalidate_cache(this);
                    cx.notify();
                }),
            ),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("miniflux-set-interval"),
            &crate::t!("miniflux-set-interval-desc"),
            segmented(
                &t,
                &interval_labels,
                interval_idx,
                Rc::new(cx.listener(move |this, &idx, _, cx| {
                    let Some(&secs) = intervals.get(idx) else {
                        return;
                    };
                    let root = this.vault.root_dir.clone();
                    let mut c = load_config(&root);
                    c.auto_refresh_secs = secs;
                    let _ = save_config(&root, &c);
                    invalidate_cache(this);
                    cx.notify();
                })),
            ),
            true,
        ));

    div()
        .flex()
        .flex_col()
        .w_full()
        .pb(px(16.0))
        .gap(px(4.0))
        .child(banner)
        .child(section_title_icon(
            &t,
            Some("rss"),
            &crate::t!("miniflux-set-sec-conn"),
        ))
        .child(conn_card)
        .children(test_banner.map(|b| div().mt(px(8.0)).child(b)))
        .child(conn_actions)
        .child(section_title_icon(
            &t,
            Some("file-plus"),
            &crate::t!("miniflux-set-sec-clip"),
        ))
        .child(clip_card)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry(id: i64) -> Entry {
        Entry {
            id,
            feed_id: 1,
            title: format!("Article {id}"),
            url: String::new(),
            author: String::new(),
            content: String::new(),
            published_at: "2027-01-02T00:00:00Z".into(),
            status: "unread".into(),
            starred: false,
            reading_time: 1,
            tags: Vec::new(),
            feed: None,
        }
    }

    #[test]
    fn resolve_selected_after_refresh_keeps_existing_or_falls_back_to_first() {
        let entries = vec![sample_entry(10), sample_entry(20)];
        // Keeps current when still present in the refreshed list.
        assert_eq!(
            resolve_selected_after_refresh(Some(20), &entries, true),
            Some(20)
        );
        // Falls back to the first entry when reader is active and current disappeared.
        assert_eq!(
            resolve_selected_after_refresh(Some(99), &entries, true),
            Some(10)
        );
        // Does not force-override when reader is not active.
        assert_eq!(
            resolve_selected_after_refresh(Some(99), &entries, false),
            Some(99)
        );
        // Empty refreshed list preserves current/None without panicking.
        assert_eq!(resolve_selected_after_refresh(None, &[], true), None);
        assert_eq!(
            resolve_selected_after_refresh(Some(10), &[], true),
            Some(10)
        );
    }

    #[test]
    fn format_compact_date_and_short_chip_label_handle_unicode() {
        assert_eq!(format_compact_date("2027-01-02T12:34:56Z"), "01-02");
        assert_eq!(format_compact_date("bad-date"), "bad-date");
        assert_eq!(short_chip_label("中文短标题", 10), "中文短标题");
        let clipped = short_chip_label("这是一个很长很长的中文订阅源名称", 6);
        assert_eq!(clipped.chars().count(), 6);
        assert!(clipped.ends_with('…'));
    }
}
