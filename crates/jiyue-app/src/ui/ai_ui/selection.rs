//! Selection actions: the Ctrl+J menu, the rewrite dialog entry point, and the result card with a
//! word-level diff. 接受 replaces the selection as one undo step; 拒绝 and Escape change nothing.
//!
//! Without a selection, 续写 appends to the end of the note and 总结 goes through `notes`.

use std::ops::Range;

use gpui::{
    AnyElement, App, ClipboardItem, Context, FontWeight, HighlightStyle, MouseButton,
    MouseDownEvent, SharedString, StrikethroughStyle, StyledText, Window, div, prelude::*, px,
};
use jiyue_ai::prompts::{self, Prompt};
use jiyue_ai::{AiError, CancelToken, ChatMessage};

use super::diff::{self, SegKind};
use super::{Modal, active_editor};
use super::{context, editing, effective_config, errors, input_clear, input_text, runner, worker};
use crate::RustdianApp;
use crate::theme::{RADIUS_L, RADIUS_M, RADIUS_S};
use crate::ui::ext::ToastKind;
use crate::ui::icons::icon;
use crate::ui::widgets::overlay::{EDGE_MARGIN, place_menu, place_popover};
use crate::ui::widgets::{ButtonKind, button, indeterminate_progress_bar, kbd, spinner_colored};

/// Longest selection an action may take. Longer ones are refused with a message.
pub const MAX_ACTION_CHARS: usize = 8000;
/// Characters of the note given to 续写.
const TAIL_CHARS: usize = 4000;
const PANEL_WIDTH: f32 = 348.0;
const PANEL_EST_H: f32 = 348.0;
const CARD_WIDTH: f32 = 480.0;

/// Text an action works on, with where it goes back into the note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub path: String,
    /// Byte range in the note. For a position (no selection) start equals end.
    pub start: usize,
    pub end: usize,
    /// The selected text, or the whole note for 续写 and 总结 without a selection.
    pub text: String,
    pub selected: bool,
}

/// One item of the selection menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Polish,
    FixGrammar,
    Professional,
    Casual,
    Shorten,
    Expand,
    Rewrite,
    TranslateEn,
    TranslateZh,
    Summarize,
    Continue,
    Explain,
}

/// Action items in canonical order.
pub const MENU_ITEMS: [Action; 12] = [
    Action::Polish,
    Action::FixGrammar,
    Action::Professional,
    Action::Casual,
    Action::Shorten,
    Action::Expand,
    Action::Rewrite,
    Action::TranslateEn,
    Action::TranslateZh,
    Action::Summarize,
    Action::Continue,
    Action::Explain,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    Item(Action),
    Sep,
}

/// Menu order with logical group separators.
pub const MENU_ENTRIES: &[MenuEntry] = &[
    MenuEntry::Item(Action::Polish),
    MenuEntry::Item(Action::FixGrammar),
    MenuEntry::Item(Action::Professional),
    MenuEntry::Item(Action::Casual),
    MenuEntry::Sep,
    MenuEntry::Item(Action::Shorten),
    MenuEntry::Item(Action::Expand),
    MenuEntry::Item(Action::Rewrite),
    MenuEntry::Sep,
    MenuEntry::Item(Action::TranslateEn),
    MenuEntry::Item(Action::TranslateZh),
    MenuEntry::Item(Action::Summarize),
    MenuEntry::Item(Action::Continue),
    MenuEntry::Item(Action::Explain),
];

impl Action {
    pub fn label(self) -> String {
        crate::t!(match self {
            Action::Polish => "ai-sel-polish",
            Action::FixGrammar => "ai-sel-fix-grammar",
            Action::Professional => "ai-sel-professional",
            Action::Casual => "ai-sel-casual",
            Action::Shorten => "ai-sel-shorten",
            Action::Expand => "ai-sel-expand",
            Action::Rewrite => "ai-sel-rewrite",
            Action::TranslateEn => "ai-sel-translate-en",
            Action::TranslateZh => "ai-sel-translate-zh",
            Action::Summarize => "ai-sel-summarize",
            Action::Continue => "ai-sel-continue",
            Action::Explain => "ai-sel-explain",
        })
    }

    pub fn icon(self) -> &'static str {
        match self {
            Action::Polish => "sparkles",
            Action::FixGrammar => "check",
            Action::Professional => "book-2",
            Action::Casual => "quote",
            Action::Shorten => "minus",
            Action::Expand => "plus",
            Action::Rewrite => "pencil",
            Action::TranslateEn | Action::TranslateZh => "globe",
            Action::Summarize => "file-text",
            Action::Continue => "corner-down-left",
            Action::Explain => "help-circle",
        }
    }

    /// Actions that need a selection. 续写 and 总结 also work on the whole note.
    pub fn needs_selection(self) -> bool {
        !matches!(self, Action::Continue | Action::Summarize)
    }
}

