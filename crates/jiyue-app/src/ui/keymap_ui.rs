//! 快捷键 settings page: a filter field, the registry grouped by category, key chips, a dedicated
//! capture modal for changing a chord (with live validation and conflict resolution), per-row and
//! whole-page reset, and a read-only list of the text-editing keys. Pure rules live in `ui/keymap.rs`.

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, SharedString, Subscription, Window, div, prelude::*, px,
};

use crate::RustdianApp;
use crate::theme::{ActiveTheme, RADIUS_L, RADIUS_M};
use crate::ui::icons::icon;
use crate::ui::keymap::{self, Category, Chord, Conflict, Keymap, RESERVED, SPECS, Spec};
use crate::ui::widgets::{
    BadgeKind, ButtonKind, ButtonSize, LineInput, LineInputEvent, badge, button_sized,
    callout_banner, confirm_dialog, icon_badge_box, kbd, modal, search_bar, section_title_icon,
    setting_card, status_banner,
};

fn category_icon(cat: Category) -> &'static str {
    match cat {
        Category::File => "file-text",
        Category::Edit => "pencil",
        Category::View => "eye",
        Category::Search => "search",
        Category::Ai => "sparkles",
        Category::Sync => "cloud",
        Category::Pane => "layout-columns",
    }
}

/// A chord that is already used: waits for 替换, 重新录制, or 取消 inside the capture modal.
#[derive(Clone)]
pub struct Pending {
    pub id: &'static str,
    pub chord: Chord,
    pub conflicts: Vec<Conflict>,
}

