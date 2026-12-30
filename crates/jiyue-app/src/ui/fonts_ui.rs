//! The font and size rows of the 外观 page: a top live preview, single-row sliders with inline
//! numeric entry and per-row reset buttons, and three searchable font family pickers. Changes
//! apply at once; the file is written after a short pause (see `schedule_save`).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, Div, Focusable, FontWeight, IntoElement, MouseButton,
    MouseDownEvent, Pixels, ScrollHandle, SharedString, Subscription, Window, div, prelude::*, px,
};
use jiyue_core::config::appearance::{
    Appearance, CODE_SIZE_FOLLOW, CODE_SIZE_RANGE, EDITOR_SIZE_DEFAULT, EDITOR_SIZE_RANGE,
    LINE_HEIGHT_DEFAULT,
};

use crate::RustdianApp;
use crate::theme::{ActiveTheme, CONTROL_MD, RADIUS_M, RADIUS_S};
use crate::ui::ext::ToastKind;
use crate::ui::fonts::{self, Slot};
use crate::ui::widgets::controls::{
    ButtonKind, ButtonSize, IconBtnSize, button_sized, form_row, icon_button_sized,
    section_title_icon, setting_card, slider, toggle,
};
use crate::ui::widgets::{LineInput, LineInputEvent};

/// Pause after the last change before the file is written.
const SAVE_DELAY: Duration = Duration::from_millis(300);
/// Most families drawn in the picker at once (narrow with the search box).
const PICKER_MAX_ROWS: usize = 200;

/// A numeric field that is being typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumField {
    EditorSize,
    CodeSize,
    LineHeight,
}

/// The open font picker: which font it changes, and its search field.
pub struct Picker {
    pub slot: Slot,
    pub input: gpui::Entity<LineInput>,
    pub scroll: ScrollHandle,
    _sub: Subscription,
}

/// The numeric field being typed into.
pub struct NumberEdit {
    pub field: NumField,
    pub input: gpui::Entity<LineInput>,
    _sub: Subscription,
    _blur_sub: Subscription,
}

/// State of the font rows. Lives in `SettingsState`.
#[derive(Default)]
pub struct FontUi {
    pub picker: Option<Picker>,
    pub number: Option<NumberEdit>,
    /// Cached track bounds for continuous click/drag sliders.
    editor_slider: Rc<Cell<Option<Bounds<Pixels>>>>,
    line_slider: Rc<Cell<Option<Bounds<Pixels>>>>,
    code_slider: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Counts the changes; a pending write runs only when it is still the latest one.
    save_seq: u64,
}