/// Builds the prompt for an action. `instruction` is used by 改写 only.
pub fn build_prompt(action: Action, text: &str, instruction: Option<&str>) -> Prompt {
    match action {
        Action::Polish => prompts::polish(text),
        Action::FixGrammar => prompts::fix_grammar(text),
        Action::Professional => prompts::professional(text),
        Action::Casual => prompts::casual(text),
        Action::Shorten => prompts::shorten(text),
        Action::Expand => prompts::expand(text),
        Action::Rewrite => prompts::rewrite(text, instruction.unwrap_or("")),
        Action::TranslateEn => prompts::translate(text, "English"),
        // i18n-allow-cjk: target language sent to the model, not UI text
        Action::TranslateZh => prompts::translate(text, "简体中文"),
        Action::Summarize => prompts::summarize(text),
        Action::Continue => prompts::continue_writing(&last_chars(text, TAIL_CHARS), None),
        Action::Explain => prompts::explain(text),
    }
}

/// The last `n` characters of `text`.
pub fn last_chars(text: &str, n: usize) -> String {
    let total = text.chars().count();
    if total <= n {
        text.to_string()
    } else {
        text.chars().skip(total - n).collect()
    }
}

/// The selection action panel.
pub struct Menu {
    /// Anchor rect `(x, y, w, h)` in window px. When `w == 0 && h == 0`, placed as a point via `place_menu`.
    pub anchor: (f32, f32, f32, f32),
    pub window: (f32, f32),
    pub selected_idx: usize,
    pub target: Target,
}

fn is_action_enabled(action: Action, has_selection: bool) -> bool {
    !action.needs_selection() || has_selection
}

fn first_enabled_idx(has_selection: bool) -> usize {
    MENU_ITEMS
        .iter()
        .position(|a| is_action_enabled(*a, has_selection))
        .unwrap_or(0)
}

fn step_selection(current: usize, has_selection: bool, delta: isize) -> usize {
    let len = MENU_ITEMS.len() as isize;
    let mut idx = current.min(MENU_ITEMS.len().saturating_sub(1)) as isize;
    for _ in 0..MENU_ITEMS.len() {
        idx = (idx + delta).rem_euclid(len);
        if is_action_enabled(MENU_ITEMS[idx as usize], has_selection) {
            return idx as usize;
        }
    }
    first_enabled_idx(has_selection)
}

fn compute_menu_pos(
    anchor: (f32, f32, f32, f32),
    size: (f32, f32),
    window: (f32, f32),
) -> (f32, f32) {
    if anchor.2 <= 0.0 && anchor.3 <= 0.0 {
        place_menu((anchor.0, anchor.1), size, window, EDGE_MARGIN)
    } else {
        place_popover(anchor, size, window, EDGE_MARGIN)
    }
}

fn compute_card_rect(
    sidebar_open: bool,
    ai_panel_open: bool,
    raw_win: (f32, f32),
) -> (f32, f32, f32, f32) {
    let (win_w, win_h) = if raw_win.0 <= 100.0 || raw_win.1 <= 100.0 {
        (1280.0, 800.0)
    } else {
        raw_win
    };
    let right_reserve = if ai_panel_open { 386.0 } else { 0.0 };
    let avail_w = (win_w - right_reserve - 2.0 * EDGE_MARGIN).max(300.0);
    let width = CARD_WIDTH.min(avail_w);
    let desired_left = crate::theme::ACTIVITY_BAR_WIDTH
        + if sidebar_open {
            crate::theme::SIDEBAR_WIDTH
        } else {
            0.0
        }
        + 24.0;
    let max_left = (win_w - right_reserve - width - EDGE_MARGIN).max(EDGE_MARGIN);
    let left = desired_left.clamp(EDGE_MARGIN, max_left);
    let top = 120.0_f32.min((win_h - 260.0).max(48.0));
    let body_max_h = (win_h - top - 140.0).clamp(160.0, 340.0);
    (left, top, width, body_max_h)
}

/// The floating result of one action.
pub struct Card {
    pub id: u64,
    pub action: Action,
    pub target: Target,
    pub instruction: Option<String>,
    pub output: String,
    pub streaming: bool,
    pub error: Option<AiError>,
    pub request: Vec<ChatMessage>,
    pub cancel: Option<CancelToken>,
}

impl Card {
    /// 续写 adds text at the end of the note; the other actions replace the target.
    pub fn replaces(&self) -> bool {
        self.action != Action::Continue
    }
}

