//! The template rows of the 目录与模板 settings page, plus a centred SSOT template picker modal.

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ScrollHandle, SharedString, Subscription, Window, div, prelude::*, px,
};
use jiyue_export::{TemplateRules, list_templates};

use super::pure;
use crate::RustdianApp;
use crate::theme::{CONTROL_MD, RADIUS_M, RADIUS_S, ThemeMode};
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{
    ButtonKind, ButtonSize, button_sized, form_row, form_row_with_extra, option_rail, rail_option,
    search_bar,
};
use crate::ui::widgets::{LineInput, LineInputEvent, modal};

/// Which settings slot is currently picking a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplatePickerTarget {
    Daily,
    Todo,
    Inbox,
}

/// State of the centred template picker modal owned by `SettingsState`.
pub struct TemplatePickerModal {
    pub target: TemplatePickerTarget,
    pub input: Entity<LineInput>,
    pub scroll: ScrollHandle,
    pub highlight: usize,
    _sub: Subscription,
}

#[derive(Clone)]
struct PickerOption {
    label: String,
    sub: String,
    path: String,
}

fn target_title(target: TemplatePickerTarget) -> String {
    match target {
        TemplatePickerTarget::Daily => crate::t!("settings-template-modal-title-daily"),
        TemplatePickerTarget::Todo => crate::t!("settings-template-modal-title-todo"),
        TemplatePickerTarget::Inbox => crate::t!("settings-template-modal-title-inbox"),
    }
}

fn current_template_path(app: &RustdianApp, target: TemplatePickerTarget) -> Option<String> {
    match target {
        TemplatePickerTarget::Daily => {
            let daily = app
                .settings
                .daily
                .clone()
                .unwrap_or_else(|| app.vault.daily_settings());
            Some(daily.template_path.trim().to_string()).filter(|p| !p.is_empty())
        }
        TemplatePickerTarget::Todo => {
            let inbox = jiyue_core::inbox::InboxSettings::load(&app.vault.root_dir);
            Some(inbox.todo_template_path.trim().to_string()).filter(|p| !p.is_empty())
        }
        TemplatePickerTarget::Inbox => {
            let inbox = jiyue_core::inbox::InboxSettings::load(&app.vault.root_dir);
            Some(inbox.inbox_template_path.trim().to_string()).filter(|p| !p.is_empty())
        }
    }
}

fn apply_template_path(
    app: &mut RustdianApp,
    target: TemplatePickerTarget,
    next: String,
    cx: &mut Context<RustdianApp>,
) {
    match target {
        TemplatePickerTarget::Daily => {
            let mut settings = app
                .settings
                .daily
                .clone()
                .unwrap_or_else(|| app.vault.daily_settings());
            settings.template_path = next;
            let _ = settings.save(&app.vault.root_dir);
            app.settings.daily = Some(settings);
        }
        TemplatePickerTarget::Todo => {
            let root = app.vault.root_dir.clone();
            let mut inbox = jiyue_core::inbox::InboxSettings::load(&root);
            inbox.todo_template_path = next;
            let _ = inbox.save(&root);
            crate::ui::memos_ui::invalidate_cache(app);
        }
        TemplatePickerTarget::Inbox => {
            let root = app.vault.root_dir.clone();
            let mut inbox = jiyue_core::inbox::InboxSettings::load(&root);
            inbox.inbox_template_path = next;
            let _ = inbox.save(&root);
            crate::ui::memos_ui::invalidate_cache(app);
        }
    }
    app.settings.template_picker = None;
    cx.notify();
}

