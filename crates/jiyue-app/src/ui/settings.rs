//! Settings dialog (920x640, centred over a scrim).

use std::rc::Rc;

#[cfg(not(feature = "no-self-update"))]
use futures_util::StreamExt;
use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, KeyDownEvent, MouseButton, Rgba,
    ScrollHandle, SharedString, div, img, prelude::*, px,
};

use crate::daily::{self, DailySettings, Date};
use crate::theme::{ActiveTheme, RADIUS_M, RADIUS_XL, ThemeKind, ThemeMode};
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{
    BadgeKind, ButtonKind, ButtonSize, IconBtnSize, badge, button, button_sized, callout_banner,
    form_block, form_row, form_row_with_extra, icon_badge_box, icon_button, icon_button_sized,
    option_rail, rail_option, search_bar, section_title_icon, segmented, setting_card,
    status_banner, toggle_view,
};
#[cfg(not(feature = "no-self-update"))]
use crate::ui::widgets::controls::{
    indeterminate_progress_bar, loading_banner, progress_bar, spinner,
};
use crate::ui::{display_family, fonts};
use crate::{AppCommand, RustdianApp};

/// Index of the 外观 category (the default when the dialog opens).
pub const CAT_APPEARANCE: usize = 1;
/// Index of the 日记 category.
pub const CAT_DAILY: usize = 2;
/// Index of the 同步 category (sync settings, rendered by `sync_ui`).
pub const CAT_SYNC: usize = 3;
/// Index of the AI category (rendered by `ai_ui`).
pub const CAT_AI: usize = 4;
/// Index of the Memos category (rendered by `memos_ui`).
pub const CAT_MEMOS: usize = 5;
/// Index of the Miniflux category (rendered by `miniflux_ui`).
pub const CAT_MINIFLUX: usize = 6;
/// Index of the 快捷键 category (rendered by `keymap_ui`).
pub const CAT_KEYMAP: usize = 7;
/// Index of the 笔记库 category (rendered by `vaults_ui`).
pub const CAT_LIBRARY: usize = 8;
/// Index of the 安全与隐私 category (rendered by `security_ui`).
pub const CAT_SECURITY: usize = 9;
/// Index of the 关于与更新 category.
pub const CAT_ABOUT: usize = 10;

/// Category rows: (label, icon name).
const CATEGORIES: [(&str, &str); 11] = [
    ("编辑器", "pencil"),
    ("外观", "palette"),
    ("目录与模板", "folder-open"),
    ("同步", "cloud"),
    ("AI", "sparkles"),
    ("随手记与待办", "checkbox"),
    ("Miniflux", "rss"),
    ("快捷键", "keyboard"),
    ("笔记库", "book-2"),
    ("安全与隐私", "shield"), // i18n-allow-cjk: category key; rendered via category_label()
    ("关于", "info-circle"),
];

fn category_subtitle(idx: usize) -> String {
    match idx {
        0 => crate::t!("settings-cat-desc-editor"),
        1 => crate::t!("settings-cat-desc-appearance"),
        2 => crate::t!("settings-cat-desc-daily"),
        3 => crate::t!("settings-cat-desc-sync"),
        4 => crate::t!("settings-cat-desc-ai"),
        5 => crate::t!("settings-cat-desc-memos"),
        6 => crate::t!("settings-cat-desc-miniflux"),
        7 => crate::t!("settings-cat-desc-keymap"),
        8 => crate::t!("settings-cat-desc-vaults"),
        9 => crate::t!("settings-cat-desc-security"),
        10 => crate::t!("settings-cat-desc-about"),
        _ => String::new(),
    }
}

/// Returns the localized label for a category.
pub fn category_label(idx: usize) -> String {
    let key = match idx {
        0 => "settings-cat-editor",
        1 => "settings-cat-appearance",
        2 => "settings-cat-daily",
        3 => "settings-cat-sync",
        4 => "settings-cat-ai",
        5 => "settings-cat-memos",
        6 => "settings-cat-miniflux",
        7 => "settings-cat-keymap",
        8 => "settings-cat-vaults",
        9 => "settings-cat-security",
        _ => "settings-cat-about",
    };
    crate::t!(key)
}

/// Daily folder presets, shown as a segmented control.
const FOLDER_PRESETS: [&str; 3] = ["Daily", "日记", "Notes/Daily"];
/// Inbox folder presets.
const INBOX_PRESETS: [&str; 2] = ["Inbox", "随手记"];
/// Todo folder presets.
const TODO_PRESETS: [&str; 2] = ["Todo", "待办"];
/// Attachment fixed/subfolder name presets.
const ATTACH_PRESETS: [&str; 3] = ["_resources", "附件", "assets"];
/// Daily date format presets, cycled by clicking the format button.
const DATE_FORMAT_PRESETS: [&str; 3] = ["YYYY-MM-DD", "YYYY年M月D日", "YYYYMMDD"];

/// State of the settings dialog. Add fields freely.
pub struct SettingsState {
    pub open: bool,
    /// Selected category index (0 editor, 1 appearance, ...).
    pub category: usize,
    /// Working copy of the daily-note settings, written through on every change.
    /// `None` until the first change; the vault's file is read until then.
    pub daily: Option<DailySettings>,
    /// Scroll position of the right pane. Reset to the top when the category changes.
    pub scroll: ScrollHandle,
    /// Open font picker and number field of the 外观 page (see `ui/fonts_ui.rs`).
    pub fonts: crate::ui::fonts_ui::FontUi,
    /// Auto update state.
    pub update: crate::update::UpdateState,
    /// Cooperative cancel token for an active installer download.
    #[cfg_attr(feature = "no-self-update", allow(dead_code))]
    pub update_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Cached update metadata so cancelling a download returns cleanly to `Available`.
    #[cfg_attr(feature = "no-self-update", allow(dead_code))]
    pub update_last_info: Option<crate::update::UpdateInfo>,
    /// Input entity for custom daily folder.
    pub daily_folder_input: Option<Entity<crate::ui::widgets::LineInput>>,
    /// Input entity for custom inbox folder.
    pub inbox_folder_input: Option<Entity<crate::ui::widgets::LineInput>>,
    /// Input entity for custom todo folder.
    pub todo_folder_input: Option<Entity<crate::ui::widgets::LineInput>>,
    /// Input entity for custom template folder.
    pub template_folder_input: Option<Entity<crate::ui::widgets::LineInput>>,
    /// Input entity for attachment folder name.
    pub attach_folder_input: Option<Entity<crate::ui::widgets::LineInput>>,
    /// Open template picker modal for daily / todo / inbox template selection.
    pub template_picker: Option<crate::ui::template_ui::TemplatePickerModal>,
    /// Global search input in the settings sidebar.
    pub search_input: Option<Entity<crate::ui::widgets::LineInput>>,
    /// Current settings search query.
    pub search_query: String,
    /// Currently highlighted index in the settings search results list.
    pub search_highlight: usize,
    /// Scroll position of the settings search results list.
    pub search_scroll: ScrollHandle,
    pub _search_sub: Option<gpui::Subscription>,
    pub _daily_sub: Option<gpui::Subscription>,
    pub _inbox_sub: Option<gpui::Subscription>,
    pub _todo_sub: Option<gpui::Subscription>,
    pub _tmpl_sub: Option<gpui::Subscription>,
    pub _attach_sub: Option<gpui::Subscription>,
    /// State of mobile config export QR modal.
    pub export_qr_open: bool,
    pub export_include_sync: bool,
    pub export_include_ai: bool,
    pub export_include_memos: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            open: false,
            category: CAT_APPEARANCE,
            daily: None,
            scroll: ScrollHandle::default(),
            fonts: Default::default(),
            update: crate::update::UpdateState::Idle,
            update_cancel: None,
            update_last_info: None,
            daily_folder_input: None,
            inbox_folder_input: None,
            todo_folder_input: None,
            template_folder_input: None,
            attach_folder_input: None,
            template_picker: None,
            search_input: None,
            search_query: String::new(),
            search_highlight: 0,
            search_scroll: ScrollHandle::default(),
            _search_sub: None,
            _daily_sub: None,
            _inbox_sub: None,
            _todo_sub: None,
            _tmpl_sub: None,
            _attach_sub: None,
            export_qr_open: false,
            export_include_sync: true,
            export_include_ai: true,
            export_include_memos: true,
        }
    }
}