/// Text of the diff with the ranges that changed, for `StyledText`.
pub fn diff_runs(segs: &[diff::Seg]) -> (String, Vec<(Range<usize>, SegKind)>) {
    let mut text = String::new();
    let mut runs = Vec::new();
    for s in segs {
        let start = text.len();
        text.push_str(&s.text);
        if s.kind != SegKind::Same {
            runs.push((start..text.len(), s.kind));
        }
    }
    (text, runs)
}

/// Ctrl+J and the palette: opens the panel near the selection (or centered without one).
pub fn open_menu(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    open_menu_at(app, None, None, cx);
}

/// Opens the selection action panel anchored to `click_pos`, the active selection, or the window center.
pub fn open_menu_at(
    app: &mut RustdianApp,
    click_pos: Option<(f32, f32)>,
    win_override: Option<(f32, f32)>,
    cx: &mut Context<RustdianApp>,
) {
    if !app.ext.ai.config.enabled {
        app.toast(ToastKind::Warn, crate::t!("ai-sel-ai-off"));
        return;
    }
    if app.viewport_mode != crate::ViewportMode::Editor {
        return;
    }
    let Some((path, editor)) = active_editor(app) else {
        app.toast(ToastKind::Info, crate::t!("ai-sel-open-note-first"));
        return;
    };
    let cfg = effective_config(&app.ext.ai);
    if let Some(note) = app.vault.active_note() {
        let tags = super::exclusion_tags(note.content(), &note.tags);
        if cfg.is_note_excluded(&note.path, &tags) {
            app.toast(ToastKind::Warn, crate::t!("ai-sel-note-excluded"));
            return;
        }
    }
    let (text, (anchor_off, head_off), bubble_anchor) = {
        let ed = editor.read(cx);
        (ed.text(), ed.selection_offsets(), ed.bubble_anchor())
    };
    let target = match context::selection_slice(&text, anchor_off, head_off) {
        Some((range, body)) => Target {
            path,
            start: range.start,
            end: range.end,
            text: body,
            selected: true,
        },
        None => Target {
            path,
            start: text.len(),
            end: text.len(),
            text,
            selected: false,
        },
    };
    let raw_win = win_override.unwrap_or_else(|| app.ext.slash.viewport_size());
    let window = if raw_win.0 <= 100.0 || raw_win.1 <= 100.0 {
        (1280.0, 800.0)
    } else {
        raw_win
    };
    let anchor = if let Some((px_, py)) = click_pos {
        (px_, py, 0.0, 0.0)
    } else if target.selected
        && let Some((wx, wy, rw, rh, _, _)) = bubble_anchor
    {
        (wx, wy + 6.0, rw, rh)
    } else {
        (
            ((window.0 - PANEL_WIDTH) * 0.5).max(EDGE_MARGIN),
            (window.1 * 0.22).clamp(72.0, 180.0),
            0.0,
            0.0,
        )
    };
    let selected_idx = first_enabled_idx(target.selected);
    app.ext.ai.menu = Some(Menu {
        anchor,
        window,
        selected_idx,
        target,
    });
    cx.notify();
}

/// Handles keyboard navigation while the AI action panel is open.
pub fn handle_menu_key(app: &mut RustdianApp, key: &str, cx: &mut Context<RustdianApp>) -> bool {
    if app.ext.ai.menu.is_none() {
        return false;
    }
    match key {
        "escape" => {
            app.ext.ai.menu = None;
            cx.notify();
            true
        }
        "up" | "left" => {
            if let Some(menu) = app.ext.ai.menu.as_mut() {
                menu.selected_idx = step_selection(menu.selected_idx, menu.target.selected, -1);
                cx.notify();
            }
            true
        }
        "down" | "right" | "tab" => {
            if let Some(menu) = app.ext.ai.menu.as_mut() {
                menu.selected_idx = step_selection(menu.selected_idx, menu.target.selected, 1);
                cx.notify();
            }
            true
        }
        "enter" => {
            let Some(menu) = app.ext.ai.menu.take() else {
                return true;
            };
            let idx = menu.selected_idx.min(MENU_ITEMS.len().saturating_sub(1));
            let action = MENU_ITEMS[idx];
            pick_action(app, action, menu.target, None, cx);
            true
        }
        _ => false,
    }
}

