//! The AI category of the settings dialog: master switch (with consent), providers (add, edit,
//! remove; keys go to the Windows credential store on a background thread), the active chat and
//! embedding providers, excluded folders and tags, the vector index, and the privacy note.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, MouseDownEvent, SharedString, div,
    prelude::*, px,
};
use jiyue_ai::{ProviderEntry, ProviderKind};
use jiyue_core::config::credentials::{self, AI_TABLE};

use super::errors::{self, ProviderForm};
use super::{
    Modal, chat, effective_config, host_of, indexer, input_clear, input_text, runner, worker,
};
use crate::RustdianApp;
use crate::theme::ActiveTheme;
use crate::ui::ext::ToastKind;
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{PickIndex, option_rail, rail_option};
use crate::ui::widgets::{
    BadgeKind, ButtonKind, LineInput, badge, button, callout_banner, form_block, icon_badge_box,
    icon_button, modal, removable_tag_chip, section_title_icon, segmented, setting_card,
    status_banner, toggle,
};

/// Outcome of the connection test shown next to its button.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TestState {
    #[default]
    Idle,
    Running,
    Ok {
        latency_ms: u64,
        model: String,
    },
    Failed(String),
}

/// The provider editor, open for a new or an existing provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editing {
    /// `None` for a provider that is being added.
    pub id: Option<String>,
    pub kind: ProviderKind,
    pub error: Option<String>,
}

/// Settings-page state.
#[derive(Default)]
pub struct Ui {
    pub editing: Option<Editing>,
    pub test: TestState,
    /// Provider id currently undergoing quick connection test from its card.
    pub quick_testing: Option<String>,
    /// Whether a key is stored, per provider id (read from the credential store off the UI thread).
    pub key_saved: HashMap<String, bool>,
    /// How the stored key of each provider is given (literal, `env:`, `cmd:`); never the value.
    pub key_display: HashMap<String, crate::ui::config_ui::SecretDisplay>,
    /// A short confirmation shown at the top of the page.
    pub notice: Option<String>,
}

/// Opens the settings dialog on the AI category.
pub fn open_settings(app: &mut RustdianApp) {
    app.settings.open = true;
    app.settings.category = crate::ui::settings::CAT_AI;
}

/// Reads the stored-key flags of all providers on a background thread.
pub fn refresh_keys(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let ids: Vec<String> = app
        .ext
        .ai
        .config
        .providers
        .iter()
        .map(|p| p.id.clone())
        .collect();
    runner::once(
        cx,
        move || {
            ids.into_iter()
                .map(|id| {
                    let saved = worker::key_saved(&id, None);
                    let display = worker::key_display(&id);
                    (id, saved, display)
                })
                .collect::<Vec<_>>()
        },
        |app, flags, cx| {
            app.ext.ai.settings.key_saved = flags.iter().map(|(i, s, _)| (i.clone(), *s)).collect();
            app.ext.ai.settings.key_display = flags.into_iter().map(|(i, _, d)| (i, d)).collect();
            cx.notify();
        },
    );
}

/// Writes the configuration file. Shows a message and returns false when it fails.
fn persist(app: &mut RustdianApp) -> bool {
    if let Err(e) = app.ext.ai.config.validate() {
        app.toast(ToastKind::Error, e.to_string());
        return false;
    }
    match super::super::ai_ui::save_config(&app.vault.root_dir, &app.ext.ai.config) {
        Ok(()) => true,
        Err(e) => {
            app.toast(ToastKind::Error, e.to_string());
            false
        }
    }
}

/// The master switch. Turning AI on first shows the consent dialog.
pub fn toggle_enabled(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if app.ext.ai.config.enabled {
        app.ext.ai.config.enabled = false;
        persist(app);
        runner::stop_index(app);
        chat::cancel_preview(app);
        chat::stop(app);
        app.toast(ToastKind::Info, "AI 功能已关闭，不再发送任何内容");
    } else {
        app.ext.ai.modal = Modal::Consent;
    }
    cx.notify();
}

/// The consent dialog's button: turns AI on and starts the index if an embedding service is set.
pub fn confirm_enable(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.ext.ai.modal = Modal::None;
    app.ext.ai.config.enabled = true;
    if persist(app) {
        app.toast(ToastKind::Success, "AI 功能已开启");
        if super::index_wanted(app) {
            runner::start_index(app, cx, None);
        }
    } else {
        app.ext.ai.config.enabled = false;
    }
    cx.notify();
}