/// The rows of the 字体与字号 block, below the theme and sidebar card of the 外观 page.
pub fn render_section(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> Div {
    let t = app.theme;
    fonts::ensure_installed(|| cx.text_system().all_font_names());
    let cfg = fonts::appearance();
    let snapshot = fonts::current();
    let m = fonts::current_metrics();

    let sizing_modified_count =
        usize::from((cfg.editor_font_size - EDITOR_SIZE_DEFAULT).abs() > 0.005)
            + usize::from((cfg.line_height - LINE_HEIGHT_DEFAULT).abs() > 0.005)
            + usize::from(cfg.code_font_size != CODE_SIZE_FOLLOW);

    let sizing_card = setting_card(&t)
        .child(form_row(
            &t,
            &crate::t!("settings-editor-font-size"),
            &crate::t!("settings-editor-font-size-desc"),
            editor_size_control(app, cx, &cfg),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("settings-line-height"),
            &crate::t!("settings-line-height-desc"),
            line_height_control(app, cx, &cfg),
            false,
        ))
        .child(form_row(
            &t,
            &crate::t!("settings-code-font-size"),
            &crate::t!("settings-code-font-size-desc"),
            code_size_control(app, cx, &cfg),
            true,
        ));

    let ui_row = font_row(
        app,
        cx,
        Slot::Ui,
        &cfg.ui_font,
        &crate::t!("settings-font-default-ui"),
        &snapshot.ui_family,
        false,
    );
    let editor_row = font_row(
        app,
        cx,
        Slot::Editor,
        &cfg.editor_font,
        &crate::t!("settings-font-same-as-ui"),
        &snapshot.editor_family,
        false,
    );
    let code_row = font_row(
        app,
        cx,
        Slot::Code,
        &cfg.code_font,
        &crate::t!("settings-font-default-code"),
        &snapshot.code_family,
        true,
    );

    let family_card = setting_card(&t)
        .child(ui_row)
        .child(editor_row)
        .child(code_row);

    let mut sizing_header =
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(section_title_icon(
                &t,
                Some("sliders"),
                &crate::t!("settings-font-section-sizing"),
            ));
    if sizing_modified_count >= 2 {
        sizing_header = sizing_header.child(div().pt(px(8.0)).child(button_sized(
            &t,
            &crate::t!("settings-font-reset"),
            ButtonKind::Ghost,
            ButtonSize::Xs,
            Some("refresh"),
            cx.listener(|this, _, _, cx| {
                edit(this, cx, |a| {
                    a.editor_font_size = EDITOR_SIZE_DEFAULT;
                    a.code_font_size = CODE_SIZE_FOLLOW;
                    a.line_height = LINE_HEIGHT_DEFAULT;
                });
                this.settings.fonts.number = None;
                cx.notify();
            }),
        )));
    }

    div()
        .flex()
        .flex_col()
        .mt(px(4.0))
        .child(sizing_header)
        .child(preview(
            &t,
            &snapshot.editor_family,
            &snapshot.code_family,
            &cfg,
            &m,
        ))
        .child(sizing_card)
        .child(section_title_icon(
            &t,
            Some("text-size"),
            &crate::t!("settings-font-section-family"),
        ))
        .child(family_card)
        .children(missing_lines(&t, &snapshot.missing))
        .children(missing_lines(&t, &snapshot.clamp_warnings))
}

fn row_reset_btn(
    t: &ActiveTheme,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    icon_button_sized(t, "refresh", IconBtnSize::Small, on_click)
}

// ---------------------------------------------------------------------------
// Font families
// ---------------------------------------------------------------------------

/// One font row: the title, the trigger that opens the picker, and the inline picker when open.
fn font_row(
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
    slot: Slot,
    value: &str,
    default_label: &str,
    resolved: &str,
    last: bool,
) -> Div {
    let t = app.theme;
    let open = app.settings.fonts.picker.as_ref().map(|p| p.slot) == Some(slot);
    let (title, desc) = match slot {
        Slot::Ui => (
            crate::t!("settings-ui-font"),
            crate::t!("settings-ui-font-desc"),
        ),
        Slot::Editor => (
            crate::t!("settings-editor-font"),
            crate::t!("settings-editor-font-desc"),
        ),
        Slot::Code => (
            crate::t!("settings-code-font"),
            crate::t!("settings-code-font-desc"),
        ),
    };
    let shown = if value.is_empty() {
        crate::t!("settings-font-default", label = default_label)
    } else {
        value.to_string()
    };
    let mut trigger = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .w(px(228.0))
        .h(px(CONTROL_MD))
        .px(px(10.0))
        .rounded(px(RADIUS_M))
        .border_1()
        .border_color(if open { t.ac } else { t.border_default })
        .bg(t.surface)
        .hover(|s| s.bg(t.hover))
        .cursor_pointer()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .truncate()
                .font_family(SharedString::from(resolved.to_string()))
                .text_size(px(13.0))
                .text_color(t.tx)
                .child(SharedString::from(shown)),
        )
        .child(crate::ui::icons::icon(
            "chevron-down",
            14.0,
            if open { t.ac } else { t.tx3 },
        ));
    if !open {
        trigger = trigger.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                toggle_picker(this, slot, window, cx);
                cx.notify();
            }),
        );
    }
    let mut wrap = div().relative().flex_none().w(px(228.0)).child(trigger);
    if open && let Some(panel) = picker_panel(app, cx, slot, value) {
        wrap = wrap.child(gpui::deferred(panel).with_priority(10));
    }
    let mut right = div().flex().flex_none().items_center().gap(px(6.0));
    if !value.is_empty() {
        right = right.child(row_reset_btn(
            &t,
            cx.listener(move |this, _, _, cx| {
                edit(this, cx, |a| match slot {
                    Slot::Ui => a.ui_font.clear(),
                    Slot::Editor => a.editor_font.clear(),
                    Slot::Code => a.code_font.clear(),
                });
                this.settings.fonts.picker = None;
                cx.notify();
            }),
        ));
    }
    right = right.child(wrap);
    form_row(&t, &title, &desc, right, last)
}