/// Renders the grouped two-column AI action panel anchored to the selection or trigger point.
pub fn render_menu(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Vec<AnyElement> {
    let t = app.theme;
    let Some(menu) = app.ext.ai.menu.as_ref() else {
        return Vec::new();
    };
    let has_sel = menu.target.selected;
    let selected_idx = menu.selected_idx;
    let char_count = menu.target.text.chars().count();
    let (x, y) = compute_menu_pos(menu.anchor, (PANEL_WIDTH, PANEL_EST_H), menu.window);

    let title_key = if has_sel {
        "ai-sel-menu-title"
    } else {
        "ai-sel-menu-title-note"
    };
    let badge_text = if has_sel {
        crate::t!("ai-sel-menu-chars", count = char_count)
    } else {
        crate::t!("ai-sel-menu-no-sel")
    };

    let header = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .h(px(38.0))
        .px(px(12.0))
        .border_b_1()
        .border_color(t.border_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .min_w_0()
                .child(icon("sparkles", 14.0, t.ac))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.tx)
                        .truncate()
                        .child(SharedString::from(crate::t!(title_key))),
                )
                .child(
                    div()
                        .flex_none()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(RADIUS_S))
                        .bg(if has_sel { t.ac_soft } else { t.input_bg })
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if has_sel { t.ac } else { t.tx3 })
                        .child(SharedString::from(badge_text)),
                ),
        )
        .child(kbd(&t, "Esc"));

    let action_tile = |idx: usize, full_width: bool, cx: &mut Context<RustdianApp>| -> AnyElement {
        let action = MENU_ITEMS[idx];
        let enabled = is_action_enabled(action, has_sel);
        let active = enabled && selected_idx == idx;
        let is_rewrite = action == Action::Rewrite;
        let fg = if !enabled {
            t.tx3
        } else if active {
            t.ac
        } else {
            t.tx
        };
        let icon_fg = if !enabled {
            t.tx3
        } else if active {
            t.ac
        } else {
            t.tx2
        };

        let mut tile = div()
            .id(("ai_sel_act", idx))
            .flex()
            .items_center()
            .gap(px(7.0))
            .h(px(32.0))
            .px(px(9.0))
            .rounded(px(RADIUS_M))
            .border_1()
            .min_w_0()
            .when(full_width, |d| d.w_full())
            .when(!full_width, |d| d.flex_1());

        if active {
            tile = tile.bg(t.ac_soft).border_color(t.ac_line);
        } else if is_rewrite {
            tile = tile.bg(t.surface).border_color(t.border_subtle);
        } else {
            tile = tile.border_color(gpui::transparent_black());
        }

        tile = tile.child(icon(action.icon(), 14.0, icon_fg)).child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.5))
                .font_weight(if active || is_rewrite {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(fg)
                .truncate()
                .child(SharedString::from(action.label())),
        );

        if is_rewrite {
            tile = tile.child(icon("chevron-right", 13.0, icon_fg));
        }

        if enabled {
            tile = tile
                .cursor_pointer()
                .when(!active, |d| d.hover(|s| s.bg(t.hover)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        if let Some(m) = this.ext.ai.menu.take() {
                            pick_action(this, action, m.target, Some(window), cx);
                        }
                        cx.stop_propagation();
                    }),
                );
        } else {
            tile = tile.opacity(0.42);
        }

        tile.into_any_element()
    };

    let group_label = |key: &str| {
        div()
            .px(px(4.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.tx3)
            .child(SharedString::from(crate::t!(key)))
    };

    let row_pair = |left: AnyElement, right: AnyElement| {
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .w_full()
            .child(left)
            .child(right)
    };

    let style_group = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(group_label("ai-sel-group-style"))
        .child(row_pair(
            action_tile(0, false, cx),
            action_tile(1, false, cx),
        ))
        .child(row_pair(
            action_tile(2, false, cx),
            action_tile(3, false, cx),
        ));

    let edit_group = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(group_label("ai-sel-group-edit"))
        .child(row_pair(
            action_tile(4, false, cx),
            action_tile(5, false, cx),
        ))
        .child(action_tile(6, true, cx));

    let more_group = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(group_label("ai-sel-group-more"))
        .child(row_pair(
            action_tile(7, false, cx),
            action_tile(8, false, cx),
        ))
        .child(row_pair(
            action_tile(9, false, cx),
            action_tile(10, false, cx),
        ))
        .child(row_pair(
            action_tile(11, false, cx),
            div().flex_1().into_any_element(),
        ));

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(10.0))
        .child(style_group)
        .child(edit_group)
        .child(more_group);

    let card = div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(PANEL_WIDTH))
        .rounded(px(RADIUS_L))
        .border_1()
        .border_color(t.border_default)
        .bg(t.elevated)
        .shadow(t.shadow_popover())
        .overflow_hidden()
        .font_family(crate::ui::fonts::ui_name())
        .text_color(t.tx)
        .child(header)
        .child(body)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    let close = cx.listener(|this, _: &MouseDownEvent, _window, cx| {
        this.ext.ai.menu = None;
        cx.notify();
    });

    vec![
        div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, close)
            .child(card)
            .into_any_element(),
    ]
}