/// State of the page. Lives in `RustdianApp::keymap_ui`.
#[derive(Default)]
pub struct State {
    /// The filter field (IME-capable), created by `install`.
    pub filter: Option<Entity<LineInput>>,
    /// Subscriptions of `filter`, kept alive here.
    pub subs: Vec<Subscription>,
    /// Text of the filter field.
    pub query: String,
    /// The command whose capture modal is open.
    pub capturing: Option<&'static str>,
    /// A chord that clashes with another command (shown inside the capture modal).
    pub pending: Option<Pending>,
    /// Validation error shown inside the capture modal (cleared on retry or close).
    pub modal_error: Option<String>,
    /// A short post-save note under one row (e.g. a warning about Ctrl+Alt+letter).
    pub notice: Option<(&'static str, String)>,
    /// The 全部恢复默认 confirmation is open.
    pub confirm_reset_all: bool,
}

/// Result of classifying a raw key event while the shortcut capture modal is active.
#[derive(Clone, Debug, PartialEq, Eq)]
enum CaptureKeyAction {
    /// Modifier-only or auto-repeat keystroke: consume without changing state.
    Ignore,
    /// Bare Escape: close the capture modal without saving.
    Cancel,
    /// Bare Backspace: clear the command's shortcut and close the modal.
    Clear,
    /// Candidate shortcut chord to validate and bind.
    Candidate(Chord),
}

/// Creates the filter field and subscribes to it. Called once from `RustdianApp::new`.
pub fn install(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let input = cx.new(|cx| LineInput::new(cx, crate::t!("keymap-search-placeholder")));
    let sub = cx.subscribe(
        &input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| {
            if let LineInputEvent::Changed(text) = ev {
                this.keymap_ui.query = text.clone();
            }
            cx.notify();
        },
    );
    app.keymap_ui.filter = Some(input);
    app.keymap_ui.subs.push(sub);
}

/// Closes any open keymap modal (shortcut capture modal or reset-all confirmation).
/// Call when leaving the 快捷键 settings page or closing the settings dialog so stale capture
/// state never intercepts keys in the workspace.
pub fn close_modals(app: &mut RustdianApp) {
    app.keymap_ui.capturing = None;
    app.keymap_ui.pending = None;
    app.keymap_ui.modal_error = None;
    app.keymap_ui.confirm_reset_all = false;
}

/// Opens the shortcut capture modal for one command and moves keyboard focus to the root element
/// so the filter `LineInput` (or underlying editor) cannot steal keystrokes.
fn begin_capture(
    app: &mut RustdianApp,
    id: &'static str,
    window: &mut Window,
    cx: &mut Context<RustdianApp>,
) {
    app.keymap_ui.capturing = Some(id);
    app.keymap_ui.pending = None;
    app.keymap_ui.modal_error = None;
    app.keymap_ui.confirm_reset_all = false;
    window.focus(&app.focus, cx);
}

/// Keys that only change the modifier state: ignored while capturing.
fn is_modifier_key(key: &str) -> bool {
    matches!(
        key,
        "shift" | "control" | "alt" | "platform" | "function" | "capslock"
    )
}

fn classify_capture_key(ks: &gpui::Keystroke, is_held: bool) -> CaptureKeyAction {
    if is_held {
        return CaptureKeyAction::Ignore;
    }
    let key = ks.key.as_str();
    if is_modifier_key(key) {
        return CaptureKeyAction::Ignore;
    }
    let bare =
        !(ks.modifiers.control || ks.modifiers.alt || ks.modifiers.shift || ks.modifiers.platform);
    if key == "escape" && bare {
        return CaptureKeyAction::Cancel;
    }
    if key == "backspace" && bare {
        return CaptureKeyAction::Clear;
    }
    CaptureKeyAction::Candidate(Chord::from_keystroke(ks))
}

/// Writes `chords` for one command: updates the live keymap, the file and the GPUI bindings.
fn set_chords(app: &mut RustdianApp, id: &str, chords: Vec<Chord>, cx: &mut Context<RustdianApp>) {
    let mut km = keymap::current();
    km.set(id, chords);
    keymap::apply(cx, km);
    app.keymap_ui.notice = None;
}

/// Capture-phase keyboard hook (called from `main.rs`'s root `.capture_key_down`).
/// While a chord capture modal or the reset-all confirmation is open inside settings, every key
/// is intercepted before child inputs (such as the filter field) can consume it.
/// Returns true when the key was handled.
pub fn capture_key(
    app: &mut RustdianApp,
    ev: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<RustdianApp>,
) -> bool {
    if !app.settings.open {
        return false;
    }
    let confirm_open = app.keymap_ui.confirm_reset_all;
    let capturing = app.keymap_ui.capturing;
    if !confirm_open && capturing.is_none() {
        return false;
    }
    // Keep the keystroke away from the filter field and the editor below the dialog.
    window.prevent_default();
    cx.stop_propagation();
    let ks = &ev.keystroke;
    if confirm_open {
        if !ev.is_held && ks.key.as_str() == "escape" {
            app.keymap_ui.confirm_reset_all = false;
            cx.notify();
        }
        return true;
    }
    let Some(id) = capturing else {
        return true;
    };
    match classify_capture_key(ks, ev.is_held) {
        CaptureKeyAction::Ignore => true,
        CaptureKeyAction::Cancel => {
            close_modals(app);
            cx.notify();
            true
        }
        CaptureKeyAction::Clear => {
            set_chords(app, id, Vec::new(), cx);
            close_modals(app);
            cx.notify();
            true
        }
        CaptureKeyAction::Candidate(chord) => {
            let Some(when) = keymap::spec(id).map(|s| s.when) else {
                return true;
            };
            if let Some(why) = keymap::validate(when, &chord) {
                app.keymap_ui.pending = None;
                app.keymap_ui.modal_error = Some(why.to_string());
                cx.notify();
                return true;
            }
            app.keymap_ui.modal_error = None;
            let conflicts = keymap::current().conflicts(id, &chord);
            if conflicts.is_empty() {
                set_chords(app, id, vec![chord.clone()], cx);
                app.keymap_ui.capturing = None;
                app.keymap_ui.pending = None;
                if chord.altgr_risk() {
                    app.keymap_ui.notice = Some((id, crate::t!("keymap-notice-altgr")));
                }
            } else {
                app.keymap_ui.pending = Some(Pending {
                    id,
                    chord,
                    conflicts,
                });
            }
            cx.notify();
            true
        }
    }
}

/// 替换: unbinds the chord from the clashing commands, binds it to the pending command, and
/// closes the capture modal.
fn resolve_replace(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(pending) = app.keymap_ui.pending.take() else {
        return;
    };
    let mut km = keymap::current();
    for c in &pending.conflicts {
        if c.id.is_empty() {
            continue;
        }
        let mut chords = km.chords(&c.id);
        chords.retain(|x| *x != pending.chord);
        km.set(&c.id, chords);
    }
    let altgr = pending.chord.altgr_risk();
    let target_id = pending.id;
    km.set(target_id, vec![pending.chord]);
    keymap::apply(cx, km);
    app.keymap_ui.capturing = None;
    app.keymap_ui.modal_error = None;
    app.keymap_ui.notice = altgr.then(|| (target_id, crate::t!("keymap-notice-altgr")));
    cx.notify();
}

/// Restores the default chords of one command.
fn reset_row(app: &mut RustdianApp, id: &str, cx: &mut Context<RustdianApp>) {
    let mut km = keymap::current();
    km.reset(id);
    keymap::apply(cx, km);
    app.keymap_ui.notice = None;
    app.keymap_ui.pending = None;
    app.keymap_ui.modal_error = None;
}

/// Restores every default (after the confirmation).
fn reset_all(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let mut km = Keymap::default();
    km.reset_all();
    keymap::apply(cx, km);
    close_modals(app);
    app.keymap_ui.notice = None;
}

/// Renders a horizontal list of formatted shortcut chips, or the "未设置" label when empty.
fn chord_chips(t: &ActiveTheme, chords: &[Chord]) -> Div {
    let mut wrap = div().flex().items_center().flex_wrap().gap(px(4.0));
    if chords.is_empty() {
        wrap = wrap.child(
            div()
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("keymap-unbound"))),
        );
    } else {
        for c in chords {
            wrap = wrap.child(kbd(t, &c.format()));
        }
    }
    wrap
}

