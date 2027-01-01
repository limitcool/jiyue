//! Interface style onboarding modal and reusable style preview cards.

use gpui::{
    AnyElement, Context, FontWeight, MouseButton, Rgba, SharedString, Stateful, div, prelude::*,
    px, relative,
};

use crate::theme::{ActiveTheme, RADIUS_M, RADIUS_S, RADIUS_XL, ThemeKind, UiStyle};
use crate::ui::display_family;
use crate::ui::icons::icon;
use crate::ui::widgets::controls::{ButtonKind, ButtonSize, button_sized};
use crate::{AppCommand, RustdianApp};

/// Mini visual layout preview card shared by the onboarding modal and Settings -> Appearance.
pub fn style_preview_card(
    t: &ActiveTheme,
    style: UiStyle,
    selected: bool,
    compact: bool,
    cx: &mut Context<RustdianApp>,
) -> Stateful<gpui::Div> {
    let thumb_h = if compact { 88.0 } else { 118.0 };
    let border = if selected { t.ac } else { t.border_default };
    let line_col = Rgba { a: 0.25, ..t.tx2 };
    let soft_line = Rgba { a: 0.14, ..t.tx3 };

    let skeleton = match style {
        UiStyle::PaperFloat => {
            // Activity rail + flat sidebar + rounded floating sheet + header mode pill.
            div()
                .relative()
                .w_full()
                .h(px(thumb_h))
                .rounded(px(RADIUS_M))
                .overflow_hidden()
                .bg(t.canvas)
                .when(selected, |d| d.border_2().border_color(border))
                .when(!selected, |d| d.border_1().border_color(border))
                .flex()
                .flex_row()
                .child(div().w(px(12.0)).h_full())
                .child(
                    div()
                        .w(relative(0.24))
                        .h_full()
                        .p(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().w(px(26.0)).h(px(4.0)).rounded(px(2.0)).bg(line_col))
                        .child(div().w(px(32.0)).h(px(3.0)).rounded(px(2.0)).bg(soft_line))
                        .child(div().w(px(22.0)).h(px(3.0)).rounded(px(2.0)).bg(soft_line)),
                )
                .child(
                    div().flex_1().h_full().p(px(6.0)).child(
                        div()
                            .relative()
                            .size_full()
                            .rounded(px(RADIUS_M))
                            .bg(t.surface)
                            .p(px(8.0))
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().w(px(34.0)).h(px(4.0)).rounded(px(2.0)).bg(t.ac))
                                    .child(
                                        div().w(px(24.0)).h(px(6.0)).rounded(px(3.0)).bg(t.panel),
                                    ),
                            )
                            .child(div().w(px(68.0)).h(px(3.5)).rounded(px(2.0)).bg(line_col))
                            .child(div().w(px(56.0)).h(px(3.5)).rounded(px(2.0)).bg(soft_line))
                            .child(div().w_full().h(px(16.0)).rounded(px(4.0)).bg(t.input_bg)),
                    ),
                )
        }
        UiStyle::Minimal => {
            // Inset floating sidebar card (no activity rail) + large floating reading sheet + header pill.
            div()
                .relative()
                .w_full()
                .h(px(thumb_h))
                .rounded(px(RADIUS_M))
                .overflow_hidden()
                .bg(t.canvas)
                .when(selected, |d| d.border_2().border_color(border))
                .when(!selected, |d| d.border_1().border_color(border))
                .p(px(6.0))
                .flex()
                .flex_row()
                .gap(px(6.0))
                .child(
                    div()
                        .w(relative(0.25))
                        .h_full()
                        .rounded(px(RADIUS_M))
                        .bg(t.panel)
                        .p(px(5.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().w_full().h(px(5.0)).rounded(px(2.0)).bg(t.ac_soft))
                        .child(div().w(px(28.0)).h(px(3.0)).rounded(px(2.0)).bg(line_col))
                        .child(div().w(px(22.0)).h(px(3.0)).rounded(px(2.0)).bg(soft_line)),
                )
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .rounded(px(RADIUS_M))
                        .bg(t.surface)
                        .p(px(8.0))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().w(px(38.0)).h(px(4.0)).rounded(px(2.0)).bg(t.ac))
                                .child(div().w(px(26.0)).h(px(6.0)).rounded(px(3.0)).bg(t.panel)),
                        )
                        .child(div().w(px(76.0)).h(px(3.5)).rounded(px(2.0)).bg(line_col))
                        .child(div().w(px(62.0)).h(px(3.5)).rounded(px(2.0)).bg(soft_line))
                        .child(div().w(px(70.0)).h(px(3.5)).rounded(px(2.0)).bg(soft_line)),
                )
        }
        UiStyle::Classic => {
            // Full workbench: activity rail + sharp 1px grid borders + bottom floating mode pill.
            div()
                .relative()
                .w_full()
                .h(px(thumb_h))
                .rounded(px(RADIUS_M))
                .overflow_hidden()
                .bg(t.surface)
                .when(selected, |d| d.border_2().border_color(border))
                .when(!selected, |d| d.border_1().border_color(border))
                .flex()
                .flex_row()
                .child(
                    div()
                        .w(px(12.0))
                        .h_full()
                        .rounded_l(px((RADIUS_M - 2.0).max(2.0)))
                        .bg(t.chrome)
                        .border_r_1()
                        .border_color(t.border_default),
                )
                .child(
                    div()
                        .w(relative(0.22))
                        .h_full()
                        .bg(t.panel)
                        .border_r_1()
                        .border_color(t.border_default)
                        .p(px(5.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().w(px(24.0)).h(px(3.5)).rounded(px(2.0)).bg(line_col))
                        .child(div().w(px(28.0)).h(px(3.0)).rounded(px(2.0)).bg(soft_line)),
                )
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .h_full()
                        .p(px(7.0))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(div().w(px(36.0)).h(px(4.0)).rounded(px(2.0)).bg(t.ac))
                        .child(
                            div()
                                .w_full()
                                .h(px(20.0))
                                .rounded(px(3.0))
                                .bg(t.input_bg)
                                .border_1()
                                .border_color(t.border_default),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom(px(5.0))
                                .left(relative(0.32))
                                .w(px(34.0))
                                .h(px(8.0))
                                .rounded(px(4.0))
                                .bg(t.ac),
                        ),
                )
        }
    };

    let border_hover = t.border_hover;
    let preview_box = skeleton
        .when(!selected, |d| {
            d.hover(move |s| s.border_color(border_hover))
        })
        .when(selected, |d| {
            d.child(
                div()
                    .absolute()
                    .right(px(6.0))
                    .top(px(6.0))
                    .size(px(16.0))
                    .rounded(px(RADIUS_S))
                    .bg(t.ac)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("check", 10.0, t.ac_on)),
            )
        });

    let title_row = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(if compact { 12.5 } else { 14.0 }))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if selected { t.ac } else { t.tx })
                .child(SharedString::from(style.localized_name())),
        )
        .when(style == UiStyle::PaperFloat && !compact, |d| {
            d.child(
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(RADIUS_S))
                    .bg(t.ac_soft)
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.ac)
                    .child(SharedString::from(crate::t!(
                        "onboarding-style-recommended"
                    ))),
            )
        });

    div()
        .id(SharedString::from(format!(
            "ui_style_card_{}",
            style.as_str()
        )))
        .flex()
        .flex_1()
        .min_w_0()
        .flex_col()
        .items_start()
        .gap(px(6.0))
        .p(px(if compact { 4.0 } else { 10.0 }))
        .rounded(px(RADIUS_M + 2.0))
        .when(selected && !compact, |d| d.bg(t.ac_soft))
        .when(!compact, |d| d.hover(|s| s.bg(t.hover)))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                this.run_command(AppCommand::SetUiStyle(style));
                cx.notify();
            }),
        )
        .child(preview_box)
        .child(title_row)
        .when(!compact, |d| {
            d.child(
                div()
                    .w_full()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(t.tx3)
                    .child(SharedString::from(style.localized_desc())),
            )
        })
}

