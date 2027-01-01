//! Stateless UI controls (Single Source of Truth for app chrome).
//!
//! Every function takes `&ActiveTheme`, the caller's values, and click handlers (`cx.listener(...)`)
//! and returns a GPUI element. Nothing here keeps state, and every colour comes from `ActiveTheme`.
//!
//! Canonical SSOT primitives:
//! - Actions & toggles: `button`, `button_sized`, `icon_button`, `icon_button_sized`,
//!   `icon_toggle_button`, `toggle`, `toggle_view`, `checkbox`, `checkbox_toggle`
//! - Choices & rails: `segmented`, `segmented_full`, `option_rail`, `rail_option`,
//!   `choice_chip`, `choice_chip_icon`, `action_chip`, `removable_tag_chip`, `select`, `select_placed`
//! - Inputs & lists: `search_bar` (with borderless `LineInput`), `selectable_row`, `stepper`, `slider`
//! - Layout & status: `setting_card`, `section_title`, `section_title_icon`, `form_row`,
//!   `form_row_with_extra`, `form_block`, `status_banner`, `callout_banner`, `icon_badge_box`,
//!   `badge`, `kbd`, `progress_bar`, `spinner`, `empty_state`
//!
//! Handler types: single events take `impl Fn(&MouseDownEvent, &mut Window, &mut App)`. Handlers
//! that carry an index (segment, select option) take `Rc<dyn Fn(&usize, &mut Window, &mut App)>`,
//! which `cx.listener` builds from a closure over `usize`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, Div, ElementId, FontWeight, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, ScrollEvent, SharedString, Stateful,
    Transformation, Window, canvas, div, percentage, prelude::*, px, relative, svg,
};

use crate::theme::{
    ActiveTheme, CONTROL_LG, CONTROL_MD, CONTROL_SM, CONTROL_XS, FONT_BASE, FONT_MD, FONT_SM,
    FONT_XS, ICON_GAP_TIGHT, ICON_SIZE, ICON_SM, ICON_XS, RADIUS_L, RADIUS_M, RADIUS_PILL,
    RADIUS_S,
};
use crate::ui::icons::icon;

/// Click handler for one mouse event.
pub type Click = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;
/// Handler that receives the index of the item it belongs to.
pub type PickIndex = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonSize {
    Large,
    #[default]
    Medium,
    Small,
    Xs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum IconBtnSize {
    #[default]
    Medium,
    Small,
    Xs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeKind {
    Neutral,
    Accent,
    Ok,
    Warn,
    Danger,
}

/// Push button with configurable size, styling, and optional leading icon.
pub fn button_sized(
    t: &ActiveTheme,
    label: &str,
    kind: ButtonKind,
    size: ButtonSize,
    icon_name: Option<&str>,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    button_inner(t, None, label, kind, size, false, icon_name, Some(on_click))
}

/// Push button with built-in spinning loading state that disables duplicate clicks while `loading` is true.
#[allow(clippy::too_many_arguments)]
pub fn button_loading(
    t: &ActiveTheme,
    id: impl Into<ElementId>,
    label: &str,
    kind: ButtonKind,
    size: ButtonSize,
    loading: bool,
    icon_name: Option<&str>,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    button_inner(
        t,
        Some(id.into()),
        label,
        kind,
        size,
        loading,
        icon_name,
        (!loading).then_some(on_click),
    )
}

#[allow(clippy::too_many_arguments)]
fn button_inner(
    t: &ActiveTheme,
    spin_id: Option<ElementId>,
    label: &str,
    kind: ButtonKind,
    size: ButtonSize,
    loading: bool,
    icon_name: Option<&str>,
    on_click: Option<impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static>,
) -> Div {
    let (fg, border, hover) = match kind {
        ButtonKind::Primary => (t.ac_on, t.ac, t.ac_hover),
        ButtonKind::Secondary => (t.tx, t.border_default, t.hover),
        ButtonKind::Ghost => (t.tx2, gpui::transparent_black().into(), t.hover),
        ButtonKind::Danger => (t.ac_on, t.danger, t.danger),
    };

    let (height, padding_x, font_sz, radius, icon_sz) = match size {
        ButtonSize::Large => (CONTROL_LG, 16.0, FONT_MD, RADIUS_M, ICON_SIZE),
        ButtonSize::Medium => (CONTROL_MD, 12.0, FONT_BASE, RADIUS_M, ICON_SIZE),
        ButtonSize::Small => (CONTROL_SM, 8.0, FONT_SM, RADIUS_S, ICON_SM),
        ButtonSize::Xs => (CONTROL_XS, 6.0, FONT_XS, RADIUS_S, ICON_XS),
    };

    let mut el = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(ICON_GAP_TIGHT))
        .h(px(height))
        .px(px(padding_x))
        .rounded(px(radius))
        .border_1()
        .border_color(border)
        .font_family(crate::ui::fonts::ui_name())
        .text_size(px(font_sz))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_nowrap();

    if loading {
        let sid = spin_id.unwrap_or_else(|| ElementId::Name("btn-loading-spin".into()));
        el = el.opacity(0.82).child(spinner_colored(sid, icon_sz, fg));
    } else {
        el = el.cursor_pointer();
        if let Some(name) = icon_name {
            el = el.child(icon(name, icon_sz, fg));
        }
    }
    el = el.child(SharedString::from(label.to_string()));
    let border_hover = t.border_hover;
    let ac_hover = t.ac_hover;
    let tx = t.tx;
    el = match kind {
        ButtonKind::Primary => el
            .bg(t.ac)
            .when(!loading, |d| d.hover(move |s| s.bg(ac_hover))),
        ButtonKind::Secondary => el.bg(t.elevated).when(!loading, |d| {
            d.hover(move |s| s.bg(hover).border_color(border_hover))
        }),
        ButtonKind::Ghost => el
            .bg(gpui::transparent_black())
            .when(!loading, |d| d.hover(move |s| s.bg(hover).text_color(tx))),
        ButtonKind::Danger => el
            .bg(t.danger)
            .when(!loading, |d| d.hover(|s| s.opacity(0.90))),
    };
    if let Some(handler) = on_click {
        el = el.on_mouse_down(MouseButton::Left, handler);
    }
    el
}

/// Push button, 30px high. `icon` is an embedded icon name drawn before the label.
pub fn button(
    t: &ActiveTheme,
    label: &str,
    kind: ButtonKind,
    icon_name: Option<&str>,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    button_sized(t, label, kind, ButtonSize::Medium, icon_name, on_click)
}

/// Square icon-only button with configurable size and hover background.
pub fn icon_button_sized(
    t: &ActiveTheme,
    icon_name: &str,
    size: IconBtnSize,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let (box_sz, icon_sz, radius) = match size {
        IconBtnSize::Medium => (28.0, ICON_SIZE, RADIUS_M),
        IconBtnSize::Small => (24.0, 14.0, RADIUS_S),
        IconBtnSize::Xs => (20.0, 12.0, RADIUS_S),
    };

    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(box_sz))
        .rounded(px(radius))
        .cursor_pointer()
        .hover(|s| s.bg(t.hover))
        .child(icon(icon_name, icon_sz, t.tx2))
        .on_mouse_down(MouseButton::Left, on_click)
}