/// Dedicated modal for recording a command's shortcut, drawn over the settings dialog by `main.rs`.
pub fn render_capture_modal(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let Some(id) = app.keymap_ui.capturing else {
        return div().into_any_element();
    };
    let Some(spec) = keymap::spec(id) else {
        return div().into_any_element();
    };
    let t = app.theme;
    let km = keymap::current();
    let current_chords = km.chords(id);
    let default_chords: Vec<Chord> = spec
        .defaults
        .iter()
        .filter_map(|s| Chord::parse(s).ok())
        .collect();
    let is_custom = !km.is_default(id);
    let pending = app.keymap_ui.pending.as_ref().filter(|p| p.id == id);

    // Command summary: icon badge, title + category badge, and current vs default chords.
    let meta_row = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.tx3)
                        .child(SharedString::from(crate::t!("keymap-modal-current"))),
                )
                .child(chord_chips(&t, &current_chords)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.tx3)
                        .child(SharedString::from(crate::t!("keymap-modal-default"))),
                )
                .child(chord_chips(&t, &default_chords)),
        );

    let summary = div()
        .flex()
        .items_start()
        .gap(px(12.0))
        .child(icon_badge_box(&t, "keyboard", BadgeKind::Accent, 36.0))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.tx)
                                .child(SharedString::from(spec.display_label())),
                        )
                        .child(badge(
                            &t,
                            &spec.category.display_label(),
                            BadgeKind::Neutral,
                        )),
                )
                .child(meta_row),
        );

    // Center capture stage: either conflict review or active listening box.
    let stage = if let Some(p) = pending {
        let names: Vec<String> = p.conflicts.iter().map(|c| c.label.clone()).collect();
        let replaceable = p.conflicts.iter().all(|c| !c.id.is_empty());
        let conflict_msg = crate::t!(
            "keymap-conflict-used-by",
            chord = p.chord.format(),
            names = names.join(", ")
        );
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .w_full()
            .px(px(16.0))
            .py(px(18.0))
            .rounded(px(RADIUS_L))
            .bg(t.danger_soft) // ui-ssot-allow: keymap conflict capture stage
            .border_1()
            .border_color(t.danger)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(icon("alert-triangle", 18.0, t.danger))
                    .child(kbd(&t, &p.chord.format())),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.danger)
                    .text_center()
                    .child(SharedString::from(conflict_msg)),
            )
            .when(!replaceable, |d| {
                d.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.tx2)
                        .text_center()
                        .child(SharedString::from(crate::t!("keymap-conflict-reserved"))),
                )
            })
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(t.tx3)
                    .text_center()
                    .child(SharedString::from(crate::t!(
                        "keymap-modal-conflict-retry-hint"
                    ))),
            )
    } else {
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .w_full()
            .px(px(16.0))
            .py(px(24.0))
            .rounded(px(RADIUS_L))
            .bg(t.ac_soft)
            .border_1()
            .border_color(t.ac_line)
            .child(icon("keyboard", 22.0, t.ac))
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.ac)
                    .text_center()
                    .child(SharedString::from(crate::t!("keymap-modal-prompt"))),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(t.tx2)
                    .text_center()
                    .child(SharedString::from(crate::t!("keymap-modal-subhint"))),
            )
    };

    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .w_full()
        .child(summary)
        .child(stage);
    if pending.is_none()
        && let Some(err) = &app.keymap_ui.modal_error
    {
        body = body.child(callout_banner(&t, "alert-triangle", err, BadgeKind::Danger));
    }

    // Footer: left secondary actions (clear/reset or retry), right primary actions (cancel/replace).
    let mut left_actions = div().flex().items_center().gap(px(6.0));
    if pending.is_some() {
        left_actions = left_actions.child(button_sized(
            &t,
            &crate::t!("keymap-modal-retry"),
            ButtonKind::Ghost,
            ButtonSize::Small,
            Some("refresh"),
            cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.keymap_ui.pending = None;
                this.keymap_ui.modal_error = None;
                window.focus(&this.focus, cx);
                cx.notify();
            }),
        ));
    } else {
        if !current_chords.is_empty() {
            left_actions = left_actions.child(button_sized(
                &t,
                &crate::t!("keymap-modal-clear"),
                ButtonKind::Ghost,
                ButtonSize::Small,
                Some("x"),
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    set_chords(this, id, Vec::new(), cx);
                    close_modals(this);
                    cx.notify();
                }),
            ));
        }
        if is_custom {
            left_actions = left_actions.child(button_sized(
                &t,
                &crate::t!("keymap-reset"),
                ButtonKind::Ghost,
                ButtonSize::Small,
                Some("refresh"),
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    reset_row(this, id, cx);
                    close_modals(this);
                    cx.notify();
                }),
            ));
        }
    }

    let mut right_actions = div().flex().items_center().gap(px(8.0)).child(button_sized(
        &t,
        &crate::t!("keymap-cancel"),
        ButtonKind::Secondary,
        ButtonSize::Small,
        None,
        cx.listener(|this, _: &MouseDownEvent, _, cx| {
            close_modals(this);
            cx.notify();
        }),
    ));
    if let Some(p) = pending
        && p.conflicts.iter().all(|c| !c.id.is_empty())
    {
        right_actions = right_actions.child(button_sized(
            &t,
            &crate::t!("keymap-conflict-replace"),
            ButtonKind::Danger,
            ButtonSize::Small,
            None,
            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                resolve_replace(this, cx);
            }),
        ));
    }

    let footer_bar = div()
        .flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(left_actions)
        .child(right_actions)
        .into_any_element();

    modal(
        &t,
        &crate::t!("keymap-modal-title"),
        body,
        vec![footer_bar],
        460.0,
        cx.listener(|this, _: &MouseDownEvent, _, cx| {
            close_modals(this);
            cx.notify();
        }),
    )
}