/// The searchable list under a font row: the default entry first, then the matches.
fn picker_panel(
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
    slot: Slot,
    value: &str,
) -> Option<AnyElement> {
    let t = app.theme;
    let picker = app.settings.fonts.picker.as_ref()?;
    let query = picker.input.read(cx).text();
    let list = fonts::installed();
    let matches = fonts::filter_fonts(&list, &query);

    let mut rows = div()
        .id("font_picker_list")
        .flex()
        .flex_col()
        .gap(px(1.0))
        .max_h(px(240.0))
        .overflow_y_scroll()
        .track_scroll(&picker.scroll)
        .on_scroll(|_, _, cx| {
            cx.stop_propagation();
        });
    rows = rows.child(picker_row(
        &t,
        cx,
        slot,
        String::new(),
        crate::t!("settings-font-system-default"),
        value.is_empty(),
        None,
    ));
    for name in matches.iter().take(PICKER_MAX_ROWS) {
        rows = rows.child(picker_row(
            &t,
            cx,
            slot,
            name.clone(),
            name.clone(),
            value.eq_ignore_ascii_case(name),
            Some(name.clone()),
        ));
    }
    let footer = if list.is_empty() {
        crate::t!("settings-font-searching")
    } else if matches.is_empty() {
        crate::t!("settings-font-no-matches")
    } else if matches.len() > PICKER_MAX_ROWS {
        crate::t!(
            "settings-font-more",
            count = matches.len() - PICKER_MAX_ROWS
        )
    } else {
        crate::t!("settings-font-count", count = matches.len())
    };

    let search = div()
        .flex()
        .items_center()
        .px(px(6.0))
        .py(px(6.0))
        .border_b_1()
        .border_color(t.line_soft)
        .child(picker.input.clone());

    Some(
        div()
            .absolute()
            .top(px(CONTROL_MD + 4.0))
            .right_0()
            .w(px(280.0))
            .rounded(px(crate::theme::RADIUS_L))
            .border_1()
            .border_color(t.border_default)
            .bg(t.elevated)
            .shadow(t.shadow_popover())
            .occlude()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.settings.fonts.picker = None;
                cx.notify();
            }))
            .child(search)
            .child(rows)
            .child(
                div()
                    .px(px(12.0))
                    .py(px(6.0))
                    .border_t_1()
                    .border_color(t.line_soft)
                    .text_size(px(11.5))
                    .text_color(t.tx3)
                    .child(SharedString::from(footer)),
            )
            .into_any_element(),
    )
}