/// Square icon-only button (28px) with a hover background.
pub fn icon_button(
    t: &ActiveTheme,
    icon_name: &str,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    icon_button_sized(t, icon_name, IconBtnSize::Medium, on_click)
}

/// Square icon-only button with active/selected state support.
pub fn icon_toggle_button(
    t: &ActiveTheme,
    icon_name: &str,
    selected: bool,
    size: IconBtnSize,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let (box_sz, icon_sz, radius) = match size {
        IconBtnSize::Medium => (28.0, ICON_SIZE, RADIUS_M),
        IconBtnSize::Small => (24.0, 14.0, RADIUS_S),
        IconBtnSize::Xs => (20.0, 12.0, RADIUS_S),
    };

    let el = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(box_sz))
        .rounded(px(radius))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, on_click);

    if selected {
        el.bg(t.ac_soft)
            .border_1()
            .border_color(t.ac_line)
            .child(icon(icon_name, icon_sz, t.ac))
    } else {
        el.hover(|s| s.bg(t.hover))
            .child(icon(icon_name, icon_sz, t.tx2))
    }
}

/// Capsule choice chip for filters, tags, and radio toggles.
pub fn choice_chip(
    t: &ActiveTheme,
    label: &str,
    selected: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    choice_chip_inner(t, None, label, selected, on_click)
}

/// Capsule choice chip with a leading icon.
pub fn choice_chip_icon(
    t: &ActiveTheme,
    icon_name: &'static str,
    label: &str,
    selected: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    choice_chip_inner(t, Some(icon_name), label, selected, on_click)
}

fn choice_chip_inner(
    t: &ActiveTheme,
    icon_name: Option<&'static str>,
    label: &str,
    selected: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let icon_color = if selected { t.ac } else { t.tx3 };
    let mut el = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .h(px(26.0))
        .px(px(10.5))
        .rounded(px(RADIUS_PILL))
        .border_1()
        .text_size(px(12.0))
        .cursor_pointer()
        .font_family(crate::ui::fonts::ui_name())
        .whitespace_nowrap()
        .on_mouse_down(MouseButton::Left, on_click);
    if let Some(name) = icon_name {
        el = el.child(icon(name, 13.0, icon_color));
    }
    el = el.child(SharedString::from(label.to_string()));

    if selected {
        el.bg(t.ac_soft)
            .border_color(t.ac_line)
            .text_color(t.ac)
            .font_weight(FontWeight::MEDIUM)
    } else {
        let hover = t.hover;
        let border_default = t.border_default;
        let tx = t.tx;
        el.bg(t.surface)
            .border_color(t.border_subtle)
            .text_color(t.tx2)
            .hover(move |s| s.bg(hover).border_color(border_default).text_color(tx))
    }
}

/// Recessed option rail container (`bg(t.input_bg)`) for grouping mutually-exclusive preset pills
/// cleanly without visual border clutter. Use with [`rail_option`].
pub fn option_rail(t: &ActiveTheme) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(3.0))
        .p(px(3.0))
        .rounded(px(RADIUS_M))
        .bg(t.input_bg)
        .border_1()
        .border_color(t.border_subtle)
        .font_family(crate::ui::fonts::ui_name())
}

/// Single option item inside an [`option_rail`]: elevated crisp tile when selected, borderless
/// ghost item when unselected.
pub fn rail_option(
    t: &ActiveTheme,
    icon_name: Option<&'static str>,
    label: &str,
    selected: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let icon_color = if selected { t.ac } else { t.tx3 };
    let mut el = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.0))
        .h(px(26.0))
        .px(px(10.0))
        .rounded(px(RADIUS_S))
        .text_size(px(12.0))
        .cursor_pointer()
        .whitespace_nowrap()
        .on_mouse_down(MouseButton::Left, on_click);
    if let Some(name) = icon_name {
        el = el.child(icon(name, 13.0, icon_color));
    }
    el = el.child(SharedString::from(label.to_string()));
    if selected {
        el.bg(t.control_bg)
            .text_color(t.tx)
            .font_weight(FontWeight::MEDIUM)
            .shadow(t.shadow_control())
    } else {
        let hover = t.hover;
        let tx = t.tx;
        el.text_color(t.tx2)
            .hover(move |s| s.bg(hover).text_color(tx))
    }
}

/// Compact rectangular action/syntax chip used in AI quick actions and search syntax helpers.
pub fn action_chip(
    t: &ActiveTheme,
    icon_name: Option<&str>,
    label: &str,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let border_hover = t.border_hover;
    let hover = t.hover;
    let tx = t.tx;
    let mut el = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .h(px(24.0))
        .px(px(8.0))
        .rounded(px(RADIUS_S))
        .border_1()
        .border_color(t.border_default)
        .bg(t.elevated)
        .font_family(crate::ui::fonts::ui_name())
        .text_size(px(11.5))
        .text_color(t.tx2)
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(move |s| s.bg(hover).border_color(border_hover).text_color(tx));
    if let Some(name) = icon_name {
        el = el.child(icon(name, ICON_XS, t.ac));
    }
    el.child(SharedString::from(label.to_string()))
        .on_mouse_down(MouseButton::Left, on_click)
}