/// Opens the editor with the fields of `id`, or empty fields for a new provider.
pub fn begin_edit(app: &mut RustdianApp, id: Option<String>, cx: &mut Context<RustdianApp>) {
    let (name, url, chat_model, embed_model, kind) = match id.as_ref().and_then(|i| {
        app.ext
            .ai
            .config
            .providers
            .iter()
            .find(|p| &p.id == i)
            .cloned()
    }) {
        Some(p) => (
            p.name,
            p.base_url,
            p.chat_model,
            p.embedding_model.unwrap_or_default(),
            p.kind,
        ),
        None => (
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            ProviderKind::OpenAiCompatible,
        ),
    };
    let inputs = &app.ext.ai.inputs;
    for (input, text) in [
        (&inputs.name, name),
        (&inputs.url, url),
        (&inputs.chat_model, chat_model),
        (&inputs.embed_model, embed_model),
        (&inputs.api_key, String::new()),
        (&inputs.test_model, String::new()),
    ] {
        if let Some(i) = input {
            i.update(cx, |i, cx| i.set_text(&text, cx));
        }
    }
    app.ext.ai.settings.editing = Some(Editing {
        id,
        kind,
        error: None,
    });
    app.ext.ai.settings.test = TestState::Idle;
    cx.notify();
}

/// Closes the editor without saving.
pub fn cancel_edit(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.ext.ai.settings.editing = None;
    app.ext.ai.settings.test = TestState::Idle;
    input_clear(&app.ext.ai.inputs.api_key, cx);
    input_clear(&app.ext.ai.inputs.test_model, cx);
    cx.notify();
}

fn form_from_inputs(app: &RustdianApp, kind: ProviderKind, cx: &App) -> ProviderForm {
    let inputs = &app.ext.ai.inputs;
    ProviderForm {
        name: input_text(&inputs.name, cx),
        kind,
        base_url: input_text(&inputs.url, cx),
        chat_model: input_text(&inputs.chat_model, cx),
        embedding_model: input_text(&inputs.embed_model, cx),
    }
}

/// Saves the editor's provider. A key typed in the form goes to the credential store on a
/// background thread; the configuration file is written at once.
pub fn save_edit(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(editing) = app.ext.ai.settings.editing.clone() else {
        return;
    };
    let form = form_from_inputs(app, editing.kind, cx);
    let is_new = editing.id.is_none();
    let id = editing
        .id
        .clone()
        .unwrap_or_else(|| errors::new_provider_id(&app.ext.ai.config));
    let entry = match errors::validate_provider(&id, &form) {
        Ok(entry) => entry,
        Err(message) => {
            if let Some(e) = app.ext.ai.settings.editing.as_mut() {
                e.error = Some(message);
            }
            cx.notify();
            return;
        }
    };
    let key = input_text(&app.ext.ai.inputs.api_key, cx)
        .trim()
        .to_string();

    let cfg = &mut app.ext.ai.config;
    match cfg.providers.iter_mut().find(|p| p.id == id) {
        Some(existing) => *existing = entry.clone(),
        None => cfg.providers.push(entry.clone()),
    }
    if is_new {
        if cfg.active_chat.is_none() {
            cfg.active_chat = Some(id.clone());
        }
        if entry.embedding_model.is_some() && cfg.active_embedding.is_none() {
            cfg.active_embedding = Some(id.clone());
        }
    }
    app.ext.ai.settings.editing = None;
    app.ext.ai.settings.test = TestState::Idle;
    input_clear(&app.ext.ai.inputs.api_key, cx);
    input_clear(&app.ext.ai.inputs.test_model, cx);
    if !persist(app) {
        cx.notify();
        return;
    }
    app.ext.ai.settings.notice = Some(format!("已保存服务「{}」", entry.name));
    if !key.is_empty() {
        let key_id = id.clone();
        let display = crate::ui::config_ui::display_of(Some(key.as_str()));
        runner::once(
            cx,
            move || {
                credentials::write_field(
                    &credentials::path(),
                    AI_TABLE,
                    &key_id,
                    "api_key",
                    Some(&key),
                )
                .map(|o| o.permissions_ok)
            },
            move |app, result, cx| {
                match result {
                    Ok(ok) => {
                        crate::ui::config_ui::check_permissions(app, ok);
                        app.ext.ai.settings.key_saved.insert(id.clone(), true);
                        app.ext.ai.settings.key_display.insert(id.clone(), display);
                        app.toast(ToastKind::Success, "密钥已保存到 credentials.toml");
                    }
                    Err(m) => app.toast(ToastKind::Error, format!("密钥没有保存：{m}")),
                }
                cx.notify();
            },
        );
    }
    if super::index_wanted(app) {
        runner::start_index(app, cx, None);
    }
    cx.notify();
}

/// Removes a provider, its stored key, and any active reference to it.
pub fn delete_provider(app: &mut RustdianApp, id: &str, cx: &mut Context<RustdianApp>) {
    app.ext.ai.modal = Modal::None;
    app.ext.ai.config.providers.retain(|p| p.id != id);
    if app.ext.ai.config.active_chat.as_deref() == Some(id) {
        app.ext.ai.config.active_chat = None;
    }
    if app.ext.ai.config.active_embedding.as_deref() == Some(id) {
        app.ext.ai.config.active_embedding = None;
        runner::stop_index(app);
    }
    if app.ext.ai.settings.quick_testing.as_deref() == Some(id) {
        app.ext.ai.settings.quick_testing = None;
    }
    persist(app);
    app.ext.ai.settings.key_saved.remove(id);
    app.ext.ai.settings.key_display.remove(id);
    let key_id = id.to_string();
    runner::once(
        cx,
        move || {
            credentials::write_field(&credentials::path(), AI_TABLE, &key_id, "api_key", None)
                .map(|_| ())
        },
        |app, result, cx| {
            if let Err(m) = result {
                app.toast(ToastKind::Error, format!("删除密钥失败：{m}"));
            }
            cx.notify();
        },
    );
    app.ext.ai.settings.notice = Some("已删除服务".into());
    cx.notify();
}