/// One picker row. `family` is the name the row is drawn in (`None`: the interface font).
fn picker_row(
    t: &ActiveTheme,
    cx: &mut Context<RustdianApp>,
    slot: Slot,
    value: String,
    label: String,
    selected: bool,
    family: Option<String>,
) -> Div {
    let mut name = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px(14.0))
        .text_color(t.tx)
        .child(SharedString::from(label.clone()));
    if let Some(f) = &family {
        name = name.font_family(SharedString::from(f.clone()));
    }
    let mut right = div().flex().flex_none().items_center().gap(px(6.0));
    if let Some(f) = &family {
        if fonts::is_cjk_font(f) {
            right = right.child(tag(t, &crate::t!("settings-font-tag-cjk")));
        }
        if fonts::is_mono_font(f) {
            right = right.child(tag(t, &crate::t!("settings-font-tag-mono")));
        }
    }
    if selected {
        right = right.child(crate::ui::icons::icon("check", 13.0, t.ac));
    }
    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .h(px(32.0))
        .mx(px(6.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .child(name)
        .child(right);
    if selected {
        row = row.bg(t.active);
    } else {
        row = row.hover(|s| s.bg(t.hover));
    }
    row.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, _, _, cx| {
            let name = value.clone();
            edit(this, cx, |a| match slot {
                Slot::Ui => a.ui_font = name,
                Slot::Editor => a.editor_font = name,
                Slot::Code => a.code_font = name,
            });
            this.settings.fonts.picker = None;
            cx.notify();
        }),
    )
}