fn pick_action(
    app: &mut RustdianApp,
    action: Action,
    target: Target,
    window: Option<&mut Window>,
    cx: &mut Context<RustdianApp>,
) {
    if action.needs_selection() && !target.selected {
        return;
    }
    match action {
        Action::Rewrite => {
            app.ext.ai.target = Some(target);
            app.ext.ai.modal = Modal::Rewrite;
            // Focus the instruction field once this click has finished (as the widget demo does).
            if let (Some(w), Some(input)) = (window, app.ext.ai.inputs.rewrite.clone()) {
                w.on_next_frame(move |window, cx| input.update(cx, |i, cx| i.focus(window, cx)));
            }
        }
        Action::Summarize if !target.selected => {
            super::notes::ask_summarize_target(app, target);
        }
        _ => {
            if target.selected && target.text.chars().count() > MAX_ACTION_CHARS {
                app.toast(ToastKind::Warn, crate::t!("ai-sel-too-long"));
                return;
            }
            start_action(app, action, target, None, cx);
        }
    }
    cx.notify();
}

/// Palette command 改写选区: needs a selection, then asks for the instruction.
pub fn start_rewrite(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    if !app.ext.ai.config.enabled {
        app.toast(ToastKind::Warn, crate::t!("ai-sel-ai-off"));
        return;
    }
    if app.viewport_mode != crate::ViewportMode::Editor {
        return;
    }
    match editing::selection(app, cx) {
        Some(target) => {
            app.ext.ai.target = Some(target);
            app.ext.ai.modal = Modal::Rewrite;
            cx.notify();
        }
        None => app.toast(ToastKind::Info, crate::t!("ai-sel-select-text-first")),
    }
}

/// The 确认 button of the rewrite dialog (also Enter in its field).
pub fn confirm_rewrite_from_modal(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let instruction = input_text(&app.ext.ai.inputs.rewrite, cx)
        .trim()
        .to_string();
    if instruction.is_empty() {
        app.toast(
            ToastKind::Warn,
            crate::t!("ai-sel-rewrite-instruction-missing"),
        );
        return;
    }
    let Some(target) = app.ext.ai.target.take() else {
        app.ext.ai.modal = Modal::None;
        return;
    };
    app.ext.ai.modal = Modal::None;
    input_clear(&app.ext.ai.inputs.rewrite, cx);
    start_action(app, Action::Rewrite, target, Some(instruction), cx);
    cx.notify();
}

/// Starts an action: builds the prompt, shows the card, and streams the answer into it.
pub fn start_action(
    app: &mut RustdianApp,
    action: Action,
    target: Target,
    instruction: Option<String>,
    cx: &mut Context<RustdianApp>,
) {
    if !app.ext.ai.config.enabled || effective_config(&app.ext.ai).chat_provider().is_none() {
        app.toast(ToastKind::Warn, crate::t!("ai-sel-ai-service-missing"));
        return;
    }
    if let Some(prev) = app.ext.ai.card.as_mut()
        && let Some(c) = prev.cancel.take()
    {
        c.cancel();
    }
    let sanitized = jiyue_core::enc::strip_enc_blocks(&target.text);
    if sanitized.trim().is_empty() {
        app.toast(ToastKind::Warn, crate::t!("ai-sel-encrypted-blocked"));
        return;
    }
    let prompt = build_prompt(action, &sanitized, instruction.as_deref());
    let id = app.ext.ai.take_id();
    app.ext.ai.card = Some(Card {
        id,
        action,
        target,
        instruction,
        output: String::new(),
        streaming: false,
        error: None,
        request: prompt.messages.clone(),
        cancel: None,
    });
    stream_card(app, id, prompt.messages, cx);
    cx.notify();
}

/// Streams the answer into card `id`.
fn stream_card(
    app: &mut RustdianApp,
    id: u64,
    messages: Vec<ChatMessage>,
    cx: &mut Context<RustdianApp>,
) {
    let cfg = effective_config(&app.ext.ai);
    let Some(entry) = cfg.chat_provider().cloned() else {
        return;
    };
    let cancel = CancelToken::new();
    if let Some(card) = card_mut(app, id) {
        card.streaming = true;
        card.error = None;
        card.output.clear();
        card.cancel = Some(cancel.clone());
    }
    let rx = worker::spawn_chat(entry, app.ext.ai.test.clone(), messages, cancel);
    runner::pump(cx, rx, move |app, msg, _cx| match msg {
        worker::ChatMsg::Delta(d) => {
            if let Some(card) = card_mut(app, id) {
                card.output.push_str(&d);
            }
            true
        }
        worker::ChatMsg::Done(result) => {
            finish_card(app, id, result);
            false
        }
    });
}

fn card_mut(app: &mut RustdianApp, id: u64) -> Option<&mut Card> {
    app.ext.ai.card.as_mut().filter(|c| c.id == id)
}