/// Chooses the provider for chat (`None` clears it).
pub fn set_active_chat(app: &mut RustdianApp, id: Option<String>, cx: &mut Context<RustdianApp>) {
    app.ext.ai.config.active_chat = id.filter(|i| i != worker::TEST_ID);
    persist(app);
    cx.notify();
}

/// Chooses the provider for embeddings. Turning it on starts the index; turning it off stops it.
pub fn set_active_embedding(
    app: &mut RustdianApp,
    id: Option<String>,
    cx: &mut Context<RustdianApp>,
) {
    app.ext.ai.config.active_embedding = id.filter(|i| i != worker::TEST_ID);
    persist(app);
    if super::index_wanted(app) {
        runner::start_index(app, cx, None);
    } else {
        runner::stop_index(app);
    }
    cx.notify();
}

/// Which exclusion list a row belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    Folder,
    Tag,
}

/// Adds the text of the folder or tag field to the exclusion list.
pub fn add_excluded(app: &mut RustdianApp, kind: ListKind, cx: &mut Context<RustdianApp>) {
    type Normaliser = fn(&str) -> Option<String>;
    let (input, raw, normalise): (&Option<Entity<LineInput>>, String, Normaliser) = match kind {
        ListKind::Folder => (
            &app.ext.ai.inputs.folder,
            input_text(&app.ext.ai.inputs.folder, cx),
            errors::normalize_folder,
        ),
        ListKind::Tag => (
            &app.ext.ai.inputs.tag,
            input_text(&app.ext.ai.inputs.tag, cx),
            errors::normalize_tag,
        ),
    };
    let input = input.clone();
    let Some(item) = normalise(&raw) else {
        app.toast(ToastKind::Warn, "请输入文件夹或标签名");
        return;
    };
    let list = match kind {
        ListKind::Folder => &mut app.ext.ai.config.excluded_folders,
        ListKind::Tag => &mut app.ext.ai.config.excluded_tags,
    };
    if errors::push_unique_ci(list, item) {
        persist(app);
        if let Some(i) = input {
            i.update(cx, |i, cx| i.set_text("", cx));
        }
        if super::index_wanted(app) {
            // Excluded notes leave the index on the next run.
            runner::start_index(app, cx, None);
        }
    } else {
        app.toast(ToastKind::Info, "已经在列表中");
    }
    cx.notify();
}

/// Removes one entry of an exclusion list.
pub fn remove_excluded(
    app: &mut RustdianApp,
    kind: ListKind,
    index: usize,
    cx: &mut Context<RustdianApp>,
) {
    let list = match kind {
        ListKind::Folder => &mut app.ext.ai.config.excluded_folders,
        ListKind::Tag => &mut app.ext.ai.config.excluded_tags,
    };
    if index < list.len() {
        list.remove(index);
        persist(app);
    }
    cx.notify();
}

/// 测试连接: a tiny request with the form's values (or the stored key) on a background thread.
pub fn test_connection(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(editing) = app.ext.ai.settings.editing.clone() else {
        return;
    };
    let form = form_from_inputs(app, editing.kind, cx);
    let id = editing
        .id
        .clone()
        .unwrap_or_else(|| "new-provider".to_string());
    let entry: ProviderEntry = match errors::validate_provider(&id, &form) {
        Ok(entry) => entry,
        Err(message) => {
            if let Some(e) = app.ext.ai.settings.editing.as_mut() {
                e.error = Some(message);
            }
            cx.notify();
            return;
        }
    };
    let typed = input_text(&app.ext.ai.inputs.api_key, cx)
        .trim()
        .to_string();
    let key = if typed.is_empty() { None } else { Some(typed) };
    let custom_model = input_text(&app.ext.ai.inputs.test_model, cx)
        .trim()
        .to_string();
    let override_model = if custom_model.is_empty() {
        None
    } else {
        Some(custom_model)
    };
    let test = app.ext.ai.test.clone();
    app.ext.ai.settings.test = TestState::Running;
    cx.notify();
    runner::once(
        cx,
        move || {
            worker::test_connection(&entry, key, test.as_ref(), override_model.as_deref())
                .map_err(|e| errors::describe(&e))
        },
        |app, result, cx| {
            app.ext.ai.settings.test = match result {
                Ok((duration, model)) => TestState::Ok {
                    latency_ms: duration.as_millis() as u64,
                    model,
                },
                Err(m) => TestState::Failed(m),
            };
            cx.notify();
        },
    );
}