/// Initializes the settings inputs for custom folders.
pub fn install(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let t = app.theme;
    let daily = app
        .settings
        .daily
        .clone()
        .unwrap_or_else(|| app.vault.daily_settings());
    let initial_daily_folder = daily.folder.clone();
    let daily_input = cx.new(|cx| {
        let mut input = crate::ui::widgets::LineInput::new(cx, "自定义日记目录");
        input.set_theme(t, cx);
        input.set_text(&initial_daily_folder, cx);
        input
    });
    let sub_daily = cx.subscribe(
        &daily_input,
        |this: &mut RustdianApp, _, ev: &crate::ui::widgets::LineInputEvent, cx| match ev {
            crate::ui::widgets::LineInputEvent::Changed(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    this.update_daily(|d| d.folder = trimmed.to_string());
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Submit(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    this.update_daily(|d| d.folder = trimmed.to_string());
                    this.toast(
                        crate::ui::ext::ToastKind::Info,
                        format!("日记目录已设为: {trimmed}"),
                    );
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Cancel => {}
        },
    );

    let inbox_cfg = jiyue_core::inbox::InboxSettings::load(&app.vault.root_dir);
    let initial_inbox_folder = inbox_cfg.folder.clone();
    let inbox_input = cx.new(|cx| {
        let mut input = crate::ui::widgets::LineInput::new(cx, "自定义随手记目录");
        input.set_theme(t, cx);
        input.set_text(&initial_inbox_folder, cx);
        input
    });
    let sub_inbox = cx.subscribe(
        &inbox_input,
        |this: &mut RustdianApp, _, ev: &crate::ui::widgets::LineInputEvent, cx| match ev {
            crate::ui::widgets::LineInputEvent::Changed(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut cfg = jiyue_core::inbox::InboxSettings::load(&root);
                    cfg.folder = trimmed.to_string();
                    let _ = cfg.save(&root);
                    crate::ui::memos_ui::invalidate_cache(this);
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Submit(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut cfg = jiyue_core::inbox::InboxSettings::load(&root);
                    cfg.folder = trimmed.to_string();
                    let _ = cfg.save(&root);
                    crate::ui::memos_ui::invalidate_cache(this);
                    this.toast(
                        crate::ui::ext::ToastKind::Info,
                        format!("随手记目录已设为: {trimmed}"),
                    );
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Cancel => {}
        },
    );

    let initial_todo_folder = inbox_cfg.todo_folder.clone();
    let todo_input = cx.new(|cx| {
        let mut input = crate::ui::widgets::LineInput::new(cx, "自定义待办目录");
        input.set_theme(t, cx);
        input.set_text(&initial_todo_folder, cx);
        input
    });
    let sub_todo = cx.subscribe(
        &todo_input,
        |this: &mut RustdianApp, _, ev: &crate::ui::widgets::LineInputEvent, cx| match ev {
            crate::ui::widgets::LineInputEvent::Changed(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut cfg = jiyue_core::inbox::InboxSettings::load(&root);
                    cfg.todo_folder = trimmed.to_string();
                    let _ = cfg.save(&root);
                    crate::ui::memos_ui::invalidate_cache(this);
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Submit(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut cfg = jiyue_core::inbox::InboxSettings::load(&root);
                    cfg.todo_folder = trimmed.to_string();
                    let _ = cfg.save(&root);
                    crate::ui::memos_ui::invalidate_cache(this);
                    this.toast(
                        crate::ui::ext::ToastKind::Info,
                        format!("待办目录已设为: {trimmed}"),
                    );
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Cancel => {}
        },
    );

    let current_tmpl = jiyue_export::TemplateRules::load(&app.vault.root_dir).templates_folder;
    let template_input = cx.new(|cx| {
        let mut input = crate::ui::widgets::LineInput::new(cx, "自定义模板目录");
        input.set_theme(t, cx);
        input.set_text(&current_tmpl, cx);
        input
    });
    let sub_tmpl = cx.subscribe(
        &template_input,
        |this: &mut RustdianApp, _, ev: &crate::ui::widgets::LineInputEvent, cx| match ev {
            crate::ui::widgets::LineInputEvent::Changed(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut rules = jiyue_export::TemplateRules::load(&root);
                    rules.templates_folder = trimmed.to_string();
                    let _ = rules.save(&root);
                    crate::ui::memos_ui::invalidate_cache(this);
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Submit(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let root = this.vault.root_dir.clone();
                    let mut rules = jiyue_export::TemplateRules::load(&root);
                    rules.templates_folder = trimmed.to_string();
                    let _ = rules.save(&root);
                    crate::ui::memos_ui::invalidate_cache(this);
                    this.toast(
                        crate::ui::ext::ToastKind::Info,
                        format!("模板目录已设为: {trimmed}"),
                    );
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Cancel => {}
        },
    );

    let attach_name = crate::ui::attach_ui::settings::folder_name(&app.ext.attach.settings.folder);
    let attach_input = cx.new(|cx| {
        let mut input = crate::ui::widgets::LineInput::new(cx, "附件目录名");
        input.set_theme(t, cx);
        input.set_text(&attach_name, cx);
        input
    });
    let sub_attach = cx.subscribe(
        &attach_input,
        |this: &mut RustdianApp, _, ev: &crate::ui::widgets::LineInputEvent, cx| match ev {
            crate::ui::widgets::LineInputEvent::Changed(text)
            | crate::ui::widgets::LineInputEvent::Submit(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let mode = crate::ui::attach_ui::settings::mode_index(
                        &this.ext.attach.settings.folder,
                    );
                    let target_mode = if mode == 1 || mode == 3 { mode } else { 1 };
                    this.ext.attach.settings.folder =
                        crate::ui::attach_ui::settings::folder_for(target_mode, trimmed);
                    let _ = crate::ui::attach_ui::settings::save(
                        &this.vault.root_dir,
                        &this.ext.attach.settings,
                    );
                    if matches!(ev, crate::ui::widgets::LineInputEvent::Submit(_)) {
                        this.toast(
                            crate::ui::ext::ToastKind::Info,
                            format!("附件目录已设为: {trimmed}"),
                        );
                    }
                    cx.notify();
                }
            }
            crate::ui::widgets::LineInputEvent::Cancel => {}
        },
    );

    let search_input = cx.new(|cx| {
        let mut input =
            crate::ui::widgets::LineInput::new(cx, crate::t!("settings-search-placeholder"));
        input.set_theme(t, cx);
        input.set_borderless(true, cx);
        input
    });
    let sub_search = cx.subscribe(
        &search_input,
        |this: &mut RustdianApp, _, ev: &crate::ui::widgets::LineInputEvent, cx| match ev {
            crate::ui::widgets::LineInputEvent::Changed(text) => {
                this.settings.search_query = text.clone();
                this.settings.search_highlight = 0;
                this.settings
                    .search_scroll
                    .set_offset(gpui::point(px(0.0), px(0.0)));
                cx.notify();
            }
            crate::ui::widgets::LineInputEvent::Submit(_) => {
                if crate::ui::settings_search::has_query(this) {
                    let hits = crate::ui::settings_search::search(&this.settings.search_query);
                    if let Some(hit) = hits
                        .get(
                            this.settings
                                .search_highlight
                                .min(hits.len().saturating_sub(1)),
                        )
                        .cloned()
                    {
                        crate::ui::settings_search::activate_hit(this, hit, cx);
                    }
                }
            }
            crate::ui::widgets::LineInputEvent::Cancel => {
                if crate::ui::settings_search::has_query(this) {
                    crate::ui::settings_search::clear_search(this, cx);
                } else {
                    this.settings.open = false;
                    close_submodals(this);
                }
                cx.notify();
            }
        },
    );

    app.settings.search_input = Some(search_input);
    app.settings._search_sub = Some(sub_search);
    app.settings.daily_folder_input = Some(daily_input);
    app.settings.inbox_folder_input = Some(inbox_input);
    app.settings.todo_folder_input = Some(todo_input);
    app.settings.template_folder_input = Some(template_input);
    app.settings.attach_folder_input = Some(attach_input);
    app.settings._daily_sub = Some(sub_daily);
    app.settings._inbox_sub = Some(sub_inbox);
    app.settings._todo_sub = Some(sub_todo);
    app.settings._tmpl_sub = Some(sub_tmpl);
    app.settings._attach_sub = Some(sub_attach);
}

/// Closes every secondary modal owned by the settings dialog (font picker, template picker,
/// keymap capture/confirm, AI provider editor, security enrollment wizard, QR export).
pub fn close_submodals(app: &mut RustdianApp) {
    app.settings.fonts.picker = None;
    app.settings.fonts.number = None;
    app.settings.template_picker = None;
    app.settings.export_qr_open = false;
    app.settings.search_query.clear();
    app.settings.search_highlight = 0;
    app.ext.security.settings.wizard = None;
    app.ext.ai.settings.editing = None;
    app.ext.ai.settings.test = crate::ui::ai_ui::settings::TestState::Idle;
    crate::ui::keymap_ui::close_modals(app);
}

/// Keyboard handling while the dialog is open. Return true when the key was consumed.
pub fn handle_key(app: &mut RustdianApp, ev: &KeyDownEvent) -> bool {
    if app.settings.open && ev.keystroke.key == "escape" {
        if crate::ui::fonts_ui::handle_escape(app) {
            return true;
        }
        if app.settings.template_picker.is_some() {
            app.settings.template_picker = None;
            return true;
        }
        if app.ext.security.settings.wizard.is_some() {
            app.ext.security.settings.wizard = None;
            return true;
        }
        if app.ext.ai.settings.editing.is_some() {
            app.ext.ai.settings.editing = None;
            app.ext.ai.settings.test = crate::ui::ai_ui::settings::TestState::Idle;
            return true;
        }
        if app.settings.export_qr_open {
            app.settings.export_qr_open = false;
            return true;
        }
        if !app.settings.search_query.trim().is_empty() {
            app.settings.search_query.clear();
            app.settings.search_highlight = 0;
            return true;
        }
        app.settings.open = false;
        close_submodals(app);
        return true;
    }
    false
}

/// Next entry of `options` after `current` (wraps around). Unknown values give the first entry.
#[cfg(test)]
pub fn next_preset<'a>(options: &[&'a str], current: &str) -> &'a str {
    match options.iter().position(|o| *o == current) {
        Some(i) => options[(i + 1) % options.len()],
        None => options[0],
    }
}

/// The example shown under the date format: `date` rendered with `fmt`.
pub fn date_format_example(date: Date, fmt: &str) -> String {
    daily::format_date(date, fmt)
}

impl RustdianApp {
    /// Checks for application updates from GitHub. If `manual` is true, displays toast notifications.
    pub fn trigger_check_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        #[cfg(feature = "no-self-update")]
        {
            let _ = (manual, cx);
        }
        #[cfg(not(feature = "no-self-update"))]
        {
            if crate::update::is_update_disabled() {
                return;
            }
            if matches!(
                self.settings.update,
                crate::update::UpdateState::Checking
                    | crate::update::UpdateState::Downloading { .. }
                    | crate::update::UpdateState::Verifying { .. }
                    | crate::update::UpdateState::Applying { .. }
            ) {
                return;
            }
            self.settings.update = crate::update::UpdateState::Checking;
            cx.notify();

            let current_version = env!("CARGO_PKG_VERSION");
            let owner = crate::update::DEFAULT_REPO_OWNER;
            let repo = crate::update::DEFAULT_REPO_NAME;

            cx.spawn(async move |this, cx| {
                let res =
                    cx.background_executor()
                        .spawn(async move {
                            crate::update::check_for_update(owner, repo, current_version)
                        })
                        .await;
                let _ = this.update(cx, |app, cx| {
                    match res {
                        Ok(Some(info)) => {
                            let ver = info.version.clone();
                            app.settings.update_last_info = Some(info.clone());
                            app.settings.update = crate::update::UpdateState::Available(info);
                            app.toast_action(
                                crate::ui::ext::ToastKind::Info,
                                format!("发现新版本 v{ver}，可前往设置查看"),
                                crate::ui::ext::ToastAction::OpenSettingsCategory(CAT_ABOUT),
                            );
                        }
                        Ok(None) => {
                            let now = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0);
                            app.settings.update =
                                crate::update::UpdateState::UpToDate { checked_at: now };
                            if manual {
                                app.toast(crate::ui::ext::ToastKind::Success, "当前已是最新版本");
                            }
                        }
                        Err(err) => {
                            app.settings.update = crate::update::UpdateState::Failed(err.clone());
                            if manual {
                                app.toast(
                                    crate::ui::ext::ToastKind::Error,
                                    format!("检查更新失败: {err}"),
                                );
                            }
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// Downloads the available update installer.
    pub fn trigger_download_update(
        &mut self,
        info: crate::update::UpdateInfo,
        cx: &mut Context<Self>,
    ) {
        #[cfg(feature = "no-self-update")]
        {
            let _ = (info, cx);
        }
        #[cfg(not(feature = "no-self-update"))]
        {
            if crate::update::is_update_disabled() {
                return;
            }
            let version = info.version.clone();
            let total = info.file_size;
            let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            self.settings.update_cancel = Some(std::sync::Arc::clone(&cancel));
            self.settings.update_last_info = Some(info.clone());
            self.settings.update = crate::update::UpdateState::Downloading {
                version: version.clone(),
                progress: 0.0,
                downloaded: 0,
                total,
            };
            cx.notify();

            let (tx, mut rx) =
                futures_channel::mpsc::unbounded::<crate::update::DownloadProgress>();
            let info_clone = info.clone();
            let ver_for_rx = version.clone();
            let cancel_bg = std::sync::Arc::clone(&cancel);

            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        crate::update::download_installer_cancellable(
                            &info_clone,
                            &cancel_bg,
                            move |p| {
                                let _ = tx.unbounded_send(p);
                            },
                        )
                    })
                    .await;

                let _ = this.update(cx, |app, cx| {
                    app.settings.update_cancel = None;
                    match res {
                        Ok(crate::update::DownloadOutcome::Ready(installer_path)) => {
                            app.settings.update = crate::update::UpdateState::Ready {
                                version: version.clone(),
                                installer_path,
                            };
                            app.toast_action(
                                crate::ui::ext::ToastKind::Success,
                                format!("新版本 v{version} 已下载就绪，可立即重启更新"),
                                crate::ui::ext::ToastAction::OpenSettingsCategory(CAT_ABOUT),
                            );
                        }
                        Ok(crate::update::DownloadOutcome::Cancelled) => {
                            app.settings.update = match app.settings.update_last_info.clone() {
                                Some(last) => crate::update::UpdateState::Available(last),
                                None => crate::update::UpdateState::Idle,
                            };
                            app.toast(
                                crate::ui::ext::ToastKind::Info,
                                crate::t!("update-toast-download-cancelled"),
                            );
                        }
                        Err(err) => {
                            app.settings.update = crate::update::UpdateState::Failed(err.clone());
                            app.toast(
                                crate::ui::ext::ToastKind::Error,
                                format!("下载更新失败: {err}"),
                            );
                        }
                    }
                    cx.notify();
                });
            })
            .detach();

            cx.spawn(async move |this, cx| {
                while let Some(dp) = rx.next().await {
                    let _ = this.update(cx, |app, cx| {
                        if dp.verifying {
                            app.settings.update = crate::update::UpdateState::Verifying {
                                version: ver_for_rx.clone(),
                            };
                            cx.notify();
                            return;
                        }
                        if let crate::update::UpdateState::Downloading {
                            progress,
                            downloaded,
                            total,
                            ..
                        } = &mut app.settings.update
                        {
                            *progress = dp.progress;
                            *downloaded = dp.downloaded;
                            *total = dp.total;
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        }
    }

    /// Cooperatively cancels the currently active update download (keeping `.part` for resume).
    #[cfg_attr(feature = "no-self-update", allow(dead_code))]
    pub fn cancel_download_update(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = &self.settings.update_cancel {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            cx.notify();
        }
    }

    /// Triggers hand-off to the standalone updater window and graceful restart.
    pub fn trigger_apply_update(
        &mut self,
        version: String,
        installer_path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) {
        #[cfg(feature = "no-self-update")]
        {
            let _ = (version, installer_path, cx);
        }
        #[cfg(not(feature = "no-self-update"))]
        {
            if crate::update::is_update_disabled() {
                return;
            }
            self.prepare_exit(cx);
            self.settings.update = crate::update::UpdateState::Applying {
                version: version.clone(),
            };
            cx.notify();
            let path_bg = installer_path.clone();
            let ver_bg = version.clone();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(
                        async move { crate::update::apply_update_and_restart(&path_bg, &ver_bg) },
                    )
                    .await;
                if let Err(err) = res {
                    let _ = this.update(cx, |app, cx| {
                        app.settings.update = crate::update::UpdateState::Ready {
                            version,
                            installer_path,
                        };
                        app.toast(
                            crate::ui::ext::ToastKind::Error,
                            format!("启动更新失败: {err}"),
                        );
                        cx.notify();
                    });
                }
            })
            .detach();
        }
    }

    /// Writes a change to the daily settings: updates the working copy and saves it to the vault.
    fn update_daily(&mut self, change: impl FnOnce(&mut DailySettings)) {
        let mut settings = self
            .settings
            .daily
            .clone()
            .unwrap_or_else(|| self.vault.daily_settings());
        change(&mut settings);
        if settings.save(&self.vault.root_dir).is_ok() {
            self.vault.refresh_daily_settings();
            crate::ui::memos_ui::invalidate_cache(self);
        }
        self.settings.daily = Some(settings);
    }

    /// Full-window overlay with the dialog. Called only while `settings.open` is true.
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let category = self.settings.category.min(CATEGORIES.len() - 1);
        let searching = crate::ui::settings_search::has_query(self);
        let search_hits = if searching {
            crate::ui::settings_search::search(&self.settings.search_query)
        } else {
            Vec::new()
        };
        let hit_counts = crate::ui::settings_search::category_hit_counts(&search_hits);

        let search_widget = match &self.settings.search_input {
            Some(inp) => {
                let query_empty = self.settings.search_query.is_empty();
                let placeholder = crate::t!("settings-search-placeholder");
                inp.update(cx, |i, cx| {
                    i.set_theme(t, cx);
                    i.set_borderless(true, cx);
                    i.set_placeholder(placeholder, cx);
                    if query_empty && !i.text().is_empty() {
                        i.set_text("", cx);
                    }
                });
                let trailing = if searching {
                    Some(
                        icon_button_sized(
                            &t,
                            "x",
                            IconBtnSize::Xs,
                            cx.listener(|this, _, _, cx| {
                                crate::ui::settings_search::clear_search(this, cx);
                                cx.notify();
                            }),
                        )
                        .into_any_element(),
                    )
                } else {
                    None
                };
                search_bar(&t, inp.clone(), 32.0, searching, trailing)
                    .w_full()
                    .into_any_element()
            }
            None => div().into_any_element(),
        };

        let mut nav = div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .w(px(216.0))
            .flex_none()
            .h_full()
            .bg(t.panel)
            .border_r_1()
            .border_color(t.border_subtle)
            .px(px(12.0))
            .py(px(12.0))
            .child(div().w_full().pb(px(8.0)).child(search_widget));
        let has_update_badge = matches!(
            self.settings.update,
            crate::update::UpdateState::Available(_) | crate::update::UpdateState::Ready { .. }
        );
        for (idx, (_name, ic)) in CATEGORIES.iter().enumerate() {
            let label = category_label(idx);
            let count = searching.then(|| hit_counts.get(idx).copied().unwrap_or(0));
            let show_dot = !searching && idx == CAT_ABOUT && has_update_badge;
            nav = nav.child(nav_row(
                &t,
                idx,
                &label,
                ic,
                !searching && idx == category,
                count,
                show_dot,
                cx,
            ));
        }

        let (title, subtitle, content_area) = if searching {
            let title = crate::t!("settings-search-title");
            let subtitle = crate::t!("settings-search-subtitle", count = search_hits.len());
            let area = crate::ui::settings_search::render_results(self, &search_hits, cx);
            (title, subtitle, area)
        } else {
            let body: AnyElement = match category {
                0 => editor_section(self, cx).into_any_element(),
                1 => appearance_section(self, cx).into_any_element(),
                2 => daily_section(self, cx).into_any_element(),
                3 => crate::ui::sync_ui::render_settings_section(self, cx),
                4 => crate::ui::ai_ui::render_settings_section(self, cx),
                5 => crate::ui::memos_ui::render_settings_section(self, cx),
                6 => crate::ui::miniflux_ui::render_settings_section(self, cx),
                7 => crate::ui::keymap_ui::render_section(self, cx),
                8 => crate::ui::vaults_ui::render_library_section(self, cx),
                9 => crate::ui::security_ui::render_settings_section(self, cx),
                _ => about_section(self, cx).into_any_element(),
            };
            let area = div()
                .id("settings_body")
                .flex_1()
                .w_full()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.settings.scroll)
                .pt(px(2.0))
                .pb(px(24.0))
                .pr(px(8.0))
                .child(body)
                .into_any_element();
            (category_label(category), category_subtitle(category), area)
        };

        let close_btn = icon_button(
            &t,
            "x",
            cx.listener(|this, _, _, cx| {
                this.run_command(AppCommand::CloseSettings);
                cx.notify();
            }),
        );

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(52.0))
            .px(px(22.0))
            .bg(t.panel)
            .rounded_t(px(RADIUS_XL - 1.0))
            .border_b_1()
            .border_color(t.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(icon("settings", 16.0, t.tx2))
                    .child(
                        div()
                            .font_family(display_family(&t))
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.tx)
                            .child(SharedString::from(crate::t!("settings-title"))),
                    ),
            )
            .child(close_btn);

        let heading_row = div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .pb(px(14.0))
            .mb(px(6.0))
            .border_b_1()
            .border_color(t.border_subtle)
            .child(heading(&t, &title))
            .when(!subtitle.is_empty(), |el| {
                el.child(div().text_size(px(12.5)).text_color(t.tx3).child(subtitle))
            });

        // The heading stays put; the section (or search results) scrolls when taller than the pane.
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(32.0))
            .pt(px(22.0))
            .flex()
            .flex_col()
            .overflow_hidden()
            .children(crate::ui::config_ui::banner(self, cx))
            .child(heading_row)
            .child(content_area);

        let middle = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .child(nav)
            .child(main);

        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(52.0))
            .px(px(20.0))
            .bg(t.panel)
            .rounded_b(px(RADIUS_XL - 1.0))
            .border_t_1()
            .border_color(t.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(button_sized(
                        &t,
                        &crate::t!("settings-mobile-qr-sync"),
                        ButtonKind::Ghost,
                        ButtonSize::Small,
                        Some("qrcode"),
                        cx.listener(|this, _, _, cx| {
                            this.settings.export_qr_open = true;
                            cx.notify();
                        }),
                    ))
                    .child(div().w(px(1.0)).h(px(14.0)).bg(t.border_subtle))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .text_color(t.tx3)
                            .child(icon("check", 13.0, t.ok))
                            .child(SharedString::from(crate::t!("settings-autosave-hint"))),
                    ),
            )
            .child(button(
                &t,
                &crate::t!("settings-done"),
                ButtonKind::Primary,
                None,
                cx.listener(|this, _, _, cx| {
                    this.run_command(AppCommand::CloseSettings);
                    cx.notify();
                }),
            ));

        let dialog = div()
            .flex()
            .flex_col()
            .w(px(920.0))
            .h(px(640.0))
            .rounded(px(RADIUS_XL))
            .overflow_hidden()
            .bg(t.surface)
            .border_1()
            .border_color(t.border_default)
            .shadow(t.shadow_modal())
            // Clicks inside the dialog must not reach the scrim, which closes it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(middle)
            .child(footer);

        crate::ui::widgets::overlay::scrim_shell(
            &t,
            true,
            cx.listener(|this, _, _, cx| {
                this.run_command(AppCommand::CloseSettings);
                cx.notify();
            }),
        )
        .child(dialog)
        .when(self.settings.export_qr_open, |d| {
            d.child(crate::ui::export_config::render_modal(self, cx))
        })
        .children(crate::ui::fonts_ui::render_picker_modal(self, cx))
        .children(crate::ui::template_ui::render_settings_picker_modal(
            self, cx,
        ))
        .children(crate::ui::ai_ui::settings::render_edit_modal(self, cx))
        .children(crate::ui::security_ui::settings::render_wizard_modal(
            self, cx,
        ))
        .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// Building blocks
// ---------------------------------------------------------------------------

fn heading(t: &ActiveTheme, text: &str) -> Div {
    div()
        .font_family(display_family(t))
        .text_size(px(17.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.tx)
        .child(SharedString::from(text.to_string()))
}

#[allow(clippy::too_many_arguments)]
fn nav_row(
    t: &ActiveTheme,
    idx: usize,
    name: &str,
    ic: &str,
    on: bool,
    match_count: Option<usize>,
    show_dot: bool,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let is_light = t.mode == ThemeMode::Light;
    let icon_color = if on {
        if is_light { t.ac_on } else { t.ac }
    } else {
        t.tx3
    };
    let text_color = if on {
        if is_light { t.ac_on } else { t.ac }
    } else {
        t.tx2
    };
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .h(px(36.0))
        .px(px(12.0))
        .rounded(px(RADIUS_M))
        .cursor_pointer()
        .text_size(px(13.0))
        .text_color(text_color)
        .font_weight(if on {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .when(match_count == Some(0), |d| d.opacity(0.48))
        .child(icon(ic, 16.0, icon_color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(name.to_string())),
        );
    if let Some(count) = match_count
        && count > 0
    {
        row = row.child(badge(t, &count.to_string(), BadgeKind::Accent));
    } else if show_dot {
        row = row.child(div().size(px(6.0)).flex_none().rounded_full().bg(t.ac));
    }
    if on {
        row = row.bg(if is_light { t.ac } else { t.elevated });
        if !is_light {
            row = row.child(div().size(px(6.0)).rounded_full().bg(t.ac));
        }
    } else {
        row = row.hover(|s| s.bg(t.hover).text_color(t.tx));
    }
    row.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, _, _, cx| {
            crate::ui::settings_search::clear_search(this, cx);
            this.settings.category = idx;
            close_submodals(this);
            if idx == CAT_DAILY
                && let Some(inp) = &this.settings.attach_folder_input
            {
                let name =
                    crate::ui::attach_ui::settings::folder_name(&this.ext.attach.settings.folder);
                inp.update(cx, |i, cx| i.set_text(&name, cx));
            }
            this.settings
                .scroll
                .set_offset(gpui::point(px(0.0), px(0.0)));
            cx.notify();
        }),
    )
}

/// One settings row: title and description on the left, a control on the right.
pub(crate) fn setting_row(
    t: &ActiveTheme,
    title: &str,
    desc: &str,
    control: impl IntoElement,
    last: bool,
) -> Div {
    form_row(t, title, desc, control, last)
}

/// One theme preview card: a mini layout drawn with the theme's own colours.
fn theme_card(
    t: &ActiveTheme,
    kind: ThemeKind,
    selected: bool,
    cmd: AppCommand,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let p = ActiveTheme::from_kind(kind);
    let bar = |x: f32, y: f32, w: f32, h: f32, color: Rgba| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .rounded(px(2.0))
            .bg(color)
    };
    let line_col = Rgba { a: 0.3, ..p.ac };

    let card_border = if selected {
        t.ac
    } else {
        match (t.mode, p.mode) {
            (ThemeMode::Light, ThemeMode::Dark) => Rgba {
                a: 0.16,
                r: 0.0,
                g: 0.0,
                b: 0.0,
            },
            (ThemeMode::Dark, ThemeMode::Dark) => p.line_soft,
            _ => t.border_default,
        }
    };

    let border_hover = t.border_hover;
    let mut preview = div()
        .relative()
        .w_full()
        .min_w(px(72.0))
        .h(px(64.0))
        .rounded(px(RADIUS_M))
        .overflow_hidden()
        .bg(p.sheet)
        .when(selected, |d| d.border_2().border_color(t.ac))
        .when(!selected, |d| {
            d.border_1()
                .border_color(card_border)
                .hover(move |h| h.border_color(border_hover))
        })
        .child(
            div()
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .bottom(px(0.0))
                .w(px(27.0))
                .rounded_l(px((RADIUS_M - 2.0).max(2.0)))
                .bg(p.chrome),
        )
        .child(bar(35.0, 11.0, 32.0, 5.0, p.ac))
        .child(bar(35.0, 23.0, 46.0, 3.0, line_col))
        .child(bar(35.0, 32.0, 36.0, 3.0, line_col))
        .child(bar(35.0, 41.0, 42.0, 3.0, line_col));

    if selected {
        preview = preview.child(
            div()
                .absolute()
                .right(px(5.0))
                .top(px(5.0))
                .size(px(16.0))
                .rounded_full()
                .bg(t.ac)
                .flex()
                .items_center()
                .justify_center()
                .child(icon("check", 10.0, t.ac_on)),
        );
    }

    div()
        .flex()
        .flex_1()
        .min_w_0()
        .flex_col()
        .gap(px(5.0))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                this.run_command(cmd.clone());
                cx.notify();
            }),
        )
        .child(preview)
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .text_size(px(12.0))
                .font_weight(if selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if selected { t.ac } else { t.tx2 })
                .child(kind.localized_name()),
        )
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

fn editor_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let live = app.live_preview;
    let autoname_on =
        crate::ui::files_ui::autoname::load(&app.vault.root_dir).auto_name_from_heading;

    let (bn_title, bn_kind) = if live {
        (crate::t!("settings-editor-status-live"), BadgeKind::Ok)
    } else {
        (
            crate::t!("settings-editor-status-source"),
            BadgeKind::Accent,
        )
    };
    let bn_sub = if autoname_on {
        crate::t!("settings-editor-status-sub-auto")
    } else {
        crate::t!("settings-editor-status-sub-manual")
    };
    let mode_opts = [
        crate::t!("settings-editor-mode-live"),
        crate::t!("settings-editor-mode-source"),
    ];
    let mode_seg = segmented(
        &t,
        &mode_opts,
        usize::from(!live),
        Rc::new(cx.listener(|this, idx: &usize, _, cx| {
            this.live_preview = *idx == 0;
            cx.notify();
        })),
    );
    let banner = status_banner(
        &t,
        if live { "eye" } else { "code" },
        &bn_title,
        Some(&bn_sub),
        bn_kind,
        mode_seg,
    );

    // Visual preview cards for Live Preview vs Source Mode
    let editor_mode_card = |id: &'static str,
                            is_live_card: bool,
                            title: String,
                            desc: String,
                            selected: bool,
                            cx: &mut Context<RustdianApp>| {
        let preview = if is_live_card {
            div()
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(5.0))
                .w_full()
                .h(px(62.0))
                .px(px(12.0))
                .rounded(px(6.0))
                .bg(t.input_bg)
                .child(div().w(px(86.0)).h(px(6.0)).rounded(px(3.0)).bg(t.ac))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().w(px(2.5)).h(px(16.0)).rounded_full().bg(t.ac_line))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(div().w(px(116.0)).h(px(3.5)).rounded(px(2.0)).bg(t.tx3))
                                .child(
                                    div()
                                        .w(px(78.0))
                                        .h(px(3.5))
                                        .rounded(px(2.0))
                                        .bg(t.border_default),
                                ),
                        ),
                )
        } else {
            div()
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(2.0))
                .w_full()
                .h(px(62.0))
                .px(px(12.0))
                .rounded(px(6.0))
                .bg(t.input_bg)
                .font_family(SharedString::from(fonts::current().code_family.clone()))
                .text_size(px(10.5))
                .line_height(px(14.0))
                .child(div().text_color(t.ac).child("# Heading"))
                .child(div().text_color(t.tx2).child("> **quote** text"))
                .child(div().text_color(t.tx3).child("- [x] markdown"))
        };

        div()
            .id(id)
            .flex()
            .flex_1()
            .flex_col()
            .gap(px(8.0))
            .p(px(10.0))
            .rounded(px(10.0))
            .bg(if selected { t.ac_soft } else { t.elevated })
            .border_1()
            .border_color(if selected { t.ac } else { t.border_default })
            .cursor_pointer()
            .hover(|s| s.border_color(t.ac_line))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.live_preview = is_live_card;
                    cx.notify();
                }),
            )
            .child(preview)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(icon(
                                        if is_live_card { "eye" } else { "code" },
                                        13.5,
                                        if selected { t.ac } else { t.tx3 },
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if selected { t.ac } else { t.tx })
                                            .child(SharedString::from(title)),
                                    ),
                            )
                            .when(selected, |d| d.child(icon("check", 13.5, t.ac))),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .text_color(t.tx3)
                            .child(SharedString::from(desc)),
                    ),
            )
    };

    let mode_card = setting_card(&t).py(px(12.0)).child(
        div()
            .flex()
            .gap(px(10.0))
            .w_full()
            .child(editor_mode_card(
                "editor-mode-live",
                true,
                crate::t!("settings-editor-mode-live"),
                crate::t!("settings-editor-mode-live-desc"),
                live,
                cx,
            ))
            .child(editor_mode_card(
                "editor-mode-source",
                false,
                crate::t!("settings-editor-mode-source"),
                crate::t!("settings-editor-mode-source-desc"),
                !live,
                cx,
            )),
    );

    let behavior_card = setting_card(&t)
        .child(setting_row(
            &t,
            &crate::t!("settings-autoname"),
            &crate::t!("settings-autoname-desc"),
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(badge(
                    &t,
                    &crate::t!(if autoname_on {
                        "settings-state-on"
                    } else {
                        "settings-state-off"
                    }),
                    if autoname_on {
                        BadgeKind::Ok
                    } else {
                        BadgeKind::Neutral
                    },
                ))
                .child(toggle_view(&t, autoname_on).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        crate::ui::files_ui::autoname::toggle(this);
                        cx.notify();
                    }),
                )),
            false,
        ))
        .child(setting_row(
            &t,
            &crate::t!("typewriter-mode"),
            &crate::t!("typewriter-mode-desc"),
            toggle_view(&t, app.typewriter_mode).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.run_command(AppCommand::ToggleTypewriterMode);
                    cx.notify();
                }),
            ),
            false,
        ))
        .child({
            let cur_goal = app.daily_word_goal;
            let presets = jiyue_core::config::prefs::GOAL_PRESETS;
            let labels: Vec<String> = presets
                .iter()
                .map(|&g| {
                    if g == 0 {
                        crate::t!("settings-state-off")
                    } else {
                        g.to_string()
                    }
                })
                .collect();
            let sel = presets.iter().position(|&g| g == cur_goal).unwrap_or(0);
            setting_row(
                &t,
                &crate::t!("goal-daily-label"),
                &crate::t!("goal-daily-desc"),
                segmented(
                    &t,
                    &labels,
                    sel,
                    Rc::new(cx.listener(move |this, idx: &usize, _, cx| {
                        let g = presets.get(*idx).copied().unwrap_or(0);
                        this.run_command(AppCommand::SetDailyWordGoal(g));
                        cx.notify();
                    })),
                ),
                false,
            )
        })
        .child(setting_row(
            &t,
            &crate::t!("settings-editor-attach-row"),
            &crate::t!("settings-editor-attach-desc"),
            button_sized(
                &t,
                &crate::t!("settings-editor-attach-btn"),
                ButtonKind::Secondary,
                ButtonSize::Small,
                Some("sliders"),
                cx.listener(|this, _, _, cx| {
                    crate::ui::attach_ui::open_settings(this, cx);
                    cx.notify();
                }),
            ),
            true,
        ));

    div()
        .flex()
        .flex_col()
        .w_full()
        .pb(px(16.0))
        .child(banner)
        .child(section_title_icon(
            &t,
            Some("eye"),
            &crate::t!("settings-editor-mode-section"),
        ))
        .child(mode_card)
        .child(section_title_icon(
            &t,
            Some("pencil"),
            &crate::t!("settings-editor-behavior-section"),
        ))
        .child(behavior_card)
        .child(div().pt(px(12.0)).child(callout_banner(
            &t,
            "keyboard",
            &crate::t!("settings-editor-shortcuts-hint"),
            BadgeKind::Accent,
        )))
}