fn build_options(
    app: &RustdianApp,
    target: TemplatePickerTarget,
    query: &str,
) -> (String, Vec<PickerOption>, usize) {
    let root = &app.vault.root_dir;
    let configured = TemplateRules::load(root).templates_folder;
    let folder = pure::choose_folder(&configured, |f| root.join(f).is_dir());
    let templates = list_templates(root, &folder);
    let current = current_template_path(app, target);
    let q = query.trim().to_lowercase();

    let mut all = Vec::with_capacity(templates.len() + 2);
    all.push(PickerOption {
        label: crate::t!("settings-template-builtin"),
        sub: crate::t!("settings-template-builtin-desc"),
        path: String::new(),
    });
    for tpl in &templates {
        all.push(PickerOption {
            label: tpl.name.clone(),
            sub: tpl.path.clone(),
            path: tpl.path.clone(),
        });
    }
    if let Some(path) = &current
        && !templates.iter().any(|tpl| &tpl.path == path)
    {
        all.push(PickerOption {
            label: path.clone(),
            sub: path.clone(),
            path: path.clone(),
        });
    }

    let total_templates = templates.len();
    let filtered: Vec<PickerOption> = if q.is_empty() {
        all
    } else {
        all.into_iter()
            .filter(|o| o.label.to_lowercase().contains(&q) || o.sub.to_lowercase().contains(&q))
            .collect()
    };
    (folder, filtered, total_templates)
}

fn open_picker(
    app: &mut RustdianApp,
    target: TemplatePickerTarget,
    window: &mut Window,
    cx: &mut Context<RustdianApp>,
) {
    let current = current_template_path(app, target).unwrap_or_default();
    let (_, opts, _) = build_options(app, target, "");
    let initial_hl = opts.iter().position(|o| o.path == current).unwrap_or(0);

    let input = cx.new(|cx| LineInput::new(cx, crate::t!("settings-template-search-placeholder")));
    let theme = app.theme;
    input.update(cx, |i, cx| {
        i.set_theme(theme, cx);
        i.set_borderless(true, cx);
    });
    let sub = cx.subscribe(
        &input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| {
            match ev {
                LineInputEvent::Changed(_) => {
                    if let Some(p) = this.settings.template_picker.as_mut() {
                        p.highlight = 0;
                        p.scroll.scroll_to_item(0);
                    }
                }
                LineInputEvent::Cancel => this.settings.template_picker = None,
                LineInputEvent::Submit(_) => commit_highlighted(this, cx),
            }
            cx.notify();
        },
    );
    input.update(cx, |i, cx| i.focus(window, cx));
    let scroll = ScrollHandle::default();
    if initial_hl > 0 {
        scroll.scroll_to_item(initial_hl);
    }
    app.settings.template_picker = Some(TemplatePickerModal {
        target,
        input,
        scroll,
        highlight: initial_hl,
        _sub: sub,
    });
}

fn commit_highlighted(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some((target, query, hl)) = app
        .settings
        .template_picker
        .as_ref()
        .map(|p| (p.target, p.input.read(cx).text().to_string(), p.highlight))
    else {
        return;
    };
    let (_, opts, _) = build_options(app, target, &query);
    if let Some(chosen) = opts.get(hl).or_else(|| opts.first()) {
        apply_template_path(app, target, chosen.path.clone(), cx);
    }
}

/// Capture-phase keyboard handler while the settings template picker modal is open.
pub fn handle_settings_picker_key(
    app: &mut RustdianApp,
    ev: &KeyDownEvent,
    cx: &mut Context<RustdianApp>,
) -> bool {
    if !app.settings.open || app.settings.template_picker.is_none() {
        return false;
    }
    let mods = ev.keystroke.modifiers;
    if mods.control || mods.alt || mods.platform {
        return false;
    }
    let key = ev.keystroke.key.as_str();
    match key {
        "escape" => {
            app.settings.template_picker = None;
            cx.notify();
            true
        }
        "down" | "up" => {
            let Some((target, query)) = app
                .settings
                .template_picker
                .as_ref()
                .map(|p| (p.target, p.input.read(cx).text().to_string()))
            else {
                return false;
            };
            let (_, opts, _) = build_options(app, target, &query);
            let total = opts.len();
            if let Some(p) = app.settings.template_picker.as_mut()
                && total > 0
            {
                let next = if key == "down" {
                    (p.highlight + 1) % total
                } else {
                    (p.highlight + total - 1) % total
                };
                p.highlight = next;
                p.scroll.scroll_to_item(next);
            }
            cx.notify();
            true
        }
        "enter" if !ev.is_held => {
            commit_highlighted(app, cx);
            true
        }
        _ => false,
    }
}