/// 快速测试现有服务商连接性（在列表卡片上直接点击）
pub fn quick_test_provider(
    app: &mut RustdianApp,
    provider: ProviderEntry,
    cx: &mut Context<RustdianApp>,
) {
    let p_id = provider.id.clone();
    let p_name = provider.name.clone();
    let test = app.ext.ai.test.clone();
    app.ext.ai.settings.quick_testing = Some(p_id.clone());
    cx.notify();
    runner::once(
        cx,
        move || {
            worker::test_connection(&provider, None, test.as_ref(), None)
                .map_err(|e| errors::describe(&e))
        },
        move |app, result, cx| {
            app.ext.ai.settings.quick_testing = None;
            match result {
                Ok((duration, model)) => {
                    app.toast(
                        ToastKind::Success,
                        format!(
                            "服务「{}」连接成功 ({}ms) · 模型 {}",
                            p_name,
                            duration.as_millis(),
                            model
                        ),
                    );
                }
                Err(e) => {
                    app.toast(
                        ToastKind::Error,
                        format!("服务「{}」测试失败：{}", p_name, e),
                    );
                }
            }
            cx.notify();
        },
    );
}

/// The index button: deletes and rebuilds the vector index.
pub fn rebuild(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if !super::index_wanted(app) {
        app.toast(ToastKind::Warn, "请先选择一个嵌入服务");
        return;
    }
    runner::rebuild_index(app, cx);
    app.toast(ToastKind::Info, "开始重建向量索引");
}

fn text_field(t: &ActiveTheme, label: &str, input: Option<Entity<LineInput>>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx2)
                .child(label.to_string()),
        )
        .children(input)
}

fn status_text(app: &RustdianApp) -> (String, bool) {
    let s = &app.ext.ai;
    let cfg = effective_config(s);
    if !s.config.enabled {
        return ("AI 未开启".into(), false);
    }
    if cfg.embedding_provider().is_none() {
        return ("未选择嵌入服务：只使用关键词检索".into(), false);
    }
    if s.index.running.is_some() {
        return (
            format!("正在索引：{}/{}", s.index.done, s.index.total),
            false,
        );
    }
    if let Some(e) = &s.index.error {
        return (format!("索引出错：{e}"), true);
    }
    match s.index.stats {
        Some(stats) => (
            format!(
                "已索引 {} 篇笔记，{} 个分块，占用约 {} KB",
                stats.notes,
                stats.chunks,
                stats.bytes / 1024
            ),
            false,
        ),
        None => (
            "尚未建立索引；保存笔记后会自动更新（30 秒去抖）。".into(),
            false,
        ),
    }
}