/// Tag chip with a leading label and a clickable remove button (`×`).
pub fn removable_tag_chip(
    t: &ActiveTheme,
    id: ElementId,
    label: &str,
    on_open: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_remove: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .h(px(22.0))
        .pl(px(8.0))
        .pr(px(5.0))
        .rounded(px(RADIUS_PILL))
        .bg(t.elevated)
        .border_1()
        .border_color(t.border_subtle)
        .font_family(crate::ui::fonts::ui_name())
        .text_size(px(11.5))
        .text_color(t.tx2)
        .child(
            div()
                .cursor_pointer()
                .hover(|s| s.text_color(t.ac))
                .child(SharedString::from(label.to_string()))
                .on_mouse_down(MouseButton::Left, on_open),
        )
        .child(
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .size(px(14.0))
                .rounded(px(RADIUS_PILL))
                .cursor_pointer()
                .hover(|s| s.bg(t.hover).text_color(t.danger))
                .child(icon("x", 10.0, t.tx3))
                .on_mouse_down(MouseButton::Left, on_remove),
        )
}

/// Checkbox toggle item with a crisp 15px square checkbox and label.
pub fn checkbox_toggle(
    t: &ActiveTheme,
    label: &str,
    checked: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let mut box_el = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(15.0))
        .rounded(px(RADIUS_S))
        .border_1()
        .border_color(if checked { t.ac } else { t.border_default })
        .bg(if checked { t.ac } else { t.elevated });
    if checked {
        box_el = box_el.child(icon("check", 11.0, t.ac_on));
    }
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .cursor_pointer()
        .child(box_el)
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(if checked {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if checked { t.tx } else { t.tx2 })
                .child(SharedString::from(label.to_string())),
        )
        .on_mouse_down(MouseButton::Left, on_click)
}

/// Pill-shaped switch view element (40x22).
pub fn toggle_view(t: &ActiveTheme, on: bool) -> Div {
    let knob_left = if on { 20.0 } else { 2.0 };
    div()
        .relative()
        .flex_none()
        .w(px(40.0))
        .h(px(22.0))
        .rounded(px(RADIUS_PILL))
        .cursor_pointer()
        .bg(if on { t.ac } else { t.active })
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left(px(knob_left))
                .size(px(18.0))
                .rounded_full()
                .bg(gpui::rgb(0xFFFFFF))
                .shadow(t.shadow_control()),
        )
}

/// Switch, 36x20 as in the settings page. `on_change` is called on click; the caller flips its value.
pub fn toggle(
    t: &ActiveTheme,
    on: bool,
    on_change: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    toggle_view(t, on).on_mouse_down(MouseButton::Left, on_change)
}

/// Segmented control: one segment per option, the selected one highlighted. `on_select` gets the
/// index of the clicked segment.
pub fn segmented(
    t: &ActiveTheme,
    options: &[impl AsRef<str>],
    selected: usize,
    on_select: PickIndex,
) -> Div {
    let mut control = div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(CONTROL_MD))
        .p(px(2.0))
        .gap(px(2.0))
        .rounded(px(RADIUS_M))
        .border_1()
        .border_color(t.border_subtle)
        .bg(t.input_bg)
        .font_family(crate::ui::fonts::ui_name());
    for (i, name) in options.iter().enumerate() {
        let on = i == selected;
        let mut seg = div()
            .flex()
            .items_center()
            .px(px(11.0))
            .h_full()
            .rounded(px(RADIUS_S))
            .text_size(px(12.5))
            .cursor_pointer()
            .whitespace_nowrap()
            .child(SharedString::from(name.as_ref().to_string()));
        if on {
            seg = seg
                .bg(t.control_bg)
                .text_color(t.tx)
                .font_weight(FontWeight::MEDIUM)
                .shadow(t.shadow_control());
        } else {
            let tx = t.tx;
            seg = seg.text_color(t.tx2).hover(move |s| s.text_color(tx));
        }
        let pick = on_select.clone();
        seg = seg.on_mouse_down(MouseButton::Left, move |_, window, cx| pick(&i, window, cx));
        control = control.child(seg);
    }
    control
}

/// Full-width equal-split segmented control for sidebars and inspector panels.
pub fn segmented_full(
    t: &ActiveTheme,
    options: &[impl AsRef<str>],
    selected: usize,
    on_select: PickIndex,
) -> Div {
    let mut control = div()
        .flex()
        .items_center()
        .w_full()
        .h(px(28.0))
        .p(px(2.0))
        .gap(px(2.0))
        .rounded(px(RADIUS_M))
        .border_1()
        .border_color(t.border_subtle)
        .bg(t.input_bg)
        .font_family(crate::ui::fonts::ui_name());
    for (i, name) in options.iter().enumerate() {
        let on = i == selected;
        let mut seg = div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .h_full()
            .rounded(px(RADIUS_S))
            .text_size(px(12.0))
            .cursor_pointer()
            .whitespace_nowrap()
            .child(SharedString::from(name.as_ref().to_string()));
        if on {
            seg = seg
                .bg(t.control_bg)
                .text_color(t.tx)
                .font_weight(FontWeight::MEDIUM)
                .shadow(t.shadow_control());
        } else {
            seg = seg.text_color(t.tx2).hover(|s| s.text_color(t.tx));
        }
        let pick = on_select.clone();
        seg = seg.on_mouse_down(MouseButton::Left, move |_, window, cx| pick(&i, window, cx));
        control = control.child(seg);
    }
    control
}