fn tag(t: &ActiveTheme, text: &str) -> Div {
    div()
        .px(px(4.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(t.line)
        .text_size(px(10.5))
        .text_color(t.tx3)
        .child(SharedString::from(text.to_string()))
}

/// Opens the picker for `slot` (or closes it when it is already open).
fn toggle_picker(
    app: &mut RustdianApp,
    slot: Slot,
    window: &mut Window,
    cx: &mut Context<RustdianApp>,
) {
    if app.settings.fonts.picker.as_ref().map(|p| p.slot) == Some(slot) {
        app.settings.fonts.picker = None;
        return;
    }
    app.settings.fonts.number = None;
    if fonts::installed().is_empty() {
        // The list is read when the editor first paints; the settings page asks for it too.
        fonts::ensure_installed(|| cx.text_system().all_font_names());
    }
    let input = cx.new(|cx| LineInput::new(cx, crate::t!("settings-font-search-placeholder")));
    let theme = app.theme;
    input.update(cx, |i, cx| i.set_theme(theme, cx));
    let sub = cx.subscribe(
        &input,
        |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| {
            match ev {
                LineInputEvent::Changed(_) => {
                    if let Some(picker) = this.settings.fonts.picker.as_ref() {
                        picker.scroll.scroll_to_item(0);
                    }
                }
                LineInputEvent::Cancel => this.settings.fonts.picker = None,
                LineInputEvent::Submit(query) => {
                    let first = this
                        .settings
                        .fonts
                        .picker
                        .as_ref()
                        .map(|p| p.slot)
                        .and_then(|slot| {
                            fonts::filter_fonts(&fonts::installed(), query)
                                .into_iter()
                                .next()
                                .map(|name| (slot, name))
                        });
                    if let Some((slot, name)) = first {
                        edit(this, cx, |a| match slot {
                            Slot::Ui => a.ui_font = name,
                            Slot::Editor => a.editor_font = name,
                            Slot::Code => a.code_font = name,
                        });
                        this.settings.fonts.picker = None;
                    }
                }
            }
            cx.notify();
        },
    );
    input.update(cx, |i, cx| i.focus(window, cx));
    let scroll = ScrollHandle::default();
    app.settings.fonts.picker = Some(Picker {
        slot,
        input,
        scroll,
        _sub: sub,
    });
}

// ---------------------------------------------------------------------------
// Sizes
// ---------------------------------------------------------------------------

fn fmt_num(v: f32) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

fn fmt_line_height(v: f32) -> String {
    let rounded = (v * 100.0).round() / 100.0;
    if (rounded * 10.0 - (rounded * 10.0).round()).abs() < 1e-3 {
        format!("{rounded:.1}")
    } else {
        format!("{rounded:.2}")
    }
}

fn line_text(cfg: &Appearance) -> String {
    fmt_line_height(cfg.line_height)
}

fn range_fraction(value: f32, bounds: (f32, f32)) -> f32 {
    let span = (bounds.1 - bounds.0).max(1e-4);
    ((value - bounds.0) / span).clamp(0.0, 1.0)
}

fn editor_size_control(app: &RustdianApp, cx: &mut Context<RustdianApp>, cfg: &Appearance) -> Div {
    let t = app.theme;
    let bounds = fonts::STEP_EDITOR;
    let modified = (cfg.editor_font_size - EDITOR_SIZE_DEFAULT).abs() > 0.005;

    let mut row = div().flex().flex_none().items_center().gap(px(8.0));
    if modified {
        row = row.child(row_reset_btn(
            &t,
            cx.listener(|this, _, _, cx| {
                this.settings.fonts.number = None;
                edit(this, cx, |a| a.editor_font_size = EDITOR_SIZE_DEFAULT);
                cx.notify();
            }),
        ));
    }

    let track = slider(
        "editor_size_slider",
        &t,
        152.0,
        range_fraction(cfg.editor_font_size, bounds),
        Some(range_fraction(EDITOR_SIZE_DEFAULT, bounds)),
        app.settings.fonts.editor_slider.clone(),
        cx.listener(move |this, frac: &f32, _, cx| {
            this.settings.fonts.number = None;
            let next = (bounds.0 + *frac * (bounds.1 - bounds.0))
                .round()
                .clamp(bounds.0, bounds.1);
            edit(this, cx, |a| a.editor_font_size = next);
            cx.notify();
        }),
        cx.listener(move |this, dir: &i32, _, cx| {
            this.settings.fonts.number = None;
            edit(this, cx, |a| {
                a.editor_font_size = fonts::step_float(a.editor_font_size, *dir as f32, bounds);
            });
            cx.notify();
        }),
    );

    row.child(track).child(editable_value(
        app,
        cx,
        NumField::EditorSize,
        format!("{} px", fmt_num(cfg.editor_font_size)),
    ))
}

fn line_height_control(app: &RustdianApp, cx: &mut Context<RustdianApp>, cfg: &Appearance) -> Div {
    let t = app.theme;
    let bounds = fonts::STEP_LINE;
    let step = fonts::LINE_HEIGHT_STEP;
    let modified = (cfg.line_height - LINE_HEIGHT_DEFAULT).abs() > 0.005;

    let mut row = div().flex().flex_none().items_center().gap(px(8.0));
    if modified {
        row = row.child(row_reset_btn(
            &t,
            cx.listener(|this, _, _, cx| {
                this.settings.fonts.number = None;
                edit(this, cx, |a| a.line_height = LINE_HEIGHT_DEFAULT);
                cx.notify();
            }),
        ));
    }

    let track = slider(
        "line_height_slider",
        &t,
        152.0,
        range_fraction(cfg.line_height, bounds),
        Some(range_fraction(LINE_HEIGHT_DEFAULT, bounds)),
        app.settings.fonts.line_slider.clone(),
        cx.listener(move |this, frac: &f32, _, cx| {
            this.settings.fonts.number = None;
            let raw = bounds.0 + *frac * (bounds.1 - bounds.0);
            let snapped = ((raw / step).round() * step * 100.0).round() / 100.0;
            edit(this, cx, |a| {
                a.line_height = snapped.clamp(bounds.0, bounds.1)
            });
            cx.notify();
        }),
        cx.listener(move |this, dir: &i32, _, cx| {
            this.settings.fonts.number = None;
            edit(this, cx, |a| {
                a.line_height = fonts::step_grid(a.line_height, step, *dir, bounds);
            });
            cx.notify();
        }),
    );

    row.child(track).child(editable_value(
        app,
        cx,
        NumField::LineHeight,
        line_text(cfg),
    ))
}

fn code_size_control(app: &RustdianApp, cx: &mut Context<RustdianApp>, cfg: &Appearance) -> Div {
    let t = app.theme;
    let bounds = fonts::STEP_CODE;
    let following = cfg.code_font_size == CODE_SIZE_FOLLOW;

    let switch = toggle(
        &t,
        following,
        cx.listener(move |this, _, _, cx| {
            this.settings.fonts.number = None;
            let resolved = fonts::current().code_size;
            edit(this, cx, |a| {
                if a.code_font_size == CODE_SIZE_FOLLOW {
                    a.code_font_size = resolved.round().clamp(bounds.0, bounds.1);
                } else {
                    a.code_font_size = CODE_SIZE_FOLLOW;
                }
            });
            cx.notify();
        }),
    );

    if following {
        let display_size = fonts::current().code_size;
        return div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(26.0))
                    .px(px(9.0))
                    .rounded(px(RADIUS_S))
                    .border_1()
                    .border_color(t.border_subtle)
                    .bg(t.input_bg)
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.tx2)
                    .whitespace_nowrap()
                    .child(SharedString::from(crate::t!(
                        "settings-font-code-auto",
                        size = fmt_num(display_size)
                    ))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.tx2)
                            .whitespace_nowrap()
                            .child(SharedString::from(crate::t!("settings-font-code-follow"))),
                    )
                    .child(switch),
            );
    }

    let track = slider(
        "code_size_slider",
        &t,
        112.0,
        range_fraction(cfg.code_font_size, bounds),
        None,
        app.settings.fonts.code_slider.clone(),
        cx.listener(move |this, frac: &f32, _, cx| {
            this.settings.fonts.number = None;
            let next = (bounds.0 + *frac * (bounds.1 - bounds.0))
                .round()
                .clamp(bounds.0, bounds.1);
            edit(this, cx, |a| a.code_font_size = next);
            cx.notify();
        }),
        cx.listener(move |this, dir: &i32, _, cx| {
            this.settings.fonts.number = None;
            edit(this, cx, |a| {
                a.code_font_size = fonts::step_float(a.code_font_size, *dir as f32, bounds);
            });
            cx.notify();
        }),
    );

    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.0))
        .child(row_reset_btn(
            &t,
            cx.listener(|this, _, _, cx| {
                this.settings.fonts.number = None;
                edit(this, cx, |a| a.code_font_size = CODE_SIZE_FOLLOW);
                cx.notify();
            }),
        ))
        .child(track)
        .child(editable_value(
            app,
            cx,
            NumField::CodeSize,
            format!("{} px", fmt_num(cfg.code_font_size)),
        ))
        .child(switch)
}