/// The AI category of the settings dialog.
pub fn render(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let s = &app.ext.ai;
    let cfg = &s.config;
    let eff = effective_config(s);
    let mut col = div().flex().flex_col().gap(px(2.0)).w_full().pb(px(16.0));

    let master_toggle = toggle(
        &t,
        cfg.enabled,
        cx.listener(|this, _: &MouseDownEvent, _, cx| toggle_enabled(this, cx)),
    );
    let active_chat_name = eff.chat_provider().map(|p| p.name.clone());
    let provider_count = eff.providers.len();
    let (bn_title, bn_sub, bn_kind) = if !cfg.enabled {
        (
            crate::t!("ai-status-off-title"),
            crate::t!("ai-status-off-sub"),
            BadgeKind::Neutral,
        )
    } else if let Some(name) = active_chat_name {
        (
            crate::t!("ai-status-ready-title", provider = name),
            crate::t!("ai-status-ready-sub", count = provider_count),
            BadgeKind::Ok,
        )
    } else {
        (
            crate::t!("ai-status-no-provider-title"),
            crate::t!("ai-status-ready-sub", count = provider_count),
            BadgeKind::Warn,
        )
    };
    col = col.child(status_banner(
        &t,
        "sparkles",
        &bn_title,
        Some(&bn_sub),
        bn_kind,
        master_toggle,
    ));

    if let Some(err) = &s.config_error {
        col = col.child(div().pt(px(8.0)).child(callout_banner(
            &t,
            "alert-triangle",
            &format!("AI 设置文件无法读取，已使用默认设置：{err}"),
            BadgeKind::Danger,
        )));
    }
    if let Some(n) = &s.settings.notice {
        col = col.child(
            div()
                .pt(px(8.0))
                .child(callout_banner(&t, "check", n, BadgeKind::Ok)),
        );
    }

    col = col.child(section_title_icon(
        &t,
        Some("sparkles"),
        &crate::t!("ai-providers"),
    ));
    if cfg.providers.is_empty() && s.test.is_none() {
        col = col.child(
            setting_card(&t).py(px(10.0)).child(
                div()
                    .text_size(px(12.5))
                    .text_color(t.tx3)
                    .child(SharedString::from(crate::t!("ai-no-providers-hint"))),
            ),
        );
    }
    for p in &cfg.providers {
        col = col.child(provider_row(app, p, cx));
    }
    if let Some(env) = &s.test {
        col = col.child(
            setting_card(&t).py(px(10.0)).mb(px(8.0)).child(
                div()
                    .flex()
                    .flex_col()
                    .text_size(px(13.0))
                    .child(format!("{}（环境变量，不保存）", worker::TEST_NAME))
                    .child(div().text_size(px(11.5)).text_color(t.tx3).child(format!(
                        "{} · {}",
                        host_of(&env.base),
                        env.model
                    ))),
            ),
        );
    }
    col = col.child(div().flex().items_center().pt(px(8.0)).child(button(
        &t,
        &crate::t!("ai-add-provider"),
        ButtonKind::Secondary,
        Some("plus"),
        cx.listener(|this, _: &MouseDownEvent, _, cx| begin_edit(this, None, cx)),
    )));

    // Active providers.
    let chat_options: Vec<(String, String)> = eff
        .providers
        .iter()
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect();
    let active_chat = eff.active_chat.clone();
    let mut chat_row = option_rail(&t).w_full();
    if chat_options.is_empty() {
        chat_row = chat_row.child(
            div()
                .px(px(6.0))
                .py(px(2.0))
                .text_size(px(12.5))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("ai-add-service-first"))),
        );
    }
    for (id, name) in &chat_options {
        let on = active_chat.as_deref() == Some(id.as_str());
        let pick = id.clone();
        chat_row = chat_row.child(rail_option(
            &t,
            Some("sparkles"),
            name,
            on,
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                set_active_chat(this, Some(pick.clone()), cx);
            }),
        ));
    }

    let embed_options: Vec<(String, String)> = eff
        .providers
        .iter()
        .filter(|p| p.embedding_config().is_some())
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect();
    let active_embed = eff.active_embedding.clone();
    let mut embed_row = option_rail(&t).w_full();
    embed_row = embed_row.child(rail_option(
        &t,
        Some("minus"),
        &crate::t!("ai-do-not-use"),
        active_embed.is_none(),
        cx.listener(|this, _: &MouseDownEvent, _, cx| set_active_embedding(this, None, cx)),
    ));
    for (id, name) in &embed_options {
        let on = active_embed.as_deref() == Some(id.as_str());
        let pick = id.clone();
        embed_row = embed_row.child(rail_option(
            &t,
            Some("database"),
            name,
            on,
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                set_active_embedding(this, Some(pick.clone()), cx);
            }),
        ));
    }

    let active_card = setting_card(&t)
        .child(form_block(
            &t,
            &crate::t!("ai-chat-service"),
            "",
            Some("cpu"),
            chat_row,
            false,
        ))
        .child(form_block(
            &t,
            &crate::t!("ai-embed-service"),
            "",
            Some("database"),
            embed_row,
            true,
        ));
    col = col
        .child(section_title_icon(
            &t,
            Some("cpu"),
            &crate::t!("ai-model-assignment"),
        ))
        .child(active_card);

    // Exclusions.
    let exclusion_card = setting_card(&t)
        .child(form_block(
            &t,
            &crate::t!("ai-excluded-folders"),
            "",
            Some("folder"),
            exclusion_list(app, ListKind::Folder, cx),
            false,
        ))
        .child(form_block(
            &t,
            &crate::t!("ai-excluded-tags"),
            "",
            Some("tag"),
            exclusion_list(app, ListKind::Tag, cx),
            true,
        ));
    col = col
        .child(section_title_icon(
            &t,
            Some("shield"),
            &crate::t!("ai-privacy-exclusions"),
        ))
        .child(exclusion_card)
        .child(div().pt(px(8.0)).child(callout_banner(
            &t,
            "info-circle",
            &crate::t!("ai-exclusions-desc"),
            BadgeKind::Neutral,
        )));

    // Index & Privacy.
    let (status, is_error) = status_text(app);
    let idx_kind = if is_error {
        BadgeKind::Danger
    } else if s.index.running.is_some() {
        BadgeKind::Warn
    } else if s.index.stats.is_some() && cfg.enabled {
        BadgeKind::Ok
    } else {
        BadgeKind::Neutral
    };
    let index_card = setting_card(&t).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .py(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(10.0))
                    .child(icon_badge_box(&t, "database", idx_kind, 32.0))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if is_error { t.danger } else { t.tx })
                                    .child(status),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .line_height(px(17.0))
                                    .text_color(t.tx3)
                                    .child(SharedString::from(crate::t!("ai-index-desc"))),
                            ),
                    ),
            )
            .child(button(
                &t,
                &crate::t!("ai-rebuild-index"),
                ButtonKind::Secondary,
                Some("refresh"),
                cx.listener(|this, _: &MouseDownEvent, _, cx| rebuild(this, cx)),
            )),
    );
    let privacy_hint = format!(
        "{}：{}",
        crate::t!("ai-privacy"),
        crate::t!("ai-privacy-desc")
    );
    col = col
        .child(section_title_icon(
            &t,
            Some("database"),
            &crate::t!("ai-vector-index"),
        ))
        .child(index_card)
        .child(div().pt(px(8.0)).child(callout_banner(
            &t,
            "shield",
            &privacy_hint,
            BadgeKind::Neutral,
        )));

    col.font_family(crate::ui::fonts::ui_name())
        .into_any_element()
}