/// Icon-and-label segmented control for view-mode switchers (`compact = true` for header bars,
/// `compact = false` for the floating classic bottom pill).
pub fn segmented_icons(
    t: &ActiveTheme,
    options: &[(&'static str, &str)],
    selected: usize,
    compact: bool,
    on_select: PickIndex,
) -> Div {
    let mut control = if compact {
        div()
            .flex()
            .items_center()
            .h(px(26.0))
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(RADIUS_M))
            .bg(t.input_bg)
            .border_1()
            .border_color(t.border_subtle)
    } else {
        div()
            .flex()
            .p(px(3.0))
            .gap(px(2.0))
            .rounded(px(RADIUS_PILL))
            .bg(ActiveTheme::with_alpha(t.elevated, 0.92))
            .border_1()
            .border_color(t.border_default)
            .shadow(t.shadow_popover())
    }
    .font_family(crate::ui::fonts::ui_name());

    for (i, (ic, label)) in options.iter().enumerate() {
        let on = i == selected;
        let fg = if compact {
            if on { t.ac } else { t.tx3 }
        } else if on {
            t.ac_on
        } else {
            t.tx2
        };
        let mut seg = if compact {
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .h_full()
                .px(px(8.0))
                .rounded(px(RADIUS_S))
                .text_size(px(11.5))
                .child(icon(ic, 12.5, fg))
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .h(px(26.0))
                .px(px(12.0))
                .rounded(px(RADIUS_PILL))
                .text_size(px(12.0))
                .child(icon(ic, 14.0, fg))
        }
        .text_color(fg)
        .font_weight(if on || !compact {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .whitespace_nowrap()
        .cursor_pointer()
        .child(SharedString::from((*label).to_string()));

        if on {
            seg = if compact {
                seg.bg(t.control_bg).shadow(t.shadow_control())
            } else {
                seg.bg(t.ac)
            };
        } else {
            let hover = t.hover;
            let tx2 = t.tx2;
            seg = if compact {
                seg.hover(move |s| s.bg(hover).text_color(tx2))
            } else {
                seg.hover(move |s| s.bg(hover))
            };
        }
        let pick = on_select.clone();
        seg = seg.on_mouse_down(MouseButton::Left, move |_, window, cx| pick(&i, window, cx));
        control = control.child(seg);
    }
    control
}

/// Dropdown. The trigger shows `options[selected]`. While closed the trigger opens the list
/// (`on_open`); while open the list closes (`on_close`) on any mouse down outside it, and an option
/// click calls `on_pick` with its index. The trigger has no listener while the list is open, so one
/// click never both closes and reopens it. Keyboard: `select_action` on Up/Down/Enter/Escape.
///
/// The returned element is `relative`; place it where the dropdown should sit. Opens downward by
/// default; use `select_placed` when the trigger may sit near the bottom edge of a dialog.
#[allow(clippy::too_many_arguments)]
pub fn select(
    t: &ActiveTheme,
    options: &[&str],
    selected: usize,
    open: bool,
    highlight: usize,
    width: f32,
    on_open: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_pick: PickIndex,
) -> Div {
    select_placed(
        t, options, selected, open, highlight, width, false, on_open, on_close, on_pick,
    )
}

/// Dropdown with explicit upward/downward placement control (`open_upward = true` opens above the
/// trigger so controls near the bottom of a dialog never overflow its footer).
#[allow(clippy::too_many_arguments)]
pub fn select_placed(
    t: &ActiveTheme,
    options: &[&str],
    selected: usize,
    open: bool,
    highlight: usize,
    width: f32,
    open_upward: bool,
    on_open: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_pick: PickIndex,
) -> Div {
    let current = options.get(selected).copied().unwrap_or("");
    let is_light = t.mode == crate::theme::ThemeMode::Light;
    let closed_bg = if is_light { t.elevated } else { t.surface };
    let border_hover = t.border_hover;
    let mut trigger = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .w(px(width))
        .h(px(CONTROL_MD))
        .px(px(10.0))
        .rounded(px(RADIUS_M))
        .border_1()
        .border_color(if open { t.ac_line } else { t.border_default })
        .bg(if open { t.ac_soft } else { closed_bg })
        .when(!open, |d| {
            d.when(is_light, |d| d.shadow(t.shadow_control()))
                .hover(move |s| s.bg(t.surface).border_color(border_hover))
        })
        .font_family(crate::ui::fonts::ui_name())
        .text_size(px(13.0))
        .font_weight(if open {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if open { t.ac } else { t.tx })
        .cursor_pointer()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .truncate()
                .child(SharedString::from(current.to_string())),
        )
        .child(icon("chevron-down", 13.5, if open { t.ac } else { t.tx3 }));
    if !open {
        trigger = trigger.on_mouse_down(MouseButton::Left, on_open);
    }

    let mut wrap = div().relative().flex_none().w(px(width)).child(trigger);
    if open {
        let mut list = div()
            .id("controls-select-menu")
            .flex()
            .flex_col()
            .gap(px(2.0))
            .absolute()
            .left_0()
            .w_full()
            .max_h(px(200.0))
            .overflow_y_scroll()
            .p(px(4.0))
            .rounded(px(RADIUS_L))
            .border_1()
            .border_color(t.border_default)
            .bg(t.elevated)
            .shadow(t.shadow_popover())
            .occlude()
            .font_family(crate::ui::fonts::ui_name())
            .text_size(px(13.0))
            .text_color(t.tx)
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(on_close);
        list = if open_upward {
            list.bottom(px(CONTROL_MD + 4.0))
        } else {
            list.top(px(CONTROL_MD + 4.0))
        };
        for (i, name) in options.iter().enumerate() {
            let is_selected = i == selected;
            let on = i == highlight;
            let pick = on_pick.clone();
            let mut row = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .h(px(30.0))
                .px(px(10.0))
                .rounded(px(RADIUS_S))
                .cursor_pointer()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .truncate()
                        .font_weight(if is_selected {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if is_selected { t.ac } else { t.tx })
                        .child(SharedString::from(name.to_string())),
                );
            if is_selected {
                row = row.bg(t.ac_soft);
            } else if on {
                row = row.bg(t.hover);
            } else {
                row = row.hover(|s| s.bg(t.hover));
            }
            if is_selected {
                row = row.child(icon("check", 13.0, t.ac));
            }
            row = row.on_mouse_down(MouseButton::Left, move |_, window, cx| pick(&i, window, cx));
            list = list.child(row);
        }
        wrap = wrap.child(gpui::deferred(list).with_priority(10));
    }
    wrap
}

/// Checkbox, 16px. `on_change` is called on click; the caller flips its value.
pub fn checkbox(
    t: &ActiveTheme,
    checked: bool,
    on_change: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let is_light = t.mode == crate::theme::ThemeMode::Light;
    let mut boxed = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.0))
        .rounded(px(RADIUS_S))
        .border_1()
        .border_color(if checked { t.ac } else { t.border_default })
        .bg(if checked {
            t.ac
        } else if is_light {
            t.elevated
        } else {
            t.surface
        })
        .when(!checked && is_light, |d| d.shadow(t.shadow_control()))
        .cursor_pointer();
    if checked {
        boxed = boxed.child(icon("check", 11.0, t.ac_on));
    }
    boxed.on_mouse_down(MouseButton::Left, on_change)
}

/// Unified search bar shell for a borderless `LineInput`.
///
/// Wraps `input` in `div().flex_1().min_w_0().h_full()` so borderless `LineInput` never collapses
/// its placeholder or caret to 0px, and applies crisp surface/border/shadow styling in both light
/// and dark themes.
pub fn search_bar(
    t: &ActiveTheme,
    input: impl IntoElement,
    height: f32,
    active: bool,
    trailing: Option<AnyElement>,
) -> Div {
    let is_light = t.mode == crate::theme::ThemeMode::Light;
    let icon_sz = if height >= 34.0 { 15.0 } else { 13.5 };
    let mut bar = div()
        .flex()
        .items_center()
        .gap(px(7.0))
        .h(px(height))
        .px(px(10.0))
        .rounded(px(RADIUS_M))
        .bg(if is_light { t.elevated } else { t.surface })
        .border_1()
        .border_color(if active { t.ac_line } else { t.border_default })
        .when(is_light, |d| d.shadow(t.shadow_control()))
        .child(icon("search", icon_sz, if active { t.ac } else { t.tx3 }))
        .child(div().flex_1().min_w_0().h_full().child(input));
    if let Some(el) = trailing {
        bar = bar.child(el);
    }
    bar
}

/// Base container for a selectable list/menu row.
///
/// Uses soft accent fill (`t.ac_soft`) when selected and subtle hover (`t.hover`) otherwise,
/// ensuring consistent selection feedback across command palettes, pickers, history lists, and
/// search results.
pub fn selectable_row(t: &ActiveTheme, selected: bool) -> Div {
    let d = div().rounded(px(RADIUS_M)).cursor_pointer();
    if selected {
        d.bg(t.ac_soft)
    } else {
        d.hover(|s| s.bg(t.hover))
    }
}

/// Key cap chip, for example `Ctrl` or `Esc`.
pub fn kbd(t: &ActiveTheme, text: &str) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(px(6.0))
        .h(px(20.0))
        .rounded(px(RADIUS_S))
        .border_1()
        .border_b_2()
        .border_color(t.border_default)
        .bg(t.elevated)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.tx2)
        .whitespace_nowrap()
        .child(SharedString::from(text.to_string()))
}