/// Clickable numeric readout that switches inline into a compact text input.
fn editable_value(
    app: &RustdianApp,
    cx: &mut Context<RustdianApp>,
    field: NumField,
    label: String,
) -> AnyElement {
    let t = app.theme;
    let editing = app
        .settings
        .fonts
        .number
        .as_ref()
        .filter(|n| n.field == field);
    match editing {
        Some(n) => div()
            .flex()
            .flex_none()
            .items_center()
            .w(px(64.0))
            .h(px(26.0))
            .px(px(4.0))
            .rounded(px(RADIUS_S))
            .border_1()
            .border_color(t.ac)
            .bg(t.surface)
            .child(n.input.clone())
            .into_any_element(),
        None => div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .min_w(px(54.0))
            .h(px(26.0))
            .px(px(6.0))
            .rounded(px(RADIUS_S))
            .cursor_pointer()
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.tx)
            .hover(|s| s.bg(t.hover))
            .whitespace_nowrap()
            .child(SharedString::from(label))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    open_number(this, field, window, cx);
                    cx.notify();
                }),
            )
            .into_any_element(),
    }
}

/// Starts typing into a numeric field.
fn open_number(
    app: &mut RustdianApp,
    field: NumField,
    window: &mut Window,
    cx: &mut Context<RustdianApp>,
) {
    let cfg = fonts::appearance();
    let text = match field {
        NumField::EditorSize => fmt_num(cfg.editor_font_size),
        NumField::CodeSize => {
            if cfg.code_font_size == CODE_SIZE_FOLLOW {
                fmt_num(fonts::current().code_size)
            } else {
                fmt_num(cfg.code_font_size)
            }
        }
        NumField::LineHeight => fmt_line_height(cfg.line_height),
    };
    app.settings.fonts.picker = None;
    let input = cx.new(|cx| LineInput::new(cx, "数值"));
    let theme = app.theme;
    input.update(cx, |i, cx| {
        i.set_theme(theme, cx);
        i.set_borderless(true, cx);
        i.set_text(&text, cx);
        i.select_all(cx);
    });
    let sub = cx.subscribe(
        &input,
        move |this: &mut RustdianApp, _, ev: &LineInputEvent, cx| {
            match ev {
                LineInputEvent::Changed(_) => {}
                LineInputEvent::Cancel => this.settings.fonts.number = None,
                LineInputEvent::Submit(text) => {
                    if let Some(v) = fonts::parse_number(text) {
                        apply_number(this, field, v, cx);
                    }
                    this.settings.fonts.number = None;
                }
            }
            cx.notify();
        },
    );
    let fh = input.read(cx).focus_handle(cx);
    let blur_sub = cx.on_focus_out(&fh, window, move |this: &mut RustdianApp, _, _, cx| {
        let text = this
            .settings
            .fonts
            .number
            .as_ref()
            .filter(|n| n.field == field)
            .map(|n| n.input.read(cx).text());
        if let Some(text) = text {
            if let Some(v) = fonts::parse_number(&text) {
                apply_number(this, field, v, cx);
            }
            this.settings.fonts.number = None;
            cx.notify();
        }
    });
    input.update(cx, |i, cx| i.focus(window, cx));
    app.settings.fonts.number = Some(NumberEdit {
        field,
        input,
        _sub: sub,
        _blur_sub: blur_sub,
    });
}