fn finish_card(app: &mut RustdianApp, id: u64, result: Result<jiyue_ai::ChatResponse, AiError>) {
    let Some(card) = card_mut(app, id) else {
        return;
    };
    card.streaming = false;
    card.cancel = None;
    match result {
        Ok(resp) => {
            let full = if resp.content.trim().is_empty() {
                std::mem::take(&mut card.output)
            } else {
                resp.content
            };
            card.output = prompts::clean_output(&full);
        }
        // Keep the partial output so the user can still accept it.
        Err(AiError::Cancelled) => {}
        Err(e) => card.error = Some(e),
    }
}

/// 重试 on the card: the same request, replacing the output.
pub fn retry(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(card) = app.ext.ai.card.as_ref() else {
        return;
    };
    if card.streaming {
        return;
    }
    let (id, request) = (card.id, card.request.clone());
    stream_card(app, id, request, cx);
    cx.notify();
}

/// 停止 on the card.
pub fn stop(app: &mut RustdianApp) {
    if let Some(cancel) = app.ext.ai.card.as_ref().and_then(|c| c.cancel.clone()) {
        cancel.cancel();
    }
}

/// 拒绝, the close button, and Escape: nothing in the note changes.
pub fn close_overlays(app: &mut RustdianApp) {
    app.ext.ai.menu = None;
    if let Some(card) = app.ext.ai.card.take()
        && let Some(c) = card.cancel
    {
        c.cancel();
    }
}

/// 接受: replaces the target as one undo step (续写 appends at the end of the note).
pub fn accept(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    let Some(card) = app.ext.ai.card.as_ref() else {
        return;
    };
    if card.streaming || card.error.is_some() || card.output.trim().is_empty() {
        app.toast(ToastKind::Warn, crate::t!("ai-sel-not-finished"));
        return;
    }
    let output = card.output.clone();
    let target = card.target.clone();
    let replaces = card.replaces();
    let original = target.text.clone();
    let outcome = if replaces {
        let expected = if target.selected {
            Some(original.as_str())
        } else {
            None
        };
        editing::apply_target(app, &target, expected, &output, cx)
    } else {
        editing::append_to_note(app, &target.path, &output, cx)
    };
    match outcome {
        Ok(()) => {
            if let Some(card) = app.ext.ai.card.take()
                && let Some(c) = card.cancel
            {
                c.cancel();
            }
            app.toast(ToastKind::Success, crate::t!("ai-sel-applied"));
        }
        Err(msg) => app.toast(ToastKind::Error, msg),
    }
    cx.notify();
}

/// 复制 on the card.
pub fn copy_output(app: &RustdianApp, cx: &mut App) {
    if let Some(card) = app.ext.ai.card.as_ref() {
        cx.write_to_clipboard(ClipboardItem::new_string(card.output.clone()));
    }
}