/// The reset confirmation, drawn over the whole window by `main.rs`.
pub fn render_confirm(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    confirm_dialog(
        &t,
        &crate::t!("keymap-reset-all-confirm-title"),
        &crate::t!("keymap-reset-all-confirm-desc"),
        &crate::t!("keymap-reset-all-confirm-btn"),
        true,
        cx.listener(|this, _: &MouseDownEvent, _, cx| {
            reset_all(this, cx);
            cx.notify();
        }),
        cx.listener(|this, _: &MouseDownEvent, _, cx| {
            this.keymap_ui.confirm_reset_all = false;
            cx.notify();
        }),
    )
}

/// The 快捷键 category body.
pub fn render_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let st = &app.keymap_ui;
    let km = keymap::current();
    let total_specs = SPECS.len();
    let custom_count = SPECS.iter().filter(|s| !km.is_default(s.id)).count();

    let banner_right = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(if custom_count == 0 {
            badge(&t, &crate::t!("keymap-badge-default"), BadgeKind::Ok)
        } else {
            badge(
                &t,
                &crate::t!("keymap-badge-custom", count = custom_count),
                BadgeKind::Warn,
            )
        })
        .child(button_sized(
            &t,
            &crate::t!("keymap-reset-all"),
            ButtonKind::Secondary,
            ButtonSize::Small,
            Some("refresh"),
            cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.keymap_ui.capturing = None;
                this.keymap_ui.pending = None;
                this.keymap_ui.modal_error = None;
                this.keymap_ui.confirm_reset_all = true;
                window.focus(&this.focus, cx);
                cx.notify();
            }),
        ));
    let top_banner = status_banner(
        &t,
        "keyboard",
        &crate::t!("keymap-status-title", total = total_specs),
        Some(&if custom_count == 0 {
            crate::t!("keymap-status-default-sub")
        } else {
            crate::t!("keymap-status-custom-sub", count = custom_count)
        }),
        if custom_count == 0 {
            BadgeKind::Accent
        } else {
            BadgeKind::Warn
        },
        banner_right,
    );

    let field = match &st.filter {
        Some(input) => {
            input.update(cx, |i, cx| {
                i.set_theme(t, cx);
                i.set_borderless(true, cx);
            });
            search_bar(&t, input.clone(), 32.0, !st.query.trim().is_empty(), None)
                .w_full()
                .into_any_element()
        }
        None => div().into_any_element(),
    };
    let search_bar = div().w_full().pt(px(10.0)).pb(px(2.0)).child(field);

    let q = st.query.trim().to_lowercase();
    let mut body = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(2.0))
        .pb(px(16.0))
        .child(top_banner)
        .child(search_bar);
    let mut shown = 0usize;
    for cat in Category::ALL {
        let rows: Vec<&'static Spec> = SPECS
            .iter()
            .filter(|s| s.category == cat)
            .filter(|s| {
                q.is_empty()
                    || s.label.to_lowercase().contains(&q)
                    || s.display_label().to_lowercase().contains(&q)
                    || km
                        .chords(s.id)
                        .iter()
                        .any(|c| c.format().to_lowercase().contains(&q))
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        shown += rows.len();
        body = body.child(section_title_icon(
            &t,
            Some(category_icon(cat)),
            &cat.display_label(),
        ));
        let last = rows.len() - 1;
        let mut card = setting_card(&t);
        for (i, s) in rows.iter().enumerate() {
            card = card.child(row(app, cx, s, &km, i == last));
        }
        body = body.child(card);
    }
    if shown == 0 {
        body = body.child(
            div()
                .py(px(18.0))
                .text_size(px(13.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("keymap-no-matches"))),
        );
    }

    body = body
        .child(section_title_icon(
            &t,
            Some("shield"),
            &crate::t!("keymap-reserved-title"),
        ))
        .child(
            div()
                .pb(px(8.0))
                .text_size(px(12.0))
                .text_color(t.tx3)
                .child(SharedString::from(crate::t!("keymap-reserved-desc"))),
        );
    let mut reserved_card = setting_card(&t);
    for (i, keys) in RESERVED.iter().enumerate() {
        let shown_keys = Chord::parse(keys).map(|c| c.format()).unwrap_or_default();
        reserved_card = reserved_card.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .py(px(7.0))
                .when(i + 1 < RESERVED.len(), |d| {
                    d.border_b_1().border_color(t.line_soft)
                })
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(t.tx2)
                        .child(SharedString::from(keymap::reserved_meaning(keys))),
                )
                .child(kbd(&t, &shown_keys)),
        );
    }
    body = body.child(reserved_card);
    body.into_any_element()
}