/// Applies a typed number. Out-of-range values are clamped by the rules (the file keeps the
/// clamped value, see `Appearance::clamped`).
fn apply_number(app: &mut RustdianApp, field: NumField, v: f32, cx: &mut Context<RustdianApp>) {
    edit(app, cx, |a| match field {
        NumField::EditorSize => {
            a.editor_font_size = v.clamp(EDITOR_SIZE_RANGE.0, EDITOR_SIZE_RANGE.1)
        }
        NumField::CodeSize => {
            a.code_font_size = v.clamp(CODE_SIZE_RANGE.0, CODE_SIZE_RANGE.1);
        }
        NumField::LineHeight => a.line_height = v,
    });
}

// ---------------------------------------------------------------------------
// Preview and warnings
// ---------------------------------------------------------------------------

fn missing_lines(t: &ActiveTheme, messages: &[String]) -> Vec<Div> {
    messages
        .iter()
        .map(|m| {
            div()
                .pt(px(4.0))
                .text_size(px(12.0))
                .text_color(t.danger)
                .child(SharedString::from(m.clone()))
        })
        .collect()
}

/// A short sample in the chosen body and code faces and sizes.
fn preview(t: &ActiveTheme, body: &str, code: &str, cfg: &Appearance, m: &fonts::Metrics) -> Div {
    let h2 = m.heading[1];
    let meta = crate::t!(
        "settings-font-preview-meta",
        body = fmt_num(m.font),
        lh = fmt_line_height(cfg.line_height),
        line = fmt_num(m.line),
        code = fmt_num(m.code)
    );
    setting_card(t)
        .mb(px(10.0))
        .py(px(12.0))
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.tx3)
                        .child(SharedString::from(crate::t!("settings-font-preview-title"))),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.tx3)
                        .child(SharedString::from(meta)),
                ),
        )
        .child(
            div()
                .font_family(SharedString::from(body.to_string()))
                .text_size(px(h2))
                .line_height(px(m.heading_lh[1]))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.tx)
                .child(SharedString::from(crate::t!(
                    "settings-font-preview-heading"
                ))),
        )
        .child(
            div()
                .font_family(SharedString::from(body.to_string()))
                .text_size(px(m.font))
                .line_height(px(m.line))
                .text_color(t.tx)
                .child(SharedString::from(crate::t!("settings-font-preview-body"))),
        )
        .child(
            div()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(RADIUS_M))
                .border_1()
                .border_color(t.border_subtle)
                .bg(t.input_bg)
                .font_family(SharedString::from(code.to_string()))
                .text_size(px(m.code))
                .line_height(px(m.code_row))
                .text_color(t.tx2)
                .child("fn main() { println!(\"你好，世界 · Jiyue\"); }"),
        )
}