fn appearance_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let cur_locale = crate::i18n::configured_locale();
    let lang_label = crate::i18n::SUPPORTED_LOCALES
        .iter()
        .find(|(code, _)| *code == cur_locale)
        .map(|(_, label)| *label)
        .unwrap_or(&cur_locale);
    let font_cfg = fonts::appearance();
    let size_txt = if font_cfg.editor_font_size.fract() == 0.0 {
        format!("{:.0}", font_cfg.editor_font_size)
    } else {
        format!("{:.1}", font_cfg.editor_font_size)
    };
    let lh_txt = format!("{:.2}", font_cfg.line_height)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string();

    let banner = status_banner(
        &t,
        "palette",
        &crate::t!(
            "settings-appearance-status-title",
            style = app.ui_style.localized_name(),
            theme = t.kind.localized_name()
        ),
        Some(&crate::t!(
            "settings-appearance-status-sub",
            size = size_txt,
            lh = lh_txt,
            lang = lang_label
        )),
        BadgeKind::Accent,
        button_sized(
            &t,
            &crate::t!("settings-open-style-guide"),
            ButtonKind::Secondary,
            ButtonSize::Small,
            Some("sparkles"),
            cx.listener(|this, _, _, cx| {
                this.run_command(AppCommand::OpenStyleOnboarding);
                cx.notify();
            }),
        ),
    );

    let mut style_cards = div().flex().w_full().gap(px(10.0));
    for style in crate::theme::UiStyle::all() {
        style_cards = style_cards.child(crate::ui::style_onboarding::style_preview_card(
            &t,
            style,
            app.ui_style == style,
            true,
            cx,
        ));
    }
    let style_block = form_block(
        &t,
        &crate::t!("settings-ui-style"),
        &crate::t!("settings-ui-style-desc"),
        Some("sparkles"),
        style_cards,
        false,
    );

    let mode_labels = [
        crate::t!("settings-appearance-system"),
        crate::t!("settings-appearance-light"),
        crate::t!("settings-appearance-dark"),
    ];
    let mode_label_refs: Vec<&str> = mode_labels.iter().map(String::as_str).collect();
    let mode_idx = match app.theme_mode {
        crate::theme::AppearanceMode::System => 0,
        crate::theme::AppearanceMode::Light => 1,
        crate::theme::AppearanceMode::Dark => 2,
    };
    let mode_seg = segmented(
        &t,
        &mode_label_refs,
        mode_idx,
        Rc::new(cx.listener(|this, idx: &usize, _, cx| {
            let mode = match idx {
                0 => crate::theme::AppearanceMode::System,
                1 => crate::theme::AppearanceMode::Light,
                _ => crate::theme::AppearanceMode::Dark,
            };
            this.run_command(AppCommand::SetAppearanceMode(mode));
            cx.notify();
        })),
    );
    let mode_row = setting_row(
        &t,
        &crate::t!("settings-appearance-mode"),
        &crate::t!("settings-appearance-mode-desc"),
        mode_seg,
        false,
    );

    let mut light_cards = div().flex().w_full().gap(px(10.0));
    for kind in ThemeKind::light_themes() {
        light_cards = light_cards.child(theme_card(
            &t,
            kind,
            app.light_theme == kind,
            AppCommand::SetLightTheme(kind),
            cx,
        ));
    }
    let light_theme_block = form_block(
        &t,
        &crate::t!("settings-light-theme"),
        &crate::t!("settings-light-theme-desc"),
        Some("palette"),
        light_cards,
        false,
    );

    let mut dark_cards = div().flex().w_full().gap(px(10.0));
    for kind in ThemeKind::dark_themes() {
        dark_cards = dark_cards.child(theme_card(
            &t,
            kind,
            app.dark_theme == kind,
            AppCommand::SetDarkTheme(kind),
            cx,
        ));
    }
    let dark_theme_block = form_block(
        &t,
        &crate::t!("settings-dark-theme"),
        &crate::t!("settings-dark-theme-desc"),
        Some("palette"),
        dark_cards,
        true,
    );

    let left_toggle = toggle_view(&t, app.left_sidebar_open).on_mouse_down(
        MouseButton::Left,
        cx.listener(|this, _, _, cx| {
            this.run_command(AppCommand::ToggleSidebar);
            cx.notify();
        }),
    );
    let right_toggle = toggle_view(&t, app.right_sidebar_open).on_mouse_down(
        MouseButton::Left,
        cx.listener(|this, _, _, cx| {
            this.run_command(AppCommand::ToggleRightPanel);
            cx.notify();
        }),
    );

    let locale_labels: Vec<&str> = crate::i18n::SUPPORTED_LOCALES
        .iter()
        .map(|(_, label)| *label)
        .collect();
    let locale_idx = crate::i18n::SUPPORTED_LOCALES
        .iter()
        .position(|(code, _)| *code == cur_locale)
        .unwrap_or(0);
    let lang_seg = segmented(
        &t,
        &locale_labels,
        locale_idx,
        Rc::new(cx.listener(|this, idx: &usize, _, cx| {
            if let Some((code, _)) = crate::i18n::SUPPORTED_LOCALES.get(*idx) {
                crate::i18n::set_locale(code);
                crate::config_store::sync_ui(this);
                cx.notify();
            }
        })),
    );

    let theme_card_group = setting_card(&t)
        .child(style_block)
        .child(mode_row)
        .child(light_theme_block)
        .child(dark_theme_block);

    let layout_card = setting_card(&t)
        .child(setting_row(
            &t,
            &crate::t!("settings-language"),
            &crate::t!("settings-language-desc"),
            lang_seg,
            false,
        ))
        .child(setting_row(
            &t,
            &crate::t!("settings-show-left-sidebar"),
            &crate::t!("settings-show-left-sidebar-desc"),
            left_toggle,
            false,
        ))
        .child(setting_row(
            &t,
            &crate::t!("settings-show-right-panel"),
            &crate::t!("settings-show-right-panel-desc"),
            right_toggle,
            true,
        ));

    div()
        .flex()
        .flex_col()
        .w_full()
        .pb(px(16.0))
        .child(banner)
        .child(section_title_icon(
            &t,
            Some("palette"),
            &crate::t!("settings-theme-section"),
        ))
        .child(theme_card_group)
        .child(section_title_icon(
            &t,
            Some("layout-sidebar"),
            &crate::t!("settings-layout-section"),
        ))
        .child(layout_card)
        .child(crate::ui::fonts_ui::render_section(app, cx))
}