fn badge_palette(t: &ActiveTheme, kind: BadgeKind) -> (gpui::Rgba, gpui::Rgba) {
    match kind {
        BadgeKind::Neutral => (t.tx2, t.hover),
        BadgeKind::Accent => (t.ac, t.ac_soft),
        BadgeKind::Ok => (t.ok, t.ok_soft),
        BadgeKind::Warn => (t.warn, t.warn_soft),
        BadgeKind::Danger => (t.danger, t.danger_soft),
    }
}

/// Small status label.
pub fn badge(t: &ActiveTheme, text: &str, kind: BadgeKind) -> Div {
    let (fg, bg) = badge_palette(t, kind);
    div()
        .flex_none()
        .px(px(6.5))
        .py(px(1.5))
        .rounded(px(RADIUS_S))
        .bg(bg)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_nowrap()
        .child(SharedString::from(text.to_string()))
}

/// Subtle semantic banner for settings tips, security notices, or passive status callouts.
pub fn callout_banner(t: &ActiveTheme, icon_name: &str, text: &str, kind: BadgeKind) -> Div {
    let (fg, bg) = badge_palette(t, kind);
    div()
        .flex()
        .items_start()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(RADIUS_M))
        .border_1()
        .border_color(t.border_subtle)
        .bg(bg)
        .font_family(crate::ui::fonts::ui_name())
        .child(
            div()
                .flex_none()
                .mt(px(2.0))
                .child(icon(icon_name, 14.0, fg)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(t.tx2)
                .child(SharedString::from(text.to_string())),
        )
}

/// Semantic callout banner with an action slot (`stacked == true`: actions below text;
/// `stacked == false`: action button trailing on the right).
pub fn callout_banner_action(
    t: &ActiveTheme,
    icon_name: &str,
    text: &str,
    kind: BadgeKind,
    actions: impl IntoElement,
    stacked: bool,
) -> Div {
    let soft_border = |c: gpui::Rgba| gpui::Rgba { a: 0.36, ..c };
    let (bg, border) = match kind {
        BadgeKind::Ok => (t.ok_soft, soft_border(t.ok)),
        BadgeKind::Warn => (t.warn_soft, soft_border(t.warn)),
        BadgeKind::Danger => (t.danger_soft, soft_border(t.danger)),
        BadgeKind::Accent => (t.ac_soft, t.ac_line),
        BadgeKind::Neutral => (t.panel, t.border_default),
    };
    let icon_box = icon_badge_box(t, icon_name, kind, 28.0);
    let msg = div()
        .flex_1()
        .min_w_0()
        .text_size(px(12.5))
        .line_height(px(18.0))
        .text_color(t.tx)
        .child(SharedString::from(text.to_string()));
    if stacked {
        div()
            .flex()
            .items_start()
            .gap(px(10.0))
            .p(px(12.0))
            .rounded(px(RADIUS_M))
            .border_1()
            .border_color(border)
            .bg(bg)
            .font_family(crate::ui::fonts::ui_name())
            .child(icon_box)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_col()
                    .gap(px(8.0))
                    .child(msg)
                    .child(actions),
            )
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(RADIUS_M))
            .border_1()
            .border_color(border)
            .bg(bg)
            .font_family(crate::ui::fonts::ui_name())
            .child(icon_box)
            .child(msg)
            .child(div().flex_none().child(actions))
    }
}