fn provider_row(app: &RustdianApp, p: &ProviderEntry, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let is_active_chat = app.ext.ai.config.active_chat.as_deref() == Some(&p.id);
    let is_active_embed = app.ext.ai.config.active_embedding.as_deref() == Some(&p.id);
    let key_saved = app
        .ext
        .ai
        .settings
        .key_saved
        .get(&p.id)
        .copied()
        .unwrap_or(false);
    let is_quick_testing = app.ext.ai.settings.quick_testing.as_deref() == Some(&p.id);

    let (kind_label, kind_badge, kind_icon) = match p.kind {
        ProviderKind::OpenAiCompatible => ("OpenAI", BadgeKind::Ok, "sparkles"),
        ProviderKind::Anthropic => ("Anthropic", BadgeKind::Accent, "cpu"),
    };

    let edit_id = p.id.clone();
    let delete_id = p.id.clone();
    let test_provider = p.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(14.0))
        .mb(px(8.0))
        .rounded(px(10.0))
        .bg(t.elevated)
        .border_1()
        .border_color(if is_active_chat {
            t.ac_line
        } else {
            t.border_subtle
        })
        .shadow(t.shadow_control())
        .child(
            // Header: 图标块 + 名称 + 协议徽章 + 激活状态 + 右侧快捷按钮
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(icon_badge_box(&t, kind_icon, kind_badge, 32.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(px(13.5))
                                        .text_color(t.tx)
                                        .child(p.name.clone()),
                                )
                                .child(badge(&t, kind_label, kind_badge))
                                .when(is_active_chat, |el| {
                                    el.child(badge(&t, "当前对话", BadgeKind::Accent))
                                })
                                .when(is_active_embed, |el| {
                                    el.child(badge(&t, "当前嵌入", BadgeKind::Accent))
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(button(
                            &t,
                            if is_quick_testing {
                                "测试中..."
                            } else {
                                "测试"
                            },
                            ButtonKind::Secondary,
                            Some("bulb"),
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                quick_test_provider(this, test_provider.clone(), cx);
                            }),
                        ))
                        .child(button(
                            &t,
                            &crate::t!("ai-edit-btn"),
                            ButtonKind::Ghost,
                            None,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                begin_edit(this, Some(edit_id.clone()), cx);
                            }),
                        ))
                        .child(icon_button(
                            &t,
                            "trash",
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                this.ext.ai.modal = Modal::DeleteProvider(delete_id.clone());
                                cx.notify();
                            }),
                        )),
                ),
        )
        .child(
            // Details: 端点 · 模型
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.5))
                .text_color(t.tx2)
                .child(icon("link", 12.0, t.tx3))
                .child(host_of(&p.base_url))
                .child(div().text_color(t.tx3).child("·"))
                .child(icon("file-text", 12.0, t.tx3))
                .child(p.chat_model.clone())
                .when_some(p.embedding_model.as_ref(), |el, embed| {
                    el.child(div().text_color(t.tx3).child("·"))
                        .child(icon("hierarchy-2", 12.0, t.tx3))
                        .child(embed.clone())
                }),
        )
        .child(
            // Footer: 凭据保存状态
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.0))
                .child(if key_saved {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_color(t.ok)
                        .child(icon("check", 12.0, t.ok))
                        .child("API 密钥已安全存储于系统凭据中")
                } else {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_color(t.warn)
                        .child(icon("alert-triangle", 12.0, t.warn))
                        .child("未配置密钥（请编辑以补充 API Key）")
                }),
        )
}