fn daily_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let root = app.vault.root_dir.clone();
    let daily = app
        .settings
        .daily
        .clone()
        .unwrap_or_else(|| app.vault.daily_settings());
    let inbox_cfg = jiyue_core::inbox::InboxSettings::load(&root);
    let top_folders = jiyue_core::inbox::list_vault_top_folders(&root);

    for inp in [
        &app.settings.daily_folder_input,
        &app.settings.inbox_folder_input,
        &app.settings.todo_folder_input,
        &app.settings.template_folder_input,
        &app.settings.attach_folder_input,
    ]
    .into_iter()
    .flatten()
    {
        inp.update(cx, |i, cx| i.set_theme(t, cx));
    }

    // 1. Daily folder row
    let mut folder_presets = option_rail(&t);
    let mut daily_candidates: Vec<String> =
        FOLDER_PRESETS.iter().map(|s| (*s).to_string()).collect();
    for f in &top_folders {
        let low = f.to_lowercase();
        if (low.contains("daily") || low.contains("日记") || low.contains("journal"))
            && !daily_candidates.iter().any(|x| x == f)
        {
            daily_candidates.push(f.clone());
        }
    }
    for name in daily_candidates {
        let on = name == daily.folder;
        let name_click = name.clone();
        folder_presets = folder_presets.child(rail_option(
            &t,
            Some("folder"),
            &name,
            on,
            cx.listener(move |this, _, _, cx| {
                let target = name_click.clone();
                this.update_daily(|d| d.folder = target.clone());
                if let Some(inp) = &this.settings.daily_folder_input {
                    inp.update(cx, |i, cx| i.set_text(&target, cx));
                }
                cx.notify();
            }),
        ));
    }
    let folder_input = div()
        .w(px(200.0))
        .h(px(30.0))
        .when_some(app.settings.daily_folder_input.clone(), |d, inp| {
            d.child(inp)
        });

    // 2. Inbox / fleeting capture folder row (smart-matches existing folders like `📥 Inbox ...`)
    let mut inbox_candidates: Vec<String> =
        INBOX_PRESETS.iter().map(|s| (*s).to_string()).collect();
    for f in &top_folders {
        let low = f.to_lowercase();
        if (low.contains("inbox") || f.contains("收集") || f.contains("闪念") || f.contains("随手"))
            && !inbox_candidates.iter().any(|x| x == f)
        {
            inbox_candidates.push(f.clone());
        }
    }
    let mut inbox_presets = option_rail(&t);
    for name in inbox_candidates {
        let on = name == inbox_cfg.folder;
        let name_click = name.clone();
        inbox_presets = inbox_presets.child(rail_option(
            &t,
            Some("folder"),
            &name,
            on,
            cx.listener(move |this, _, _, cx| {
                let root = this.vault.root_dir.clone();
                let mut cfg = jiyue_core::inbox::InboxSettings::load(&root);
                cfg.folder = name_click.clone();
                let _ = cfg.save(&root);
                crate::ui::memos_ui::invalidate_cache(this);
                if let Some(inp) = &this.settings.inbox_folder_input {
                    inp.update(cx, |i, cx| i.set_text(&name_click, cx));
                }
                cx.notify();
            }),
        ));
    }
    let inbox_input = div()
        .w(px(200.0))
        .h(px(30.0))
        .when_some(app.settings.inbox_folder_input.clone(), |d, inp| {
            d.child(inp)
        });

    // 3. Todo folder row
    let mut todo_candidates: Vec<String> = TODO_PRESETS.iter().map(|s| (*s).to_string()).collect();
    for f in &top_folders {
        let low = f.to_lowercase();
        if (low.contains("todo") || f.contains("待办") || f.contains("任务"))
            && !todo_candidates.iter().any(|x| x == f)
        {
            todo_candidates.push(f.clone());
        }
    }
    let mut todo_presets = option_rail(&t);
    for name in todo_candidates {
        let on = name == inbox_cfg.todo_folder;
        let name_click = name.clone();
        todo_presets = todo_presets.child(rail_option(
            &t,
            Some("folder"),
            &name,
            on,
            cx.listener(move |this, _, _, cx| {
                let root = this.vault.root_dir.clone();
                let mut cfg = jiyue_core::inbox::InboxSettings::load(&root);
                cfg.todo_folder = name_click.clone();
                let _ = cfg.save(&root);
                crate::ui::memos_ui::invalidate_cache(this);
                if let Some(inp) = &this.settings.todo_folder_input {
                    inp.update(cx, |i, cx| i.set_text(&name_click, cx));
                }
                cx.notify();
            }),
        ));
    }
    let todo_input = div()
        .w(px(200.0))
        .h(px(30.0))
        .when_some(app.settings.todo_folder_input.clone(), |d, inp| {
            d.child(inp)
        });

    // 4. Attachments folder row (synced directly with `[attachments]` and `app.ext.attach.settings`)
    let attach_settings = &app.ext.attach.settings;
    let attach_mode = crate::ui::attach_ui::settings::mode_index(&attach_settings.folder);
    let attach_uses_name = attach_mode == 1 || attach_mode == 3;
    let attach_cur_name = crate::ui::attach_ui::settings::folder_name(&attach_settings.folder);

    let mode_order = [1usize, 2usize, 3usize, 0usize];
    let mode_labels = [
        crate::t!("settings-attach-mode-fixed"),
        crate::t!("settings-attach-mode-same"),
        crate::t!("settings-attach-mode-sub"),
        crate::t!("settings-attach-mode-root"),
    ];
    let mode_selected = mode_order
        .iter()
        .position(|&m| m == attach_mode)
        .unwrap_or(0);
    let mode_seg = segmented(
        &t,
        &mode_labels,
        mode_selected,
        Rc::new(cx.listener(move |this, pos: &usize, _, cx| {
            let idx = mode_order.get(*pos).copied().unwrap_or(1);
            let current_name = this
                .settings
                .attach_folder_input
                .as_ref()
                .map(|i| i.read(cx).text())
                .unwrap_or_else(|| {
                    crate::ui::attach_ui::settings::folder_name(&this.ext.attach.settings.folder)
                });
            let next = crate::ui::attach_ui::settings::folder_for(idx, &current_name);
            this.ext.attach.settings.folder = next.clone();
            let _ = crate::ui::attach_ui::settings::save(
                &this.vault.root_dir,
                &this.ext.attach.settings,
            );
            let display = crate::ui::attach_ui::settings::folder_name(&next);
            if let Some(inp) = &this.settings.attach_folder_input {
                inp.update(cx, |i, cx| i.set_text(&display, cx));
            }
            cx.notify();
        })),
    );

    let mut attach_extra = div().flex().flex_col().gap(px(8.0)).child(mode_seg);

    if attach_uses_name {
        let mut attach_name_chips = option_rail(&t);
        let mut attach_candidates: Vec<String> =
            ATTACH_PRESETS.iter().map(|s| (*s).to_string()).collect();
        for f in &top_folders {
            let low = f.to_lowercase();
            if (low.contains("resource") || low.contains("asset") || f.contains("附件"))
                && !attach_candidates.iter().any(|x| x == f)
            {
                attach_candidates.push(f.clone());
            }
        }
        for name in attach_candidates {
            let on = name == attach_cur_name;
            let name_click = name.clone();
            attach_name_chips = attach_name_chips.child(rail_option(
                &t,
                Some("folder"),
                &name,
                on,
                cx.listener(move |this, _, _, cx| {
                    let mode = crate::ui::attach_ui::settings::mode_index(
                        &this.ext.attach.settings.folder,
                    );
                    let target_mode = if mode == 1 || mode == 3 { mode } else { 1 };
                    let target = name_click.clone();
                    this.ext.attach.settings.folder =
                        crate::ui::attach_ui::settings::folder_for(target_mode, &target);
                    let _ = crate::ui::attach_ui::settings::save(
                        &this.vault.root_dir,
                        &this.ext.attach.settings,
                    );
                    if let Some(inp) = &this.settings.attach_folder_input {
                        inp.update(cx, |i, cx| i.set_text(&target, cx));
                    }
                    cx.notify();
                }),
            ));
        }
        attach_extra = attach_extra.child(attach_name_chips);
    }

    let attach_control: gpui::AnyElement = if attach_uses_name {
        div()
            .w(px(200.0))
            .h(px(30.0))
            .when_some(app.settings.attach_folder_input.clone(), |d, inp| {
                d.child(inp)
            })
            .into_any_element()
    } else {
        badge(
            &t,
            &crate::t!(if attach_mode == 0 {
                "settings-attach-mode-root-hint"
            } else {
                "settings-attach-mode-same-hint"
            }),
            BadgeKind::Neutral,
        )
        .into_any_element()
    };

    let dirs_card = setting_card(&t)
        .child(form_row_with_extra(
            &t,
            &crate::t!("settings-daily-folder"),
            &crate::t!("settings-daily-folder-desc"),
            folder_input,
            folder_presets,
            false,
        ))
        .child(form_row_with_extra(
            &t,
            &crate::t!("settings-daily-inbox-folder"),
            &crate::t!("settings-daily-inbox-folder-desc"),
            inbox_input,
            inbox_presets,
            false,
        ))
        .child(form_row_with_extra(
            &t,
            &crate::t!("settings-daily-todo-folder"),
            &crate::t!("settings-daily-todo-folder-desc"),
            todo_input,
            todo_presets,
            false,
        ))
        .child(crate::ui::template_ui::folder_row(app, cx))
        .child(form_row_with_extra(
            &t,
            &crate::t!("settings-daily-attach-folder"),
            &crate::t!("settings-daily-attach-folder-desc"),
            attach_control,
            attach_extra,
            true,
        ));

    // Date format preset rail + templates card
    let mut format_options: Vec<String> = DATE_FORMAT_PRESETS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    if !format_options.iter().any(|f| f == &daily.date_format) {
        format_options.push(daily.date_format.clone());
    }
    let mut format_rail = option_rail(&t);
    for fmt in format_options {
        let on = fmt == daily.date_format;
        let pick_fmt = fmt.clone();
        format_rail = format_rail.child(rail_option(
            &t,
            Some("calendar"),
            &fmt,
            on,
            cx.listener(move |this, _, _, cx| {
                this.update_daily(|d| d.date_format = pick_fmt.clone());
                cx.notify();
            }),
        ));
    }
    let example = date_format_example(Date::today(), &daily.date_format);
    let format_badge = badge(
        &t,
        &crate::t!("settings-daily-format-example", example = example.as_str()),
        BadgeKind::Accent,
    );

    let init_templates_btn = button_sized(
        &t,
        &crate::t!("settings-daily-init-templates-btn"),
        ButtonKind::Secondary,
        ButtonSize::Small,
        Some("sparkles"),
        cx.listener(|this, _, _, cx| {
            crate::ui::template_ui::run(
                this,
                crate::ui::template_ui::Command::InitStandardTemplates,
                cx,
            );
        }),
    );

    let templates_card = setting_card(&t)
        .child(form_row_with_extra(
            &t,
            &crate::t!("settings-daily-format"),
            &crate::t!("settings-daily-format-desc"),
            format_badge,
            format_rail,
            false,
        ))
        .child(crate::ui::template_ui::daily_template_row(app, cx))
        .child(crate::ui::template_ui::todo_template_row(app, cx))
        .child(crate::ui::template_ui::inbox_template_row(app, cx))
        .child(setting_row(
            &t,
            &crate::t!("settings-daily-standard-templates"),
            &crate::t!("settings-daily-standard-templates-desc"),
            init_templates_btn,
            true,
        ));

    let daily_banner = status_banner(
        &t,
        "folder-open",
        &crate::t!("settings-daily-status-title"),
        Some(&crate::t!(
            "settings-daily-status-sub",
            daily = daily.folder.as_str(),
            inbox = inbox_cfg.folder.as_str(),
            todo = inbox_cfg.todo_folder.as_str()
        )),
        BadgeKind::Accent,
        button_sized(
            &t,
            &crate::t!("settings-daily-init-templates-btn"),
            ButtonKind::Secondary,
            ButtonSize::Small,
            Some("sparkles"),
            cx.listener(|this, _, _, cx| {
                crate::ui::template_ui::run(
                    this,
                    crate::ui::template_ui::Command::InitStandardTemplates,
                    cx,
                );
            }),
        ),
    );

    div()
        .flex()
        .flex_col()
        .w_full()
        .pb(px(16.0))
        .child(daily_banner)
        .child(section_title_icon(
            &t,
            Some("folder-open"),
            &crate::t!("settings-daily-section-dirs"),
        ))
        .child(dirs_card)
        .child(section_title_icon(
            &t,
            Some("file-text"),
            &crate::t!("settings-daily-section-templates"),
        ))
        .child(templates_card)
        .child(div().pt(px(12.0)).child(callout_banner(
            &t,
            "info-circle",
            &crate::t!("settings-daily-note-hint"),
            BadgeKind::Neutral,
        )))
}