/// Centred SSOT modal for choosing a daily/todo/inbox template. Rendered over settings by `settings.rs`.
pub fn render_settings_picker_modal(
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
) -> Option<AnyElement> {
    let picker = app.settings.template_picker.as_ref()?;
    let t = app.theme;
    let target = picker.target;
    let query = picker.input.read(cx).text();
    let current = current_template_path(app, target).unwrap_or_default();
    let (folder, opts, total_templates) = build_options(app, target, &query);
    let hl = picker.highlight.min(opts.len().saturating_sub(1));

    let search = search_bar(
        &t,
        picker.input.clone(),
        34.0,
        !query.trim().is_empty(),
        None,
    )
    .w_full();

    let mut list = div()
        .id("settings_template_picker_list")
        .flex()
        .flex_col()
        .gap(px(2.0))
        .h(px(292.0))
        .p(px(4.0))
        .rounded(px(RADIUS_M))
        .bg(t.surface)
        .border_1()
        .border_color(t.border_subtle)
        .overflow_y_scroll()
        .track_scroll(&picker.scroll)
        .on_scroll(|_, _, cx| cx.stop_propagation());

    if opts.is_empty() {
        list = list.child(
            div()
                .flex_none()
                .py(px(14.0))
                .px(px(12.0))
                .text_size(px(12.5))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!(
                    "settings-template-no-matches"
                ))),
        );
    }

    for (i, opt) in opts.iter().enumerate() {
        let is_selected = opt.path == current;
        let is_hl = i == hl;
        let chosen_path = opt.path.clone();
        let row_icon = if opt.path.is_empty() {
            "sparkles"
        } else {
            "file-text"
        };
        let mut row = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(RADIUS_S))
            .cursor_pointer()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(9.0))
                    .child(icon(row_icon, 14.0, if is_selected { t.ac } else { t.tx3 }))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.0))
                                    .font_weight(if is_selected || is_hl {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if is_selected { t.ac } else { t.tx })
                                    .child(SharedString::from(opt.label.clone())),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(t.tx3)
                                    .child(SharedString::from(opt.sub.clone())),
                            ),
                    ),
            );
        if is_selected {
            row = row.bg(t.ac_soft).child(icon("check", 13.5, t.ac));
        } else if is_hl {
            row = row.bg(t.hover);
        } else {
            row = row.hover(|s| s.bg(t.hover));
        }
        list = list.child(row.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                apply_template_path(this, target, chosen_path.clone(), cx);
            }),
        ));
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w_full()
        .child(search)
        .child(list);

    let footer_bar = div()
        .flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .min_w_0()
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(icon("folder", 12.5, t.tx3))
                .child(div().min_w_0().truncate().child(SharedString::from(format!(
                    "{} · {}",
                    folder,
                    crate::t!("settings-template-count", count = total_templates)
                )))),
        )
        .child(button_sized(
            &t,
            &crate::t!("common-close"),
            ButtonKind::Secondary,
            ButtonSize::Small,
            None,
            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                this.settings.template_picker = None;
                cx.notify();
            }),
        ))
        .into_any_element();

    Some(modal(
        &t,
        &target_title(target),
        body,
        vec![footer_bar],
        460.0,
        cx.listener(|this, _: &MouseDownEvent, _, cx| {
            this.settings.template_picker = None;
            cx.notify();
        }),
    ))
}