/// Square rounded icon box with soft semantic tint (e.g. inside banners, tiles, and cards).
pub fn icon_badge_box(t: &ActiveTheme, icon_name: &str, kind: BadgeKind, size: f32) -> Div {
    let (fg, bg) = match kind {
        BadgeKind::Neutral => (t.tx2, t.input_bg),
        other => badge_palette(t, other),
    };
    let icon_sz = (size * 0.52).clamp(13.0, 20.0);
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(RADIUS_M))
        .bg(bg)
        .child(icon(icon_name, icon_sz, fg))
}

/// Semantic top status banner for settings pages: elevated icon box + title/subtitle + right action.
pub fn status_banner(
    t: &ActiveTheme,
    icon_name: &str,
    title: &str,
    subtitle: Option<&str>,
    kind: BadgeKind,
    trailing: impl IntoElement,
) -> Div {
    let soft_border = |c: gpui::Rgba| gpui::Rgba { a: 0.36, ..c };
    let (bg, border, fg, title_fg) = match kind {
        BadgeKind::Ok => (t.ok_soft, soft_border(t.ok), t.ok, t.ok),
        BadgeKind::Warn => (t.warn_soft, soft_border(t.warn), t.warn, t.warn),
        BadgeKind::Danger => (t.danger_soft, soft_border(t.danger), t.danger, t.danger),
        BadgeKind::Accent => (t.ac_soft, t.ac_line, t.ac, t.tx),
        BadgeKind::Neutral => (t.panel, t.border_default, t.tx2, t.tx),
    };
    let mut text_col = div()
        .flex()
        .flex_1()
        .min_w_0()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(title_fg)
                .child(SharedString::from(title.to_string())),
        );
    if let Some(sub) = subtitle
        && !sub.is_empty()
    {
        text_col = text_col.child(
            div()
                .text_size(px(11.5))
                .line_height(px(16.0))
                .text_color(t.tx2)
                .child(SharedString::from(sub.to_string())),
        );
    }
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .w_full()
        .px(px(14.0))
        .py(px(11.0))
        .rounded(px(RADIUS_M))
        .bg(bg)
        .border_1()
        .border_color(border)
        .font_family(crate::ui::fonts::ui_name())
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(32.0))
                        .rounded(px(8.0))
                        .bg(t.elevated)
                        .border_1()
                        .border_color(t.border_subtle)
                        .child(icon(icon_name, 16.0, fg)),
                )
                .child(text_col),
        )
        .child(div().flex_none().child(trailing))
}

/// Small caption above a group of rows or a settings card, with an optional leading icon.
pub fn section_title_icon(t: &ActiveTheme, icon_name: Option<&str>, text: &str) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pt(px(14.0))
        .pb(px(6.0))
        .font_family(crate::ui::fonts::ui_name())
        .text_size(px(12.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.tx2);
    if let Some(name) = icon_name {
        row = row.child(icon(name, 13.0, t.tx3));
    }
    row.child(SharedString::from(text.to_string()))
}

/// Small caption above a group of rows or a settings card.
pub fn section_title(t: &ActiveTheme, text: &str) -> Div {
    section_title_icon(t, None, text)
}

/// Elevated rounded card container for grouping settings rows on `t.surface`.
pub fn setting_card(t: &ActiveTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(RADIUS_L))
        .border_1()
        .border_color(t.border_subtle)
        .bg(t.elevated)
        .px(px(18.0))
        .py(px(4.0))
}

fn form_row_header(
    t: &ActiveTheme,
    title: &str,
    description: &str,
    control: impl IntoElement,
) -> Div {
    let left = div()
        .flex()
        .flex_1()
        .flex_col()
        .gap(px(2.0))
        .min_w(px(170.0))
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.tx)
                .child(SharedString::from(title.to_string())),
        )
        .child(
            div()
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(t.tx3)
                .child(SharedString::from(description.to_string())),
        );
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(20.0))
        .child(left)
        .child(control)
}

/// Stacked form block: optional icon + title + description on top, multi-item control row below.
/// Ideal for chip groups, style pickers, and multi-field blocks without squeezing the title column.
pub fn form_block(
    t: &ActiveTheme,
    title: &str,
    description: &str,
    icon_name: Option<&str>,
    content: impl IntoElement,
    last: bool,
) -> Div {
    let mut header = div().flex().items_center().gap(px(6.0));
    if let Some(name) = icon_name {
        header = header.child(icon(name, 14.0, t.tx2));
    }
    header = header.child(
        div()
            .text_size(px(13.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.tx)
            .child(SharedString::from(title.to_string())),
    );

    let mut row = div()
        .flex()
        .flex_col()
        .w_full()
        .py(px(13.0))
        .font_family(crate::ui::fonts::ui_name())
        .child(header);
    if !description.is_empty() {
        row = row.child(
            div()
                .pt(px(2.0))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(t.tx3)
                .child(SharedString::from(description.to_string())),
        );
    }
    row = row.child(div().w_full().pt(px(8.0)).child(content));
    if !last {
        row = row.border_b_1().border_color(t.line_soft);
    }
    row
}

/// Settings row: title and description on the left, `control` on the right, a thin separator
/// below unless `last`.
pub fn form_row(
    t: &ActiveTheme,
    title: &str,
    description: &str,
    control: impl IntoElement,
    last: bool,
) -> Div {
    let mut row = div()
        .flex()
        .flex_col()
        .w_full()
        .py(px(13.0))
        .font_family(crate::ui::fonts::ui_name())
        .child(form_row_header(t, title, description, control));
    if !last {
        row = row.border_b_1().border_color(t.line_soft);
    }
    row
}

/// Settings row with an embedded secondary block (e.g. preset chips or inline font picker) kept
/// inside the same row boundary above its separator.
pub fn form_row_with_extra(
    t: &ActiveTheme,
    title: &str,
    description: &str,
    control: impl IntoElement,
    extra: impl IntoElement,
    last: bool,
) -> Div {
    let mut row = div()
        .flex()
        .flex_col()
        .w_full()
        .py(px(13.0))
        .font_family(crate::ui::fonts::ui_name())
        .child(form_row_header(t, title, description, control))
        .child(div().w_full().pt(px(8.0)).child(extra));
    if !last {
        row = row.border_b_1().border_color(t.line_soft);
    }
    row
}

/// Integrated compact stepper (`− | value | +`) with unified outer border and height.
pub fn stepper(
    t: &ActiveTheme,
    value_el: impl IntoElement,
    can_dec: bool,
    can_inc: bool,
    on_dec: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_inc: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let dec = step_btn(t, "−", true, can_dec, on_dec);
    let inc = step_btn(t, "+", false, can_inc, on_inc);

    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(CONTROL_MD))
        .rounded(px(RADIUS_M))
        .border_1()
        .border_color(t.border_default)
        .bg(t.surface)
        .overflow_hidden()
        .font_family(crate::ui::fonts::ui_name())
        .child(dec)
        .child(value_el)
        .child(inc)
}