fn about_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let brand_card = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .w_full()
        .px(px(18.0))
        .py(px(16.0))
        .rounded(px(crate::theme::RADIUS_L))
        .bg(t.ac_soft)
        .border_1()
        .border_color(t.ac_line)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(58.0))
                        .rounded(px(14.0))
                        .bg(t.elevated)
                        .border_1()
                        .border_color(t.border_subtle)
                        .shadow(t.shadow_control())
                        .child(img("logo/icon-64.png").size(px(46.0)).flex_none()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .font_family(display_family(&t))
                                        .text_size(px(20.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.tx)
                                        .child(SharedString::from(crate::t!(
                                            "settings-about-brand"
                                        ))),
                                )
                                .child(badge(
                                    &t,
                                    &format!("v{}", env!("CARGO_PKG_VERSION")),
                                    BadgeKind::Accent,
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(t.tx2)
                                .child(SharedString::from(crate::t!("settings-about-subtitle"))),
                        ),
                ),
        )
        .child(badge(
            &t,
            &crate::t!("settings-about-offline-badge"),
            BadgeKind::Ok,
        ));

    let pillar_card = |ic: &str, kind: BadgeKind, title_key: &str, desc_key: &str| {
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_col()
            .gap(px(8.0))
            .p(px(12.0))
            .rounded(px(10.0))
            .bg(t.elevated)
            .border_1()
            .border_color(t.border_subtle)
            .child(icon_badge_box(&t, ic, kind, 30.0))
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
                            .child(SharedString::from(crate::t!(title_key))),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(16.0))
                            .text_color(t.tx3)
                            .child(SharedString::from(crate::t!(desc_key))),
                    ),
            )
    };
    let pillars = div()
        .flex()
        .gap(px(10.0))
        .w_full()
        .pt(px(12.0))
        .child(pillar_card(
            "file-text",
            BadgeKind::Accent,
            "settings-about-pill-md-title",
            "settings-about-pill-md-desc",
        ))
        .child(pillar_card(
            "shield",
            BadgeKind::Ok,
            "settings-about-pill-privacy-title",
            "settings-about-pill-privacy-desc",
        ))
        .child(pillar_card(
            "sparkles",
            BadgeKind::Warn,
            "settings-about-pill-crypto-title",
            "settings-about-pill-crypto-desc",
        ));

    div()
        .flex()
        .flex_col()
        .w_full()
        .pb(px(16.0))
        .child(brand_card)
        .child(pillars)
        .child(section_title_icon(
            &t,
            Some("refresh"),
            &crate::t!("settings-about-updates"),
        ))
        .child(update_block(app, cx))
        .child(div().pt(px(12.0)).child(callout_banner(
            &t,
            "shield",
            &crate::t!("settings-about-local-first"),
            BadgeKind::Ok,
        )))
}