// ---------------------------------------------------------------------------
// Changes and saving
// ---------------------------------------------------------------------------

/// Applies one change: the new settings take effect at once, and the file is written after a
/// short pause (so a stepper held down writes once).
pub fn edit(
    app: &mut RustdianApp,
    cx: &mut Context<RustdianApp>,
    change: impl FnOnce(&mut Appearance),
) {
    let mut value = fonts::appearance();
    change(&mut value);
    let (clean, _) = value.clamped();
    fonts::set_appearance(clean);
    schedule_save(app, cx);
}

pub fn schedule_save_public(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    schedule_save(app, cx);
}

/// Zooms the editor body font size synchronously (for `run_command` keybindings without `Context`).
/// Sets `app.pending_font_save = true` so the next render schedules debounced disk persistence.
pub fn zoom_editor_size_sync(app: &mut RustdianApp, delta: Option<f32>) {
    let mut value = fonts::appearance();
    let next = match delta {
        Some(d) => fonts::step_float(value.editor_font_size, d, fonts::STEP_EDITOR),
        None => EDITOR_SIZE_DEFAULT,
    };
    if (next - value.editor_font_size).abs() < 0.005 && delta.is_some() {
        return;
    }
    value.editor_font_size = next;
    let (clean, _) = value.clamped();
    let applied = clean.editor_font_size;
    fonts::set_appearance(clean);
    app.pending_font_save = true;
    app.toast(
        ToastKind::Info,
        crate::t!("toast-editor-font-size", size = fmt_num(applied)),
    );
}

/// Zooms the editor body font size and immediately schedules debounced saving.
pub fn zoom_editor_size(app: &mut RustdianApp, delta: Option<f32>, cx: &mut Context<RustdianApp>) {
    zoom_editor_size_sync(app, delta);
    if app.pending_font_save {
        app.pending_font_save = false;
        schedule_save(app, cx);
    }
}

fn schedule_save(app: &mut RustdianApp, cx: &mut Context<RustdianApp>) {
    app.settings.fonts.save_seq += 1;
    let seq = app.settings.fonts.save_seq;
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        let _ = this.update(cx, |app, cx| {
            if app.settings.fonts.save_seq == seq {
                save_now(app);
                cx.notify();
            }
        });
    })
    .detach();
}

fn save_now(app: &mut RustdianApp) {
    let value = fonts::appearance();
    if let Err(message) = app.configs.write_appearance(&value) {
        app.toast(ToastKind::Error, message);
    }
}

/// Keyboard for the font rows: Escape closes an open picker or number field first. Returns true
/// when the key was used.
pub fn handle_escape(app: &mut RustdianApp) -> bool {
    if app.settings.fonts.picker.is_some() {
        app.settings.fonts.picker = None;
        return true;
    }
    if app.settings.fonts.number.is_some() {
        app.settings.fonts.number = None;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_without_trailing_zeros() {
        assert_eq!(fmt_num(15.0), "15");
        assert_eq!(fmt_num(17.5), "17.5");
    }

    #[test]
    fn line_height_shows_clean_decimals() {
        let cfg = Appearance::default();
        assert_eq!(line_text(&cfg), "1.6");
        let quarter = Appearance {
            line_height: 1.75,
            ..Appearance::default()
        };
        assert_eq!(line_text(&quarter), "1.75");
    }
}