fn step_btn(
    t: &ActiveTheme,
    label: &'static str,
    border_right: bool,
    enabled: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let mut b = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(28.0))
        .h_full()
        .text_size(px(14.5))
        .child(label);
    b = if border_right {
        b.border_r_1().border_color(t.border_subtle)
    } else {
        b.border_l_1().border_color(t.border_subtle)
    };
    if enabled {
        let hover_bg = t.hover;
        let hover_tx = t.tx;
        b.cursor_pointer()
            .text_color(t.tx2)
            .hover(move |s| s.bg(hover_bg).text_color(hover_tx))
            .on_mouse_down(MouseButton::Left, on_click)
    } else {
        b.text_color(gpui::Rgba {
            a: t.tx3.a * 0.4,
            ..t.tx3
        })
    }
}

fn slider_fraction(x: Pixels, bounds: Option<Bounds<Pixels>>) -> Option<f32> {
    let b = bounds?;
    let w = f32::from(b.size.width).max(1.0);
    Some(((f32::from(x) - f32::from(b.origin.x)) / w).clamp(0.0, 1.0))
}

/// Interactive horizontal slider with click-to-seek, drag, wheel nudging, and optional default tick.
#[allow(clippy::too_many_arguments)]
pub fn slider(
    id: impl Into<ElementId>,
    t: &ActiveTheme,
    width: f32,
    fraction: f32,
    default_fraction: Option<f32>,
    bounds_cell: Rc<Cell<Option<Bounds<Pixels>>>>,
    on_change: impl Fn(&f32, &mut Window, &mut App) + 'static,
    on_wheel: impl Fn(&i32, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let f = clamp_fraction(fraction);
    let on_change = Rc::new(on_change);
    let on_down = on_change.clone();
    let on_move = on_change;
    let down_cell = bounds_cell.clone();
    let move_cell = bounds_cell.clone();
    let paint_cell = bounds_cell;

    let mut track = div()
        .relative()
        .w_full()
        .h(px(4.0))
        .rounded(px(RADIUS_PILL))
        .bg(t.active);

    if let Some(df) = default_fraction {
        let df = clamp_fraction(df);
        track = track.child(
            div()
                .absolute()
                .top(px(-2.0))
                .left(relative(df))
                .ml(px(-1.0))
                .w(px(2.0))
                .h(px(8.0))
                .rounded(px(1.0))
                .bg(gpui::Rgba {
                    a: t.tx3.a * 0.45,
                    ..t.tx3
                }),
        );
    }

    track = track
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(relative(f))
                .rounded(px(RADIUS_PILL))
                .bg(t.ac),
        )
        .child(
            div()
                .absolute()
                .top(px(-5.0))
                .left(relative(f))
                .ml(px(-7.0))
                .size(px(14.0))
                .rounded_full()
                .bg(gpui::rgb(0xFFFFFF))
                .border_2()
                .border_color(t.ac)
                .shadow(t.shadow_control()),
        );

    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .w(px(width))
        .h(px(24.0))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
            if let Some(next) = slider_fraction(ev.position.x, down_cell.get()) {
                on_down(&next, window, cx);
            }
            cx.stop_propagation();
        })
        .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
            if ev.pressed_button == Some(MouseButton::Left)
                && let Some(next) = slider_fraction(ev.position.x, move_cell.get())
            {
                on_move(&next, window, cx);
            }
        })
        // Only nudge on Shift+wheel so ordinary scrolling through settings pages never
        // accidentally alters slider values.
        .on_scroll(move |ev: &ScrollEvent, window, cx| {
            if !ev.modifiers.shift {
                return;
            }
            let delta = ev.delta.pixel_delta(px(20.0));
            let primary = if delta.y.abs() >= delta.x.abs() {
                f32::from(delta.y)
            } else {
                f32::from(delta.x)
            };
            if primary.abs() > 0.5 {
                let dir = if primary > 0.0 { 1 } else { -1 };
                on_wheel(&dir, window, cx);
            }
            cx.stop_propagation();
        })
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, _, _| paint_cell.set(Some(bounds)),
            )
            .absolute()
            .inset_0(),
        )
        .child(track)
}

/// Determinate progress bar, 6px high. `fraction` is clamped to 0..=1.
pub fn progress_bar(t: &ActiveTheme, fraction: f32) -> Div {
    let f = clamp_fraction(fraction);
    div()
        .w_full()
        .h(px(6.0))
        .rounded(px(RADIUS_PILL))
        .bg(t.active)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(f))
                .rounded(px(RADIUS_PILL))
                .bg(t.ac),
        )
}

/// Clamps a progress value to 0..=1 (NaN counts as 0).
pub fn clamp_fraction(f: f32) -> f32 {
    if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) }
}

/// Square icon-only button that swaps to a spinning loader and disables clicks while `loading` is true.
pub fn icon_button_loading(
    t: &ActiveTheme,
    id: impl Into<ElementId>,
    icon_name: &str,
    size: IconBtnSize,
    loading: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    if !loading {
        return icon_button_sized(t, icon_name, size, on_click);
    }
    let (box_sz, icon_sz, radius) = match size {
        IconBtnSize::Medium => (28.0, 15.0, RADIUS_M),
        IconBtnSize::Small => (24.0, 14.0, RADIUS_S),
        IconBtnSize::Xs => (20.0, 12.0, RADIUS_S),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(box_sz))
        .rounded(px(radius))
        .bg(t.ac_soft)
        .child(spinner_colored(id, icon_sz, t.ac))
}