fn update_block(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let managed_card =
        || {
            setting_card(&t).py(px(14.0)).gap(px(10.0)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(icon_badge_box(&t, "info-circle", BadgeKind::Neutral, 32.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.tx)
                                    .child(SharedString::from(crate::t!("update-managed-by-pkg"))),
                            )
                            .child(div().text_size(px(12.0)).text_color(t.tx3).child(
                                SharedString::from(crate::t!("update-managed-by-pkg-desc")),
                            )),
                    ),
            )
        };

    #[cfg(feature = "no-self-update")]
    {
        let _ = cx;
        managed_card()
    }

    #[cfg(not(feature = "no-self-update"))]
    {
        if crate::update::is_update_disabled() {
            return managed_card();
        }
        let card = setting_card(&t).py(px(14.0)).gap(px(10.0));
        match &app.settings.update {
            crate::update::UpdateState::Idle => {
                let btn = button(
                    &t,
                    &crate::t!("update-check-now"),
                    ButtonKind::Secondary,
                    Some("refresh"),
                    cx.listener(|this, _, _, cx| {
                        this.trigger_check_update(true, cx);
                    }),
                );
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(icon_badge_box(&t, "refresh", BadgeKind::Accent, 32.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.tx)
                                                .child(SharedString::from(crate::t!(
                                                    "update-channel"
                                                ))),
                                        )
                                        .child(div().text_size(px(12.0)).text_color(t.tx3).child(
                                            SharedString::from(crate::t!("update-channel-desc")),
                                        )),
                                ),
                        )
                        .child(btn),
                )
            }
            crate::update::UpdateState::Checking => card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(32.0))
                                    .rounded(px(RADIUS_M))
                                    .bg(t.ac_soft)
                                    .child(spinner(&t, 16.0)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(t.tx2)
                                    .child(SharedString::from(crate::t!("update-checking"))),
                            ),
                    )
                    .child(indeterminate_progress_bar(&t, "update-check-bar")),
            ),
            crate::update::UpdateState::UpToDate { .. } => {
                let recheck = button(
                    &t,
                    &crate::t!("update-check-now"),
                    ButtonKind::Secondary,
                    Some("refresh"),
                    cx.listener(|this, _, _, cx| {
                        this.trigger_check_update(true, cx);
                    }),
                );
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(icon_badge_box(&t, "check", BadgeKind::Ok, 32.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.tx)
                                                .child(SharedString::from(crate::t!(
                                                    "update-up-to-date"
                                                ))),
                                        )
                                        .child(badge(
                                            &t,
                                            &crate::t!("settings-about-status-latest"),
                                            BadgeKind::Ok,
                                        )),
                                ),
                        )
                        .child(recheck),
                )
            }
            crate::update::UpdateState::Available(info) => {
                let info_clone = info.clone();
                let dl_btn = button(
                    &t,
                    &crate::t!("update-download"),
                    ButtonKind::Primary,
                    Some("download"),
                    cx.listener(move |this, _, _, cx| {
                        this.trigger_download_update(info_clone.clone(), cx);
                    }),
                );
                let mb = (info.file_size as f64) / (1024.0 * 1024.0);
                let size_text = if info.file_size > 0 {
                    format!("({:.1} MB)", mb)
                } else {
                    String::new()
                };
                let mut col = div().flex().flex_col().gap(px(10.0));
                col = col.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(icon_badge_box(&t, "arrow-up", BadgeKind::Accent, 32.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(px(14.0))
                                                .text_color(t.tx)
                                                .child(SharedString::from(format!(
                                                    "发现新版本 v{}",
                                                    info.version
                                                ))),
                                        )
                                        .child(badge(
                                            &t,
                                            &crate::t!("settings-about-status-available"),
                                            BadgeKind::Accent,
                                        ))
                                        .when(!size_text.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(t.tx3)
                                                    .child(SharedString::from(size_text)),
                                            )
                                        }),
                                ),
                        )
                        .child(dl_btn),
                );
                let cleaned_notes = crate::update::format_release_notes_plain(&info.release_notes);
                if !cleaned_notes.is_empty() {
                    col = col.child(
                        div()
                            .id("update_release_notes")
                            .max_h(px(160.0))
                            .overflow_y_scroll()
                            .p(px(10.0))
                            .rounded(px(RADIUS_M))
                            .bg(t.surface)
                            .border_1()
                            .border_color(t.border_subtle)
                            .text_size(px(12.0))
                            .line_height(px(18.0))
                            .text_color(t.tx2)
                            .child(SharedString::from(cleaned_notes)),
                    );
                }
                card.child(col)
            }
            crate::update::UpdateState::Downloading {
                version,
                progress,
                downloaded,
                total,
            } => {
                let dl_mb = (*downloaded as f64) / (1024.0 * 1024.0);
                let tot_mb = (*total as f64) / (1024.0 * 1024.0);
                let pct = (*progress * 100.0).clamp(0.0, 100.0);
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(icon_badge_box(
                                            &t,
                                            "download",
                                            BadgeKind::Accent,
                                            30.0,
                                        ))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(px(13.5))
                                                .text_color(t.tx)
                                                .child(SharedString::from(format!(
                                                    "正在下载更新 v{}…",
                                                    version
                                                ))),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(div().text_size(px(12.0)).text_color(t.tx2).child(
                                            SharedString::from(format!(
                                                "{:.1} MB / {:.1} MB ({:.0}%)",
                                                dl_mb, tot_mb, pct
                                            )),
                                        ))
                                        .child(button_sized(
                                            &t,
                                            &crate::t!("update-cancel"),
                                            ButtonKind::Ghost,
                                            ButtonSize::Small,
                                            Some("x"),
                                            cx.listener(|this, _, _, cx| {
                                                this.cancel_download_update(cx);
                                            }),
                                        )),
                                ),
                        )
                        .child(progress_bar(&t, *progress)),
                )
            }
            crate::update::UpdateState::Verifying { .. } => card.child(loading_banner(
                &t,
                "update-verify",
                &crate::t!("update-verifying"),
                None,
            )),
            crate::update::UpdateState::Applying { .. } => card.child(loading_banner(
                &t,
                "update-apply",
                &crate::t!("update-launching"),
                None,
            )),
            crate::update::UpdateState::Ready {
                version,
                installer_path,
            } => {
                let ver_clone = version.clone();
                let path_clone = installer_path.clone();
                let restart_btn = button(
                    &t,
                    &crate::t!("update-install"),
                    ButtonKind::Primary,
                    Some("arrow-up"),
                    cx.listener(move |this, _, _, cx| {
                        this.trigger_apply_update(ver_clone.clone(), path_clone.clone(), cx);
                    }),
                );
                let ready_title = crate::t!("update-ready", version = version.as_str());
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(icon_badge_box(&t, "check", BadgeKind::Ok, 32.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(px(13.5))
                                                        .text_color(t.tx)
                                                        .child(SharedString::from(ready_title)),
                                                )
                                                .child(badge(
                                                    &t,
                                                    &crate::t!("settings-about-status-ready"),
                                                    BadgeKind::Ok,
                                                )),
                                        )
                                        .child(div().text_size(px(12.0)).text_color(t.tx3).child(
                                            SharedString::from(crate::t!("update-ready-desc")),
                                        )),
                                ),
                        )
                        .child(restart_btn),
                )
            }
            crate::update::UpdateState::Failed(err) => {
                let err_clone = err.clone();
                let retry_btn = button(
                    &t,
                    &crate::t!("update-retry"),
                    ButtonKind::Secondary,
                    Some("refresh"),
                    cx.listener(|this, _, _, cx| {
                        this.trigger_check_update(true, cx);
                    }),
                );
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(icon_badge_box(
                                    &t,
                                    "alert-triangle",
                                    BadgeKind::Danger,
                                    32.0,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(badge(
                                            &t,
                                            &crate::t!("settings-about-status-failed"),
                                            BadgeKind::Danger,
                                        ))
                                        .child(div().text_size(px(12.5)).text_color(t.tx2).child(
                                            SharedString::from(format!("更新出错: {err_clone}")),
                                        )),
                                ),
                        )
                        .child(retry_btn),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_cycling() {
        let options = ["a", "b", "c"];
        assert_eq!(next_preset(&options, "a"), "b");
        assert_eq!(next_preset(&options, "b"), "c");
        assert_eq!(next_preset(&options, "c"), "a");
        assert_eq!(next_preset(&options, "unknown"), "a");
    }

    #[test]
    fn date_format_presets_cycle_through_all() {
        let mut current = DATE_FORMAT_PRESETS[0].to_string();
        let mut seen = Vec::new();
        for _ in 0..DATE_FORMAT_PRESETS.len() {
            current = next_preset(&DATE_FORMAT_PRESETS, &current).to_string();
            seen.push(current.clone());
        }
        assert_eq!(seen, vec!["YYYY年M月D日", "YYYYMMDD", "YYYY-MM-DD"]);
    }

    #[test]
    fn date_format_examples() {
        let date = Date::new(2026, 11, 4).expect("valid date");
        assert_eq!(date_format_example(date, "YYYY-MM-DD"), "2026-11-04");
        assert_eq!(date_format_example(date, "YYYY年M月D日"), "2026年11月4日");
        assert_eq!(date_format_example(date, "YYYYMMDD"), "20261104");
    }

    #[test]
    fn presets_are_parseable_formats() {
        let date = Date::new(2026, 11, 4).expect("valid date");
        for fmt in DATE_FORMAT_PRESETS {
            let text = date_format_example(date, fmt);
            assert_eq!(daily::parse_date(&text, fmt), Some(date), "format {fmt}");
        }
    }

    #[test]
    fn default_state_opens_appearance() {
        let state = SettingsState::default();
        assert!(!state.open);
        assert_eq!(state.category, CAT_APPEARANCE);
        assert!(state.daily.is_none());
        assert_eq!(CATEGORIES[CAT_DAILY].0, "目录与模板");
    }

    #[test]
    fn sync_and_ai_categories_follow_daily() {
        assert_eq!(CATEGORIES[CAT_SYNC].0, "同步");
        assert_eq!(CATEGORIES[CAT_AI].0, "AI");
        assert_eq!(CATEGORIES[CAT_MEMOS].0, "随手记与待办");
        assert_eq!(CAT_SYNC, CAT_DAILY + 1);
        assert_eq!(CAT_AI, CAT_SYNC + 1);
        assert_eq!(CAT_MEMOS, CAT_AI + 1);
        assert_eq!(CAT_MINIFLUX, CAT_MEMOS + 1);
        assert_eq!(CATEGORIES[CAT_MINIFLUX + 1].0, "快捷键");
        assert_eq!(CATEGORIES[CAT_SECURITY].0, "安全与隐私");
        assert_eq!(CATEGORIES.len(), 11);
    }
}