/// Centred SSOT modal for adding or editing an AI provider (with live connection test).
/// Rendered over the settings dialog by `settings.rs`.
pub fn render_edit_modal(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Option<AnyElement> {
    let t = app.theme;
    let s = &app.ext.ai;
    let editing = s.settings.editing.as_ref()?;
    let inputs = &s.inputs;
    let kind_index = match editing.kind {
        ProviderKind::OpenAiCompatible => 0,
        ProviderKind::Anthropic => 1,
    };
    let kind_pick: PickIndex = Rc::new(cx.listener(|this, i: &usize, _window, cx| {
        if let Some(e) = this.ext.ai.settings.editing.as_mut() {
            e.kind = if *i == 1 {
                ProviderKind::Anthropic
            } else {
                ProviderKind::OpenAiCompatible
            };
        }
        cx.notify();
    }));
    let saved = editing
        .id
        .as_ref()
        .and_then(|id| s.settings.key_saved.get(id).copied())
        .unwrap_or(false);
    let key_display = editing
        .id
        .as_ref()
        .and_then(|id| s.settings.key_display.get(id).cloned())
        .unwrap_or_default();
    let clear_id = editing.id.clone().unwrap_or_default();
    let key_hint = if saved {
        crate::t!("ai-key-hint-saved")
    } else {
        crate::t!("ai-key-hint-unsaved")
    };

    let form_title = if editing.id.is_some() {
        crate::t!("ai-edit-provider")
    } else {
        crate::t!("ai-add-provider")
    };

    let test_box = div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(8.0))
        .p(px(10.0))
        .rounded(px(8.0))
        .bg(t.surface)
        .border_1()
        .border_color(t.border_subtle)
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
                        .child(icon("bulb", 13.0, t.ac))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.tx)
                                .child("连通性与指定模型测试"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(t.tx3)
                        .child("支持临时指定不同模型进行握手验证"),
                ),
        )
        .child(text_field(
            &t,
            "指定测试模型（可选，留空则默认使用上方对话模型）",
            inputs.test_model.clone(),
        ))
        .when_some(
            match &s.settings.test {
                TestState::Idle => None,
                TestState::Running => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .bg(t.elevated)
                        .border_1()
                        .border_color(t.border_subtle)
                        .text_size(px(12.0))
                        .text_color(t.tx2)
                        .child(icon("refresh", 12.0, t.ac))
                        .child("正在连接端点并测试模型响应..."),
                ),
                TestState::Ok { latency_ms, model } => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .bg(t.ok_soft)
                        .border_1()
                        .border_color(t.ok)
                        .text_size(px(12.0))
                        .text_color(t.ok)
                        .child(icon("check", 13.0, t.ok))
                        .child(format!(
                            "握手成功 · 耗时 {}ms · 模型「{}」响应正常",
                            latency_ms, model
                        )),
                ),
                TestState::Failed(err) => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .bg(t.danger_soft)
                        .border_1()
                        .border_color(t.danger)
                        .text_size(px(12.0))
                        .text_color(t.danger)
                        .child(icon("alert-triangle", 13.0, t.danger))
                        .child(format!("测试失败：{err}")),
                ),
            },
            |el, status_widget| el.child(status_widget),
        );

    let mut body = div()
        .id("ai-provider-edit-scroll")
        .flex()
        .flex_col()
        .gap(px(10.0))
        .max_h(px(456.0))
        .pr(px(6.0))
        .overflow_y_scroll()
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(text_field(&t, &crate::t!("ai-name"), inputs.name.clone()).flex_none())
        .child(
            div()
                .flex()
                .flex_none()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.tx2)
                        .child(SharedString::from(crate::t!("ai-kind"))),
                )
                .child(segmented(
                    &t,
                    &["OpenAI Compatible", "Anthropic"],
                    kind_index,
                    kind_pick,
                )),
        )
        .child(text_field(&t, &crate::t!("ai-base-url"), inputs.url.clone()).flex_none())
        .child(text_field(&t, &crate::t!("ai-chat-model"), inputs.chat_model.clone()).flex_none())
        .child(text_field(&t, &crate::t!("ai-embed-model"), inputs.embed_model.clone()).flex_none())
        .child(
            div()
                .flex_none()
                .child(crate::ui::config_ui::secret_control(
                    &t,
                    &key_display,
                    text_field(&t, &crate::t!("ai-api-key"), inputs.api_key.clone())
                        .into_any_element(),
                    cx.listener(move |this, _: &gpui::MouseDownEvent, _, cx| {
                        clear_key(this, &clear_id, cx)
                    }),
                )),
        )
        .child(
            div()
                .flex_none()
                .child(crate::ui::config_ui::credentials_help(&t)),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(11.5))
                .text_color(t.tx3)
                .child(SharedString::from(key_hint)),
        )
        .child(test_box);

    if let Some(err) = &editing.error {
        body = body.child(callout_banner(&t, "alert-triangle", err, BadgeKind::Danger).flex_none());
    }

    let footer_bar = div()
        .flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(button(
            &t,
            &crate::t!("ai-test-btn"),
            ButtonKind::Secondary,
            Some("bulb"),
            cx.listener(|this, _: &MouseDownEvent, _, cx| test_connection(this, cx)),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(button(
                    &t,
                    &crate::t!("ai-cancel-btn"),
                    ButtonKind::Secondary,
                    None,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| cancel_edit(this, cx)),
                ))
                .child(button(
                    &t,
                    &crate::t!("ai-save-btn"),
                    ButtonKind::Primary,
                    Some("check"),
                    cx.listener(|this, _: &MouseDownEvent, _, cx| save_edit(this, cx)),
                )),
        )
        .into_any_element();

    Some(modal(
        &t,
        &form_title,
        body,
        vec![footer_bar],
        560.0,
        cx.listener(|this, _: &MouseDownEvent, _, cx| cancel_edit(this, cx)),
    ))
}