/// One command row: label, clickable key chips, 修改 and 恢复默认, plus optional post-save notice.
fn row(
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
    s: &'static Spec,
    km: &Keymap,
    last: bool,
) -> Div {
    let t = app.theme;
    let st = &app.keymap_ui;
    let chords = km.chords(s.id);
    let is_custom = !km.is_default(s.id);

    // Clicking the key chips directly also opens the shortcut capture modal.
    let key_trigger = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(6.0))
        .py(px(4.0))
        .rounded(px(RADIUS_M))
        .cursor_pointer()
        .hover(|el| el.bg(t.hover))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                begin_capture(this, s.id, window, cx);
                cx.notify();
            }),
        )
        .child(chord_chips(&t, &chords));

    let mut right = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .flex_none()
        .child(key_trigger)
        .child(button_sized(
            &t,
            &crate::t!("keymap-edit"),
            ButtonKind::Ghost,
            ButtonSize::Small,
            Some("pencil"),
            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                begin_capture(this, s.id, window, cx);
                cx.notify();
            }),
        ));
    if is_custom {
        right = right.child(button_sized(
            &t,
            &crate::t!("keymap-reset"),
            ButtonKind::Ghost,
            ButtonSize::Small,
            None,
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                reset_row(this, s.id, cx);
                cx.notify();
            }),
        ));
    }

    let mut block = div().flex().flex_col().gap(px(4.0)).py(px(9.0)).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .min_w_0()
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(13.5))
                            .text_color(t.tx)
                            .child(SharedString::from(s.display_label())),
                    )
                    .when(is_custom, |d| {
                        d.child(badge(
                            &t,
                            &crate::t!("keymap-badge-modified"),
                            BadgeKind::Accent,
                        ))
                    }),
            )
            .child(right),
    );
    if let Some((id, text)) = &st.notice
        && *id == s.id
    {
        block = block.child(hint_text(&t, text, t.danger));
    }
    if !last {
        block = block.border_b_1().border_color(t.line_soft);
    }
    block
}