/// First-launch (or manually reopened) UI style selection modal with live preview.
pub fn render_onboarding(app: &RustdianApp, cx: &mut Context<RustdianApp>) -> AnyElement {
    let t = app.theme;

    let mut style_cards = div().flex().w_full().items_start().gap(px(14.0));
    for style in UiStyle::all() {
        style_cards = style_cards.child(style_preview_card(
            &t,
            style,
            app.ui_style == style,
            false,
            cx,
        ));
    }

    let mut theme_dots = div().flex().items_center().gap(px(8.0));
    for kind in ThemeKind::all() {
        let p = ActiveTheme::from_kind(kind);
        let active = kind == t.kind;
        theme_dots = theme_dots.child(
            div()
                .id(SharedString::from(format!(
                    "onboard_theme_{}",
                    kind.name_zh()
                )))
                .flex()
                .items_center()
                .gap(px(5.0))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(RADIUS_M))
                .cursor_pointer()
                .border_1()
                .border_color(if active { t.ac } else { t.border_default })
                .bg(if active { t.ac_soft } else { t.surface })
                .hover(|s| s.border_color(t.ac))
                .child(div().size(px(10.0)).rounded(px(5.0)).bg(p.ac))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(if active { t.ac } else { t.tx2 })
                        .child(SharedString::from(kind.localized_name())),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.run_command(AppCommand::SetTheme(kind));
                        cx.notify();
                    }),
                ),
        );
    }

    let confirm_btn = button_sized(
        &t,
        &crate::t!("onboarding-style-confirm"),
        ButtonKind::Primary,
        ButtonSize::Medium,
        Some("check"),
        cx.listener(|this, _, _, cx| {
            this.run_command(AppCommand::ConfirmStyleOnboarding);
            cx.notify();
        }),
    );

    let dialog =
        div()
            .w(px(760.0))
            .rounded(px(RADIUS_XL))
            .bg(t.elevated)
            .border_1()
            .border_color(t.border_default)
            .shadow(t.shadow_modal())
            .p(px(26.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icon("sparkles", 20.0, t.ac))
                                    .child(
                                        div()
                                            .font_family(display_family(&t))
                                            .text_size(px(21.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.tx)
                                            .child(SharedString::from(crate::t!(
                                                "onboarding-style-title"
                                            ))),
                                    ),
                            )
                            .child(
                                div().text_size(px(13.0)).text_color(t.tx3).child(
                                    SharedString::from(crate::t!("onboarding-style-subtitle")),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .id("onboarding_close")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.0))
                            .rounded(px(RADIUS_S))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.hover))
                            .child(icon("x", 16.0, t.tx3))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.run_command(AppCommand::ConfirmStyleOnboarding);
                                    cx.notify();
                                }),
                            ),
                    ),
            )
            .child(style_cards)
            .child(
                div()
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(div().text_size(px(12.0)).text_color(t.tx3).child(
                                SharedString::from(crate::t!("onboarding-style-theme-hint")),
                            ))
                            .child(theme_dots),
                    )
                    .child(confirm_btn),
            );

    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(t.scrim) // ui-ssot-allow: dedicated full-screen overlay shell
        .occlude()
        .font_family(crate::ui::fonts::ui_name())
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.run_command(AppCommand::ConfirmStyleOnboarding);
                cx.notify();
            }),
        )
        .child(dialog)
        .into_any_element()
}