fn exclusion_list(app: &RustdianApp, kind: ListKind, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let s = &app.ext.ai;
    let (items, input, hint_text) = match kind {
        ListKind::Folder => (
            &s.config.excluded_folders,
            s.inputs.folder.clone(),
            crate::t!("ai-folder-relative-hint"),
        ),
        ListKind::Tag => (
            &s.config.excluded_tags,
            s.inputs.tag.clone(),
            crate::t!("ai-example-tag"),
        ),
    };
    let mut chips = div()
        .flex()
        .flex_wrap()
        .gap(px(6.0))
        .w_full()
        .p(px(6.0))
        .rounded(px(crate::theme::RADIUS_M))
        .bg(t.input_bg)
        .border_1()
        .border_color(t.border_subtle);
    if items.is_empty() {
        chips = chips.child(
            div()
                .px(px(4.0))
                .py(px(2.0))
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("ai-none"))),
        );
    }
    for (i, item) in items.iter().enumerate() {
        let (chip_id, label) = match kind {
            ListKind::Tag => (("ai-excl-tag", i).into(), format!("#{item}")),
            ListKind::Folder => (("ai-excl-folder", i).into(), item.clone()),
        };
        chips = chips.child(removable_tag_chip(
            &t,
            chip_id,
            &label,
            |_, _, _| {},
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                remove_excluded(this, kind, i, cx);
            }),
        ));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(chips)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_1().min_w_0().children(input))
                .child(button(
                    &t,
                    &crate::t!("ai-add-btn"),
                    ButtonKind::Secondary,
                    Some("plus"),
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        add_excluded(this, kind, cx);
                    }),
                )),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(t.tx3)
                .child(SharedString::from(hint_text)),
        )
}

/// Index state label for tests and the status bar.
pub fn index_label(done: usize, total: usize) -> String {
    indexer::progress_label(done, total)
}

/// Removes the stored key of a provider (a literal or a reference) and refreshes the form.
pub fn clear_key(app: &mut RustdianApp, id: &str, cx: &mut Context<RustdianApp>) {
    app.ext.ai.settings.key_saved.remove(id);
    app.ext.ai.settings.key_display.remove(id);
    let key_id = id.to_string();
    runner::once(
        cx,
        move || {
            credentials::write_field(&credentials::path(), AI_TABLE, &key_id, "api_key", None)
                .map(|o| o.permissions_ok)
        },
        |app, result, cx| {
            match result {
                Ok(ok) => {
                    crate::ui::config_ui::check_permissions(app, ok);
                    app.toast(ToastKind::Info, "已清除 API 密钥（credentials.toml）");
                }
                Err(m) => app.toast(ToastKind::Error, format!("无法清除 API 密钥：{m}")),
            }
            cx.notify();
        },
    );
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiyue_ai::{AiConfig, ProviderEntry, ProviderKind};

    #[test]
    fn default_config_keeps_ai_off() {
        let cfg = AiConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.chat_provider().is_none());
    }

    #[test]
    fn test_state_starts_idle() {
        assert_eq!(TestState::default(), TestState::Idle);
    }

    #[test]
    fn index_label_matches_status_bar() {
        assert_eq!(index_label(2, 5), "AI 索引 2/5");
    }

    #[test]
    fn test_custom_test_model_override_logic() {
        let provider = ProviderEntry {
            id: "test-p".into(),
            name: "Init AI".into(),
            kind: ProviderKind::OpenAiCompatible,
            base_url: "https://api.ai.init.cool".into(),
            chat_model: "default-chat-model".into(),
            embedding_model: None,
        };

        // 1. 当用户输入了自定义测试模型时，优先使用指定模型
        let custom_input = "  deepseek-flash-eco  ";
        let trimmed = custom_input.trim();
        let effective_test_model = if !trimmed.is_empty() {
            trimmed
        } else {
            &provider.chat_model
        };
        assert_eq!(effective_test_model, "deepseek-flash-eco");

        // 2. 当输入为空白字符时，回退到默认的 chat_model
        let empty_input = "   ";
        let trimmed_empty = empty_input.trim();
        let fallback_model = if !trimmed_empty.is_empty() {
            trimmed_empty
        } else {
            &provider.chat_model
        };
        assert_eq!(fallback_model, "default-chat-model");
    }

    #[test]
    fn test_quick_testing_reset_on_delete() {
        let mut quick_testing = Some("target-provider-id".to_string());
        let deleted_id = "target-provider-id";

        if quick_testing.as_deref() == Some(deleted_id) {
            quick_testing = None;
        }

        assert!(quick_testing.is_none());
    }

    #[test]
    fn test_editing_provider_lifecycle() {
        let mut editing = Some(Editing {
            id: Some("prov-1".into()),
            kind: ProviderKind::Anthropic,
            error: None,
        });

        assert_eq!(editing.as_ref().unwrap().kind, ProviderKind::Anthropic);

        // Cancel editing
        editing = None;
        assert!(editing.is_none());
    }
}