/// 模板文件夹: the folder the templates are read from (`_templates`, `Templates`, or `模板`), kept in
/// `.jiyue/config.toml` (`[templates]`).
pub fn folder_row(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    let current = TemplateRules::load(&app.vault.root_dir).templates_folder;
    let options = [
        pure::OBSIDIAN_FOLDER,
        pure::DEFAULT_FOLDER,
        pure::CHINESE_FOLDER,
    ];

    let mut chips = option_rail(&t);
    for name in options {
        let on = name == current;
        chips = chips.child(rail_option(
            &t,
            Some("folder"),
            name,
            on,
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                let root = this.vault.root_dir.clone();
                let mut rules = TemplateRules::load(&root);
                rules.templates_folder = name.to_owned();
                let _ = rules.save(&root);
                crate::ui::memos_ui::invalidate_cache(this);
                if let Some(inp) = &this.settings.template_folder_input {
                    inp.update(cx, |i, cx| i.set_text(name, cx));
                }
                cx.notify();
            }),
        ));
    }

    let input_box = div()
        .w(px(200.0))
        .h(px(30.0))
        .when_some(app.settings.template_folder_input.clone(), |d, inp| {
            d.child(inp)
        });

    form_row_with_extra(
        &t,
        &crate::t!("settings-template-folder"),
        &crate::t!("settings-template-folder-desc"),
        input_box,
        chips,
        false,
    )
}

fn template_picker_row(
    app: &RustdianApp,
    target: TemplatePickerTarget,
    title: &str,
    description: &str,
    last: bool,
    cx: &mut Context<RustdianApp>,
) -> Div {
    let t = app.theme;
    let open = app.settings.template_picker.as_ref().map(|p| p.target) == Some(target);
    let current = current_template_path(app, target);
    let root = &app.vault.root_dir;
    let configured = TemplateRules::load(root).templates_folder;
    let folder = pure::choose_folder(&configured, |f| root.join(f).is_dir());
    let templates = list_templates(root, &folder);
    let shown = match &current {
        None => crate::t!("settings-template-builtin"),
        Some(path) => templates
            .iter()
            .find(|tpl| &tpl.path == path)
            .map(|tpl| tpl.name.clone())
            .unwrap_or_else(|| path.clone()),
    };

    let is_light = t.mode == ThemeMode::Light;
    let closed_bg = if is_light { t.elevated } else { t.surface };
    let trigger = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .w(px(220.0))
        .h(px(CONTROL_MD))
        .pl(px(6.0))
        .pr(px(10.0))
        .rounded(px(RADIUS_M))
        .border_1()
        .border_color(if open { t.ac_line } else { t.border_default })
        .bg(if open { t.ac_soft } else { closed_bg })
        .when(!open, |d| {
            d.when(is_light, |d| d.shadow(t.shadow_control()))
                .hover(|s| s.bg(t.surface).border_color(t.border_hover))
        })
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                open_picker(this, target, window, cx);
                cx.notify();
            }),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(7.0))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(20.0))
                        .rounded(px(RADIUS_S))
                        .bg(if open { t.elevated } else { t.ac_soft })
                        .child(icon(
                            if current.is_none() {
                                "sparkles"
                            } else {
                                "file-text"
                            },
                            12.0,
                            t.ac,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .truncate()
                        .text_size(px(13.0))
                        .font_weight(if open {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if open { t.ac } else { t.tx })
                        .child(SharedString::from(shown)),
                ),
        )
        .child(icon("chevron-down", 13.5, if open { t.ac } else { t.tx3 }));

    form_row(&t, title, description, trigger, last)
}

/// 模板 of the daily note: the built-in one, or one of the templates. The choice is saved in
/// `.jiyue/config.toml` (`[daily]`).
pub fn daily_template_row(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    template_picker_row(
        app,
        TemplatePickerTarget::Daily,
        &crate::t!("settings-daily-template"),
        &crate::t!("settings-daily-template-desc"),
        false,
        cx,
    )
}

/// 待办清单模板选择器（存入 `[inbox].todo_template_path`）。
pub fn todo_template_row(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    template_picker_row(
        app,
        TemplatePickerTarget::Todo,
        &crate::t!("settings-template-todo"),
        &crate::t!("settings-template-todo-desc"),
        false,
        cx,
    )
}

/// 随手记卡片模板选择器（存入 `[inbox].inbox_template_path`）。
pub fn inbox_template_row(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    template_picker_row(
        app,
        TemplatePickerTarget::Inbox,
        &crate::t!("settings-template-inbox"),
        &crate::t!("settings-template-inbox-desc"),
        false,
        cx,
    )
}