/// Renders the card near the editor.
pub fn render_card(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;
    let Some(card) = app.ext.ai.card.as_ref() else {
        return div().into_any_element();
    };
    let status: (String, gpui::Rgba) = if card.streaming {
        (crate::t!("ai-sel-generating"), t.tx3)
    } else if let Some(e) = &card.error {
        (errors::describe(e), t.danger)
    } else if card.output.trim().is_empty() {
        (crate::t!("ai-sel-no-result"), t.tx3)
    } else {
        (crate::t!("ai-sel-done-pending-accept"), t.tx3)
    };
    let title = match card.action {
        Action::Continue => crate::t!("ai-sel-continue-tail", label = card.action.label()),
        Action::Rewrite => match &card.instruction {
            Some(i) => crate::t!(
                "ai-sel-rewrite-prefix",
                text = i.chars().take(20).collect::<String>()
            ),
            None => card.action.label(),
        },
        other => other.label().to_string(),
    };

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(40.0))
        .px(px(14.0))
        .border_b_1()
        .border_color(t.line_soft)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(icon("sparkles", 15.0, t.ac))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(title)),
                ),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(status.1)
                .child(SharedString::from(status.0)),
        );

    let body_text: AnyElement = if card.output.is_empty() {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .py(px(12.0))
            .text_color(t.tx3)
            .text_size(px(12.5))
            .child(if card.streaming {
                spinner_colored("ai-sel-spin", 14.0, t.ac)
            } else {
                icon("info-circle", 14.0, t.ac).into_any_element()
            })
            .child(if card.streaming {
                crate::t!("ai-sel-thinking")
            } else {
                crate::t!("ai-sel-empty")
            })
            .into_any_element()
    } else {
        let segs = diff::word_diff(&card.target.text, &card.output);
        let (text, runs) = diff_runs(&segs);
        let highlights: Vec<(Range<usize>, HighlightStyle)> = runs
            .into_iter()
            .map(|(range, kind)| {
                let style = match kind {
                    SegKind::Removed => HighlightStyle {
                        color: Some(t.danger.into()),
                        strikethrough: Some(StrikethroughStyle {
                            thickness: px(1.0),
                            color: Some(t.danger.into()),
                        }),
                        ..Default::default()
                    },
                    _ => HighlightStyle {
                        background_color: Some(t.ok_soft.into()),
                        ..Default::default()
                    },
                };
                (range, style)
            })
            .collect();
        let styled = StyledText::new(SharedString::from(text)).with_highlights(highlights);
        div()
            .text_color(t.tx)
            .line_height(px(20.0))
            .child(styled)
            .into_any_element()
    };

    let mut footer = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .h(px(52.0))
        .px(px(12.0))
        .border_t_1()
        .border_color(t.line_soft)
        .bg(t.hover);
    footer = footer.child(button(
        &t,
        &crate::t!("ai-sel-reject"),
        ButtonKind::Secondary,
        None,
        cx.listener(|this, _: &MouseDownEvent, _, cx| {
            close_overlays(this);
            cx.notify();
        }),
    ));
    if card.streaming {
        footer = footer.child(button(
            &t,
            &crate::t!("ai-sel-stop"),
            ButtonKind::Secondary,
            Some("square"),
            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                stop(this);
                cx.notify();
            }),
        ));
    } else {
        footer = footer.child(button(
            &t,
            &crate::t!("ai-sel-retry"),
            ButtonKind::Ghost,
            None,
            cx.listener(|this, _: &MouseDownEvent, _, cx| retry(this, cx)),
        ));
        footer = footer.child(button(
            &t,
            &crate::t!("ai-sel-copy"),
            ButtonKind::Ghost,
            Some("copy"),
            cx.listener(|this, _: &MouseDownEvent, _, cx| copy_output(this, cx)),
        ));
        footer = footer.child(button(
            &t,
            &crate::t!("ai-sel-accept"),
            ButtonKind::Primary,
            Some("check"),
            cx.listener(|this, _: &MouseDownEvent, _, cx| accept(this, cx)),
        ));
    }

    let (left, top, width, body_max_h) = compute_card_rect(
        app.left_sidebar_open,
        app.ext.ai.panel_open,
        app.ext.slash.viewport_size(),
    );
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .flex()
        .flex_col()
        .bg(t.elevated)
        .border_1()
        .border_color(t.border_default)
        .rounded(px(crate::theme::RADIUS_XL))
        .shadow(t.shadow_popover())
        .overflow_hidden()
        .font_family(crate::ui::fonts::ui_name())
        .text_size(px(13.0))
        .text_color(t.tx)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(header)
        .when(card.streaming, |d| {
            d.child(indeterminate_progress_bar(&t, "ai-sel-bar"))
        })
        .child(
            div()
                .id("ai-card-body")
                .max_h(px(body_max_h))
                .overflow_y_scroll()
                .px(px(14.0))
                .py(px(10.0))
                .child(body_text),
        )
        .child(footer)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_marks_selection_actions_and_keeps_continue_and_summary_open() {
        assert!(Action::Shorten.needs_selection());
        assert!(Action::Polish.needs_selection());
        assert!(!Action::Continue.needs_selection());
        assert!(!Action::Summarize.needs_selection());
        assert_eq!(MENU_ITEMS.len(), 12);
        crate::i18n::with_locale(crate::i18n::LOCALE_ZH_CN, || {
            assert_eq!(MENU_ITEMS[0].label(), "智能润色");
        });
        crate::i18n::with_locale(crate::i18n::LOCALE_EN_US, || {
            assert_eq!(MENU_ITEMS[0].label(), "Polish");
        });
    }

    #[test]
    fn last_chars_takes_the_tail() {
        assert_eq!(last_chars("一二三四五", 2), "四五");
        assert_eq!(last_chars("abc", 10), "abc");
    }

    #[test]
    fn prompts_carry_the_selected_text_and_the_instruction() {
        let p = build_prompt(Action::Rewrite, "原文内容", Some("更简洁"));
        let user = p
            .messages
            .iter()
            .find(|m| m.role == jiyue_ai::ChatRole::User)
            .expect("user");
        assert!(user.content.contains("原文内容"));
        assert!(user.content.contains("更简洁"));
        let c = build_prompt(Action::Continue, &"字".repeat(TAIL_CHARS + 50), None);
        assert!(c.preview.total_chars > 0);
    }

    #[test]
    fn diff_runs_point_at_changed_text_only() {
        let segs = diff::word_diff("今天很好", "今天非常好");
        let (text, runs) = diff_runs(&segs);
        // Removed text stays in the run text, followed by the added text.
        assert_eq!(text, "今天很非常好");
        let changed: Vec<&str> = runs.iter().map(|(r, _)| &text[r.clone()]).collect();
        assert_eq!(changed, vec!["很", "非常"]);
        for (r, kind) in &runs {
            assert!(r.end <= text.len());
            assert_ne!(*kind, SegKind::Same);
        }
    }

    #[test]
    fn test_menu_entries_structure_and_icons() {
        let mut action_count = 0;
        let mut sep_count = 0;
        for entry in MENU_ENTRIES {
            match entry {
                MenuEntry::Item(act) => {
                    action_count += 1;
                    assert!(!act.label().is_empty());
                    assert!(!act.icon().is_empty());
                }
                MenuEntry::Sep => {
                    sep_count += 1;
                }
            }
        }
        assert_eq!(action_count, 12);
        assert_eq!(sep_count, 2);
    }

    #[test]
    fn test_all_actions_produce_valid_prompts() {
        let sample_text = "这是一段用于测试改写和分析的样本文本。";
        for act in MENU_ITEMS {
            let prompt = build_prompt(act, sample_text, Some("测试补充指令"));
            assert!(!prompt.messages.is_empty());
            let user = prompt
                .messages
                .iter()
                .find(|m| m.role == jiyue_ai::ChatRole::User)
                .expect("user message required");
            assert!(user.content.contains(sample_text));
        }
    }

    #[test]
    fn menu_labels_have_no_cjk_in_english() {
        fn has_cjk(s: &str) -> bool {
            s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        }
        crate::i18n::with_locale(crate::i18n::LOCALE_EN_US, || {
            for a in MENU_ITEMS {
                let label = a.label();
                assert!(!has_cjk(&label), "{a:?} shows {label:?} in English");
            }
        });
    }

    #[test]
    fn menu_keyboard_step_skips_disabled_actions() {
        // Without a selection, only Summarize (9) and Continue (10) are enabled.
        let start = first_enabled_idx(false);
        assert_eq!(MENU_ITEMS[start], Action::Summarize);
        assert_eq!(
            MENU_ITEMS[step_selection(start, false, 1)],
            Action::Continue
        );
        assert_eq!(
            MENU_ITEMS[step_selection(step_selection(start, false, 1), false, 1)],
            Action::Summarize
        );
        assert_eq!(
            MENU_ITEMS[step_selection(start, false, -1)],
            Action::Continue
        );

        // With a selection, stepping cycles across all 12 items.
        assert_eq!(first_enabled_idx(true), 0);
        assert_eq!(step_selection(0, true, -1), MENU_ITEMS.len() - 1);
        assert_eq!(step_selection(MENU_ITEMS.len() - 1, true, 1), 0);
    }

    #[test]
    fn menu_pos_stays_inside_viewport() {
        let size = (PANEL_WIDTH, PANEL_EST_H);
        let win = (1280.0, 800.0);
        // Bottom-right capsule click flips left and upward inside margins.
        let (px_, py) = compute_menu_pos((1240.0, 740.0, 0.0, 0.0), size, win);
        assert!(px_ >= EDGE_MARGIN && px_ + size.0 <= win.0 - EDGE_MARGIN);
        assert!(py >= EDGE_MARGIN && py + size.1 <= win.1 - EDGE_MARGIN);
        assert!(px_ < 1240.0 && py < 740.0);

        // Selection near bottom flips above the selection rect.
        let (ax, ay) = compute_menu_pos((320.0, 680.0, 120.0, 24.0), size, win);
        assert!(ax >= EDGE_MARGIN && ax + size.0 <= win.0 - EDGE_MARGIN);
        assert!(ay >= EDGE_MARGIN && ay + size.1 <= 680.0);
    }

    #[test]
    fn card_rect_stays_inside_viewport_and_avoids_ai_panel() {
        // Regular wide screen without AI panel.
        let (l1, t1, w1, h1) = compute_card_rect(true, false, (1440.0, 900.0));
        assert_eq!(w1, CARD_WIDTH);
        assert!(l1 >= EDGE_MARGIN && l1 + w1 <= 1440.0 - EDGE_MARGIN);
        assert!(t1 >= 48.0 && (160.0..=340.0).contains(&h1));

        // Narrow window clamps width and keeps card inside margins.
        let (l2, t2, w2, h2) = compute_card_rect(true, false, (720.0, 540.0));
        assert!(l2 >= EDGE_MARGIN && l2 + w2 <= 720.0 - EDGE_MARGIN);
        assert!(t2 + h2 <= 540.0);

        // With AI panel open, card stays clear of the right-hand 386px reserve.
        let (l3, _, w3, _) = compute_card_rect(true, true, (1024.0, 768.0));
        assert!(l3 >= EDGE_MARGIN);
        assert!(l3 + w3 <= 1024.0 - 386.0 - EDGE_MARGIN);
    }
}