/// Rotating spinner, `size` px. Uses `loader-2.svg` turned by an 850 ms repeating animation.
pub fn spinner(t: &ActiveTheme, size: f32) -> AnyElement {
    spinner_colored("widgets-spinner", size, t.ac)
}

/// Rotating arc spinner with an explicit animation `id` and tint `color`.
pub fn spinner_colored(id: impl Into<ElementId>, size: f32, color: gpui::Rgba) -> AnyElement {
    svg()
        .path("icons/loader-2.svg")
        .size(px(size))
        .flex_none()
        .text_color(color)
        .with_animation(
            id,
            Animation::new(Duration::from_millis(850)).repeat(),
            |el, delta| el.with_transformation(Transformation::rotate(percentage(delta))),
        )
        .into_any_element()
}

/// Thin animated indeterminate progress bar for asynchronous operations with unknown total size.
pub fn indeterminate_progress_bar(t: &ActiveTheme, id: impl Into<ElementId>) -> AnyElement {
    let ac = t.ac;
    div()
        .relative()
        .flex_none()
        .w_full()
        .h(px(3.0))
        .rounded(px(RADIUS_PILL))
        .bg(t.ac_soft)
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(relative(0.36))
                .rounded(px(RADIUS_PILL))
                .bg(ac)
                .with_animation(
                    id,
                    Animation::new(Duration::from_millis(1250)).repeat(),
                    |el, delta| {
                        let offset = -0.36 + 1.36 * delta;
                        el.left(relative(offset))
                    },
                ),
        )
        .into_any_element()
}

/// Standard async loading banner: spinning arc, title, optional subtitle, and bottom animated bar.
pub fn loading_banner(
    t: &ActiveTheme,
    id: impl Into<ElementId>,
    title: &str,
    subtitle: Option<&str>,
) -> Div {
    let base_id = id.into();
    let spin_id = ElementId::Name(SharedString::from(format!("{base_id:?}-spin")));
    let bar_id = ElementId::Name(SharedString::from(format!("{base_id:?}-bar")));
    let mut text_col = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.tx)
                .child(SharedString::from(title.to_string())),
        );
    if let Some(sub) = subtitle.filter(|s| !s.is_empty()) {
        text_col = text_col.child(
            div()
                .text_size(px(11.5))
                .line_height(px(16.0))
                .text_color(t.tx3)
                .child(SharedString::from(sub.to_string())),
        );
    }
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .rounded(px(RADIUS_M))
        .bg(t.ac_soft)
        .border_1()
        .border_color(t.ac_line)
        .overflow_hidden()
        .font_family(crate::ui::fonts::ui_name())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .px(px(12.0))
                .py(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(26.0))
                        .rounded(px(RADIUS_S))
                        .bg(t.elevated)
                        .border_1()
                        .border_color(t.ac_line)
                        .child(spinner_colored(spin_id, 14.0, t.ac)),
                )
                .child(text_col),
        )
        .child(indeterminate_progress_bar(t, bar_id))
}

/// Centred placeholder for an empty list or panel.
pub fn empty_state(t: &ActiveTheme, icon_name: &str, title: &str, text: &str) -> Div {
    let mut el = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .py(px(28.0))
        .px(px(16.0))
        .font_family(crate::ui::fonts::ui_name())
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(42.0))
                .rounded(px(12.0))
                .bg(t.input_bg)
                .border_1()
                .border_color(t.border_subtle)
                .child(icon(icon_name, 20.0, t.tx3)),
        )
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.tx2)
                .child(SharedString::from(title.to_string())),
        );
    if !text.is_empty() {
        el = el.child(
            div()
                .max_w(px(260.0))
                .text_center()
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(t.tx3)
                .child(SharedString::from(text.to_string())),
        );
    }
    el
}

// ----- pure helpers for keyboard navigation -----

/// What a dropdown or menu key press asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListAction {
    /// Highlight this index.
    Highlight(usize),
    /// Choose this index and close.
    Pick(usize),
    Close,
    /// Not a list key.
    Ignore,
}

/// Dropdown keys. `key` is the keystroke key name (`up`, `down`, `enter`, `escape`). Up and Down
/// stop at the ends of the list. With no `len`, only Escape closes.
pub fn select_action(key: &str, highlight: usize, len: usize) -> ListAction {
    match key {
        "escape" => ListAction::Close,
        _ if len == 0 => ListAction::Ignore,
        "down" => ListAction::Highlight((highlight + 1).min(len - 1)),
        "up" => ListAction::Highlight(highlight.saturating_sub(1)),
        "enter" => ListAction::Pick(highlight.min(len - 1)),
        _ => ListAction::Ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_navigation_clamps_at_both_ends() {
        assert_eq!(select_action("down", 0, 3), ListAction::Highlight(1));
        assert_eq!(select_action("down", 2, 3), ListAction::Highlight(2));
        assert_eq!(select_action("up", 0, 3), ListAction::Highlight(0));
        assert_eq!(select_action("up", 2, 3), ListAction::Highlight(1));
    }

    #[test]
    fn select_enter_and_escape() {
        assert_eq!(select_action("enter", 1, 3), ListAction::Pick(1));
        assert_eq!(select_action("enter", 9, 3), ListAction::Pick(2));
        assert_eq!(select_action("escape", 0, 0), ListAction::Close);
        assert_eq!(select_action("a", 0, 3), ListAction::Ignore);
        assert_eq!(select_action("down", 0, 0), ListAction::Ignore);
        assert_eq!(select_action("enter", 0, 0), ListAction::Ignore);
    }

    #[test]
    fn progress_fraction_is_clamped() {
        assert_eq!(clamp_fraction(-1.0), 0.0);
        assert_eq!(clamp_fraction(0.25), 0.25);
        assert_eq!(clamp_fraction(3.0), 1.0);
        assert_eq!(clamp_fraction(f32::NAN), 0.0);
    }
}