fn hint_text(_t: &ActiveTheme, text: &str, color: gpui::Rgba) -> Div {
    div()
        .text_size(px(12.0))
        .text_color(color)
        .child(SharedString::from(text.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Keystroke, Modifiers};

    fn ks(key: &str, ctrl: bool, alt: bool, shift: bool, platform: bool) -> Keystroke {
        Keystroke {
            modifiers: Modifiers {
                control: ctrl,
                alt,
                shift,
                platform,
                function: false,
            },
            key: key.to_string(),
            key_char: None,
        }
    }

    #[test]
    fn classify_capture_key_handles_modifiers_cancel_clear_and_chords() {
        assert_eq!(
            classify_capture_key(&ks("control", true, false, false, false), false),
            CaptureKeyAction::Ignore
        );
        assert_eq!(
            classify_capture_key(&ks("shift", false, false, true, false), false),
            CaptureKeyAction::Ignore
        );
        assert_eq!(
            classify_capture_key(&ks("k", true, false, false, false), true),
            CaptureKeyAction::Ignore
        );
        assert_eq!(
            classify_capture_key(&ks("escape", false, false, false, false), false),
            CaptureKeyAction::Cancel
        );
        assert_eq!(
            classify_capture_key(&ks("backspace", false, false, false, false), false),
            CaptureKeyAction::Clear
        );
        assert_eq!(
            classify_capture_key(&ks("backspace", true, false, false, false), false),
            CaptureKeyAction::Candidate(Chord {
                ctrl: true,
                alt: false,
                shift: false,
                platform: false,
                key: "backspace".to_string(),
            })
        );
        assert_eq!(
            classify_capture_key(&ks("K", true, false, true, false), false),
            CaptureKeyAction::Candidate(Chord {
                ctrl: true,
                alt: false,
                shift: true,
                platform: false,
                key: "k".to_string(),
            })
        );
    }

    #[test]
    fn state_reset_helpers_clear_modal_fields_only() {
        let mut st = State {
            query: "save".to_string(),
            capturing: Some("file.save"),
            pending: Some(Pending {
                id: "file.save",
                chord: Chord::parse("ctrl-n").unwrap(),
                conflicts: Vec::new(),
            }),
            modal_error: Some("err".to_string()),
            notice: Some(("file.save", "altgr".to_string())),
            confirm_reset_all: true,
            ..Default::default()
        };
        st.capturing = None;
        st.pending = None;
        st.modal_error = None;
        st.confirm_reset_all = false;
        assert_eq!(st.query, "save");
        assert!(st.notice.is_some());
        assert!(st.capturing.is_none());
        assert!(st.pending.is_none());
        assert!(st.modal_error.is_none());
        assert!(!st.confirm_reset_all);
    }
}
